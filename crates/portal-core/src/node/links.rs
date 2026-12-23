//! Which link to use when there are two to one computer (Mission 11 §2.5).
//!
//! A link is dead only when it's dead. After a couple of seconds without a
//! word a second connection is tried beside it, and the old one stays open
//! until the new one takes over: when it speaks first, it stays and the new
//! one goes. The same rules carry a **spare**: for the first ten seconds after
//! an outage a second link is kept beside the one in use, because the first
//! connection after a Wi-Fi return often stumbles (it carried a few megabytes
//! and went quiet in both of the owner's test rounds, and a second one worked
//! at once).
//!
//! # One side decides
//! The computer with the smaller id. Both could be right about what they see
//! and still choose differently (one direction of a connection can die on its
//! own), so the other one only reports:
//!
//! - `link_heard {ms, spare}`, on the link it would rather use: how long the
//!   one in use has been quiet *there* (none: it has no other).
//! - `link_use`, the answer: "we talk here from now on". Both close the others,
//!   and what was under way moves over the way it continues after any drop,
//!   so a transfer never runs over two links.
//! - `link_quiet {ms}`, from either side on the link in use: "I hear nothing
//!   from you", for the side that still hears everything.
//!
//! Older versions know neither message and close a second link themselves;
//! with them the old rules stay (`adopt_link`), only that a silent link never
//! again turns away the one that works.

use std::time::{Duration, Instant};

use super::Node;
use crate::consts::APP_NAME;
use crate::events::{Tone, TransferPhase};
use crate::model::DeviceId;
use crate::net::link::{Link, LinkId};
use crate::proto::Msg;
use crate::transfer::shown::{Facts, Shown};

/// One that's to take over must have spoken this recently.
const ANSWERS: Duration = Duration::from_millis(500);
/// After an outage the network counts as settling until it has been steady this long.
const SETTLING: Duration = Duration::from_secs(10);
/// While something is under way on a quiet link: a round of tries beside it this often…
const BESIDE_EVERY: Duration = Duration::from_secs(1);
/// …and beside an idle one when it has been quiet for this long.
const BESIDE_IDLE: [Duration; 3] = [Duration::from_secs(2), Duration::from_secs(4), Duration::from_secs(8)];
/// The same report about the same link isn't repeated faster than this.
const TELL_EVERY: Duration = Duration::from_millis(250);
/// "I hear nothing from you" counts for this long.
const DEAF_FOR: Duration = Duration::from_secs(1);
/// A spare that couldn't be made is tried again after this long.
const SPARE_EVERY: Duration = Duration::from_secs(2);
/// A computer that's been quiet for this long isn't shown as there any more.
const OFF_AFTER: Duration = Duration::from_secs(5);
/// A transfer whose computer was heard this recently is watched ten times a second.
const WATCHED_FOR: Duration = Duration::from_secs(90);

/// Between two computers: how their links have been doing.
#[derive(Debug, Default)]
pub(super) struct Lane {
    /// Something went wrong since the link in use was made; and how often in all.
    outage: bool,
    outages: u64,
    /// When the link in use was taken into use, and whether that ended an outage.
    since: Option<Instant>,
    ended: Option<LinkId>,
    /// The network is settling after an outage, until then.
    settling: Option<Instant>,
    /// The last round of tries beside a quiet link, and how many there were for this quiet.
    beside: Option<Instant>,
    besides: usize,
    /// When the other side was last told its link in use is quiet here.
    told: Option<Instant>,
    /// It hears nothing from this side: since when, and when it last said so.
    deaf: Option<(Duration, Instant)>,
    /// The other side has been told so from here.
    said_deaf: bool,
    /// Quiet for `OFF_AFTER`: shown as not there, though the link is still kept.
    off: bool,
    /// When a spare was last dialled.
    spare: Option<Instant>,
    /// Without any link: when it was last heard, how long its answers took at
    /// most, and whether its last word was goodbye.
    heard: Option<Instant>,
    limit: Option<Duration>,
    goodbye: bool,
    /// What happened since nothing comes from it any more, for the log.
    pub(super) away: Option<super::outage::Outage>,
}

/// What becomes of two links to one computer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Keep {
    New,
    Old,
    /// For now: the new one is the spare.
    Both,
}

/// The one in use, and another one that works.
#[derive(Clone, Copy, Debug)]
pub(super) struct Two {
    /// How long the one in use has been quiet here…
    pub here: Duration,
    /// …and there. None: over there it's gone.
    pub there: Option<Duration>,
    /// Quiet for longer than this isn't alive.
    pub alive: Duration,
    pub settling: bool,
    /// A transfer runs on the one in use.
    pub busy: bool,
    /// The new one's path is a better one (a cable instead of Wi-Fi).
    pub better: bool,
}

/// The one that's alive; of two that are, the better path, and of two as
/// good as each other (both sides dialled at once) the first. Nothing that
/// carries a transfer is dropped for a better one.
pub(super) fn keep(t: Two) -> Keep {
    match t.there {
        None => Keep::New,
        Some(there) if t.here.max(there) >= t.alive => Keep::New,
        _ if t.settling => Keep::Both,
        _ if t.better && !t.busy => Keep::New,
        _ => Keep::Old,
    }
}

/// Is another round of tries due beside a link that's been quiet for `quiet`?
fn beside_due(busy: bool, quiet: Duration, last: Option<Duration>, rounds: usize) -> bool {
    if busy {
        last.is_none_or(|ago| ago >= BESIDE_EVERY)
    } else {
        BESIDE_IDLE.get(rounds).is_some_and(|at| quiet >= *at)
    }
}

impl Node {
    /// Between two links to `id` this computer decides.
    pub(super) fn leads(&self, id: &DeviceId) -> bool {
        self.identity.device_id < *id
    }

    /// The other open links to the same computer, with its pinned key.
    fn other_links(&self, id: &DeviceId, but: LinkId) -> Vec<Link> {
        self.links
            .values()
            .filter(|l| l.id() != but && !l.is_closed() && &l.info().hello.id == id && self.link_trusted(l))
            .cloned()
            .collect()
    }

    /// Something is under way with it that no person is holding up.
    pub(super) fn under_way_with(&self, id: &DeviceId) -> bool {
        self.transfers.iter().any(|t| &t.peer == id && t.active() && t.manual.is_none())
    }

    /// The connection to it broke, or went quiet: the next one is watched closely.
    pub(super) fn note_outage(&mut self, id: &DeviceId) {
        let lane = self.lanes.entry(id.clone()).or_default();
        if !std::mem::replace(&mut lane.outage, true) {
            lane.outages += 1;
        }
    }

    /// Since when each computer's link has been in use (`Core::link_stats`).
    pub(super) fn in_use_since(&self) -> std::collections::BTreeMap<DeviceId, Instant> {
        self.lanes.iter().filter_map(|(id, l)| Some((id.clone(), l.since?))).collect()
    }

    /// How often that happened, by computer (`Core::link_stats`).
    pub(super) fn outages(&self) -> std::collections::BTreeMap<DeviceId, u64> {
        self.lanes.iter().map(|(id, l)| (id.clone(), l.outages)).collect()
    }

    /// A second link to a computer that can move came up. The side that
    /// doesn't decide says how the one in use is doing there.
    pub(super) fn on_second_link(&mut self, id: &DeviceId, link: &Link) {
        self.tech("link", format!("a second connection to {} ({})", link.info().hello.name, link.info().remote));
        if self.leads(id) {
            return;
        }
        let Some(used) = self.link_for(id).filter(|l| l.id() != link.id()) else { return };
        let spare = self.lanes.get(id).is_some_and(|l| l.settling.is_some());
        link.try_send(Msg::LinkHeard { ms: Some(used.quiet_for().as_millis() as u64), spare });
    }

    /// `link_heard` on `link`: the other side has it too, and says how the one
    /// in use is doing there.
    pub(super) fn on_link_heard(&mut self, link: &Link, ms: Option<u64>, spare: bool) {
        let id = link.info().hello.id.clone();
        if !self.leads(&id) || !link.info().can_move {
            return;
        }
        let Some(used) = self.link_for(&id).filter(|l| l.id() != link.id()) else {
            // It's the one in use here already; there an old one is still
            // open, which here broke (or never was: both dialled at once)
            if self.peers.get(&id).is_some_and(|p| p.link == Some(link.id())) {
                let quiet = self.lanes.get(&id).is_some_and(|l| l.ended == Some(link.id()));
                link.try_send(Msg::LinkUse { quiet });
            } else {
                self.use_link(&id, link, "the other one is gone", false);
            }
            return;
        };
        let busy = self.transfers.iter().any(|t| t.active() && t.link == Some(used.id()));
        // One spare is enough
        let another =
            self.other_links(&id, used.id()).iter().any(|l| l.id() != link.id() && l.quiet_for() < l.alive_within());
        let settling = self.lanes.get(&id).is_some_and(|l| l.settling.is_some());
        if spare && !settling && !another && self.under_way_with(&id) {
            self.lanes.entry(id.clone()).or_default().settling = Some(Instant::now() + SETTLING);
        }
        let two = Two {
            here: used.quiet_for(),
            there: ms.map(Duration::from_millis),
            alive: used.alive_within(),
            settling: (settling || spare) && !another,
            busy,
            better: self.link_rank(link) < self.link_rank(&used),
        };
        match keep(two) {
            Keep::New => {
                let quiet = two.here.max(two.there.unwrap_or_default());
                let silent = two.there.is_none() || quiet >= two.alive;
                let why = if silent {
                    format!("the other one was quiet for {:.1} s", quiet.as_secs_f32())
                } else {
                    "it's the better path".into()
                };
                self.use_link(&id, link, &why, silent);
            }
            Keep::Old => {
                link.try_send(Msg::Superseded);
                link.close();
            }
            Keep::Both => link.watch_closely(true),
        }
    }

    /// `link_use` on `link`: the other side decided (`quiet`: the other one
    /// had gone quiet).
    pub(super) fn on_link_use(&mut self, link: &Link, quiet: bool) {
        let id = link.info().hello.id.clone();
        if self.leads(&id) || !self.link_trusted(link) {
            return;
        }
        if self.peers.get(&id).is_some_and(|p| p.link == Some(link.id())) {
            for old in self.other_links(&id, link.id()) {
                old.close();
            }
            return;
        }
        self.use_link(&id, link, "decided there", quiet);
    }

    /// From now on, this link. The others close, and what was under way on
    /// them continues here. `quiet`: because the other one had gone quiet (or
    /// broke: then `outage` says so already).
    pub(super) fn use_link(&mut self, id: &DeviceId, link: &Link, why: &str, quiet: bool) {
        let Some(peer) = self.peers.get_mut(id) else { return };
        peer.link = Some(link.id());
        self.dirty = true;
        let quiet = quiet || self.lanes.get(id).is_some_and(|l| l.outage);
        if self.leads(id) {
            link.try_send(Msg::LinkUse { quiet });
        }
        self.tech(
            "link",
            format!("using the connection to {} at {} from here on: {why}", link.info().hello.name, link.info().remote),
        );
        for old in self.other_links(id, link.id()) {
            old.close();
        }
        if quiet {
            self.note_outage(id);
        }
        self.taken_up(id, link);
    }

    /// `link` is the one in use from now on. What the other side should know
    /// is said on it (an old one may have lost its last words), and what
    /// waits goes on.
    pub(super) fn taken_up(&mut self, id: &DeviceId, link: &Link) {
        let under_way = self.under_way_with(id);
        let lane = self.lanes.entry(id.clone()).or_default();
        lane.since = Some(Instant::now());
        (lane.beside, lane.besides, lane.told, lane.spare, lane.deaf) = (None, 0, None, None, None);
        (lane.said_deaf, lane.off) = (false, false);
        let outage = std::mem::take(&mut lane.outage);
        lane.ended = outage.then_some(link.id());
        self.came_back(id, link, None);
        let lane = self.lanes.entry(id.clone()).or_default();
        if outage && under_way && link.info().can_move {
            lane.settling = Some(Instant::now() + SETTLING);
            link.watch_closely(true);
        }
        self.send_status(link);
        self.shelf_on_link(link);
        self.offers_on_link(id, link);
        self.peer_back(id);
        self.tell_next_on_link(id);
        self.start_next();
    }

    /// Does anything need a look ten times a second? (Something under way
    /// with a computer that's there, or was a moment ago; a transfer waiting
    /// for one that's been away for longer has time.)
    pub(super) fn links_need_watching(&self) -> bool {
        self.lanes.values().any(|l| l.settling.is_some())
            || self
                .transfers
                .iter()
                .any(|t| t.active() && t.manual.is_none() && self.silent_for(&t.peer).is_none_or(|s| s < WATCHED_FOR))
    }

    /// Is it there, as far as the window shows?
    pub(super) fn online(&self, id: &DeviceId) -> bool {
        self.link_for(id).is_some() && !self.lanes.get(id).is_some_and(|l| l.off)
    }

    /// A link to it closed. Was that a goodbye (asleep, or closed there)?
    pub(super) fn note_closed(&mut self, id: &DeviceId, link: &Link) -> bool {
        let heard = Instant::now().checked_sub(link.quiet_for());
        let lane = self.lanes.entry(id.clone()).or_default();
        lane.heard = lane.heard.max(heard);
        lane.limit = Some(link.quiet_limit());
        // An older version says goodbye without a reason, also when it quits.
        lane.goodbye = match link.goodbye() {
            Some(why) => why.is_some() || !link.info().can_move,
            None => false,
        };
        let (goodbye, since) = (lane.goodbye, lane.heard.unwrap_or_else(Instant::now));
        if self.link_for(id).is_none() {
            self.went_away(id, since);
            if goodbye {
                self.went_with_goodbye(id);
            }
        }
        goodbye
    }

    /// Nothing heard from it on any link for this long, here or there (None:
    /// not since this app started).
    pub(super) fn silent_for(&self, id: &DeviceId) -> Option<Duration> {
        let open = self.links.values().filter(|l| !l.is_closed() && &l.info().hello.id == id && self.link_trusted(l));
        let closed = self.lanes.get(id).and_then(|l| l.heard).map(|t| t.elapsed());
        let here = open.map(|l| l.quiet_for()).chain(closed).min();
        here.map(|here| here.max(self.quiet_there(id).unwrap_or_default()))
    }

    /// `link_quiet` on the link in use: it hears nothing from here (or again, with 0).
    pub(super) fn on_link_quiet(&mut self, link: &Link, ms: u64) {
        let id = link.info().hello.id.clone();
        if self.peers.get(&id).is_some_and(|p| p.link == Some(link.id())) {
            let quiet = (ms > 0).then(|| Duration::from_millis(ms.min(60_000)));
            self.lanes.entry(id).or_default().deaf = quiet.map(|q| (q, Instant::now()));
        }
    }

    /// How long the other side has heard nothing on the link in use, by its
    /// own word: longer than it ever takes there (None: it hears this side).
    fn quiet_there(&self, id: &DeviceId) -> Option<Duration> {
        let (quiet, said) = self.lanes.get(id)?.deaf?;
        (said.elapsed() < DEAF_FOR).then_some(quiet)
    }

    /// Its last word was goodbye: asleep, or closed there.
    pub(super) fn said_goodbye(&self, id: &DeviceId) -> bool {
        self.link_for(id).is_none() && self.lanes.get(id).is_some_and(|l| l.goodbye)
    }

    /// What every transfer under way shows from now on.
    pub(super) fn look_at_shown(&mut self) {
        let now = Instant::now();
        let offline = self.offline();
        let looks: Vec<_> = self
            .transfers
            .iter()
            .filter(|t| t.active())
            .map(|t| {
                let limit = match self.link_for(&t.peer) {
                    Some(l) => l.quiet_limit(),
                    None => self.lanes.get(&t.peer).and_then(|l| l.limit).unwrap_or(crate::net::link::QUIET),
                };
                let silent = self.silent_for(&t.peer).unwrap_or(Duration::MAX);
                let facts = Facts {
                    paused_by: t.manual,
                    asks: t.asks.is_some(),
                    asks_there: t.waiting_there,
                    silent,
                    // By the other side's own word it's silence there
                    limit: if self.quiet_there(&t.peer).is_some() { limit.min(silent) } else { limit },
                    goodbye: self.said_goodbye(&t.peer),
                    offline,
                    bytes: t.moved_bytes(),
                    settled: matches!(t.phase, TransferPhase::Preparing | TransferPhase::Offered)
                        || t.moved_bytes() >= t.total(),
                };
                (t.tid, facts)
            })
            .collect();
        for (tid, facts) in looks {
            let Some(t) = super::xfer::find_mut(&mut self.transfers, tid) else { continue };
            let was = t.showing.shown();
            let shown = t.showing.look(&facts, now);
            if shown != was {
                self.dirty = true;
                self.say_shown(tid, was, shown);
            }
        }
    }

    /// The story in Details: one line when it's lost, one when it's back.
    fn say_shown(&self, tid: crate::proto::TransferId, was: Shown, shown: Shown) {
        let Some(t) = super::xfer::find(&self.transfers, tid) else { return };
        let (name, pct) = (&t.peer_name, t.percent());
        let here = self.this_computer();
        match shown {
            Shown::Reconnecting if !was.away() => self.say(
                "pause",
                format!("Lost the connection to {name} at {pct} %; reconnecting by itself"),
                None,
                Some(Tone::Warn),
            ),
            Shown::Asleep => self.say(
                "pause",
                format!("{name} is asleep, or {APP_NAME} was closed there; it carries on when it’s back"),
                Some(format!("at {pct} %")),
                None,
            ),
            Shown::Offline => self.say(
                "pause",
                format!("{} is offline; it carries on when the network is back", super::xfer::capitalise(here)),
                Some(format!("at {pct} %")),
                Some(Tone::Warn),
            ),
            Shown::Waiting => self.tech("stream", format!("{name} answers, but nothing has moved for 5 s ({pct} %)")),
            Shown::Moving if was.away() => {
                self.say("resume", format!("Connected to {name} again; carrying on from {pct} %"), None, None)
            }
            _ => {}
        }
    }

    /// Looks after every link: tries beside a quiet one, moves to one that
    /// answers, keeps a spare while the network settles.
    pub(super) fn look_at_links(&mut self) {
        let ids: Vec<DeviceId> = self
            .store
            .peers()
            .iter()
            .filter(|t| t.trusted && !t.disconnected)
            .map(|t| t.id.clone())
            .filter(|id| self.peers.get(id).is_some_and(|p| p.link.is_some()))
            .collect();
        for id in ids {
            self.look_at_links_to(&id);
        }
    }

    fn look_at_links_to(&mut self, id: &DeviceId) {
        let Some(used) = self.link_for(id) else { return };
        let others = self.other_links(id, used.id());
        let here = used.quiet_for();
        let there = self.quiet_there(id);
        let quiet = here.max(there.unwrap_or_default());
        let (can_move, leads) = (used.info().can_move, self.leads(id));
        let under_way = self.under_way_with(id);
        let off = quiet >= OFF_AFTER.max(used.quiet_limit());
        let lane = self.lanes.entry(id.clone()).or_default();
        if std::mem::replace(&mut lane.off, off) != off {
            self.dirty = true;
            if off {
                self.reach.start(id, Instant::now());
            } else {
                self.reach.connected(id);
            }
        }
        let now = Instant::now();

        // Another one answers while the one in use doesn't: over to it
        if can_move && quiet >= used.alive_within() {
            let answering = others.iter().filter(|l| l.quiet_for() < ANSWERS).min_by_key(|l| l.quiet_for());
            if let Some(better) = answering {
                if leads {
                    let why = format!("the other one was quiet for {:.1} s", quiet.as_secs_f32());
                    self.use_link(id, better, &why, true);
                } else {
                    let lane = self.lanes.entry(id.clone()).or_default();
                    if lane.told.is_none_or(|t| now.duration_since(t) >= TELL_EVERY) {
                        lane.told = Some(now);
                        let spare = lane.settling.is_some();
                        better.try_send(Msg::LinkHeard { ms: Some(quiet.as_millis() as u64), spare });
                    }
                }
                return;
            }
        }

        // Nothing heard: the other side may not know, if it still hears this one
        if can_move {
            let deaf = here >= used.quiet_limit();
            let lane = self.lanes.entry(id.clone()).or_default();
            if deaf && lane.told.is_none_or(|t| now.duration_since(t) >= TELL_EVERY) {
                (lane.told, lane.said_deaf) = (Some(now), true);
                used.try_send(Msg::LinkQuiet { ms: here.as_millis() as u64 });
            } else if !deaf && std::mem::take(&mut lane.said_deaf) {
                used.try_send(Msg::LinkQuiet { ms: 0 });
            }
        }

        // Quiet for longer than answers ever take here: a try beside it.
        // (An older version that decides turns a second link away while a
        // transfer runs, and has given this one up in half a second.)
        if here >= used.quiet_limit() || there.is_some() {
            self.note_outage(id);
            self.went_away(id, now.checked_sub(quiet).unwrap_or(now));
            let lane = self.lanes.entry(id.clone()).or_default();
            let last = lane.beside.map(|t| now.duration_since(t));
            if (can_move || leads || !under_way) && beside_due(under_way, quiet, last, lane.besides) {
                lane.beside = Some(now);
                lane.besides += 1;
                self.dial_beside(id, now);
            }
        } else if let Some(lane) = self.lanes.get_mut(id)
            && lane.away.is_some()
        {
            (lane.beside, lane.besides) = (None, 0);
            self.came_back(id, &used, Some("it spoke again on the same connection"));
        }

        let Some(until) = self.lanes.get(id).and_then(|l| l.settling) else { return };
        // Steady for long enough, or nothing left to carry over: the spare goes
        if now >= until || !under_way {
            if let Some(lane) = self.lanes.get_mut(id) {
                lane.settling = None;
            }
            used.watch_closely(false);
            if leads {
                for spare in others {
                    spare.try_send(Msg::Superseded);
                    spare.close();
                }
            }
            return;
        }
        // The side that made the one in use knows an address that works
        if others.is_empty() && can_move && used.info().dialer {
            let lane = self.lanes.entry(id.clone()).or_default();
            if lane.spare.is_none_or(|t| now.duration_since(t) >= SPARE_EVERY)
                && let Some(t) = self.store.peer(id).map(|t| t.fingerprint)
            {
                lane.spare = Some(now);
                self.start_tries(id, t, vec![used.info().remote], now);
            }
        }
    }

    /// Every address, beside the link that's gone quiet.
    fn dial_beside(&mut self, id: &DeviceId, now: Instant) {
        let Some(t) = self.store.peer(id).cloned() else { return };
        let to = self.dial_candidates(&t);
        if !to.is_empty() {
            self.try_at(&t, to, now);
        }
    }

    /// Is another way tried beside the link to it, which has gone quiet?
    pub(super) fn beside(&self, id: &DeviceId) -> bool {
        self.lanes.get(id).is_some_and(|l| l.beside.is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    /// Both alive, nothing special.
    const TWO: Two =
        Two { here: ms(100), there: Some(ms(100)), alive: ms(1000), settling: false, busy: false, better: true };

    #[test]
    fn a_silent_link_never_turns_away_the_one_that_works() {
        // The trap: it carries a transfer, so before Mission 11 the new one was closed
        assert_eq!(keep(Two { busy: true, here: ms(2100), ..TWO }), Keep::New);
        assert_eq!(keep(Two { busy: true, better: false, here: ms(2100), ..TWO }), Keep::New);
        // …also when only the other side hears nothing (one direction is dead)
        assert_eq!(keep(Two { busy: true, there: Some(ms(2100)), ..TWO }), Keep::New);
        // …or has already given it up
        assert_eq!(keep(Two { busy: true, there: None, ..TWO }), Keep::New);
    }

    #[test]
    fn if_the_old_link_speaks_first_it_stays() {
        assert_eq!(keep(Two { busy: true, ..TWO }), Keep::Old);
        assert_eq!(keep(Two { busy: true, here: ms(900), there: Some(ms(950)), ..TWO }), Keep::Old);
        // On a slow network "alive" is allowed longer gaps
        assert_eq!(keep(Two { busy: true, here: ms(1400), alive: ms(1600), ..TWO }), Keep::Old);
    }

    #[test]
    fn while_the_network_settles_the_second_one_is_the_spare() {
        assert_eq!(keep(Two { settling: true, busy: true, ..TWO }), Keep::Both);
        assert_eq!(keep(Two { settling: true, busy: true, here: ms(1000), ..TWO }), Keep::New, "it stumbled");
    }

    #[test]
    fn of_two_idle_links_the_better_path_stays_and_the_first_of_equals() {
        assert_eq!(keep(TWO), Keep::New);
        // Both computers dial after an outage, and both get through
        assert_eq!(keep(Two { better: false, ..TWO }), Keep::Old);
    }

    #[test]
    fn beside_a_quiet_link_one_round_a_second_or_three_in_all_when_idle() {
        assert!(beside_due(true, ms(2000), None, 0));
        assert!(!beside_due(true, ms(2900), Some(ms(900)), 1));
        assert!(beside_due(true, ms(14_000), Some(ms(1000)), 12));
        let idle: Vec<bool> = [(2000, 0), (3900, 1), (4000, 1), (7000, 2), (8000, 2), (19_000, 3)]
            .map(|(quiet, rounds)| beside_due(false, ms(quiet), Some(ms(100)), rounds))
            .to_vec();
        assert_eq!(idle, [true, false, true, false, true, false]);
    }
}
