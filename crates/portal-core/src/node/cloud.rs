//! Files of a send that are only in the cloud (Mission 12 §36), as the node sees them: what both windows show
//! while they come, what's asked when one doesn't, and the plan with what came of it. The fetching itself is
//! `transfer/cloud.rs`, the step before the send is `transfer/send.rs`.

use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::oneshot;

use super::Node;
use super::xfer::{Transfer, find, find_mut, plural, size};
use crate::events::{Asks, Direction, FromCloudView, ListedItem, TransferPhase};
use crate::net::link::Link;
use crate::news::News;
use crate::proto::{CloudPlace, SkipNote, SkipReason, TransferId};
use crate::transfer::LISTED;
use crate::transfer::cloud::Coming;
use crate::transfer::journal::{Saved, Stopped};
use crate::transfer::left_out::{self, Seen};
use crate::transfer::plan::{Behind, Planned};
use crate::transfer::send::{self, Arrivals};

/// Each news of it draws the whole window again: no more often than this.
const TOLD_EVERY: Duration = Duration::from_millis(500);

/// What a transfer shows of it, and when that last changed.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Shows {
    pub view: Option<FromCloudView>,
    told: Option<Instant>,
    began: Option<Instant>,
    /// Receiver: how much had arrived when it heard so. More by now: it's over.
    bytes: u64,
    /// It has said that it takes long, and so Send the rest is there; and that was pressed.
    slow: bool,
    enough: bool,
    /// A person has paused it, and what was asked of the cloud is forgotten with that.
    forgotten: bool,
}

/// Send the rest, pressed when nothing asks for that (any more), or the send itself has gone.
const NOT_WAITING: &str = "It isn’t waiting for that any more.";

impl Shows {
    /// They're being fetched at this moment, here or there.
    pub fn comes(&self) -> bool {
        self.view.is_some_and(|v| !v.over)
    }

    /// Paused by a person: the next run begins anew, with whatever isn't here by then.
    pub fn forget(&mut self) {
        self.forgotten = true;
    }
}

impl Transfer {
    /// It runs again. What was said of the cloud before a person paused it doesn't hold any more.
    pub(super) fn cloud_anew(&mut self) {
        if self.from_cloud.forgotten {
            self.progress.set_coming(None);
            self.from_cloud = Shows::default();
        }
    }
}

fn view(c: Coming) -> FromCloudView {
    let Coming { place, files, of, bytes, total, added, slow, rest } = c;
    FromCloudView { place, files, of, bytes, total, added, over: false, slow, rest }
}

impl Node {
    /// A few times a second, for one that runs. True: it waits for the cloud, and there are no bytes to tell of.
    pub(super) fn look_at_cloud(&mut self, tid: TransferId) -> bool {
        let Some(t) = find_mut(&mut self.transfers, tid) else { return false };
        let (now, was) = (t.progress.coming().map(view), t.from_cloud);
        if t.dir == Direction::In {
            if was.comes() && t.moved_bytes() != was.bytes {
                t.from_cloud = Shows::default();
                self.dirty = true;
            }
            return false;
        }
        let Some(now) = now else {
            let Some(v) = was.view.filter(|v| !v.over) else { return false };
            // They're here, and the send begins: its speed and its time left count from this moment
            t.from_cloud.view = Some(FromCloudView { over: true, files: v.of, bytes: v.total, slow: false, ..v });
            t.goes_from_here(was.began.map(|at| at.elapsed()).unwrap_or_default());
            self.dirty = true;
            let from = v.place.name();
            let words = match v.of {
                1 => format!("The file is here from {from}"),
                n => format!("All {n} files are here from {from}"),
            };
            self.say("cloud", words, Some(size(v.total)), None);
            return false;
        };
        let begins = was.view.is_none_or(|v| v.over);
        if begins {
            t.from_cloud = Shows { view: Some(now), began: Some(Instant::now()), ..Shows::default() };
        }
        t.from_cloud.slow |= now.slow;
        let due = t.from_cloud.told.is_none_or(|at| at.elapsed() >= TOLD_EVERY);
        if begins || (due && was.view != Some(now)) {
            (t.from_cloud.view, t.from_cloud.told) = (Some(now), Some(Instant::now()));
            self.dirty = true;
        }
        if begins {
            let from = now.place.name();
            let words = match now.of {
                1 => format!("Getting one file from {from} first"),
                n => format!("Getting {n} files from {from} first"),
            };
            self.say("cloud", words, Some(size(now.total)), None);
        }
        if now.slow && !was.view.is_some_and(|v| v.slow) {
            let from = now.place.name();
            self.say("cloud", format!("Nothing has come from {from} for a while; it’s still waited for"), None, None);
        }
        true
    }

    /// `from_cloud` from the sender: the window says why nothing comes yet.
    pub(super) fn on_from_cloud(&mut self, link: &Link, tid: TransferId, on: bool, now: Coming) {
        let peer = &link.info().hello.id;
        let Some(t) =
            find_mut(&mut self.transfers, tid).filter(|t| &t.peer == peer && t.dir == Direction::In && t.active())
        else {
            return;
        };
        let (was, forgotten) = (t.from_cloud.view, t.from_cloud.forgotten);
        t.from_cloud = Shows { view: on.then(|| view(now)), bytes: t.moved_bytes(), forgotten, ..Default::default() };
        // (how many there are by now isn't shown here)
        let shown = |v: FromCloudView| (v.place, v.added);
        self.dirty |= t.from_cloud.view.map(shown) != was.map(shown);
    }

    /// All that could come has: the plan goes on with that, and is saved so.
    pub(super) fn on_fetched(&mut self, tid: TransferId, came: Arrivals, reply: oneshot::Sender<Arc<Planned>>) {
        let Some(t) = find_mut(&mut self.transfers, tid) else { return };
        let Some(planned) = t.planned.clone() else { return };
        let mut plan = (*planned).clone();
        for (at, date) in came.here {
            if let (Some(f), Some(date)) = (plan.files.get_mut(at), date) {
                f.mtime = Some(date);
            }
        }
        leave_behind(&mut plan, &came.behind);
        let plan = Arc::new(plan);
        t.planned = Some(plan.clone());
        let (state, journal) = (t.to_save(&plan), self.journal.clone());
        tokio::task::spawn_blocking(move || {
            // (not saved: after a restart it's asked for again)
            let _ = journal.save(Saved::Out(Box::new(state)));
            let _ = reply.send(plan);
        });
    }

    /// Some didn't come, and nothing has gone yet: the person here decides, and the other side waits.
    pub(super) fn not_here(&mut self, tid: TransferId, behind: Vec<(usize, Behind)>) {
        let here = self.this_computer();
        let Some(t) = find_mut(&mut self.transfers, tid) else { return };
        let Some(planned) = t.planned.clone() else { return };
        let seen = Seen::There { here, to: &t.peer_name };
        let item = |(at, b): &(usize, Behind)| {
            let path = planned.files.get(*at).map(|f| f.rel.clone()).unwrap_or_default();
            let why = SkipNote { path, reason: SkipReason::Unreadable, why: b.why, cloud: b.cloud };
            ListedItem { path: why.path.join("/"), why: left_out::reason(&why, seen) }
        };
        let items: Vec<ListedItem> = behind.iter().take(LISTED).map(item).collect();
        let files = behind.len() as u64;
        // (Send the rest was pressed in the moment in which this became known: that's the answer)
        let answered = t.from_cloud.enough;
        let rest = (planned.files.iter().filter(|f| f.behind.is_none()).count() as u64).saturating_sub(files);
        let place = behind.first().and_then(|(_, b)| b.cloud).unwrap_or(CloudPlace::Other);
        let why = items.first().map(|i| i.why.clone()).unwrap_or_default();
        let asks = Asks::Cloud { place, files, rest, items };
        (t.not_here, t.from_cloud, t.asks) = (behind, Shows::default(), Some(asks.clone()));
        self.pause(tid);
        if answered && self.send_the_rest(tid).is_ok() {
            return;
        }
        if find(&self.transfers, tid).is_some_and(|t| t.phase == TransferPhase::Paused) {
            self.ask_person(tid, asks);
            let what = format!("{} didn’t come from {}", plural(files, "file", "files"), place.name());
            self.news(News::CloudAsks { transfer: tid, what, why });
        }
    }

    /// Send the rest: what didn't come stays behind, and is named at the end. Also while it's still waited for, once that
    /// takes long; and then a press counts whatever has come since the key was drawn. (Was it the last one? Then the rest
    /// is all of it.)
    pub(super) fn send_the_rest(&mut self, tid: TransferId) -> Result<(), String> {
        let Some(t) = find_mut(&mut self.transfers, tid) else { return Err(NOT_WAITING.into()) };
        let asks = t.phase == TransferPhase::Paused && matches!(t.asks, Some(Asks::Cloud { .. }));
        let waits = |v: FromCloudView| v.over || t.active();
        if !asks && t.from_cloud.slow && t.from_cloud.view.is_some_and(waits) {
            t.from_cloud.enough = true;
            send::enough(&t.coming);
            return Ok(());
        }
        if !asks {
            return Err(NOT_WAITING.into());
        }
        let Some(planned) = t.planned.clone() else { return Err("It isn’t there any more.".into()) };
        let mut plan = (*planned).clone();
        leave_behind(&mut plan, &std::mem::take(&mut t.not_here));
        let plan = Arc::new(plan);
        t.planned = Some(plan.clone());
        let mut state = t.to_save(&plan);
        (state.paused_at, state.stopped) = (t.paused_at, Some(Stopped::Network));
        let journal = self.journal.clone();
        tokio::task::spawn_blocking(move || journal.save(Saved::Out(Box::new(state))));
        self.asked_enough(tid);
        Ok(())
    }
}

fn leave_behind(plan: &mut Planned, behind: &[(usize, Behind)]) {
    for (at, why) in behind {
        if let Some(f) = plan.files.get_mut(*at) {
            f.behind = Some(*why);
        }
    }
}
