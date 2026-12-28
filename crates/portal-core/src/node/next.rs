//! What goes next to a busy device (Mission 05 §1.5).
//!
//! Files sent to a device that's busy with a transfer (one at a time per
//! device, decision 177) wait here instead of being refused: "Next for Desk
//! PC: 2 files · starts when the current transfer finishes". When that
//! device's slot comes free the earliest one is offered as usual (Ask every
//! time / Always accept still apply).
//!
//! Both computers can have something waiting for each other. Each tells the
//! other when its earliest item for it was queued (`queue_head`); when the
//! slot frees, the one queued earliest goes first, and the other waits for
//! the next free slot. Which one that is, the computer with the smaller id
//! decides, by the order in which it heard about them: two computers' clocks
//! can be a minute apart (Mission 11 §2.5). An offer that crosses anyway and
//! is refused as busy goes back to the front.
//!
//! Kept in `<app data>/next.json`, so it survives a restart, whatever that
//! was, and then goes on by itself like a transfer does (Mission 11 §2.7). One
//! whose files are being listed stays in it until its offer is saved
//! (`journal::OutState::offered`). If Ithmo closes unexpectedly twice while it
//! lists the same files, the third try is the person's.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use super::Node;
use super::xfer::Transfer;
use crate::consts::APP_NAME;
use crate::events::{Direction, NextView, Tone, TransferPhase};
use crate::ids::NextId;
use crate::model::DeviceId;
use crate::proto::{Msg, TransferId};
use crate::transfer::journal::Stopped;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NextUp {
    pub id: NextId,
    pub peer: DeviceId,
    pub paths: Vec<PathBuf>,
    /// When it was queued (unix ms): the earliest goes first.
    pub at: u64,
    /// Its files were being listed, as this transfer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tid: Option<TransferId>,
    /// Crashes in a row while they were.
    #[serde(default, skip_serializing_if = "none")]
    pub crashes: u8,
    /// It couldn't join a send that was under way: it goes on its own.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub alone: bool,
    /// Sent to several computers in one go: the same round as with the others (`say_sent`).
    #[serde(skip)]
    pub round: Option<TransferId>,
    /// Which of what was picked each of the `paths` was, once some of it was
    /// taken off (Mission 12 §17); until then it's its place.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub places: Vec<u32>,
    /// Which of the `paths` are folders: the drive is asked once, when they're added, and not each time the window is
    /// drawn (it may be asleep, or a network's).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub folders: Vec<bool>,
}

/// A number for one thing that was added, the same for as long as it's here (`proto::AddedThing`).
const PLACES: u32 = 20;

fn folders(paths: &[PathBuf]) -> Vec<bool> {
    paths.iter().map(|p| p.is_dir()).collect()
}

impl NextUp {
    pub fn new(id: NextId, peer: DeviceId, paths: Vec<PathBuf>, at: u64) -> Self {
        let folders = folders(&paths);
        Self { id, peer, paths, at, tid: None, crashes: 0, alone: false, round: None, places: Vec::new(), folders }
    }

    /// The same, with these paths.
    pub fn with(self, paths: Vec<PathBuf>) -> Self {
        Self { folders: folders(&paths), paths, ..self }
    }

    /// Each thing, by its number.
    pub fn things(&self) -> impl Iterator<Item = (u64, &PathBuf)> {
        let place = |i: usize| self.places.get(i).map_or(i as u64, |p| u64::from(*p));
        self.paths.iter().enumerate().map(move |(i, path)| ((self.id.0 << PLACES) | place(i), path))
    }

    /// Without these: how many that were.
    pub fn take_off(&mut self, those: &dyn Fn(u64) -> bool) -> usize {
        let before = self.paths.len();
        let folder = |i: usize| self.folders.get(i).copied().unwrap_or(false);
        let left: Vec<(u32, (PathBuf, bool))> = self
            .things()
            .enumerate()
            .filter(|(_, (thing, _))| !those(*thing))
            .map(|(i, (thing, path))| ((thing & ((1 << PLACES) - 1)) as u32, (path.clone(), folder(i))))
            .collect();
        if left.len() < before {
            (self.places, (self.paths, self.folders)) = left.into_iter().unzip();
        }
        before - self.paths.len()
    }

    /// Whose thing that is.
    pub fn of(thing: u64) -> NextId {
        NextId(thing >> PLACES)
    }
}

fn none(n: &u8) -> bool {
    *n == 0
}

#[derive(Default, Serialize, Deserialize)]
struct Saved {
    items: Vec<NextUp>,
    /// Why the app last stopped (None: it didn't stop cleanly).
    stopped: Option<Stopped>,
}

#[derive(Default)]
pub(super) struct Queue {
    pub items: Vec<NextUp>,
    /// What waits for a device with a send under way (`join`).
    pub listed: HashMap<DeviceId, super::join::Listed>,
    /// Joined one, which isn't saved with it yet.
    pub joining: Vec<NextUp>,
    /// What each device said it has waiting for us (its earliest).
    pub theirs: HashMap<DeviceId, Theirs>,
    /// What we last told each device: our earliest, and which of theirs goes before it.
    told: HashMap<DeviceId, (Option<u64>, Option<u64>)>,
    /// An older version turned the last one away as busy: when. (Offered again at once, it was
    /// turned away once a second for as long as a question stood open there.)
    pub busy_there: HashMap<DeviceId, Instant>,
}

/// What's next for an older version that's busy is offered this seldom.
const OLDER_BUSY: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Default)]
pub(super) struct Theirs {
    /// When it was queued, by its own clock: to tell one item from the next.
    at: Option<u64>,
    /// When this side heard about it, by this computer's clock.
    heard: u64,
    /// Which of ours goes before it, by its word.
    after: Option<u64>,
}

pub(super) fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

impl Node {
    pub(super) fn next_path(&self) -> PathBuf {
        self.cfg.data_dir.join("next.json")
    }

    /// At start (after the transfers): what was waiting, or being listed.
    pub(super) fn load_next(&mut self) {
        let Ok(bytes) = std::fs::read(self.next_path()) else { return };
        let Ok(saved) = serde_json::from_slice::<Saved>(&bytes) else { return };
        let mut again = Vec::new();
        let joined: Vec<NextId> =
            self.transfers.iter().filter_map(|t| t.joined.as_ref()).flat_map(|j| j.ids.iter().copied()).collect();
        self.next_id = saved.items.iter().map(|n| n.id.0).chain(joined.iter().map(|id| id.0)).max().unwrap_or(0);
        for mut n in saved.items {
            // (saved as an offer already, or with a send it joined: it goes on as that)
            let went_on = n.tid.is_some_and(|tid| self.journal.load(tid).is_some())
                || (n.id != NextId(0) && !n.alone && joined.contains(&n.id));
            if went_on || !self.trusts(&n.peer) {
                continue;
            }
            n.crashes = if n.tid.take().is_some() && saved.stopped.is_none() { n.crashes + 1 } else { 0 };
            if n.id == NextId(0) {
                self.next_id += 1;
                n.id = NextId(self.next_id);
            }
            if n.folders.len() != n.paths.len() {
                n.folders = folders(&n.paths); // (saved by an older version)
            }
            if n.crashes < 2 { self.next.items.push(n) } else { again.push(n) }
        }
        for n in again {
            self.crashed_listing(n);
        }
        self.save_next(None);
    }

    /// Twice in a row: not a third time by itself.
    fn crashed_listing(&mut self, n: NextUp) {
        let name = self.store.peer(&n.peer).map(|p| p.name.clone()).unwrap_or_default();
        let mut t = Transfer::new(TransferId::random(), Direction::Out, n.peer, name.clone());
        t.phase = TransferPhase::Failed;
        t.failure = Some(format!(
            "{APP_NAME} closed unexpectedly twice while it was getting these files ready, so nothing was sent."
        ));
        (t.paths, t.gathered) = (n.paths, true);
        self.transfers.push(t);
        let text = format!(
            "{APP_NAME} closed unexpectedly twice while getting files for {name} ready; it doesn’t try again by itself"
        );
        self.say("stop", text, None, Some(Tone::Warn));
    }

    /// Writes the queue; `stopped` only when the app stops cleanly.
    pub(super) fn save_next(&self, stopped: Option<Stopped>) {
        let mut items = [self.next.items.clone(), self.next.joining.clone()].concat();
        for t in self.transfers.iter().filter(|t| t.dir == Direction::Out && t.phase == TransferPhase::Preparing) {
            let at = now_ms().saturating_sub(t.age().as_millis() as u64);
            let new = || NextUp::new(NextId(0), t.peer.clone(), t.paths.clone(), at);
            let n = t.from_next.clone().unwrap_or_else(new);
            items.push(NextUp { tid: Some(t.tid), ..n });
        }
        match serde_json::to_vec(&Saved { items, stopped }) {
            Ok(bytes) => {
                let _ = self.saves.write("what goes next", &self.next_path(), bytes); // (it says so itself)
            }
            Err(e) => tracing::warn!("couldn't save what goes next: {e}"),
        }
    }

    /// Files for a busy device: they go next, or join what goes there already.
    pub(super) fn queue_next(&mut self, peer: DeviceId, paths: Vec<PathBuf>, round: Option<TransferId>) {
        self.next_id += 1;
        let name = self.store.peer(&peer).map(|p| p.name.clone()).unwrap_or_default();
        let text = match self.active_with(&peer) {
            Some(t) if t.dir == Direction::Out => format!("Added to what goes to {name}"),
            _ => format!("Next for {name}: it starts when the current transfer finishes"),
        };
        let n = NextUp::new(NextId(self.next_id), peer.clone(), paths, self.queue_clock());
        self.next.items.push(NextUp { round, ..n });
        self.say("next", text, None, None);
        self.next_changed(&peer);
    }

    /// ✕ on one waiting item.
    pub(super) fn cmd_unqueue_next(&mut self, id: NextId) {
        let Some(i) = self.next.items.iter().position(|n| n.id == id) else { return };
        let peer = self.next.items.remove(i).peer;
        self.next_changed(&peer);
    }

    fn queue_clock(&self) -> u64 {
        now_ms() + self.cfg.fault_clock_ahead.map_or(0, |by| by.as_millis() as u64)
    }

    /// Does what `peer` has waiting go before `ours`? The computer with the
    /// smaller id knows by its own clock, and says so.
    fn theirs_first(&self, peer: &DeviceId, ours: &NextUp) -> bool {
        let theirs = self.next.theirs.get(peer).copied().unwrap_or_default();
        let Some(at) = theirs.at else { return false };
        if !self.link_for(peer).is_some_and(|l| l.info().can_move) {
            // An older version compares the clocks, so this side does too
            return (at, peer) < (ours.at, &self.identity.device_id);
        }
        if self.leads(peer) { theirs.heard < ours.at } else { theirs.after != Some(ours.at) }
    }

    pub(super) fn next_changed(&mut self, peer: &DeviceId) {
        self.save_next(None);
        self.tell_next(peer);
        self.dirty = true;
        self.waiting_changed(peer);
        self.start_next();
    }

    /// Our earliest for `peer`.
    fn our_head(&self, peer: &DeviceId) -> Option<&NextUp> {
        self.next.items.iter().filter(|n| &n.peer == peer).min_by_key(|n| (n.at, n.id))
    }

    /// Tells `peer` when our earliest for it was queued, if that changed
    /// (and always on a fresh link: `force`).
    pub(super) fn tell_next(&mut self, peer: &DeviceId) {
        self.tell_next_inner(peer, false);
    }

    pub(super) fn tell_next_on_link(&mut self, peer: &DeviceId) {
        self.tell_next_inner(peer, true);
        self.waiting_changed(peer);
        self.tell_added(peer);
        self.tell_more(peer);
        self.tell_taken_off(peer);
    }

    fn tell_next_inner(&mut self, peer: &DeviceId, force: bool) {
        // One of ours from the queue is still being prepared: say nothing
        // until its offer is on the wire, or the other side would see a free
        // slot with nothing ahead and start its own (both would offer).
        if self
            .transfers
            .iter()
            .any(|t| &t.peer == peer && t.from_next.is_some() && t.phase == TransferPhase::Preparing)
        {
            return;
        }
        let ours = self.our_head(peer);
        let after = ours
            .filter(|ours| self.leads(peer) && self.theirs_first(peer, ours))
            .and_then(|_| self.next.theirs.get(peer)?.at);
        let said = (ours.map(|n| n.at), after);
        if !force && self.next.told.get(peer) == Some(&said) {
            return;
        }
        if let Some(link) = self.link_for(peer)
            && link.try_send(Msg::QueueHead { at: said.0, after })
        {
            self.next.told.insert(peer.clone(), said);
        }
    }

    /// `queue_head` from a trusted device.
    pub(super) fn on_queue_head(&mut self, peer: DeviceId, at: Option<u64>, after: Option<u64>) {
        let now = self.queue_clock();
        let theirs = self.next.theirs.entry(peer.clone()).or_default();
        if theirs.at != at {
            (theirs.at, theirs.heard) = (at, now);
        }
        theirs.after = after;
        self.tell_next(&peer);
        self.start_next();
    }

    /// Starts what's next wherever a slot is free and it's our turn.
    pub(super) fn start_next(&mut self) {
        self.gather_ended();
        let peers: Vec<DeviceId> = {
            let mut p: Vec<DeviceId> = self.next.items.iter().map(|n| n.peer.clone()).collect();
            p.sort();
            p.dedup();
            p
        };
        for peer in peers {
            let Some(ours) = self.our_head(&peer).cloned() else { continue };
            if self.active_with(&peer).is_some() || self.link_for(&peer).is_none() {
                continue;
            }
            if self.theirs_first(&peer, &ours)
                || self.next.busy_there.get(&peer).is_some_and(|t| t.elapsed() < OLDER_BUSY)
            {
                continue;
            }
            self.next.items.retain(|n| n.id != ours.id);
            let name = self.store.peer(&peer).map(|p| p.name.clone()).unwrap_or_default();
            match self.start_send(peer.clone(), ours.paths.clone(), Some(ours)) {
                Ok(()) => self.say("next", format!("Starting what was next for {name}"), None, None),
                Err(e) => {
                    self.say("next", format!("What was next for {name} couldn’t start"), Some(e), None);
                    self.save_next(None);
                }
            }
            // Told once its offer is out (`on_planned`, or the next tick).
            self.tell_next(&peer);
            self.dirty = true;
        }
    }

    /// A send that turned out to have to wait, begun `age` ago.
    pub(super) fn next_up(&mut self, peer: DeviceId, paths: Vec<PathBuf>, age: std::time::Duration) -> NextUp {
        self.next_id += 1;
        let at = self.queue_clock().saturating_sub(age.as_millis() as u64);
        NextUp::new(NextId(self.next_id), peer, paths, at)
    }

    /// Our offer crossed theirs and was refused as busy: it goes back to the
    /// front, or waits from now on.
    pub(super) fn requeue_next(&mut self, n: NextUp) {
        let peer = n.peer.clone();
        self.next.items.push(n);
        self.save_next(None);
        self.tell_next(&peer);
        self.dirty = true;
    }

    /// Every tick: tell each connected device if our head for it changed.
    pub(super) fn tell_next_all(&mut self) {
        let peers: Vec<DeviceId> = self.links.values().map(|l| l.info().hello.id.clone()).collect();
        for p in peers {
            if self.trusts(&p) {
                self.tell_next(&p);
            }
        }
    }

    /// Forgets everything waiting for a device (unpaired).
    pub(super) fn forget_next_for(&mut self, peer: &DeviceId) {
        let before = self.next.items.len();
        self.next.items.retain(|n| &n.peer != peer);
        self.next.theirs.remove(peer);
        self.next.told.remove(peer);
        self.next.busy_there.remove(peer);
        if self.next.items.len() != before {
            self.save_next(None);
            self.dirty = true;
        }
    }

    pub(super) fn next_views(&self) -> Vec<NextView> {
        let mut items: Vec<&NextUp> = self.next.items.iter().collect();
        items.sort_by_key(|n| (n.at, n.id));
        items
            .into_iter()
            .map(|n| {
                let busy = self.active_with(&n.peer);
                NextView {
                    id: n.id,
                    peer_id: n.peer.clone(),
                    peer_name: self.store.peer(&n.peer).map(|p| p.name.clone()).unwrap_or_default(),
                    names: n
                        .paths
                        .iter()
                        .map(|p| p.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default())
                        .collect(),
                    folders: n.folders.iter().filter(|folder| **folder).count() as u64,
                    waiting_for_paused: busy.is_some_and(|t| t.phase == TransferPhase::Paused),
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The drive is asked once: it may be asleep, or a network's, and the window is drawn all the time.
    #[test]
    fn which_are_folders_is_known_from_when_they_were_added() {
        let dir = tempfile::tempdir().unwrap();
        let [a, trip, b] = ["a.txt", "Trip", "b.txt"].map(|n| dir.path().join(n));
        std::fs::create_dir(&trip).unwrap();
        [&a, &b].iter().for_each(|f| std::fs::write(f, "x").unwrap());
        let mut n = NextUp::new(NextId(7), DeviceId::random(), vec![a.clone(), trip.clone(), b.clone()], 1);
        std::fs::remove_dir(&trip).unwrap();
        assert_eq!(n.folders, [false, true, false]);
        let first = n.things().next().unwrap().0;
        assert_eq!(n.take_off(&|thing| thing == first), 1);
        assert_eq!((&n.paths, &n.folders, &n.places), (&vec![trip, b], &vec![true, false], &vec![1, 2]));
        assert_eq!(n.with(vec![a]).folders, [false]);
    }
}
