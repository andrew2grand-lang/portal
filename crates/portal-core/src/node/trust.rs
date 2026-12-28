//! Trusted devices: keeping a link to each one, and settings that touch trust.

use std::net::SocketAddr;
use std::time::{Duration, Instant};

use super::effort::{Away, Out};
use super::{Node, Purpose};
use crate::events::{ReachStep, Tone};
use crate::model::{DeviceId, Incoming, Role};
use crate::net::discovery::Via;
use crate::net::link::Link;
use crate::net::networks;
use crate::proto::{ErrorCode, Msg};

/// Don't keep re-dialling the same better path if it doesn't answer, or the
/// other side doesn't want it: each time that changes nothing, three times as
/// long until the next (at most ten minutes), until the network changes.
const UPGRADE_EVERY: Duration = Duration::from_secs(10);
const UPGRADE_AT_LEAST: Duration = Duration::from_secs(600);

fn next_upgrade(tried: u32) -> Duration {
    (UPGRADE_EVERY * 3u32.pow(tried.saturating_sub(1).min(6))).min(UPGRADE_AT_LEAST)
}
/// A sighting this recent counts as "found just now".
const FRESH: Duration = Duration::from_secs(10);
/// A sign of a computer doesn't start another try at an address where one
/// began this recently.
const SIGN_APART: Duration = Duration::from_millis(500);
/// How often to check back with a device that disconnected from us.
const REMOTE_DISCONNECTED_WAIT: Duration = Duration::from_secs(60);

/// The addresses known at the two ends of a link.
#[derive(Default)]
pub(super) struct Ends {
    /// Where the link reaches the other computer.
    addr: Option<SocketAddr>,
    /// What this computer told it of its own addresses…
    told: Vec<String>,
    /// …and what it told of its.
    theirs: Vec<SocketAddr>,
}

/// Partial settings change from the UI.
#[derive(Clone, Debug, Default, serde::Deserialize)]
// Every field may be left out: the window sends only what changed. Without
// this, the one plain bool (clear_receive_note) made every other patch fail
// to deserialize, so Settings did nothing in 0.5.0-beta.1.
#[serde(rename_all = "camelCase", default)]
pub struct SettingsPatch {
    pub device_name: Option<String>,
    pub receive_dir: Option<std::path::PathBuf>,
    /// (with `receive_dir`, by the core itself: which folder was chosen for it)
    #[serde(skip)]
    pub chosen_dir: Option<std::path::PathBuf>,
    pub skip_junk: Option<bool>,
    pub auto_update: Option<bool>,
    /// "Get test builds"
    pub test_builds: Option<bool>,
    /// On: agree to sync with every paired device; off: "Turn off clipboard
    /// sync" (with every device). Per device: `Core::set_clip_sync`.
    pub clipboard_sync: Option<bool>,
    /// The Send clipboard shortcut ("" puts the default back).
    pub clipboard_shortcut: Option<String>,
    /// Where files and the clipboard go: the devices ticked (remembered).
    pub send_to: Option<Vec<DeviceId>>,
    /// System, Light or Dark
    pub appearance: Option<crate::model::Appearance>,
    /// "A folder for each device"
    pub folder_per_device: Option<bool>,
    /// Mission 05 §4: how received files are put away, and their dates.
    pub receive_mode: Option<crate::store::ReceiveMode>,
    /// More than fifty at once (Mission 11 §4.5)
    pub many: Option<crate::store::Many>,
    /// Off: Received asks once more where files go (Help → Show tips again).
    pub place_asked: Option<bool>,
    pub keep_dates: Option<bool>,
    /// Mission 08 §2.4 and §2.5.
    pub bring_forward: Option<bool>,
    pub show_popups: Option<bool>,
    pub say_not_shared: Option<bool>,
    pub edge_light: Option<bool>,
    /// The one-time note about received files was read.
    pub clear_receive_note: bool,
    /// "Show it as" (Mission 09 §2.3)
    pub device_kind: Option<crate::model::KindChoice>,
    /// The welcome and the tour: done, or again (Mission 09)
    pub first_run: Option<crate::model::FirstRun>,
}

impl Node {
    /// Sends what's due to find the paired computers that are away, and the
    /// ones a person is looking for. `effort` decides what and when, and
    /// nothing else in the core sends anything for that.
    pub(super) fn reach_out(&mut self) {
        if self.asleep() {
            return; // whatever is tried now goes silent in a moment
        }
        let now = Instant::now();
        self.tries.forget_lost(now);
        let away: Vec<Away> = self
            .store
            .peers()
            .iter()
            .filter(|p| p.trusted && !p.disconnected && self.link_for(&p.id).is_none())
            .map(|p| Away { id: p.id.clone(), waits: self.under_way_with(&p.id) })
            // (awake for a moment, with the lid shut: nobody else is looked for)
            .filter(|a| a.waits || !self.half_awake())
            .collect();
        if self.half_awake() && away.is_empty() {
            return;
        }
        let online = !self.offline();
        let strangers = self.strangers();
        for out in self.effort.due(now, online, &away, strangers) {
            match (out, &self.discovery) {
                (Out::Try(id), _) => self.try_all(&id, now),
                (Out::Announce, Some(d)) => {
                    d.announce();
                    self.sent.announces += 1;
                }
                (Out::Ask, Some(d)) => {
                    d.ask();
                    self.sent.asks += 1;
                }
                (Out::Rest, Some(d)) => d.rest(),
                (Out::Sweep, Some(d)) => {
                    d.sweep();
                    self.sent.sweeps += 1;
                    self.say("search", "Asking every address on this network directly", None, Some(Tone::Dim));
                }
                (Out::StopSweep, Some(d)) => d.stop_sweep(),
                (_, None) => {} // tests without discovery
            }
        }
    }

    /// How many computers that aren't paired are on the list.
    pub(super) fn strangers(&self) -> usize {
        self.peers.keys().filter(|id| !self.store.peer(id).is_some_and(|t| t.trusted)).count()
    }

    /// A round of tries at a computer without a link: every address known for
    /// it, a quarter second apart. An earlier round that's still waiting for
    /// an answer doesn't hold it up: the network may be back since (`flights`).
    fn try_all(&mut self, id: &DeviceId, now: Instant) {
        let Some(t) = self.store.peer(id).cloned() else { return };
        let to = self.dial_candidates(&t);
        if to.is_empty() {
            return self.reach.looking(id, now);
        }
        // "Found just now" only for a fresh discovery; an address from an
        // earlier connection is where it was last seen.
        let found = self.peers.get(id).is_some_and(|p| {
            p.paths.iter().any(|x| x.seen.elapsed() < FRESH && matches!(x.via, Via::Mdns | Via::Broadcast))
        });
        self.reach.dialing(id, now, if found { ReachStep::TryingFound } else { ReachStep::TryingKnown });
        self.try_at(&t, to, now);
    }

    /// Tries at these addresses, and a small UDP question to the same ones: a
    /// lost question costs nothing, and the answer starts a try at once
    /// (`on_sign`), where a lost connection request waits seconds to go again.
    pub(super) fn try_at(&mut self, t: &crate::store::TrustedPeer, to: Vec<SocketAddr>, now: Instant) {
        if let Some(d) = &self.discovery {
            let port = self.peers.get(&t.id).and_then(|p| p.uport).unwrap_or(self.cfg.udp_port);
            let ask = |a: &SocketAddr| {
                let mut a = *a;
                a.set_port(port);
                a
            };
            d.question(to.iter().map(ask).collect());
            self.sent.questions += to.len() as u64;
        }
        self.start_tries(&t.id, t.fingerprint, to, now);
    }

    /// A paired computer was heard from at `addr` just now, while there's no
    /// connection to it, or only one that has gone quiet. `itself`: by the
    /// computer itself; what mDNS says can be remembered by somebody else, or by
    /// this system, from before it went (Mission 12 §2: "first heard from it" was
    /// twice a moment when it had no network).
    pub(super) fn on_sign(&mut self, id: &DeviceId, addr: SocketAddr, itself: bool) {
        let Some(t) = self.store.peer(id).filter(|t| t.trusted && !t.disconnected).cloned() else { return };
        if self.asleep() || (self.half_awake() && !self.under_way_with(id)) {
            return;
        }
        let now = Instant::now();
        if itself {
            self.count_heard(id, now);
        }
        let lost = self.link_for(id).is_none();
        if lost {
            if !self.effort.sign(id, now) {
                return;
            }
        } else if !self.beside(id) {
            return;
        }
        if now.checked_sub(SIGN_APART).is_some_and(|since| self.tries.begun_since(id, &addr, since)) {
            return;
        }
        if lost {
            self.reach.dialing(id, now, ReachStep::TryingFound);
        }
        self.start_tries(id, t.fingerprint, vec![addr], now);
    }

    /// The addresses to dial for a paired device, most promising first: only
    /// those of the network this computer is on now (`net::networks`).
    pub(super) fn dial_candidates(&self, t: &crate::store::TrustedPeer) -> Vec<SocketAddr> {
        let seen = self.peers.get(&t.id).map(|p| p.paths.as_slice()).unwrap_or_default();
        let paths: Vec<super::cands::Path> = seen
            .iter()
            .filter(|x| x.seen >= self.networks.since())
            .map(|x| super::cands::Path { addr: x.addr, if_index: x.if_index, age: x.seen.elapsed() })
            .collect();
        let (known, worked) = networks::usable(&t.known, self.networks.place(Instant::now()));
        super::cands::order(&paths, &known, worked, &self.ifaces)
    }

    /// The connection runs over `addr`, an address of the other computer.
    pub(super) fn runs_over(&mut self, link: &Link, addr: SocketAddr) {
        self.ends.entry(link.id()).or_default().addr = Some(addr);
        self.keep_addrs(link);
    }

    /// Tells a paired computer where this one can be reached, unless it was
    /// told just that on this link already (Mission 11 §2.4).
    pub(super) fn tell_addrs(&mut self, link: &Link) {
        if !self.link_trusted(link) || !link.info().can_move {
            return; // (a version before Mission 11 would only skip it)
        }
        let addrs = match &self.cfg.fault_told_addrs {
            Some(addrs) => addrs.clone(),
            None if self.cfg.loopback_only => return,
            None => networks::to_tell(&self.ifaces, link.info().local.ip(), self.port),
        };
        let addrs: Vec<String> = addrs.iter().map(crate::store::plain).collect();
        let ends = self.ends.entry(link.id()).or_default();
        if addrs.is_empty() || ends.told == addrs {
            return;
        }
        let uport = self.discovery.as_ref().map(|_| self.cfg.udp_port);
        if link.try_send(Msg::Addrs { addrs: addrs.clone(), uport }) {
            ends.told = addrs;
        }
    }

    /// A computer said where it can be reached.
    pub(super) fn on_addrs(&mut self, id: &DeviceId, link: &Link, addrs: Vec<String>, uport: Option<u16>) {
        if !self.link_trusted(link) {
            return;
        }
        if let Some(p) = self.peers.get_mut(id) {
            p.uport = uport.or(p.uport);
        }
        self.ends.entry(link.id()).or_default().theirs = networks::taken(&addrs, &self.ifaces, self.cfg.loopback_only);
        self.keep_addrs(link);
    }

    /// Keeps what's known of a paired computer's addresses, with the network
    /// the link is on. Again once it's clear which one that is: right after
    /// joining a network it may not be.
    pub(super) fn keep_addrs(&mut self, link: &Link) {
        let Some(ends) = self.ends.get(&link.id()).filter(|_| self.link_trusted(link)) else { return };
        let (id, now) = (&link.info().hello.id, crate::util::now_ms());
        let net = self.networks.of(&self.ifaces, link.info().local.ip());
        let mut saved = Ok(false);
        if let Some(addr) = &ends.addr {
            saved = self.store.addr_worked(id, addr, net.as_ref(), now);
        }
        // Where the network can't be told, only what worked and what's heard
        // count: an address without a network would be tried everywhere
        if let Some(net) = &net
            && !ends.theirs.is_empty()
        {
            saved = saved.and(self.store.addrs_told(id, &ends.theirs, net, now));
        }
        if let Err(e) = saved {
            tracing::warn!("couldn't save an address: {e}");
        }
    }

    /// Starts a round of tries at a paired device.
    pub(super) fn start_tries(
        &mut self,
        id: &DeviceId,
        fp: crate::model::Fingerprint,
        addrs: Vec<SocketAddr>,
        now: Instant,
    ) {
        let client = match crate::tls::client_config(&self.identity, Some(fp)) {
            Ok(c) => c,
            Err(e) => return tracing::error!("client TLS config: {e}"),
        };
        let hello = self.hello.read().unwrap_or_else(|e| e.into_inner()).clone();
        let (starts, over) = self.tries.begin(id, &addrs, super::DIAL_STAGGER, now);
        for failed in over {
            self.round_failed(failed);
        }
        *self.dial_counts.entry(id.clone()).or_default() += 1;
        self.sent.tries += starts.len() as u64;
        self.count_tries(id, starts.iter().map(|s| s.addr), now);
        for start in starts {
            let (number, addr) = (start.number, start.addr);
            let local = super::local_bind_for(&self.ifaces, &addr);
            let (client, hello, link_tx) = (client.clone(), hello.clone(), self.link_tx.clone());
            let (internal, id, gate) = (self.internal_tx.clone(), id.clone(), self.cfg.fault_no_answer.clone());
            let task = tokio::spawn(async move {
                tokio::time::sleep(start.after).await;
                let result = if gate.is_some_and(|n| (n.0)(&addr)) {
                    tokio::time::sleep(super::DIAL_TIMEOUT).await;
                    Err(super::DialFailure::timed_out())
                } else {
                    super::dial_one(addr, local, client, hello, link_tx, &start.reached).await
                };
                // On a task of its own: this one may be ended any moment, and
                // a link that's been made must reach the node all the same.
                let report = super::Internal::Dialed { addr, purpose: Purpose::Reconnect(id, number), result };
                tokio::spawn(async move { internal.send(report).await });
            });
            let task = task.abort_handle();
            self.tries.started(number, Box::new(move || task.abort()));
        }
    }

    /// One address didn't work out.
    pub(super) fn try_failed(&mut self, number: u64, why: &str, plain: String) {
        if let Some(failed) = self.tries.failed(number, why, plain) {
            self.round_failed(failed);
        }
    }

    /// None of the addresses worked: one failed attempt for the window, and
    /// now and then a line in the technical log.
    fn round_failed(&mut self, round: super::flights::Failed) {
        let id = &round.device;
        self.count_failed(id, &round.tried);
        self.facts.known_silent = self.link_for(id).is_none();
        if let Some(name) = self.store.peer(id).map(|p| p.name.clone()) {
            let period = self.reach.period(id).unwrap_or(0);
            if let Some(more) =
                self.attempt_log.worth(id, period, &super::attempts::reasons(&round.tried), self.clocks().0)
            {
                let tried = super::attempts::describe(&round.tried);
                let since = if more > 0 { format!("; {more} more tries since the last line") } else { String::new() };
                self.tech("link", format!("dial {name}: no link ({tried}){since}"));
            }
        }
        if self.wants_link(id) && self.link_for(id).is_none() {
            self.reach.failed(id, round.plain);
            self.dirty = true;
        }
    }

    /// Between transfers, re-dial a linked peer over a strictly better path
    /// (e.g. a cable just plugged in). The duplicate-link rule then keeps the
    /// better link and closes the other.
    pub(super) fn upgrade_links(&mut self) {
        let now = Instant::now();
        let busy_links: Vec<_> = self.transfers.iter().filter(|t| t.active()).filter_map(|t| t.link).collect();
        let candidates: Vec<_> = self
            .store
            .peers()
            .iter()
            .filter(|t| t.trusted)
            .filter_map(|t| {
                let link = self.link_for(&t.id)?;
                if busy_links.contains(&link.id()) || self.tries.any(&t.id) {
                    return None;
                }
                let current = self.link_rank(&link).0;
                let peer = self.peers.get(&t.id)?;
                let best = self.best_path(peer)?;
                let best_kind = self.link_kind(&best.addr, None, best.if_index);
                super::paths::is_upgrade(current, best_kind)
                    .then(|| (t.id.clone(), t.fingerprint, best.addr, best_kind))
            })
            .collect();
        for (id, fp, addr, kind) in candidates {
            let tried = self.upgrade_tried.entry(id.clone()).or_insert((now, 0));
            if tried.1 > 0 && now.duration_since(tried.0) < next_upgrade(tried.1) {
                continue;
            }
            *tried = (now, tried.1 + 1);
            self.tech("link", format!("faster path {addr} ({kind:?}), connecting"));
            self.start_tries(&id, fp, vec![addr], now);
        }
    }

    /// The other side told us whether it still trusts us.
    pub(super) fn on_welcome(&mut self, id: &DeviceId, name: &str, paired: bool) {
        let trusted_here = self.store.peer(id).is_some_and(|p| p.trusted);
        if !paired && let Some(p) = self.peers.get_mut(id) {
            p.accepts = None; // what it said about our files ended with the pairing
        }
        if trusted_here && !paired {
            let _ = self.store.update_peer(id, |p| p.trusted = false);
            self.say("trust", format!("{name} removed this computer. Pair again to send"), None, Some(Tone::Warn));
            self.end_all_with(id);
            self.forget_clips_from(id, name);
            self.forget_next_for(id);
            self.forget_shelf_from(id);
            self.dirty = true;
        }
    }

    pub(super) fn cmd_remove_peer(&mut self, id: &DeviceId) {
        let name = self.store.peer(id).map(|p| p.name.clone()).unwrap_or_default();
        self.drop_paused_with(id, None, "removed from paired devices");
        self.end_all_with(id);
        if let Ok(true) = self.store.remove_peer(id) {
            self.reach.forget(id);
            self.lanes.remove(id);
            if let Some(p) = self.peers.get_mut(id) {
                p.accepts = None;
            }
            // Revoke at once: tell it, and treat its link as untrusted from now on.
            if let Some(link) = self.link_for(id) {
                link.try_send(Msg::Welcome { paired: false });
            }
            self.say("trust", format!("Removed {name}"), Some("no longer trusted".into()), None);
            self.forget_clips_from(id, &name);
            self.forget_next_for(id);
            self.forget_shelf_from(id);
            self.dirty = true;
        }
    }

    /// Disconnect (stay paired, stop connecting either way) or Connect again.
    pub(super) fn cmd_set_connected(&mut self, id: &DeviceId, connect: bool) {
        let Some(peer) = self.store.peer(id).filter(|p| p.trusted).cloned() else { return };
        if peer.disconnected != connect {
            return; // already so
        }
        if let Err(e) = self.store.set_disconnected(id, !connect) {
            self.say("error", "Couldn’t save the settings", Some(e.to_string()), Some(Tone::Err));
            return;
        }
        self.sync_turned_away();
        if connect {
            let now = Instant::now();
            self.reach.start(id, now);
            self.effort.lost(id, now);
            self.say("link", format!("Connecting to {} again", peer.name), None, None);
            self.reach_out();
        } else {
            self.reach.forget(id);
            self.lanes.remove(id);
            self.end_all_with(id);
            let links: Vec<_> = self.links.values().filter(|l| &l.info().hello.id == id).cloned().collect();
            for link in links {
                link.try_send(Msg::Error {
                    code: ErrorCode::Disconnected,
                    msg: "disconnected on the other side".into(),
                });
                link.close();
            }
            self.say("link", format!("Disconnected from {}; still paired", peer.name), None, None);
        }
        self.dirty = true;
    }

    /// Nothing goes on with it any more (disconnected, or not paired now):
    /// what's under way is cancelled, and what's offered isn't.
    fn end_all_with(&mut self, id: &DeviceId) {
        let active: Vec<_> = self.transfers.iter().filter(|t| t.active() && &t.peer == id).map(|t| t.tid).collect();
        for tid in active {
            self.cmd_cancel(tid);
        }
    }

    /// The keys the accept loop turns away: paired devices disconnected here.
    pub(super) fn sync_turned_away(&self) {
        let keys = self.store.peers().iter().filter(|p| p.trusted && p.disconnected).map(|p| p.fingerprint).collect();
        *self.turned_away.write().unwrap_or_else(|e| e.into_inner()) = keys;
    }

    /// The other side pressed Disconnect: say so, and stop knocking for a while.
    pub(super) fn on_remote_disconnected(&mut self, id: &DeviceId, name: &str) {
        self.effort.hold(id, Instant::now(), REMOTE_DISCONNECTED_WAIT);
        self.left(id);
        if self.facts.remote_disconnected.as_deref() != Some(name) {
            self.facts.remote_disconnected = Some(name.to_owned());
            self.say("link", format!("{name} disconnected from this computer; still paired"), None, Some(Tone::Warn));
            self.refresh_doctor();
        }
    }

    pub(super) fn cmd_rename_peer(&mut self, id: &DeviceId, name: &str) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        if let Ok(true) = self.store.rename_peer(id, &name.chars().take(63).collect::<String>()) {
            self.dirty = true;
        }
    }

    pub(super) fn cmd_set_incoming(&mut self, id: &DeviceId, value: Incoming) {
        if value == Incoming::Never {
            self.drop_paused_with(id, Some(crate::events::Direction::In), "files from it are now set to Never");
        }
        if let Ok(true) = self.store.set_incoming(id, value) {
            let name = self.store.peer(id).map(|p| p.name.clone()).unwrap_or_default();
            let word = match value {
                Incoming::Ask => "ask every time",
                Incoming::Always => "always accept",
                Incoming::Never => "never accept",
            };
            self.say("trust", format!("Files from {name}: {word}"), None, Some(Tone::Dim));
            if let Some(link) = self.link_for(id) {
                self.send_status(&link);
            }
            self.dirty = true;
        }
    }

    /// Tells a paired device our name and what we do with its files.
    pub(super) fn send_status(&self, link: &Link) {
        if !self.link_trusted(link) {
            return;
        }
        let accepts = self.store.peer(&link.info().hello.id).map(|p| p.incoming).unwrap_or_default();
        link.try_send(Msg::Status {
            role: if accepts == Incoming::Never { Role::Send } else { Role::Both },
            name: self.store.settings().device_name.clone(),
            accepts: Some(accepts),
            kind: Some(self.form().kind),
            system: Some(self.os_version.clone()),
            one_folder: Some(self.keeps_many_together()),
        });
    }

    pub(super) fn cmd_settings(&mut self, patch: SettingsPatch) {
        let new_name =
            patch.device_name.map(|n| n.trim().chars().take(63).collect::<String>()).filter(|n| !n.is_empty());
        let result = self.store.update_settings(|s| {
            if let Some(n) = &new_name {
                s.device_name = n.clone();
            }
            if let Some(d) = &patch.receive_dir {
                (s.receive_dir, s.chosen_dir) = (d.clone(), patch.chosen_dir.clone());
            }
            if let Some(j) = patch.skip_junk {
                s.skip_junk = j;
            }
            if let Some(a) = patch.auto_update {
                s.auto_update = a;
            }
            if let Some(t) = patch.test_builds {
                s.test_builds = t;
            }
            if let Some(k) = &patch.clipboard_shortcut {
                s.clipboard_shortcut = Some(k.clone()).filter(|k| !k.is_empty());
            }
            if let Some(to) = &patch.send_to {
                s.send_to = to.clone();
            }
            if let Some(a) = patch.appearance {
                s.appearance = a;
            }
            if let Some(f) = patch.folder_per_device {
                s.folder_per_device = f;
            }
            if let Some(m) = patch.receive_mode {
                // In the same folder: the Ithmo folder is one inside it
                if patch.receive_dir.is_none() && m != s.receive_mode.unwrap_or_default() {
                    (s.receive_dir, s.chosen_dir) = super::put_away::receive_dir_as(s, m);
                }
                s.receive_mode = Some(m);
                s.ask_place = false;
            }
            if let Some(asked) = patch.place_asked {
                s.ask_place = !asked;
            }
            if let Some(m) = patch.many {
                s.many = m;
            }
            if let Some(k) = patch.keep_dates {
                s.keep_dates = k;
            }
            if let Some(b) = patch.bring_forward {
                s.bring_forward = b;
            }
            if let Some(show) = patch.show_popups {
                s.show_popups = show;
            }
            if let Some(say) = patch.say_not_shared {
                s.say_not_shared = say;
            }
            if let Some(e) = patch.edge_light {
                s.edge_light = e;
            }
            if let Some(k) = patch.device_kind {
                s.device_kind = k;
            }
            if let Some(f) = patch.first_run {
                s.first_run = f;
            }
            if patch.clear_receive_note {
                s.receive_note = None;
            }
        });
        if let Err(e) = result {
            self.say("error", "Couldn’t save the settings", Some(e.to_string()), Some(Tone::Err));
            return;
        }
        if patch.receive_mode.is_some() || patch.receive_dir.is_some() {
            self.answered_in_settings();
        }
        if let Some(many) = patch.many {
            self.every_time_is(many);
        }
        // How many at once arrive here: the other computers may say so before they send (Mission 12 §15)
        if patch.receive_mode.is_some() || patch.many.is_some() {
            for link in self.links.values() {
                self.send_status(link);
            }
        }
        match patch.clipboard_sync {
            Some(true) => {
                let ids: Vec<DeviceId> =
                    self.store.peers().iter().filter(|p| p.trusted).map(|p| p.id.clone()).collect();
                for id in ids {
                    self.set_clip_sync(&id, true, crate::util::now_ms());
                }
            }
            Some(false) => self.clip_sync_off_all(),
            None => {}
        }
        // Laptop or desktop: the other computers hear it now (Mission 09 §2.3)
        if patch.device_kind.is_some() {
            let kind = self.form().kind;
            if let Some(d) = &self.discovery {
                d.set_kind(Some(kind));
            }
            for link in self.links.values() {
                self.send_status(link);
            }
            self.dirty = true;
        }
        if let Some(name) = new_name {
            self.hello.write().unwrap_or_else(|e| e.into_inner()).name = name.clone();
            if let Some(d) = &self.discovery {
                d.rename(&name);
            }
            for link in self.links.values() {
                self.send_status(link);
            }
            self.say("name", format!("This computer is now called {name}"), None, None);
        }
        self.dirty = true;
    }
}

/// The folder a way of receiving starts with: Downloads, or Downloads/Ithmo.
pub(super) fn default_dir(m: crate::store::ReceiveMode) -> std::path::PathBuf {
    match m {
        crate::store::ReceiveMode::AppFolder => crate::store::default_receive_dir(),
        _ => crate::store::downloads_dir(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_better_path_the_other_side_doesnt_want_is_tried_less_and_less() {
        let waits: Vec<u64> = (1..=7).map(|n| next_upgrade(n).as_secs()).collect();
        assert_eq!(waits, [10, 30, 90, 270, 600, 600, 600]);
    }
}
