//! Pausing and resuming transfers (Mission 03 §2).
//!
//! A drop pauses a running transfer on both sides (the receiver keeps its
//! staging folder and a saved state; the sender keeps its file list). When a
//! trusted link to the same device comes back, the sender asks and the
//! receiver answers with what it already has; the sender continues from
//! there. No new prompt: the original accept still counts. Paused transfers
//! survive restarts (every one is loaded from the journal at start) and
//! expire after `Config::resume_for`. With one device, paused transfers
//! continue one after another (one transfer at a time per device).
//!
//! It goes on by itself whatever stopped it: a drop, a quit, a crash, a
//! restart of the computer (Mission 11 §2.7). Only a pause that a person
//! pressed waits for a person, and what it can't decide itself, it asks
//! ([`Asks`]): what's left to send is gone, or changed while Ithmo was closed;
//! the folder it's received in isn't there; Ithmo closed unexpectedly twice in a
//! row at the same place. Meanwhile the other side hears `hold`, and shows that it
//! waits for this computer.

use tokio::sync::{mpsc, oneshot, watch};

use super::xfer::{Transfer, describe, find, find_mut, size};
use super::{Internal, Node};
use crate::consts::{APP_NAME, INCOMING_DIR};
use crate::events::{Asks, Direction, PausedBy, Tone, TransferPhase};
use crate::model::DeviceId;
use crate::net::link::{Link, LinkId};
use crate::proto::{CancelReason, Msg, TransferId};
use crate::store::{Many, ReceiveMode};
use crate::transfer::finish::{self, Undone};
use crate::transfer::journal::{Began, Ending, OutState, Saved, Stopped, now_secs};
use crate::transfer::plan::Planned;
use crate::transfer::put_away::MANY;
use crate::transfer::recv::Carried;
use crate::transfer::send::Start;
use crate::transfer::{Failure, UNKNOWN, away, recv, send};

/// A question about a paused transfer with no answer is asked again after this long.
const ASK_AGAIN: std::time::Duration = std::time::Duration::from_secs(5);
/// Nobody there knows it (Mission 12 §35): asked again this often, on every
/// connection to that computer, for so long. (A longer break ends the count.)
const UNKNOWN_EVERY: std::time::Duration = std::time::Duration::from_millis(950);
const UNKNOWN_FOR: std::time::Duration = std::time::Duration::from_secs(10);
const UNKNOWN_BREAK: std::time::Duration = std::time::Duration::from_secs(5);
/// How far a send got is noted this often, for after a crash.
const NOTE_EVERY: std::time::Duration = std::time::Duration::from_secs(2);

/// Why the source of a send is looked at (off the node's task: it may be on
/// a drive that takes its time).
pub(super) enum Look {
    /// The receiver has said how far it got: go on from there, on this link.
    GoOn { link: LinkId, start: Start, have: u64 },
    /// It was gone. Is it back? (`pressed`: a person pressed Send again, and
    /// `heard` is told.)
    Back { pressed: bool, heard: Option<oneshot::Sender<Result<(), String>>> },
}

/// What the receiver found when it checked its partial data.
pub(super) struct Restored {
    pub from: Box<Carried>,
    pub note: Option<String>,
}

/// …or why it found nothing.
pub(super) enum NotRestored {
    /// The receive folder isn't there: what of it is missing.
    Away(String),
    Lost(String),
}

/// Bytes that keep coming for so long after a question show that it was from before…
const FROM_BEFORE: std::time::Duration = std::time::Duration::from_secs(3);
/// …and none for so long, that the sender has begun anew.
const OUT_OF_STEP: std::time::Duration = std::time::Duration::from_secs(1);

/// The sender asked what already arrived, and bytes were coming.
#[derive(Clone, Copy, Debug)]
pub(super) struct Amid {
    asked: std::time::Instant,
    /// So many had arrived when they were counted last, and since when.
    bytes: u64,
    since: std::time::Instant,
}

/// Whoever answers on the other computer doesn't know a transfer.
#[derive(Clone, Copy, Debug)]
pub(super) struct Unknown {
    since: std::time::Instant,
    /// It said so last, and was asked last (None: ask at once).
    heard: std::time::Instant,
    asked: Option<std::time::Instant>,
}

impl Transfer {
    /// Somebody else on the other computer may know it, and it's asked for.
    fn sought(&self) -> bool {
        let begun = self.phase == TransferPhase::Running
            && (self.dir == Direction::Out || self.progress.started.load(std::sync::atomic::Ordering::Relaxed));
        !begun && self.unknown.is_some_and(|u| u.heard.elapsed() < UNKNOWN_BREAK)
    }

    /// Is it time to ask (again)? Every few seconds; a little faster while it's sought.
    fn ask_is_due(&self) -> bool {
        match self.unknown {
            Some(u) => u.asked.is_none_or(|a| a.elapsed() >= UNKNOWN_EVERY),
            None => self.asked.is_none_or(|a| a.elapsed() >= ASK_AGAIN),
        }
    }
}

impl Node {
    // ---- starting a run ------------------------------------------------------

    /// Receiver: streams into what's there so far (nothing, for a new one) over `link`.
    pub(super) fn spawn_recv(&mut self, tid: TransferId, link: &Link, mut from: Carried) {
        let kind = self.link_kind(&link.info().remote, Some(link.info().local.ip()), None);
        let s = self.store.settings();
        let straight =
            s.receive_mode.unwrap_or_default() == ReceiveMode::Loose && from.state.receive_dir == s.receive_dir;
        let keep_many = straight && s.many == Many::Folder;
        let Some(t) = find_mut(&mut self.transfers, tid) else { return };
        let into = t.own_folders_in_all().into_iter().next();
        t.one_folder = keep_many && (into.is_some() || from.state.offer.items.len() > MANY);
        t.link_kind = Some(kind);
        // Running again: the checkpoints it saves aren't paused, and know the
        // presses made since the last run began.
        let bytes = from.state.bytes();
        let state = &mut from.state;
        // (a new one is saved as running already: `accept_offer`)
        let new = state.paused_at.is_none() && state.stopped.is_none() && state.began.is_none();
        state.began = (!new).then_some(Began { bytes, after_crash: t.crashed });
        t.began = state.began;
        (state.paused_at, state.stopped) = (None, None);
        (state.pause_rev, state.pauses) = (t.manual_rev, Some(t.pauses()));
        let (sink_tx, sink_rx) = mpsc::channel(64);
        link.set_sink_of(tid, sink_tx);
        let (cancel_tx, cancel_rx) = watch::channel(false);
        t.cancel = Some(cancel_tx);
        t.link = Some(link.id());
        t.wait_ask = None;
        t.progress.set(from.state.bytes());
        t.progress.set_files(from.state.done);
        t.progress.started.store(false, std::sync::atomic::Ordering::Relaxed);
        t.run();
        let asks = self.internal_tx.clone();
        let ctx = recv::RecvCtx {
            link: link.clone(),
            inbound: sink_rx,
            cancel: cancel_rx,
            progress: t.progress.clone(),
            journal: self.journal.clone(),
            first: std::mem::take(&mut t.fresh),
            keep_many,
            into,
            from,
            write_limit: self.cfg.fault_write_limit,
            write_pause: self.cfg.fault_write_pause,
            stall: self.cfg.stall,
            finish_delay: self.cfg.fault_finish_delay,
            move_delay: self.cfg.fault_move_delay,
            may_grow: Box::new(move |offer, reply| {
                let asks = asks.clone();
                tokio::spawn(async move { asks.send(Internal::MayGrow(tid, offer, reply)).await });
            }),
            off: t.off.clone(),
            older: self.cfg.fault_cannot_move || self.cfg.fault_cannot_take_off,
        };
        let (tid, internal) = (t.tid, self.internal_tx.clone());
        tokio::spawn(async move {
            let (outcome, carried) = recv::run(ctx).await;
            let _ = internal.send(Internal::Received(tid, outcome, carried)).await;
        });
        self.tell_link_speed(tid, "begins".into());
        self.dirty = true;
    }

    /// Sender: streams the planned files from `start` over `link`.
    pub(super) fn spawn_send(&mut self, tid: TransferId, link: &Link, start: Start, bytes: u64) {
        let here = self.this_computer();
        let faults =
            send::Faults { cut_at: self.cut.clone(), rate: self.cfg.fault_rate, hash_rate: self.cfg.fault_hash_rate };
        let cloud = self.cloud.clone();
        let stall = self.cfg.stall;
        let kind = self.link_kind(&link.info().remote, Some(link.info().local.ip()), None);
        let Some(t) = find_mut(&mut self.transfers, tid) else { return };
        let Some(planned) = t.planned.clone() else { return };
        (t.link_kind, t.unknown) = (Some(kind), None);
        let began = Began { bytes, after_crash: t.crashed };
        t.began = Some(began);
        t.noted = None;
        self.journal.set_running(t.tid, t.began);
        let first = std::mem::take(&mut t.fresh).then(|| self.journal.clone());
        let (sink_tx, sink_rx) = mpsc::channel(64);
        link.set_sink_of(tid, sink_tx);
        let (cancel_tx, cancel_rx) = watch::channel(false);
        t.cancel = Some(cancel_tx);
        t.link = Some(link.id());
        t.progress.set(bytes);
        t.progress.set_acked(bytes);
        t.run();
        t.asked_more = None;
        let joined = t.joined.as_ref().filter(|_| link.info().can_grow).map(|j| j.before);
        let asks = self.internal_tx.clone();
        let ctx = send::SendCtx {
            link: link.clone(),
            planned,
            start,
            had: bytes,
            inbound: sink_rx,
            cancel: cancel_rx,
            progress: t.progress.clone(),
            here,
            faults,
            stall,
            trail: t.trail.clone(),
            joined,
            ask: Box::new(move |ask| {
                let asks = asks.clone();
                tokio::spawn(async move { asks.send(Internal::Ask(tid, ask)).await });
            }),
            cloud,
            coming: t.coming.clone(),
            patience: self.cfg.fault_cloud_slow.unwrap_or(crate::transfer::cloud::PATIENCE),
            off: t.off.clone(),
        };
        let (tid, internal) = (t.tid, self.internal_tx.clone());
        tokio::spawn(async move {
            if let Some(journal) = first {
                let _ = tokio::task::spawn_blocking(move || journal.written(tid)).await;
            }
            let outcome = send::run(ctx).await;
            let _ = internal.send(Internal::Sent(tid, outcome)).await;
        });
        self.tell_link_speed(tid, "begins".into());
        let peer = &link.info().hello.id;
        self.waiting_changed(peer);
        // (what was added while somebody there was asked: until the yes the list isn't heard)
        if find(&self.transfers, tid).is_some_and(|t| !t.added.things.is_empty()) {
            self.tell_added(peer);
        }
        self.dirty = true;
    }

    // ---- pausing -------------------------------------------------------------

    /// The connection went: keep everything and wait for the device to come back.
    pub(super) fn pause(&mut self, tid: TransferId) {
        let Some(t) = find_mut(&mut self.transfers, tid) else { return };
        let at = now_secs();
        // (this run heard from somebody who knows it)
        if t.dir == Direction::In && t.progress.started.load(std::sync::atomic::Ordering::Relaxed) {
            t.unknown = None;
        }
        t.phase = TransferPhase::Paused;
        t.paused_at = Some(at);
        t.resuming = false;
        t.cancel = None;
        t.link = None;
        let (name, pct, bytes, total) = (t.peer_name.clone(), t.percent(), t.moved_bytes(), t.total());
        let (peer, dir) = (t.peer.clone(), t.dir);
        let (manual, rev, tell) = (t.manual, t.manual_rev, std::mem::take(&mut t.tell_pause));
        let coming = t.coming.clone();
        let ended = t.ended_there.take();
        let unknown = ended.as_ref().is_some_and(|r| Failure::there(r.clone()) == Failure::Unknown);
        if let Some(reason) = ended.filter(|_| !unknown) {
            return self.paused_ended_there(tid, reason);
        }
        if let Some(who) = manual {
            // (what it has asked the cloud for isn't waited for: for how long nobody knows)
            coming.lock().unwrap_or_else(|e| e.into_inner()).take();
            t.from_cloud.forget();
            // A person paused it (Mission 07 §4.4.1): expected, so no notice;
            // it waits for Resume, here or there, and nothing else.
            t.pending = None;
            t.awake = None;
            self.journal.set_paused(tid, at, bytes, Stopped::Paused);
            // (a receiver's last checkpoint was written by its run, without it)
            if let Some(t) = find(&self.transfers, tid) {
                self.journal.set_pauses(tid, rev, t.pauses());
            }
            if tell && let Some(link) = self.link_for(&peer) {
                link.try_send(Msg::Pause { tid, on: true, rev });
            }
            let text = match who {
                PausedBy::Here => format!("Paused at {pct} %"),
                PausedBy::There => format!("{name} paused the transfer at {pct} %"),
                PausedBy::Both => format!("Paused at {pct} %, here and on {name}"),
            };
            self.say("pause", text, Some(format!("{} of {}", size(bytes), size(total))), None);
            self.dirty = true;
            // (the other side has heard of the pause, and now hears of this)
            if find_mut(&mut self.transfers, tid).is_some_and(|t| std::mem::take(&mut t.resume_then)) {
                self.resume_here(tid);
            }
            return;
        }
        if unknown {
            self.isnt_known(tid); // (it's asked about again)
        }
        // Quitting or restarting to update says so; anything else is the network.
        self.journal.set_paused(tid, at, bytes, self.stopping.unwrap_or(Stopped::Network));
        // What the person hears of it is `look_at_shown`'s (nothing at all
        // when it heals within two seconds).
        self.tech("stream", format!("its link to {name} is gone at {pct} % ({} of {})", size(bytes), size(total)));
        self.dirty = true;
        // The other side already moved to a new link: continue at once.
        let pending = find_mut(&mut self.transfers, tid).and_then(|t| t.pending.take());
        if let Some((link_id, start, have)) = pending
            && dir == Direction::Out
            && self.links.get(&link_id).is_some_and(|l| self.talks_on(l))
        {
            self.look_at_source(tid, Look::GoOn { link: link_id, start, have });
        } else if self.link_for(&peer).is_some() {
            self.peer_back(&peer);
        }
    }

    /// A trusted link to `peer` is up, or its slot came free: pick up a
    /// transfer paused with it (the oldest first; one at a time per device).
    pub(super) fn peer_back(&mut self, peer: &DeviceId) {
        let Some(link) = self.link_for(peer) else { return };
        self.announce_holds(peer, &link);
        let busy = self.transfers.iter().any(|t| {
            &t.peer == peer
                && (matches!(t.phase, TransferPhase::Running | TransferPhase::Offered | TransferPhase::Preparing)
                    || t.resuming)
        });
        if busy {
            return;
        }
        // Held ones (here or there) wait for a person; the next one can go.
        let Some(t) = self.transfers.iter_mut().find(|t| {
            &t.peer == peer
                && t.phase == TransferPhase::Paused
                && t.asks.is_none()
                && (!t.waiting_there || t.ask_anyway)
                && t.manual.is_none()
                && (t.unknown.is_none() || t.ask_is_due())
        }) else {
            return;
        };
        let tid = t.tid;
        let first = t.asked.is_none();
        (t.asked, t.ask_anyway) = (Some(std::time::Instant::now()), false);
        if let Some(u) = &mut t.unknown {
            u.asked = t.asked;
        }
        match t.dir {
            Direction::Out => {
                link.try_send(Msg::ResumeAsk { tid: t.tid });
                let (name, sought) = (t.peer_name.clone(), t.unknown.is_some());
                for other in self.other_links(peer, link.id()).iter().filter(|_| sought) {
                    other.try_send(Msg::ResumeAsk { tid });
                }
                if first {
                    self.tech("resume", format!("asking {name} what already arrived"));
                }
            }
            Direction::In if t.wait_ask == Some(link.id()) => {}
            Direction::In if !t.resuming => self.start_restore(tid),
            Direction::In => {}
        }
    }

    /// A connection to `peer` is in use from now on. That it waited over there
    /// was said on the one before, and may be over by now: it's asked once more. (It
    /// says so again if it still waits. Until then it's shown as before.) And a
    /// version that doesn't ask hears how it ended.
    pub(super) fn after_a_hold(&mut self, peer: &DeviceId) {
        for t in self.transfers.iter_mut().filter(|t| &t.peer == peer) {
            if t.dir == Direction::Out && t.waiting_there {
                (t.ask_anyway, t.asked) = (true, None);
            }
            // (somebody else may be there now)
            if let Some(u) = &mut t.unknown {
                u.asked = None;
            }
        }
        self.say_owed(peer);
    }

    /// Deliveries that ended here without the sender: it may have been told to
    /// wait, and then it doesn't ask. (Told twice does no harm.)
    pub(super) fn say_owed(&self, peer: &DeviceId) {
        let Some(link) = self.link_for(peer) else { return };
        let over = |tid| find(&self.transfers, tid).is_none_or(|t| !t.active());
        for (_, tid) in self.owed.iter().filter(|(to, tid)| to == peer && over(*tid)) {
            self.tell_ending(&link, *tid, true);
        }
    }

    /// Tells `peer` about transfers held here (a pause, or something asked):
    /// "waiting for the person here", with what the receiver kept.
    fn announce_holds(&mut self, peer: &DeviceId, link: &Link) {
        for t in self.transfers.iter_mut().filter(|t| &t.peer == peer && t.phase == TransferPhase::Paused) {
            // Who paused it (or that it was resumed while that computer was
            // away): the newer change wins on both sides (Mission 07 §4.4.1)
            // This side's own pause only (Mission 08 §2.2): each side says its own.
            let (paused, asks) = (t.manual_rev > 0, t.asks.is_some());
            if !(paused || asks) || t.asked.is_some_and(|a| a.elapsed() < ASK_AGAIN) {
                continue;
            }
            // (one that waits for nobody goes on now: `peer_back` asks for it)
            if asks || t.manual.is_some() {
                t.asked = Some(std::time::Instant::now());
            }
            if !t.says_again(link.id()) {
                continue;
            }
            if paused {
                link.try_send(Msg::Pause { tid: t.tid, on: t.pause_here, rev: t.manual_rev });
            }
            if !asks {
                continue;
            }
            link.try_send(Msg::Hold { tid: t.tid, on: true });
            if t.dir == Direction::In {
                link.try_send(Msg::Kept { tid: t.tid, bytes: t.progress.bytes() });
            }
        }
    }

    /// `hold` from a trusted link: the other side is waiting for its person
    /// (`on`), or they pressed Continue there.
    pub(super) fn on_hold(&mut self, link: &Link, tid: TransferId, on: bool) {
        let peer = link.info().hello.id.clone();
        let Some(t) = find_mut(&mut self.transfers, tid).filter(|t| t.peer == peer && t.active()) else {
            // Ended here while that computer was away (cancelled, say): it
            // isn't asking, so tell it now.
            if on {
                // "Done" here means the receiver finished, so it's news only
                // to a sender; a held receiver can't have finished.
                self.tell_ending(link, tid, true);
            }
            return;
        };
        let (dir, phase, name) = (t.dir, t.phase, t.peer_name.clone());
        if on {
            if t.waiting_there {
                return;
            }
            t.waiting_there = true;
            self.dirty = true;
            self.say("resume", format!("Waiting for {name}: somebody has to look at it there"), None, None);
            // What already started again on this link stops quietly (no
            // cancel): dropping its queue pauses it. So does a sender whose
            // receiver has nowhere to put it any more.
            if phase == TransferPhase::Running {
                link.set_sink(None);
            }
            if dir == Direction::In {
                let bytes = find(&self.transfers, tid).map_or(0, |t| t.progress.bytes());
                link.try_send(Msg::Kept { tid, bytes });
            }
        } else if t.waiting_there {
            t.waiting_there = false;
            self.dirty = true;
            self.say("resume", format!("{name} continues the transfer"), None, None);
            self.peer_back(&peer);
        }
    }

    /// `kept` from the receiver, for a paused transfer here (a held sender
    /// after a crash learns its percentage this way).
    pub(super) fn on_kept(&mut self, link: &Link, tid: TransferId, bytes: u64) {
        let peer = link.info().hello.id.clone();
        let Some(t) = find_mut(&mut self.transfers, tid)
            .filter(|t| t.peer == peer && t.phase == TransferPhase::Paused && t.dir == Direction::Out)
        else {
            return;
        };
        t.progress.set(bytes);
        t.progress.set_acked(bytes);
        t.percent_known = true;
        self.dirty = true;
    }

    // ---- pausing by hand (Mission 07 §4.4.1) ----------------------------------

    /// Pause pressed here: the run stops on both sides without a cancel.
    /// What arrived stays (the receiver's last checkpoint), and only Resume,
    /// on either side, continues it, the same way as after a drop (the
    /// receiver re-checks what it has, nothing is sent twice). The other
    /// side hears once this side's run has stopped (`pause`), so nothing of
    /// the old run follows the message on the link.
    pub(super) fn pause_here(&mut self, tid: TransferId) {
        let Some(t) = find_mut(&mut self.transfers, tid)
            .filter(|t| matches!(t.phase, TransferPhase::Running | TransferPhase::Paused))
        else {
            return;
        };
        t.resume_then = false;
        if t.pause_here {
            return;
        }
        t.pause_here = true;
        t.sync_manual();
        t.manual_rev += 1;
        t.manual_mine = true;
        t.asked = None;
        let (phase, rev, run, peer, pauses) = (t.phase, t.manual_rev, t.link, t.peer.clone(), t.pauses());
        self.journal.set_pauses(tid, rev, pauses);
        self.dirty = true;
        if phase == TransferPhase::Running {
            // Its run ends as if the link had dropped; `pause` takes it from there
            if let Some(t) = find_mut(&mut self.transfers, tid) {
                t.tell_pause = true;
            }
            if let Some(l) = run.and_then(|id| self.links.get(&id)) {
                l.set_sink(None);
            }
            return;
        }
        // Already paused (the network, or the other side): say so now
        self.journal.set_why(tid, Stopped::Paused);
        self.say("pause", "Paused", None, None);
        if let Some(link) = self.link_for(&peer) {
            link.try_send(Msg::Pause { tid, on: true, rev });
        }
    }

    /// Resume pressed here: lifts this side's own pause only (Mission 08
    /// §2.2 replaces Mission 07's "either side"). It moves again when neither
    /// side holds it: the sender asks to continue; a receiver waits for that
    /// question, which comes after everything the old run sent.
    pub(super) fn resume_here(&mut self, tid: TransferId) {
        let Some(t) = find_mut(&mut self.transfers, tid) else { return };
        // Pause was pressed a moment ago, and its run hasn't stopped yet
        t.resume_then = t.phase == TransferPhase::Running && t.pause_here;
        if t.phase != TransferPhase::Paused {
            return;
        }
        if !t.pause_here {
            // Nothing of this side's to lift (the other side's pause, or a
            // drop), except what it asks
            return self.answer_asks(tid, None);
        }
        t.pause_here = false;
        t.sync_manual();
        t.manual_rev += 1;
        t.manual_mine = true;
        t.asked = None;
        let (peer, dir, rev, name, there, pauses) =
            (t.peer.clone(), t.dir, t.manual_rev, t.peer_name.clone(), t.pause_there, t.pauses());
        self.journal.set_pauses(tid, rev, pauses);
        self.dirty = true;
        self.show_now(&peer); // (somebody pressed something for it: Mission 12 §21)
        let link = self.link_for(&peer);
        if let Some(link) = &link {
            link.try_send(Msg::Pause { tid, on: false, rev });
        }
        if there {
            self.say("resume", format!("Resumed here; {name} still has it paused"), None, None);
            return;
        }
        self.journal.set_why(tid, Stopped::Network);
        self.say("resume", format!("Resuming the transfer with {name}"), None, None);
        if let Some(link) = link
            && dir == Direction::In
            && let Some(t) = find_mut(&mut self.transfers, tid)
        {
            t.wait_ask = Some(link.id());
        }
        if dir == Direction::Out {
            self.peer_back(&peer);
        }
    }

    /// `pause` from a trusted link: a person there paused (`on`) or resumed.
    /// The newer change wins (`rev`); a tie keeps it paused.
    pub(super) fn on_pause(&mut self, link: &Link, tid: TransferId, on: bool, rev: u64) {
        let peer = link.info().hello.id.clone();
        let Some(t) = find_mut(&mut self.transfers, tid).filter(|t| t.peer == peer && t.active()) else {
            if on {
                // Ended here while that computer was away: tell it how
                self.tell_ending(link, tid, true);
            }
            return;
        };
        // That side's own pause (Mission 08 §2.2): the newer of its changes wins.
        if rev <= t.rev_there {
            return;
        }
        t.rev_there = rev;
        let was = t.pause_there;
        t.pause_there = on;
        t.sync_manual();
        let (phase, dir, run, name, here, pauses, mine) =
            (t.phase, t.dir, t.link, t.peer_name.clone(), t.pause_here, t.pauses(), t.manual_rev);
        self.journal.set_pauses(tid, mine, pauses);
        self.dirty = true;
        if on == was {
            return;
        }
        if !on {
            self.show_now(&peer); // (a person is there: Mission 12 §21)
        }
        if on {
            if phase == TransferPhase::Running {
                // Stop here too, quietly; `pause` says it
                if let Some(l) = run.and_then(|id| self.links.get(&id)) {
                    l.set_sink(None);
                }
            } else {
                self.journal.set_why(tid, Stopped::Paused);
                self.say("pause", format!("{name} paused the transfer"), None, None);
            }
            return;
        }
        if here {
            self.say("resume", format!("{name} resumed; it’s still paused here"), None, None);
            return;
        }
        let Some(t) = find_mut(&mut self.transfers, tid) else { return };
        t.asked = None;
        if dir == Direction::In {
            t.wait_ask = Some(link.id());
        }
        self.journal.set_why(tid, Stopped::Network);
        self.say("resume", format!("{name} resumed the transfer"), None, None);
        if dir == Direction::Out {
            self.peer_back(&peer);
        }
    }

    // ---- what it asks (Mission 11 §2.7) ----------------------------------------

    /// It can't go on by itself: says why here, and the other side waits.
    pub(super) fn ask_person(&mut self, tid: TransferId, asks: Asks) {
        let Some(t) = find_mut(&mut self.transfers, tid) else { return };
        t.asks = Some(asks.clone());
        (t.asked, t.stands_said) = (None, (None, 0));
        let (peer, name) = (t.peer.clone(), t.peer_name.clone());
        self.dirty = true;
        let here = self.this_computer();
        let text = match &asks {
            Asks::Twice => format!(
                "{APP_NAME} closed unexpectedly twice at the same place in the transfer with {name}; it waits for Resume"
            ),
            Asks::Gone { name: file, more: 0 } => {
                format!("“{file}” isn’t on {here} any more; the transfer with {name} waits for it")
            }
            Asks::Gone { name: file, more } => format!(
                "“{file}” and {} aren’t on {here} any more; the transfer with {name} waits for them",
                super::xfer::plural(*more, "other item", "other items")
            ),
            Asks::Changed { name: file } => {
                format!("“{file}” changed while {APP_NAME} was closed; it waits for Send again")
            }
            Asks::Cloud { place, files: 1, .. } => {
                let from = place.name();
                format!(
                    "One file didn’t come from {from}; the transfer with {name} waits for Try again or Send the rest"
                )
            }
            Asks::Cloud { place, files: n, .. } => {
                let from = place.name();
                format!(
                    "{n} files didn’t come from {from}; the transfer with {name} waits for Try again or Send the rest"
                )
            }
            Asks::Away { name: folder } => {
                format!("“{folder}” isn’t there, where files are saved; what comes from {name} waits for it")
            }
        };
        self.say("pause", text, None, Some(Tone::Warn));
        if let Some(link) = self.link_for(&peer) {
            self.announce_holds(&peer, &link);
        }
    }

    /// Resume, or Send again, pressed on a transfer that asks (`heard`: what
    /// came of it, for the window).
    pub(super) fn answer_asks(&mut self, tid: TransferId, heard: Option<oneshot::Sender<Result<(), String>>>) {
        let gone =
            find(&self.transfers, tid).is_some_and(|t| matches!(t.asks, Some(Asks::Gone { .. } | Asks::Away { .. })));
        if gone {
            return self.look_at_source(tid, Look::Back { pressed: true, heard });
        }
        self.asked_enough(tid);
        if let Some(heard) = heard {
            let _ = heard.send(Ok(()));
        }
    }

    /// Nothing is asked any more: it goes on.
    pub(super) fn asked_enough(&mut self, tid: TransferId) {
        let Some(t) =
            find_mut(&mut self.transfers, tid).filter(|t| t.phase == TransferPhase::Paused && t.asks.is_some())
        else {
            return;
        };
        // The person has seen it: what follows counts from here
        (t.asks, t.gone_from, t.asked) = (None, None, None);
        (t.from_before, t.crashed) = (false, false);
        let (peer, name) = (t.peer.clone(), t.peer_name.clone());
        self.say("resume", format!("Going on with the transfer with {name}"), None, None);
        self.dirty = true;
        if let Some(link) = self.link_for(&peer) {
            link.try_send(Msg::Hold { tid, on: false });
        }
        // All of it had arrived when its folder went: the rest of that is done now
        if let Some(left) = self.being_placed(tid) {
            return self.finish_the_rest(left);
        }
        self.peer_back(&peer);
    }

    /// Everything of it has arrived, and it was being put in its place.
    fn being_placed(&self, tid: TransferId) -> Option<finish::Left> {
        let note = self.journal.finish_note(tid);
        note.exists().then(|| finish::left(&note)).flatten()
    }

    /// The receive folder isn't there: its drive was pulled out, or isn't there
    /// yet (Mission 11 §13). Nothing is given up: it says which folder is
    /// missing, and goes on by itself once it's back (`note_places`).
    pub(super) fn folder_away(&mut self, tid: TransferId, name: String) {
        let asks = Asks::Away { name };
        let Some(t) = find_mut(&mut self.transfers, tid) else { return };
        if t.phase == TransferPhase::Running {
            // It goes on when the sender asks, which is after everything that
            // was still on its way
            (t.asks, t.wait_ask) = (Some(asks.clone()), t.link);
            self.pause(tid);
        }
        if find(&self.transfers, tid).is_some_and(|t| t.phase == TransferPhase::Paused) {
            self.ask_person(tid, asks);
        }
    }

    /// Is the receive folder of this one back? One that somebody has deleted is
    /// made again when they press Resume; a drive can only be put back.
    fn look_at_folder(&self, tid: TransferId, look: Look) {
        let (journal, internal) = (self.journal.clone(), self.internal_tx.clone());
        let pressed = matches!(look, Look::Back { pressed: true, .. });
        tokio::task::spawn_blocking(move || {
            let away = match journal.load(tid) {
                Some(Saved::In(state)) => {
                    let base = state.base();
                    if pressed && away(base).is_some() {
                        let _ = std::fs::create_dir(base);
                    }
                    away(base)
                }
                _ => None,
            };
            let _ = internal.blocking_send(Internal::Looked(tid, look, away.map(|name| Asks::Away { name })));
        });
    }

    /// Looks whether what's left to send is still there: before it begins,
    /// goes on, or (gone) can go on again.
    pub(super) fn look_at_source(&mut self, tid: TransferId, look: Look) {
        let Some(t) =
            find(&self.transfers, tid).filter(|t| matches!(t.phase, TransferPhase::Offered | TransferPhase::Paused))
        else {
            return;
        };
        if t.dir == Direction::In {
            return self.look_at_folder(tid, look);
        }
        let Some(planned) = t.planned.clone() else { return };
        let start = match &look {
            Look::GoOn { start, .. } => *start,
            Look::Back { .. } => t.gone_from.unwrap_or_default(),
        };
        // (an older version can't be told that the file it has a part of won't come)
        let leaves_out = self.link_for(&t.peer).is_none_or(|l| l.info().can_move);
        let internal = self.internal_tx.clone();
        tokio::task::spawn_blocking(move || {
            let asks = send::look(&planned.files, &start, leaves_out);
            let _ = internal.blocking_send(Internal::Looked(tid, look, asks));
        });
    }

    pub(super) fn on_looked(&mut self, tid: TransferId, look: Look, asks: Option<Asks>) {
        if matches!(look, Look::Back { pressed: false, .. })
            && let Some(t) = find_mut(&mut self.transfers, tid)
        {
            t.looking = false;
        }
        let waits =
            find(&self.transfers, tid).filter(|t| matches!(t.phase, TransferPhase::Offered | TransferPhase::Paused));
        // (changed while Ithmo stayed open: it's sent as it is now, and says so)
        let asks = asks.filter(|a| !matches!(a, Asks::Changed { .. }) || waits.is_some_and(|t| t.from_before));
        match look {
            Look::GoOn { link, start, have } => {
                let Some(t) = waits else {
                    // It answered again on another link meanwhile, and that's
                    // where it listens now
                    return self.answered_elsewhere(tid, link, start, have);
                };
                let (begins, paused) = (t.phase == TransferPhase::Offered, t.manual.is_some());
                if t.asks.is_some() || (paused && !begins) {
                    return;
                }
                let link = self.links.get(&link).cloned().filter(|l| self.talks_on(l));
                if begins && (asks.is_some() || paused) {
                    self.begin_paused(tid, asks.clone());
                }
                if let Some(asks) = asks {
                    if let Some(t) = find_mut(&mut self.transfers, tid) {
                        t.gone_from = Some(start);
                        t.progress.set(have);
                        t.progress.set_acked(have);
                        t.percent_known = true;
                    }
                    return self.ask_person(tid, asks);
                }
                match link {
                    Some(link) if begins && !paused && have == 0 => self.spawn_send(tid, &link, start, 0),
                    Some(link) if !paused => self.continue_sending(tid, &link, start, have),
                    // (gone again meanwhile: it's offered again, or asks again)
                    _ => {}
                }
            }
            Look::Back { pressed, heard } => {
                let said = match asks.filter(|_| waits.is_some()) {
                    Some(Asks::Gone { name, .. } | Asks::Away { name }) => Err(format!("“{name}” still isn’t there.")),
                    // Back, but not as it was
                    Some(asks) if !pressed => {
                        self.ask_person(tid, asks);
                        Ok(())
                    }
                    _ => {
                        self.asked_enough(tid);
                        Ok(())
                    }
                };
                if let Some(heard) = heard {
                    let _ = heard.send(said);
                }
            }
        }
    }

    /// It has its yes but can't begin yet: from here on it's like any other
    /// that's paused, and saved so.
    fn begin_paused(&mut self, tid: TransferId, asks: Option<Asks>) {
        self.journal.set_running(tid, None);
        if let Some(t) = find_mut(&mut self.transfers, tid) {
            t.run();
            t.asks = asks;
        }
        self.pause(tid);
    }

    /// Every second: how far each send got, for after a crash; and whether
    /// what was gone is back (a drive plugged in again).
    pub(super) fn note_places(&mut self) {
        let mut look = Vec::new();
        for t in &mut self.transfers {
            let bytes = t.moved_bytes();
            match t.phase {
                TransferPhase::Running if t.dir == Direction::In => {}
                TransferPhase::Running if t.noted.is_none_or(|(at, b)| at.elapsed() >= NOTE_EVERY && b != bytes) => {
                    t.noted = Some((std::time::Instant::now(), bytes));
                    let (journal, tid) = (self.journal.clone(), t.tid);
                    tokio::task::spawn_blocking(move || journal.note_place(tid, bytes));
                }
                _ if t.look_is_due() => {
                    (t.noted, t.looking) = (Some((std::time::Instant::now(), bytes)), true);
                    look.push(t.tid);
                }
                _ => {}
            }
        }
        for tid in look {
            self.look_at_source(tid, Look::Back { pressed: false, heard: None });
        }
    }

    /// The receiver goes on on another link than the one a run is on: that
    /// run ends, and the next begins there (`pause`).
    fn answered_elsewhere(&mut self, tid: TransferId, link: LinkId, start: Start, have: u64) {
        if !self.links.get(&link).is_some_and(|l| self.talks_on(l)) {
            return; // it's asked again on the one that is
        }
        let Some(t) = find_mut(&mut self.transfers, tid)
            .filter(|t| t.dir == Direction::Out && t.phase == TransferPhase::Running && t.link != Some(link))
        else {
            return;
        };
        t.pending = Some((link, start, have));
        let run = t.link;
        self.end_run_on(run);
    }

    /// Ends a run on a link that isn't in use any more. The link itself is
    /// the business of the side that decides (`links`); with an older version
    /// closing it is how the other side hears.
    pub(super) fn end_run_on(&self, link: Option<LinkId>) {
        match link.and_then(|id| self.links.get(&id)) {
            Some(link) if link.info().can_move => link.set_sink(None),
            Some(link) => link.close(),
            None => {}
        }
    }

    /// Every second: expiry, and asking again when a question about a
    /// paused transfer went unanswered (it can be lost with a link that
    /// closes as two computers connect to each other at once).
    pub(super) fn resume_tick(&mut self) {
        self.check_expiry();
        self.drop_gone_offers();
        self.answer_held();
        self.out_of_step();
        let due: Vec<DeviceId> = self
            .transfers
            .iter()
            .filter(|t| t.phase == TransferPhase::Paused && !t.resuming)
            .filter(|t| t.ask_is_due())
            .map(|t| t.peer.clone())
            .collect();
        for peer in due {
            self.peer_back(&peer);
        }
    }

    /// Every second: the sender asked in the middle of it. If nothing has come since,
    /// the two are out of step, and a fresh connection resumes from what's really on
    /// disk. If bytes keep coming, the question was from before they did: a core that's
    /// busy reads it only then (outage case 17: it closed the connection that worked).
    fn out_of_step(&mut self) {
        let now = std::time::Instant::now();
        let mut lost = Vec::new();
        for t in self.transfers.iter_mut().filter(|t| t.phase == TransferPhase::Running) {
            let Some(mut amid) = t.asked_amid else { continue };
            let bytes = t.moved_bytes();
            if bytes >= t.total() {
                t.asked_amid = None; // (all of it is there: it's being checked and put away)
                continue;
            }
            if bytes != amid.bytes {
                (amid.bytes, amid.since) = (bytes, now);
            }
            let quiet = now.duration_since(amid.since);
            let over = quiet >= OUT_OF_STEP;
            t.asked_amid = Some(amid).filter(|a| !over && now.duration_since(a.asked) < FROM_BEFORE);
            if over {
                lost.push((t.peer_name.clone(), t.link));
            }
        }
        for (name, link) in lost {
            let Some(link) = link.and_then(|l| self.links.get(&l)).cloned() else { continue };
            self.say(
                "resume",
                format!("{name} asked again mid-transfer; reconnecting to pick up from here"),
                None,
                Some(Tone::Dim),
            );
            link.close();
        }
    }

    /// Receiver: re-checks the partial data off the actor, then continues.
    fn start_restore(&mut self, tid: TransferId) {
        let Some(t) = find_mut(&mut self.transfers, tid) else { return };
        t.resuming = true;
        self.dirty = true;
        let (tid, journal, internal) = (t.tid, self.journal.clone(), self.internal_tx.clone());
        let slow = self.cfg.fault_restore_delay;
        let carried = t.carried.take();
        tokio::task::spawn_blocking(move || {
            // Without its folder nothing is known about what's in it
            let saved = journal.load(tid);
            if let Some(Saved::In(state)) = &saved
                && let Some(name) = away(state.base())
            {
                let _ = internal.blocking_send(Internal::Restored(tid, Box::new(Err(NotRestored::Away(name)))));
                return;
            }
            // The app stayed open: the check so far is still in memory
            if let Some(from) = carried.filter(|c| c.still_good()) {
                let _ = internal.blocking_send(Internal::Restored(tid, Box::new(Ok(Restored { from, note: None }))));
                return;
            }
            if let Some(delay) = slow {
                std::thread::sleep(delay);
            }
            let restored = match saved {
                Some(Saved::In(state)) => {
                    let mut state = *state;
                    let (hasher, note) = recv::restore(&mut state);
                    Ok(Restored { from: Box::new(Carried::from_disk(state, hasher)), note })
                }
                _ => Err(NotRestored::Lost("the saved state is missing".to_owned())),
            };
            let _ = internal.blocking_send(Internal::Restored(tid, Box::new(restored)));
        });
    }

    pub(super) fn on_restored(&mut self, tid: TransferId, restored: Result<Restored, NotRestored>) {
        let Some(t) = find_mut(&mut self.transfers, tid).filter(|t| t.phase == TransferPhase::Paused) else {
            return;
        };
        t.resuming = false;
        let (peer, name) = (t.peer.clone(), t.peer_name.clone());
        let r = match restored {
            Ok(r) => r,
            Err(NotRestored::Away(folder)) => return self.folder_away(tid, folder),
            Err(NotRestored::Lost(e)) => {
                self.say(
                    "resume",
                    format!("Couldn’t continue with {name}: what had arrived couldn’t be read back"),
                    Some(e),
                    Some(Tone::Err),
                );
                return self.end_paused(tid, Ending::Stopped, format!("The part that had arrived from {name} couldn’t be read back, so it was removed. Send it again from {name}."));
            }
        };
        if let Some(note) = &r.note {
            self.say("resume", note.clone(), None, None);
            if let Some(t) = find_mut(&mut self.transfers, tid) {
                t.notes.push(note.clone());
            }
        }
        let link = self.link_for(&peer);
        let Some(t) = find_mut(&mut self.transfers, tid) else { return };
        // Gone again, or held or paused by a person, here or there: next time
        let Some(link) = link.filter(|_| !t.waiting_there && t.asks.is_none() && t.manual.is_none()) else {
            t.carried = Some(r.from);
            self.dirty = true;
            return;
        };
        let state = &r.from.state;
        let total = state.offer.total_bytes;
        let prefix = state.partial.as_ref().filter(|p| p.written > 0).map(|p| p.hash);
        let msg = Msg::ResumeFrom {
            tid,
            dirs: state.dirs,
            file: state.done,
            offset: state.offset(),
            bytes: state.bytes(),
            prefix,
        };
        self.tech(
            "resume",
            format!(
                "{} of {} are here; asking {name} to continue from file {} of {}",
                size(state.bytes()),
                size(total),
                state.done + 1,
                state.offer.file_count.max(1)
            ),
        );
        let kept = state.bytes();
        self.spawn_recv(tid, &link, *r.from);
        link.try_send(msg.clone());
        if let Some(t) = find_mut(&mut self.transfers, tid) {
            t.resume_from = Some(msg);
            t.kept = Some(kept);
        }
    }

    /// Sender: the receiver says what it has; continue from there.
    fn continue_sending(&mut self, tid: TransferId, link: &Link, start: Start, have: u64) {
        let Some(t) = find(&self.transfers, tid) else { return };
        let total = t.total();
        let files = t.offer.as_ref().map_or(0, |o| o.file_count);
        let pct = have.saturating_mul(100).checked_div(total).unwrap_or(0).min(100);
        self.tech(
            "resume",
            format!(
                "{} has {} of {}: continuing from {pct} % (file {} of {})",
                t.peer_name,
                size(have),
                size(total),
                (start.file + 1).min(files.max(1)),
                files.max(1)
            ),
        );
        self.spawn_send(tid, link, start, have);
        if let Some(t) = find_mut(&mut self.transfers, tid) {
            t.kept = Some(have);
        }
    }

    /// `resume_ask` / `resume_from` from a trusted link.
    pub(super) fn on_resume_msg(&mut self, link: &Link, msg: Msg) {
        let peer = link.info().hello.id.clone();
        let (tid, from) = match &msg {
            Msg::ResumeAsk { tid } => (*tid, None),
            Msg::ResumeFrom { tid, dirs, file, offset, bytes, prefix } => {
                (*tid, Some((Start { dirs: *dirs, file: *file, offset: *offset, prefix: *prefix }, *bytes)))
            }
            _ => return,
        };
        // (one that was given up because nobody there knew it goes on after all)
        self.known_after_all(&peer, tid);
        // Only a transfer that's still under way answers; one that ended here
        // (cancelled, failed, done) answers from its note in the journal.
        let ours =
            find(&self.transfers, tid).filter(|t| t.peer == peer && t.active()).map(|t| (t.dir, t.phase, t.link));
        // Not (or no longer) here: say how it ended, on whichever link it was asked.
        // Nobody here asks again about it, and that link may be the one in use next.
        let Some(ours) = ours else {
            return self.tell_ending(link, tid, from.is_none());
        };
        // Asked on another link than the one the two talk on (or on one that
        // has closed since): it's asked again there. But when nobody on that one
        // knows this transfer, here is somebody who does: they go on here
        if !self.talks_on(link) {
            let sought = find(&self.transfers, tid).is_some_and(Transfer::sought);
            if !sought || link.is_closed() || !link.info().can_move {
                return;
            }
            self.use_link(&peer, link, "whoever is on it knows the transfer", false);
        }
        // Paused by a person (here or there): not yet, and say so
        if let Some(t) = find(&self.transfers, tid).filter(|t| t.peer == peer && t.active() && t.manual.is_some()) {
            if t.phase == TransferPhase::Paused && t.pause_here {
                link.try_send(Msg::Pause { tid, on: true, rev: t.manual_rev });
            }
            return;
        }
        match (ours, from) {
            // Sender, and it asks its person something: not yet.
            ((Direction::Out, TransferPhase::Paused, _), Some(_))
                if find(&self.transfers, tid).is_some_and(|t| t.asks.is_some()) =>
            {
                link.try_send(Msg::Hold { tid, on: true });
            }
            // Sender: the receiver is ready.
            ((Direction::Out, TransferPhase::Paused, _), Some((start, have))) => {
                self.look_at_source(tid, Look::GoOn { link: link.id(), start, have })
            }
            // Sender, still winding down a run on a link the receiver has left.
            ((Direction::Out, TransferPhase::Running, Some(old)), Some((start, have))) if old != link.id() => {
                self.answered_elsewhere(tid, link.id(), start, have)
            }
            // Receiver: the sender is back and asking.
            ((Direction::In, TransferPhase::Paused, _), None) => {
                if let Some(t) = find_mut(&mut self.transfers, tid) {
                    t.wait_ask = None;
                    // (it still waits for something here: said at once)
                    if t.asks.is_some() {
                        (t.asked, t.stands_said) = (None, (None, 0));
                    }
                    // (whatever its person there was asked, it goes on now)
                    t.waiting_there = false;
                }
                self.peer_back(&peer)
            }
            ((Direction::In, TransferPhase::Running, Some(old)), None) if old != link.id() => {
                // It has left the old link: pausing restarts from here.
                self.end_run_on(Some(old));
            }
            // Asked again on the same link. Nothing heard since: our answer
            // went missing, so repeat it. Otherwise the question may be older
            // than the bytes that are coming (both say at once where to go on),
            // or the sender has begun anew: `out_of_step`.
            ((Direction::In, TransferPhase::Running, Some(_)), None) => {
                let Some(t) = find_mut(&mut self.transfers, tid) else { return };
                if t.progress.started.load(std::sync::atomic::Ordering::Relaxed) {
                    let (now, bytes) = (std::time::Instant::now(), t.moved_bytes());
                    t.asked_amid = Some(Amid { asked: now, bytes, since: now });
                } else if let Some(again) = t.resume_from.clone() {
                    link.try_send(again);
                }
            }
            // Sender that never heard the accept (the link dropped as it came,
            // Mission 08 §1.3, 12:52): the receiver's resume is that accept.
            ((Direction::Out, TransferPhase::Offered, _), Some((start, have))) => {
                let name = link.info().hello.name.clone();
                self.say(
                    "accept",
                    format!("{name} had accepted; sending"),
                    Some("its answer was lost with the connection".into()),
                    None,
                );
                self.look_at_source(tid, Look::GoOn { link: link.id(), start, have });
            }
            _ => {}
        }
    }

    /// A transfer the other side still has that isn't under way here: say
    /// how it ended (`done` only to a sender asking: a receiver can't use it).
    pub(super) fn tell_ending(&self, link: &Link, tid: TransferId, to_sender: bool) {
        let reply = match self.journal.ending(tid) {
            Some(Ending::Done { summary }) if to_sender => Msg::Complete { tid, summary: *summary },
            Some(Ending::Cancelled) => Msg::Cancel { tid, reason: CancelReason::User },
            // (`Stopped` too: nobody cancelled it, and whoever asks would delete what it has)
            Some(Ending::Expired) => {
                Msg::Cancel { tid, reason: CancelReason::Error { code: "expired".into(), msg: String::new() } }
            }
            _ => Msg::Cancel { tid, reason: CancelReason::Error { code: UNKNOWN.into(), msg: String::new() } },
        };
        link.try_send(reply);
    }

    // ---- nobody there knows it (Mission 12 §35) --------------------------------

    /// Somebody on the other computer says it knows nothing of this one. That can be
    /// a second program there, with the same key, while the right one is about to ask:
    /// so it's asked again for a while. True: it has been long enough.
    pub(super) fn isnt_known(&mut self, tid: TransferId) -> bool {
        let Some(t) = find_mut(&mut self.transfers, tid) else { return false };
        let now = std::time::Instant::now();
        let before = t.unknown.filter(|u| now.duration_since(u.heard) < UNKNOWN_BREAK);
        let u = before.unwrap_or(Unknown { since: now, heard: now, asked: Some(now) });
        t.unknown = Some(Unknown { heard: now, ..u });
        let over = now.duration_since(u.since) >= UNKNOWN_FOR;
        if before.is_none() {
            let text = format!("{} doesn’t know this transfer; asking again for a while", t.peer_name);
            self.tech("resume", text);
        }
        over
    }

    /// Nobody did, in all that time: over, on the screen. What there is of it stays for
    /// a day, for whoever does know it after all (`known_after_all`).
    pub(super) fn not_known_there(&mut self, tid: TransferId) {
        let Some(t) = find(&self.transfers, tid) else { return };
        let (name, at) = (t.peer_name.clone(), t.paused_at.unwrap_or_else(now_secs));
        let text = self.failure_text(&Failure::Unknown, t.dir, &name, t.percent());
        self.say("stop", text.clone(), Some(UNKNOWN.into()), Some(Tone::Err));
        self.journal.set_why(tid, Stopped::Unknown);
        self.kept_back.retain(|(of, _)| *of != tid);
        self.kept_back.push((tid, at));
        let Some(t) = find_mut(&mut self.transfers, tid) else { return };
        (t.phase, t.failure) = (TransferPhase::Failed, Some(text));
        (t.resuming, t.paused_at, t.awake) = (false, None, None);
        let peer = t.peer.clone();
        self.dirty = true;
        self.peer_back(&peer); // (another one that's paused with it, or what's next)
        self.start_next();
    }

    /// `peer` asks about one that was given up: it knows it after all. (Maybe on another
    /// connection than the one in use, where whoever is on it doesn't: so it's sought again.)
    fn known_after_all(&mut self, peer: &DeviceId, tid: TransferId) {
        let Some(i) = self.kept_back.iter().position(|(of, _)| *of == tid) else { return };
        let (_, at) = self.kept_back[i];
        let theirs = match self.journal.load(tid) {
            Some(Saved::Out(s)) => s.peer,
            Some(Saved::In(s)) => s.peer,
            _ => return,
        };
        if theirs != *peer {
            return;
        }
        self.kept_back.remove(i);
        self.journal.set_why(tid, Stopped::Network);
        self.transfers.retain(|t| t.tid != tid);
        if let Some(saved) = self.journal.load(tid) {
            self.load_one(saved, at);
        }
        if let Some(t) = find_mut(&mut self.transfers, tid) {
            let now = std::time::Instant::now();
            t.unknown = Some(Unknown { since: now, heard: now, asked: Some(now) });
        }
        self.dirty = true;
    }

    /// Every second: what nobody has asked for in all that time goes.
    fn drop_kept_back(&mut self) {
        let limit = self.cfg.resume_for.as_secs().max(1);
        let over = |at: &u64| now_secs().saturating_sub(*at) >= limit;
        for (tid, _) in self.kept_back.extract_if(.., |(_, at)| over(at)).collect::<Vec<_>>() {
            self.forget_kept_back(tid);
        }
    }

    /// Nobody goes on with it: what's left of it goes.
    fn forget_kept_back(&self, tid: TransferId) {
        if matches!(self.journal.load(tid), Some(Saved::In(_))) {
            self.drop_partial(tid);
        }
        self.journal.remove(tid);
    }

    /// The same things are sent to it again: one of them that was given up before is over now, also
    /// after a restart. (Or whoever knows that one asks for it after all, and it all arrives twice.)
    pub(super) fn sent_again(&mut self, peer: &DeviceId, paths: &[std::path::PathBuf]) {
        let same = |tid: &TransferId| match self.journal.load(*tid) {
            // (all of it: what isn't sent again could still go on, and comes nowhere else)
            Some(Saved::Out(s)) => s.peer == *peer && s.paths.iter().all(|p| paths.contains(p)),
            _ => false,
        };
        let over: Vec<TransferId> = self.kept_back.iter().map(|(tid, _)| *tid).filter(same).collect();
        for tid in over {
            self.kept_back.retain(|(of, _)| *of != tid);
            self.journal.end(tid, peer, Ending::Stopped);
        }
    }

    /// What was only kept in case its sender turns up after all, the oldest first: how much each takes.
    fn kept_parts(&self) -> Vec<(TransferId, u64)> {
        let receive = &self.store.settings().receive_dir;
        let mut parts: Vec<(u64, TransferId, u64)> = self
            .kept_back
            .iter()
            .filter_map(|(tid, at)| match self.journal.load(*tid) {
                Some(Saved::In(s)) if s.staging.starts_with(receive) => Some((*at, *tid, s.bytes())),
                _ => None,
            })
            .collect();
        parts.sort_by_key(|(at, ..)| *at);
        parts.into_iter().map(|(_, tid, bytes)| (tid, bytes)).collect()
    }

    /// How much that is in all: it goes before something new is refused for space.
    pub(super) fn kept_in_all(&self) -> u64 {
        self.kept_parts().iter().map(|(_, bytes)| bytes).sum()
    }

    /// Something new was accepted, and there's no room for it: so much of what was only kept goes. Nothing
    /// does if all of it wasn't enough.
    pub(super) fn make_room(&mut self, missing: u64) {
        // (asking for them reads each one's file)
        if missing == 0 {
            return;
        }
        let parts = self.kept_parts();
        if parts.iter().map(|(_, bytes)| bytes).sum::<u64>() < missing {
            return;
        }
        let mut free = 0;
        for (tid, bytes) in parts {
            if free >= missing {
                break;
            }
            self.kept_back.retain(|(of, _)| *of != tid);
            self.forget_kept_back(tid);
            free += bytes;
        }
    }

    /// A send that nobody knew any more leaves the screen, or is sent again: that's the end of it.
    /// (What arrived of one that was coming here stays: its sender may still ask.)
    pub(super) fn done_with(&mut self, t: &Transfer) {
        if t.dir == Direction::Out && self.kept_back.iter().any(|(tid, _)| *tid == t.tid) {
            self.kept_back.retain(|(tid, _)| *tid != t.tid);
            self.journal.end(t.tid, &t.peer, Ending::Stopped);
        }
    }

    // ---- ending a paused transfer --------------------------------------------

    /// Ends the paused transfer here: partial files and saved state go; the
    /// window shows `message`.
    pub(super) fn end_paused(&mut self, tid: TransferId, ending: Ending, message: String) {
        let Some(dir) = find(&self.transfers, tid).map(|t| t.dir) else { return };
        if dir == Direction::In {
            self.drop_partial(tid);
        }
        let Some(t) = find_mut(&mut self.transfers, tid) else { return };
        self.journal.end(t.tid, &t.peer, ending);
        t.phase = TransferPhase::Failed;
        t.failure = Some(message);
        t.resuming = false;
        t.paused_at = None;
        self.dirty = true;
    }

    /// Cancel pressed while paused: it ends here, and the other side hears
    /// when it's back (or now, if it's connected).
    pub(super) fn cancel_paused(&mut self, tid: TransferId) {
        let Some(t) = find(&self.transfers, tid) else { return };
        let (peer, dir) = (t.peer.clone(), t.dir);
        if let Some(link) = self.link_for(&peer) {
            link.try_send(Msg::Cancel { tid, reason: CancelReason::User });
        }
        if dir == Direction::In {
            self.drop_partial(tid);
        }
        self.journal.end(tid, &peer, Ending::Cancelled);
        let what = if dir == Direction::In { "partial files removed" } else { "nothing more will be sent" };
        self.say("cancel", format!("Cancelled the paused transfer; {what}"), None, None);
        let name = find(&self.transfers, tid).map(|t| t.peer_name.clone()).unwrap_or_default();
        let text = self.cancelled_text(dir, &name);
        if let Some(t) = find_mut(&mut self.transfers, tid) {
            t.phase = TransferPhase::Cancelled;
            t.failure = Some(text);
            t.paused_at = None;
        }
        self.dirty = true;
        // Another transfer paused with the same device can go now.
        self.peer_back(&peer);
    }

    /// The other side said, while this one was paused, that it's over.
    pub(super) fn paused_ended_there(&mut self, tid: TransferId, reason: CancelReason) {
        let f = Failure::there(reason);
        if f == Failure::Unknown {
            if self.isnt_known(tid) {
                self.not_known_there(tid);
            }
            return;
        }
        let Some(t) = find(&self.transfers, tid) else { return };
        let text = self.failure_text(&f, t.dir, &t.peer_name.clone(), t.percent());
        let name = t.peer_name.clone();
        let by_person = matches!(f, Failure::CancelledThere { code: None, .. });
        if by_person {
            self.say("cancel", format!("Cancelled by {name}"), None, None);
        } else {
            self.say("cancel", format!("{name} ended the paused transfer"), Some(f.detail()), Some(Tone::Warn));
        }
        self.end_paused(tid, if by_person { Ending::Cancelled } else { Ending::Stopped }, text);
        // A person there cancelled (§2.3): said as a cancel, with who.
        if by_person && let Some(t) = find_mut(&mut self.transfers, tid) {
            t.phase = TransferPhase::Cancelled;
            t.cancelled_by = Some(name);
        }
    }

    /// Every second: a transfer paused for longer than `resume_for` ends. Not
    /// one that's all here and only waits for its folder.
    pub(super) fn check_expiry(&mut self) {
        let limit = self.cfg.resume_for.as_secs().max(1);
        let expired: Vec<TransferId> = self
            .transfers
            .iter()
            .filter(|t| t.phase == TransferPhase::Paused)
            .filter(|t| t.paused_at.is_some_and(|at| now_secs().saturating_sub(at) >= limit))
            .filter(|t| !matches!(t.asks, Some(Asks::Away { .. })) || !self.journal.finish_note(t.tid).exists())
            .map(|t| t.tid)
            .collect();
        for tid in expired {
            self.expire(tid);
        }
        self.drop_kept_back();
    }

    fn expire(&mut self, tid: TransferId) {
        let Some(t) = find(&self.transfers, tid) else { return };
        let (name, what, dir) = (t.peer_name.clone(), t.offer.as_ref().map(describe).unwrap_or_default(), t.dir);
        let how_long = human(self.cfg.resume_for);
        let message = match dir {
            Direction::Out => format!(
                "Paused for more than {how_long}, so {APP_NAME} stopped sending {what}. Nothing was saved on {name}. Send it again."
            ),
            Direction::In => format!(
                "Paused for more than {how_long}, so {APP_NAME} removed the part of {what} that had arrived. Send it again from {name}."
            ),
        };
        self.say(
            "expire",
            format!("Paused for more than {how_long}, so the part that had arrived was removed"),
            None,
            Some(Tone::Warn),
        );
        self.end_paused(tid, Ending::Expired, message);
    }

    // ---- at start ----------------------------------------------------------

    /// Picks up every transfer that was running or paused when the app last
    /// stopped (oldest first). None is dropped: with one device they
    /// continue one after another.
    pub(super) fn load_paused(&mut self) {
        let keep_notes = self.cfg.resume_for.as_secs() + 3600;
        let mut live: Vec<(Saved, u64)> = Vec::new();
        for (saved, modified) in self.journal.load_all() {
            match &saved {
                Saved::Ended(e) if now_secs().saturating_sub(e.at) > keep_notes => self.journal.remove(e.tid),
                Saved::Ended(_) => {}
                _ => live.push((saved, modified)),
            }
        }
        live.sort_by_key(|(_, modified)| *modified);
        for (saved, modified) in live {
            self.load_one(saved, modified);
        }
        self.check_expiry();
        self.dirty = true;
    }

    /// Nobody had said yes to it yet: it's offered again once that computer
    /// is there (the same offer: it may have said yes meanwhile). For as long
    /// as anything waits; then it's forgotten.
    fn load_offer(&mut self, s: OutState, made: u64) {
        if !self.trusts(&s.peer) || now_secs().saturating_sub(made) >= self.cfg.resume_for.as_secs() {
            return self.journal.remove(s.tid);
        }
        let name = self.store.peer(&s.peer).map_or(s.peer_name, |p| p.name.clone());
        let mut t = Transfer::new(s.tid, Direction::Out, s.peer, name.clone());
        // (saved by a version that offered it all the same: every connection closed over it)
        if !crate::proto::fits(&Msg::Offer(s.offer.clone())) {
            self.journal.remove(s.tid);
            (t.phase, t.failure) = (TransferPhase::Failed, Some(super::xfer::TOO_MANY.into()));
            (t.paths, t.gathered) = (s.paths, true);
            return self.transfers.push(t);
        }
        let what = describe(&s.offer);
        (t.phase, t.from_before, t.paths) = (TransferPhase::Offered, true, s.paths);
        t.offer = Some(s.offer.clone());
        t.planned = Some(std::sync::Arc::new(Planned::new(s.offer, s.dirs, s.files, s.skipped)));
        t.showing = crate::transfer::shown::Showing::from_before(std::time::Instant::now());
        t.offered = Some(std::time::Instant::now());
        self.transfers.push(t);
        self.say("offer", format!("{name} is offered {what} again as soon as it’s there"), None, None);
    }

    fn load_one(&mut self, saved: Saved, modified: u64) {
        // Nobody there knew it any more, and that has been said: kept, and not shown again
        let given_up = match &saved {
            Saved::Out(s) => (s.stopped == Some(Stopped::Unknown)).then_some(s.paused_at),
            Saved::In(s) => (s.stopped == Some(Stopped::Unknown)).then_some(s.paused_at),
            Saved::Ended(_) => None,
        };
        if let Some(at) = given_up {
            return self.kept_back.push((saved.tid(), at.unwrap_or(modified)));
        }
        let mut t = match saved {
            Saved::Out(s) if s.offered => return self.load_offer(*s, modified),
            Saved::Out(s) => {
                let mut t = Transfer::new(s.tid, Direction::Out, s.peer.clone(), s.peer_name.clone());
                let why = Stopped::of(s.stopped, s.paused_at);
                restore_pauses(&mut t, why, s.pauses, s.pause_rev);
                // After a crash the bytes saved are from when it started, but
                // how far it got was noted beside them (or it's told once the
                // receiver is there).
                let noted = self.journal.noted_place(s.tid);
                let bytes = if why == Stopped::Crash { noted.unwrap_or(s.bytes) } else { s.bytes };
                t.percent_known = why != Stopped::Crash || noted.is_some();
                (t.crashed, t.began) = (why == Stopped::Crash, s.began);
                (t.paths, t.joined) = (s.paths.clone(), s.joined.clone());
                t.progress.set(bytes);
                t.progress.set_acked(bytes);
                // Running when the app stopped: its saved state is from when
                // it started, so the pause counts from now.
                t.paused_at = Some(s.paused_at.unwrap_or_else(now_secs));
                t.offer = Some(s.offer.clone());
                t.planned = Some(std::sync::Arc::new(Planned::new(s.offer, s.dirs, s.files, s.skipped)));
                t
            }
            Saved::In(s) => {
                match self.being_placed(s.tid) {
                    // It was being taken back, and can't be now: another start does
                    Some(left) if left.back && left.away().is_some() => return,
                    Some(left) => return self.finish_the_rest(left),
                    None => {}
                }
                let mut t = Transfer::new(s.tid, Direction::In, s.peer.clone(), s.peer_name.clone());
                let why = Stopped::of(s.stopped, s.paused_at);
                restore_pauses(&mut t, why, s.pauses, s.pause_rev);
                (t.crashed, t.began) = (why == Stopped::Crash, s.began);
                t.progress.set(s.bytes());
                // Running when the app stopped: saved every second, so the
                // last save is when it stopped.
                t.paused_at = Some(s.paused_at.unwrap_or(modified));
                t.auto_accepted = s.auto_accepted;
                t.save_to = Some(s.receive_dir.clone());
                t.offer = Some(s.offer);
                t
            }
            Saved::Ended(_) => return,
        };
        // Trusted still? A device removed since can't resume anything.
        if !self.trusts(&t.peer) {
            if let Some(Saved::In(s)) = self.journal.load(t.tid) {
                recv::cleanup(&s.staging);
            }
            self.journal.remove(t.tid);
            return;
        }
        if let Some(p) = self.store.peer(&t.peer) {
            t.peer_name = p.name.clone();
        }
        t.phase = TransferPhase::Paused;
        t.from_before = true;
        t.showing = crate::transfer::shown::Showing::from_before(std::time::Instant::now());
        // A crash that isn't written down as one yet: from now on it is, so
        // the day it may wait counts from here
        if t.crashed
            && let Some(at) = t.paused_at
        {
            self.journal.set_paused(t.tid, at, t.moved_bytes(), Stopped::Crash);
        }
        let (tid, name, pct) = (t.tid, t.peer_name.clone(), t.percent());
        let twice = t.crashed && t.began.is_some_and(|b| b.twice(t.moved_bytes()));
        let paused = t.manual.is_some();
        self.transfers.push(t);
        if twice {
            return self.ask_person(tid, Asks::Twice);
        }
        let text = if paused {
            format!("The transfer with {name} is still paused at {pct} %")
        } else {
            format!("The transfer with {name} goes on from {pct} % as soon as {name} is there")
        };
        self.say("pause", text, None, None);
    }

    /// Ithmo went down while a delivery was being put in place: all of it is
    /// here, so the rest of that is done now, without the sender (§3.8).
    fn finish_the_rest(&mut self, left: finish::Left) {
        let state = &left.state;
        let (tid, name) = (state.tid, state.peer_name.clone());
        // (it's on screen already if it waited for its folder)
        let waited = self.transfers.iter().position(|t| t.tid == tid).map(|i| self.transfers.remove(i));
        let new = || Transfer::new(tid, Direction::In, state.peer.clone(), name.clone());
        let mut t = waited.unwrap_or_else(new);
        (t.auto_accepted, t.save_to) = (state.auto_accepted, Some(state.receive_dir.clone()));
        t.offer = Some(state.offer.clone());
        t.progress.set(state.offer.total_bytes);
        t.progress.set_files(state.offer.file_count);
        t.run();
        if left.back {
            t.cancelled_here();
        }
        // (something can be open for minutes: Cancel is for this as well)
        let (cancel, cancelled) = watch::channel(false);
        t.cancel = Some(cancel);
        self.owed.retain(|(_, of)| *of != tid);
        self.owed.push((state.peer.clone(), tid));
        self.transfers.push(t);
        self.say("saved", format!("Putting the rest of what came from {name} in its place"), None, None);
        let (note, internal) = (self.journal.finish_note(tid), self.internal_tx.clone());
        tokio::task::spawn_blocking(move || {
            let outcome = match left.go_on(&note, &|| *cancelled.borrow()) {
                Ok(placed) => Ok(recv::Received::of(&left.state, placed)),
                Err(Undone::Failed(f @ Failure::Away(_))) => Err(f),
                Err(undone) => {
                    recv::cleanup(&left.state.staging);
                    if left.state.made_dir {
                        let _ = std::fs::remove_dir(&left.state.receive_dir); // (only an empty one goes)
                    }
                    Err(match undone {
                        Undone::Cancelled => Failure::CancelledHere,
                        Undone::Failed(f) => f,
                    })
                }
            };
            let _ = internal.blocking_send(Internal::Received(tid, outcome, None));
        });
    }

    /// Removes an incoming transfer's partial files (where its saved state
    /// says they are, else where they'd be now), beside the core: there can
    /// be thousands, and one may be on its way to the drive. If Ithmo closes
    /// before they're gone, the next start removes them (`clean_staging`).
    pub(super) fn drop_partial(&self, tid: TransferId) {
        let (staging, made) = match self.journal.load(tid) {
            // (`made`: a numbered folder made for this delivery, still empty, §1.3)
            Some(Saved::In(s)) => (s.staging, s.made_dir.then_some(s.receive_dir)),
            _ => (self.store.settings().receive_dir.join(INCOMING_DIR).join(tid.to_string()), None),
        };
        self.journal.take_back(tid);
        let journal = self.journal.clone();
        tokio::task::spawn_blocking(move || {
            journal.idle(tid);
            recv::cleanup(&staging);
            if let Some(dir) = made {
                let _ = std::fs::remove_dir(dir);
            }
        });
    }

    /// The staging folders incoming transfers still need.
    pub(super) fn kept_staging(&self) -> Vec<String> {
        self.transfers.iter().filter(|t| t.dir == Direction::In && t.active()).map(|t| t.tid.to_string()).collect()
    }

    /// A device can no longer send to us (removed, or set to Never): a
    /// transfer paused with it can't resume.
    pub(super) fn drop_paused_with(&mut self, peer: &DeviceId, dir: Option<Direction>, why: &str) {
        let paused: Vec<(TransferId, String)> = self
            .transfers
            .iter()
            .filter(|t| &t.peer == peer && t.phase == TransferPhase::Paused && dir.is_none_or(|d| d == t.dir))
            .map(|t| (t.tid, t.peer_name.clone()))
            .collect();
        for (tid, name) in paused {
            self.say("cancel", format!("The paused transfer with {name} ended: {why}"), None, Some(Tone::Warn));
            self.cancel_paused(tid);
        }
    }
}

impl Transfer {
    /// What it waits for may be back: is it time to look? Never while the last look
    /// hasn't come back (a network drive can take minutes to say that it's away).
    fn look_is_due(&self) -> bool {
        self.phase == TransferPhase::Paused
            && matches!(self.asks, Some(Asks::Gone { .. } | Asks::Away { .. }))
            && !self.looking
            && self.noted.is_none_or(|(at, _)| at.elapsed() >= ASK_AGAIN)
    }
}

/// "24 hours", "2 seconds"
pub(super) fn human(d: std::time::Duration) -> String {
    let s = d.as_secs();
    let (n, unit) = if s >= 3600 && s.is_multiple_of(3600) {
        (s / 3600, "hour")
    } else if s >= 60 && s.is_multiple_of(60) {
        (s / 60, "minute")
    } else {
        (s, "second")
    };
    format!("{n} {unit}{}", if n == 1 { "" } else { "s" })
}

/// Who held a pause when it was saved (Mission 08 §2.2); a state saved before
/// that knew only "paused by a person", taken as this side's own, as then.
fn restore_pauses(t: &mut Transfer, why: Stopped, pauses: Option<crate::transfer::journal::Pauses>, rev: u64) {
    match pauses.filter(|p| p.here || p.there || why != Stopped::Paused) {
        Some(p) => {
            t.pause_here = p.here;
            t.pause_there = p.there;
            t.rev_there = p.rev_there;
        }
        None => t.pause_here = why == Stopped::Paused,
    }
    t.sync_manual();
    t.manual_mine = t.pause_here;
    t.manual_rev = rev;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_look_at_a_time_for_what_it_waits_for() {
        let mut t = Transfer::new(TransferId::from_number(1), Direction::In, DeviceId::random(), "Desk PC".into());
        assert!(!t.look_is_due(), "it waits for nothing");
        (t.phase, t.asks) = (TransferPhase::Paused, Some(Asks::Away { name: "Stick".into() }));
        assert!(t.look_is_due());
        t.looking = true;
        assert!(!t.look_is_due(), "the last one hangs");
        let just_now = std::time::Instant::now();
        (t.looking, t.noted) = (false, Some((just_now, 0)));
        assert!(!t.look_is_due(), "not again at once");
    }
}
