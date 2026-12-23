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

use tokio::sync::{mpsc, watch};

use super::xfer::{Transfer, describe, find, find_mut, size};
use super::{Internal, Node};
use crate::consts::{APP_NAME, INCOMING_DIR};
use crate::events::{Direction, PausedBy, Tone, TransferPhase};
use crate::model::DeviceId;
use crate::net::link::Link;
use crate::proto::{CancelReason, Msg, TransferId};
use crate::transfer::journal::{Ending, OutState, Saved, Stopped, now_secs};
use crate::transfer::plan::Planned;
use crate::transfer::recv::Carried;
use crate::transfer::send::Start;
use crate::transfer::{Failure, recv, send};

/// A question about a paused transfer with no answer is asked again after this long.
const ASK_AGAIN: std::time::Duration = std::time::Duration::from_secs(5);

/// What the receiver found when it checked its partial data.
pub(super) struct Restored {
    pub from: Box<Carried>,
    pub note: Option<String>,
}

impl Node {
    // ---- starting a run ------------------------------------------------------

    /// Receiver: streams into what's there so far (nothing, for a new one) over `link`.
    pub(super) fn spawn_recv(&mut self, tid: TransferId, link: &Link, mut from: Carried) {
        let Some(t) = find_mut(&mut self.transfers, tid) else { return };
        // Running again: the checkpoints it saves aren't paused, and know the
        // presses made since the last run began.
        let state = &mut from.state;
        (state.paused_at, state.stopped) = (None, None);
        (state.pause_rev, state.pauses) = (t.manual_rev, Some(t.pauses()));
        let (sink_tx, sink_rx) = mpsc::channel(64);
        link.set_sink(Some(sink_tx));
        let (cancel_tx, cancel_rx) = watch::channel(false);
        t.cancel = Some(cancel_tx);
        t.link = Some(link.id());
        t.wait_ask = None;
        t.progress.set(from.state.bytes());
        t.progress.started.store(false, std::sync::atomic::Ordering::Relaxed);
        t.run();
        let ctx = recv::RecvCtx {
            link: link.clone(),
            inbound: sink_rx,
            cancel: cancel_rx,
            progress: t.progress.clone(),
            journal: self.journal.path(tid),
            from,
            write_limit: self.cfg.fault_write_limit,
            stall: self.cfg.stall,
            finish_delay: self.cfg.fault_finish_delay,
        };
        let (tid, internal) = (t.tid, self.internal_tx.clone());
        tokio::spawn(async move {
            let (outcome, carried) = recv::run(ctx).await;
            let _ = internal.send(Internal::Received(tid, outcome, carried)).await;
        });
        self.dirty = true;
    }

    /// Sender: streams the planned files from `start` over `link`.
    pub(super) fn spawn_send(&mut self, tid: TransferId, link: &Link, start: Start, bytes: u64) {
        let here = self.this_computer();
        let faults =
            send::Faults { cut_at: self.cut.clone(), rate: self.cfg.fault_rate, hash_rate: self.cfg.fault_hash_rate };
        let stall = self.cfg.stall;
        let Some(t) = find_mut(&mut self.transfers, tid) else { return };
        let Some(planned) = t.planned.clone() else { return };
        self.journal.set_running(t.tid);
        let (sink_tx, sink_rx) = mpsc::channel(64);
        link.set_sink(Some(sink_tx));
        let (cancel_tx, cancel_rx) = watch::channel(false);
        t.cancel = Some(cancel_tx);
        t.link = Some(link.id());
        t.progress.set(bytes);
        t.progress.set_acked(bytes);
        t.run();
        let ctx = send::SendCtx {
            link: link.clone(),
            planned,
            start,
            inbound: sink_rx,
            cancel: cancel_rx,
            progress: t.progress.clone(),
            here,
            faults,
            stall,
            trail: t.trail.clone(),
        };
        let (tid, internal) = (t.tid, self.internal_tx.clone());
        tokio::spawn(async move {
            let outcome = send::run(ctx).await;
            let _ = internal.send(Internal::Sent(tid, outcome)).await;
        });
        let kind = self.link_kind(&link.info().remote, Some(link.info().local.ip()), None);
        if let Some(t) = find_mut(&mut self.transfers, tid) {
            t.link_kind = Some(kind);
        }
        self.dirty = true;
    }

    /// The sender's saved state, written when the receiver accepts.
    pub(super) fn save_out(&self, t: &Transfer, planned: &Planned) {
        let state = OutState {
            tid: t.tid,
            peer: t.peer.clone(),
            peer_name: t.peer_name.clone(),
            paths: t.paths.clone(),
            offer: planned.offer.clone(),
            dirs: planned.dirs.clone(),
            files: planned.files.clone(),
            skipped: planned.skipped.clone(),
            bytes: 0,
            paused_at: None,
            stopped: None,
            pause_rev: t.manual_rev,
            pauses: Some(t.pauses()),
        };
        if let Err(e) = self.journal.save(&Saved::Out(state)) {
            self.say("pause", super::xfer::SAVE_FAILED, Some(e.to_string()), Some(Tone::Warn));
        }
    }

    // ---- pausing -------------------------------------------------------------

    /// The connection went: keep everything and wait for the device to come back.
    pub(super) fn pause(&mut self, tid: TransferId) {
        let Some(t) = find_mut(&mut self.transfers, tid) else { return };
        let at = now_secs();
        t.phase = TransferPhase::Paused;
        t.paused_at = Some(at);
        t.resuming = false;
        t.awake = None;
        t.stalled = false;
        t.cancel = None;
        t.link = None;
        let (name, pct, bytes, total) = (t.peer_name.clone(), t.percent(), t.moved_bytes(), t.total());
        let (peer, dir) = (t.peer.clone(), t.dir);
        let (manual, rev, tell) = (t.manual, t.manual_rev, std::mem::take(&mut t.tell_pause));
        if let Some(who) = manual {
            // A person paused it (Mission 07 §4.4.1): expected, so no notice;
            // it waits for Resume, here or there, and nothing else.
            t.pending = None;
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
            return;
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
            && let Some(link) = self.links.get(&link_id).cloned().filter(|l| !l.is_closed())
        {
            self.continue_sending(tid, &link, start, have);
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
                && !t.stopped_here
                && !t.waiting_there
                && t.manual.is_none()
        }) else {
            return;
        };
        let tid = t.tid;
        let first = t.asked.is_none();
        t.asked = Some(std::time::Instant::now());
        match t.dir {
            Direction::Out => {
                link.try_send(Msg::ResumeAsk { tid: t.tid });
                let name = t.peer_name.clone();
                if first {
                    self.tech("resume", format!("asking {name} what already arrived"));
                }
            }
            Direction::In if t.wait_ask == Some(link.id()) => {}
            Direction::In if !t.resuming => self.start_restore(tid),
            Direction::In => {}
        }
    }

    /// Tells `peer` about transfers held here (quit or crashed mid-way):
    /// "waiting for the person here", with what the receiver kept.
    fn announce_holds(&mut self, peer: &DeviceId, link: &Link) {
        for t in self.transfers.iter_mut().filter(|t| &t.peer == peer && t.phase == TransferPhase::Paused) {
            // Who paused it (or that it was resumed while that computer was
            // away): the newer change wins on both sides (Mission 07 §4.4.1)
            // This side's own pause only (Mission 08 §2.2): each side says its own.
            if t.manual_rev > 0 && t.asked.is_none_or(|a| a.elapsed() >= ASK_AGAIN) {
                if t.pause_here {
                    t.asked = Some(std::time::Instant::now());
                }
                link.try_send(Msg::Pause { tid: t.tid, on: t.pause_here, rev: t.manual_rev });
            }
            if !t.stopped_here || t.asked.is_some_and(|a| a.elapsed() < ASK_AGAIN) {
                continue;
            }
            t.asked = Some(std::time::Instant::now());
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
            self.say(
                "resume",
                format!("{name} stopped partway there; waiting for someone there to continue"),
                None,
                None,
            );
            // A receiver that already started again on this link stops
            // quietly (no cancel): dropping its queue pauses it.
            if dir == Direction::In && phase == TransferPhase::Running {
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
        let Some(t) = find_mut(&mut self.transfers, tid).filter(|t| t.phase == TransferPhase::Paused) else { return };
        if t.stopped_here {
            // Quit or crashed here mid-run: that's Continue
            t.pause_here = false;
            t.sync_manual();
            return self.continue_held(tid);
        }
        if !t.pause_here {
            return; // the other side's pause, or the network's: not this side's to lift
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

    /// Continue pressed on a transfer held here.
    pub(super) fn continue_held(&mut self, tid: TransferId) {
        let Some(t) = find_mut(&mut self.transfers, tid).filter(|t| t.stopped_here) else { return };
        t.stopped_here = false;
        t.asked = None;
        let (peer, name) = (t.peer.clone(), t.peer_name.clone());
        self.say("resume", format!("Continuing the transfer with {name}"), None, None);
        self.dirty = true;
        if let Some(link) = self.link_for(&peer) {
            link.try_send(Msg::Hold { tid, on: false });
        }
        self.peer_back(&peer);
    }

    /// Every second: expiry, and asking again when a question about a
    /// paused transfer went unanswered (it can be lost with a link that
    /// closes as two computers connect to each other at once).
    pub(super) fn resume_tick(&mut self) {
        self.check_expiry();
        self.drop_gone_offers();
        let due: Vec<DeviceId> = self
            .transfers
            .iter()
            .filter(|t| t.phase == TransferPhase::Paused && !t.resuming)
            .filter(|t| t.asked.is_none_or(|a| a.elapsed() >= ASK_AGAIN))
            .map(|t| t.peer.clone())
            .collect();
        for peer in due {
            self.peer_back(&peer);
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
            // The app stayed open: the check so far is still in memory
            if let Some(from) = carried.filter(|c| c.still_good()) {
                let _ = internal.blocking_send(Internal::Restored(tid, Box::new(Ok(Restored { from, note: None }))));
                return;
            }
            if let Some(delay) = slow {
                std::thread::sleep(delay);
            }
            let restored = match journal.load(tid) {
                Some(Saved::In(state)) => {
                    let mut state = *state;
                    let (hasher, note) = recv::restore(&mut state);
                    Ok(Restored { from: Box::new(Carried::from_disk(state, hasher)), note })
                }
                _ => Err("the saved state is missing".to_owned()),
            };
            let _ = internal.blocking_send(Internal::Restored(tid, Box::new(restored)));
        });
    }

    pub(super) fn on_restored(&mut self, tid: TransferId, restored: Result<Restored, String>) {
        let Some(t) = find_mut(&mut self.transfers, tid).filter(|t| t.phase == TransferPhase::Paused) else {
            return;
        };
        t.resuming = false;
        let (peer, name) = (t.peer.clone(), t.peer_name.clone());
        let r = match restored {
            Ok(r) => r,
            Err(e) => {
                self.say(
                    "resume",
                    format!("Couldn’t continue with {name}: what had arrived couldn’t be read back"),
                    Some(e.to_string()),
                    Some(Tone::Err),
                );
                return self.end_paused(tid, Ending::Cancelled, format!("The part that had arrived from {name} couldn’t be read back, so it was removed. Send it again from {name}."));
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
        let Some(link) = link.filter(|_| !t.waiting_there && !t.stopped_here && t.manual.is_none()) else {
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
        let pct = (have * 100).checked_div(total).unwrap_or(0).min(100);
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
        // Only a transfer that's still under way answers; one that ended here
        // (cancelled, failed, done) answers from its note in the journal.
        let ours =
            find(&self.transfers, tid).filter(|t| t.peer == peer && t.active()).map(|t| (t.dir, t.phase, t.link));
        // Paused by a person (here or there): not yet, and say so
        if let Some(t) = find(&self.transfers, tid).filter(|t| t.peer == peer && t.active() && t.manual.is_some()) {
            if t.phase == TransferPhase::Paused && t.pause_here {
                link.try_send(Msg::Pause { tid, on: true, rev: t.manual_rev });
            }
            return;
        }
        match (ours, from) {
            // Sender, held by its person: not yet.
            (Some((Direction::Out, TransferPhase::Paused, _)), Some(_))
                if find(&self.transfers, tid).is_some_and(|t| t.stopped_here) =>
            {
                link.try_send(Msg::Hold { tid, on: true });
            }
            // Sender: the receiver is ready.
            (Some((Direction::Out, TransferPhase::Paused, _)), Some((start, have))) => {
                self.continue_sending(tid, link, start, have)
            }
            // Sender, still winding down a run on a link the receiver has left.
            (Some((Direction::Out, TransferPhase::Running, Some(old))), Some((start, have))) if old != link.id() => {
                if let Some(t) = find_mut(&mut self.transfers, tid) {
                    t.pending = Some((link.id(), start, have));
                }
                if let Some(old) = self.links.get(&old) {
                    old.close();
                }
            }
            // Receiver: the sender is back and asking.
            (Some((Direction::In, TransferPhase::Paused, _)), None) => {
                if let Some(t) = find_mut(&mut self.transfers, tid) {
                    t.wait_ask = None;
                }
                self.peer_back(&peer)
            }
            (Some((Direction::In, TransferPhase::Running, Some(old))), None) if old != link.id() => {
                // Its old link is dead: pausing restarts from here.
                if let Some(old) = self.links.get(&old) {
                    old.close();
                }
            }
            // Asked again on the same link. Nothing heard since: our answer
            // went missing, so repeat it. Otherwise it's out of date and the
            // two sides are out of step: a fresh connection resumes from
            // what's really on disk.
            (Some((Direction::In, TransferPhase::Running, Some(_))), None) => {
                let Some(t) = find(&self.transfers, tid) else { return };
                if t.progress.started.load(std::sync::atomic::Ordering::Relaxed) {
                    let name = t.peer_name.clone();
                    self.say(
                        "resume",
                        format!("{name} asked again mid-transfer; reconnecting to pick up from here"),
                        None,
                        Some(Tone::Dim),
                    );
                    link.close();
                } else if let Some(again) = t.resume_from.clone() {
                    link.try_send(again);
                }
            }
            // Sender that never heard the accept (the link dropped as it came,
            // Mission 08 §1.3, 12:52): the receiver's resume is that accept.
            (Some((Direction::Out, TransferPhase::Offered, _)), Some((start, have))) => {
                let Some(t) = find(&self.transfers, tid) else { return };
                let Some(planned) = t.planned.clone() else { return };
                self.save_out(t, &planned);
                let name = link.info().hello.name.clone();
                self.say(
                    "accept",
                    format!("{name} had accepted; sending"),
                    Some("its answer was lost with the connection".into()),
                    None,
                );
                self.continue_sending(tid, link, start, have);
            }
            (Some(_), _) => {}
            // Not (or no longer) here: say how it ended.
            (None, _) => self.tell_ending(link, tid, from.is_none()),
        }
    }

    /// A transfer the other side still has that isn't under way here: say
    /// how it ended (`done` only to a sender asking: a receiver can't use it).
    pub(super) fn tell_ending(&self, link: &Link, tid: TransferId, to_sender: bool) {
        let reply = match self.journal.ending(tid) {
            Some(Ending::Done { summary }) if to_sender => Msg::Complete { tid, summary },
            Some(Ending::Cancelled) => Msg::Cancel { tid, reason: CancelReason::User },
            Some(Ending::Expired) => {
                Msg::Cancel { tid, reason: CancelReason::Error { code: "expired".into(), msg: String::new() } }
            }
            _ => Msg::Cancel { tid, reason: CancelReason::Error { code: "unknown".into(), msg: String::new() } },
        };
        link.try_send(reply);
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
        let Some(t) = find(&self.transfers, tid) else { return };
        let f = match reason {
            CancelReason::User => Failure::CancelledThere { code: None, msg: String::new() },
            CancelReason::Error { code, msg } => Failure::CancelledThere { code: Some(code), msg },
        };
        let text = self.failure_text(&f, t.dir, &t.peer_name.clone(), t.percent());
        let name = t.peer_name.clone();
        let by_person = matches!(f, Failure::CancelledThere { code: None, .. });
        if by_person {
            self.say("cancel", format!("Cancelled by {name}"), None, None);
        } else {
            self.say("cancel", format!("{name} ended the paused transfer"), Some(f.detail()), Some(Tone::Warn));
        }
        self.end_paused(tid, Ending::Cancelled, text);
        // A person there cancelled (§2.3): said as a cancel, with who.
        if by_person && let Some(t) = find_mut(&mut self.transfers, tid) {
            t.phase = TransferPhase::Cancelled;
            t.cancelled_by = Some(name);
        }
    }

    /// Every second: a transfer paused for longer than `resume_for` ends.
    pub(super) fn check_expiry(&mut self) {
        let limit = self.cfg.resume_for.as_secs().max(1);
        let expired: Vec<TransferId> = self
            .transfers
            .iter()
            .filter(|t| t.phase == TransferPhase::Paused)
            .filter(|t| t.paused_at.is_some_and(|at| now_secs().saturating_sub(at) >= limit))
            .map(|t| t.tid)
            .collect();
        for tid in expired {
            self.expire(tid);
        }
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

    fn load_one(&mut self, saved: Saved, modified: u64) {
        let mut t = match saved {
            Saved::Out(s) => {
                let mut t = Transfer::new(s.tid, Direction::Out, s.peer.clone(), s.peer_name.clone());
                let why = Stopped::of(s.stopped, s.paused_at);
                t.stopped_here = why.asks();
                restore_pauses(&mut t, why, s.pauses, s.pause_rev);
                // After a crash the bytes saved are from when it started:
                // the receiver says what it kept once it's connected.
                t.percent_known = why != Stopped::Crash;
                t.paths = s.paths.clone();
                t.progress.set(s.bytes);
                t.progress.set_acked(s.bytes);
                // Running when the app stopped: its saved state is from when
                // it started, so the pause counts from now.
                t.paused_at = Some(s.paused_at.unwrap_or_else(now_secs));
                t.offer = Some(s.offer.clone());
                t.planned = Some(Planned { offer: s.offer, dirs: s.dirs, files: s.files, skipped: s.skipped });
                t
            }
            Saved::In(s) => {
                let mut t = Transfer::new(s.tid, Direction::In, s.peer.clone(), s.peer_name.clone());
                let why = Stopped::of(s.stopped, s.paused_at);
                t.stopped_here = why.asks();
                restore_pauses(&mut t, why, s.pauses, s.pause_rev);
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
        let (name, pct, held) = (t.peer_name.clone(), t.percent(), t.stopped_here);
        self.transfers.push(t);
        let text = if held {
            format!("A transfer with {name} stopped partway when {APP_NAME} last closed; it waits for Resume")
        } else {
            format!("A transfer with {name} is paused at {pct} %; it continues when {name} is back")
        };
        self.say("pause", text, None, None);
    }

    /// Removes an incoming transfer's partial files (where its saved state
    /// says they are, else where they'd be now).
    pub(super) fn drop_partial(&self, tid: TransferId) {
        let staging = match self.journal.load(tid) {
            Some(Saved::In(state)) => {
                // A numbered folder made for this delivery, still empty (§1.3).
                if state.made_dir {
                    let _ = std::fs::remove_dir(&state.receive_dir);
                }
                state.staging
            }
            _ => self.store.settings().receive_dir.join(INCOMING_DIR).join(format!("{tid:016x}")),
        };
        recv::cleanup(&staging);
    }

    /// The staging folders paused incoming transfers still need.
    pub(super) fn kept_staging(&self) -> Vec<String> {
        self.transfers
            .iter()
            .filter(|t| t.dir == Direction::In && t.phase == TransferPhase::Paused)
            .map(|t| format!("{:016x}", t.tid))
            .collect()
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

/// "24 hours", "2 seconds"
fn human(d: std::time::Duration) -> String {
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
