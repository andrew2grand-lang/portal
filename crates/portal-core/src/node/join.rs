//! Files added while a send is under way (Mission 11 §3.2).
//!
//! They wait like anything for a busy device (`next`), and are listed at once,
//! so that both windows count them in. When everything the send had is out,
//! they join it: it stays one transfer, with one hidden folder on the other
//! side, one move into place and one "Sent". So Cancel and Pause are for all of
//! it, and a cancel leaves nothing there (§3.8).
//!
//! Where they can't join, they go as the next transfer: to an older version, to
//! a computer that asks its person each time, where there's no room for them,
//! or when the send is only finishing.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::oneshot;

use super::next::NextUp;
use super::put_away::PutAway;
use super::take_off;
use super::xfer::{Transfer, find, find_mut, plural, size};
use super::{Internal, Node};
use crate::events::{Block, Direction, EarlierView, MissedView, ResultView, Tone, TransferPhase};
use crate::ids::{HistoryId, NextId};
use crate::model::{DeviceId, Incoming};
use crate::net::link::Link;
use crate::news::{Arrived, News, Part};
use crate::proto::{self, ItemKind, Msg, Offer, TransferId};
use crate::transfer::cloud::Fetching;
use crate::transfer::estimate::Amount;
use crate::transfer::journal::{Joined, OutState, Saved};
use crate::transfer::left_out::{Missed, Seen};
use crate::transfer::plan::{self, Planned};
use crate::transfer::put_away::Thing;
use crate::transfer::send::{self, Ask};

/// What follows a transfer does so within this.
const FOLLOWS_WITHIN: Duration = Duration::from_secs(5);

/// What waits for a device with a send under way, listed all together.
pub(super) struct Listed {
    /// Which things (`NextUp::things`).
    things: Vec<u64>,
    /// None: still being listed.
    plan: Option<Arc<Planned>>,
    /// What of it is only in the cloud: it's fetched while the send goes on (Mission 12 §36).
    _coming: Option<Fetching>,
}

/// How much waits to join a transfer, or to follow it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct More {
    pub items: u64,
    pub amount: Amount,
}

impl More {
    fn of(plan: &Planned) -> Self {
        let o = &plan.offer;
        More { items: o.items.len() as u64, amount: Amount { bytes: o.total_bytes, files: o.file_count } }
    }
}

/// The run that has put out everything waits for this.
pub(super) type AsksForMore = oneshot::Sender<send::More>;

impl Node {
    fn send_under_way(&self, peer: &DeviceId) -> Option<&Transfer> {
        self.active_with(peer).filter(|t| t.dir == Direction::Out)
    }

    fn waiting_for(&self, peer: &DeviceId) -> Vec<&NextUp> {
        let mut waiting: Vec<_> = self.next.items.iter().filter(|n| &n.peer == peer).collect();
        waiting.sort_by_key(|n| (n.at, n.id));
        waiting
    }

    /// Does `peer` take files from here without asking its person?
    fn takes_by_itself(&self, peer: &DeviceId) -> bool {
        self.peers.get(peer).and_then(|p| p.accepts) == Some(Incoming::Always)
    }

    /// Something more, or less, waits for `peer`. With a send under way it's
    /// listed, and counted in.
    pub(super) fn waiting_changed(&mut self, peer: &DeviceId) {
        let Some((tid, asks)) = self.send_under_way(peer).map(|t| (t.tid, t.asks.is_some())) else {
            self.next.listed.remove(peer);
            return;
        };
        let waiting = self.waiting_for(peer);
        let things = take_off::numbers(&waiting);
        let paths: Vec<PathBuf> = waiting.iter().flat_map(|n| n.paths.clone()).collect();
        let listed = self.next.listed.get(peer);
        if listed.is_some_and(|l| l.things == things) {
            return self.count_in(tid); // (it may be another transfer now)
        }
        if things.is_empty() {
            self.next.listed.remove(peer);
            self.added_are(tid, Vec::new());
            self.count_in(tid);
            // (the send may be waiting to hear about the very ones that were taken back)
            return self.answer(tid);
        }
        // (it waits for its person: perhaps something in here brings Ithmo down)
        if asks {
            return self.count_in(tid);
        }
        self.next.listed.insert(peer.clone(), Listed { things: things.clone(), plan: None, _coming: None });
        self.count_in(tid);
        let (peer, internal, delay) = (peer.clone(), self.internal_tx.clone(), self.cfg.fault_plan_delay);
        let (skip_junk, links) = (self.store.settings().skip_junk, self.links_mean_the_same(&peer));
        let cloud = self.cloud.clone();
        tokio::task::spawn_blocking(move || {
            delay.into_iter().for_each(std::thread::sleep);
            let plan = plan::plan_with(tid, &paths, skip_junk, links).map_err(|e| e.to_string());
            let coming = plan.as_ref().ok().and_then(|p| cloud.ask_for(p));
            let _ = internal.blocking_send(Internal::Listed(peer, things, plan, coming));
        });
    }

    pub(super) fn on_listed(
        &mut self,
        peer: DeviceId,
        things: Vec<u64>,
        plan: Result<Planned, String>,
        coming: Option<Fetching>,
    ) {
        let Some(listed) = self.next.listed.get_mut(&peer).filter(|l| l.things == things) else { return };
        let mut each = Vec::new();
        match plan {
            // (when nothing of it can be sent it joins all the same: it's missed then, as if it had been in the send
            // from the start: Mission 12 §37)
            Ok(plan) if !plan.is_empty() || !plan.skipped.is_empty() => {
                each = take_off::things_of(&things, &plan);
                (listed.plan, listed._coming) = (Some(Arc::new(plan)), coming);
            }
            nothing => {
                let name = self.store.peer(&peer).map(|p| p.name.clone()).unwrap_or_default();
                let ids: Vec<NextId> = things.iter().map(|thing| NextUp::of(*thing)).collect();
                self.next.items.retain(|n| !ids.contains(&n.id));
                self.say("next", format!("Nothing of what was added for {name} can be sent"), nothing.err(), None);
                self.next_changed(&peer);
            }
        }
        let Some(tid) = self.send_under_way(&peer).map(|t| t.tid) else { return };
        self.added_are(tid, each);
        self.count_in(tid);
        self.answer(tid);
    }

    /// What was added to it, thing by thing (Mission 12 §17).
    fn added_are(&mut self, tid: TransferId, things: Vec<proto::AddedThing>) {
        let Some(t) = find_mut(&mut self.transfers, tid).filter(|t| t.added.things != things) else { return };
        t.added.things = things;
        let peer = t.peer.clone();
        self.tell_added(&peer);
        self.dirty = true;
    }

    /// The window here, the time left, and the other computer: all count what waits.
    fn count_in(&mut self, tid: TransferId) {
        let Some(t) = find(&self.transfers, tid) else { return };
        let (peer, before) = (t.peer.clone(), t.more);
        let paths: usize = self.waiting_for(&peer).iter().map(|n| n.paths.len()).sum();
        let more = match self.next.listed.get(&peer) {
            None => More { items: paths as u64, amount: Amount::default() },
            Some(Listed { plan: Some(plan), .. }) => More::of(plan),
            // (how much there was, until the new list is there; without what was taken off)
            Some(_) => More {
                items: paths as u64,
                amount: match take_off::sum(t.added.things.iter()) {
                    known if known.items == paths as u64 => known.amount,
                    _ if paths as u64 > before.items => before.amount,
                    _ => Amount::default(),
                },
            },
        };
        let asks = !self.takes_by_itself(&peer);
        let Some(t) = find_mut(&mut self.transfers, tid) else { return };
        t.asks_there = asks;
        if more != before {
            t.set_more(more);
            self.tell_more(&peer);
        }
        self.dirty = true;
    }

    /// To the receiver: also on every new connection.
    pub(super) fn tell_more(&self, peer: &DeviceId) {
        let Some(t) = self.send_under_way(peer) else { return };
        if let Some(link) = self.link_for(peer).filter(|l| l.info().can_grow) {
            let More { items, amount: Amount { bytes, files } } = t.more;
            link.try_send(Msg::More { tid: t.tid, items, files, bytes });
        }
    }

    // ---- the send has put out everything it had ------------------------------

    pub(super) fn on_ask(&mut self, tid: TransferId, ask: Ask) {
        match ask {
            Ask::More(reply) => {
                if let Some(t) = find_mut(&mut self.transfers, tid) {
                    t.asked_more = Some(reply);
                    self.answer(tid);
                }
            }
            Ask::NotTaken(reply) => self.not_taken(tid, reply),
            Ask::Fetched(came, reply) => self.on_fetched(tid, came, reply),
        }
    }

    /// Is there more for it? (Once it's listed.)
    fn answer(&mut self, tid: TransferId) {
        let Some(t) = find(&self.transfers, tid).filter(|t| t.asked_more.is_some()) else { return };
        let (peer, link) = (t.peer.clone(), t.link);
        let grows = link.and_then(|id| self.links.get(&id)).is_some_and(|l| l.info().can_grow);
        let waiting = self.waiting_for(&peer);
        // Why it lets them go on their own after this, if it does
        let apart = if !grows {
            Some("its version can’t take them into this one")
        } else if !self.takes_by_itself(&peer) {
            Some("its person is asked first")
        } else if waiting.iter().any(|n| n.alone) {
            Some("they couldn’t join before") // (and what came later goes after those)
        } else {
            None
        };
        let ids: Vec<NextId> = waiting.iter().map(|n| n.id).collect();
        let things = take_off::numbers(&waiting);
        let reply = |node: &mut Self, more| {
            if let Some(reply) = find_mut(&mut node.transfers, tid).and_then(|t| t.asked_more.take()) {
                let _ = reply.send(more);
            }
        };
        if waiting.is_empty() {
            return reply(self, if apart.is_none() { send::More::None } else { send::More::Never });
        }
        if let Some(why) = apart {
            let name = self.store.peer(&peer).map(|p| p.name.clone()).unwrap_or_default();
            self.say("next", format!("What was added for {name} goes on its own after this"), Some(why.into()), None);
            return reply(self, send::More::Never);
        }
        let Some(plan) = self.next.listed.get(&peer).filter(|l| l.things == things).and_then(|l| l.plan.clone()) else {
            return self.waiting_changed(&peer); // answered when it's listed
        };
        let Some(planned) = find(&self.transfers, tid).and_then(|t| t.planned.clone()) else { return };
        let all = Arc::new(planned.with(&plan));
        // More than one message can name: they go on their own after this one. (If
        // they're too many for that as well, it's said then.)
        if !proto::fits(&Msg::Grown(all.offer.clone())) {
            self.next.items.iter_mut().filter(|n| ids.contains(&n.id)).for_each(|n| n.alone = true);
            self.save_next(None);
            return self.answer(tid); // (it says so)
        }
        let (joining, rest) = std::mem::take(&mut self.next.items).into_iter().partition(|n| ids.contains(&n.id));
        self.next.items = rest;
        self.next.listed.remove(&peer);
        let paths: Vec<PathBuf> = plan_order(&joining).flat_map(|n| n.paths.clone()).collect();
        let at = joining.iter().map(|n| n.at).min().unwrap_or_default();
        let round = joining.iter().find_map(|n| n.round);
        self.next.joining.extend(joining);
        let Some(t) = find_mut(&mut self.transfers, tid) else { return };
        t.round = t.round.or(round);
        t.joined = Some(Joined { before: planned.size(), ids: ids.clone(), at, paths: paths.clone() });
        t.paths.extend(paths);
        t.set_plan(all.clone());
        let had = (planned.offer.items.len(), planned.offer.total_bytes);
        t.added.join(take_off::things_of(&things, &plan), &all.offer, had);
        let (name, asked, state) = (t.peer_name.clone(), t.asked_more.take(), t.to_save(&all));
        match plan.offer.items.len() as u64 {
            0 => self.say("next", format!("Nothing of what was added for {name} can be sent"), None, None),
            n => {
                let what = plural(n, "more item", "more items");
                let much = Some(size(plan.offer.total_bytes));
                self.say("next", format!("{what} joined what goes to {name}"), much, None);
            }
        }
        self.say_left_out(&plan.skipped, &name);
        self.dirty = true;
        // Saved with the send first, and only then not in what's next any more:
        // a crash in between leaves them in both (`load_next`), never in neither
        let (journal, internal) = (self.journal.clone(), self.internal_tx.clone());
        tokio::task::spawn_blocking(move || {
            let saved = journal.save(Saved::Out(Box::new(state))).err().map(|e| e.to_string());
            if let Some(asked) = asked {
                let _ = asked.send(send::More::These(all));
            }
            let _ = internal.blocking_send(Internal::JoinedSaved(ids, saved));
        });
    }

    pub(super) fn on_joined_saved(&mut self, ids: Vec<NextId>, failed: Option<String>) {
        self.next.joining.retain(|n| !ids.contains(&n.id));
        self.save_next(None);
        if let Some(e) = failed {
            self.say("pause", super::xfer::SAVE_FAILED, Some(e), Some(Tone::Warn));
        }
    }

    /// The receiver can't take the ones that joined last (no room for them, or
    /// its person wants to be asked now): they go on their own after this.
    fn not_taken(&mut self, tid: TransferId, reply: oneshot::Sender<Arc<Planned>>) {
        let Some(t) = find_mut(&mut self.transfers, tid) else { return };
        let (Some(planned), Some(joined)) = (t.planned.clone(), t.joined.take()) else { return };
        let Joined { before, ids, at, paths } = joined;
        let rest = Arc::new(planned.without_the_last(before));
        t.added.stay(before.items);
        t.off.keep_below(before.files as u64);
        t.paths.truncate(t.paths.len().saturating_sub(paths.len()));
        t.set_plan(rest.clone());
        let (peer, name, state, round) = (t.peer.clone(), t.peer_name.clone(), t.to_save(&rest), t.round);
        let id = ids.first().copied().unwrap_or(NextId(0));
        self.next.items.push(NextUp { alone: true, round, ..NextUp::new(id, peer.clone(), paths, at) });
        self.next.joining.retain(|n| !ids.contains(&n.id));
        self.say(
            "next",
            format!("{name} can’t take the added files with these: they go on their own after them"),
            None,
            None,
        );
        self.next_changed(&peer);
        let (journal, saves, next) = (self.journal.clone(), self.saves.clone(), self.next_path());
        tokio::task::spawn_blocking(move || {
            saves.written(&next);
            let _ = journal.save(Saved::Out(Box::new(state)));
            let _ = reply.send(rest);
        });
    }

    /// It's done, and more follows: on the sender what waits, on the receiver
    /// what the sender said does.
    pub(super) fn note_followed(&mut self, tid: TransferId) {
        let Some(t) = find(&self.transfers, tid).filter(|t| t.phase == TransferPhase::Done) else { return };
        let follows = match t.dir {
            Direction::Out => !self.waiting_for(&t.peer).is_empty(),
            Direction::In => t.more.items > 0,
        };
        if let Some(t) = find_mut(&mut self.transfers, tid).filter(|_| follows) {
            t.followed = Some(Instant::now());
        }
    }

    /// Every second: what was to follow never came, so the first part says that
    /// it's done.
    pub(super) fn nothing_followed(&mut self) {
        let mut over = Vec::new();
        for t in self.transfers.iter_mut().filter(|t| t.followed.is_some() && !t.goes_on()) {
            t.followed = None;
            over.push(t.tid);
            self.dirty = true;
        }
        for tid in over {
            self.ask_where(tid);
            self.say_arrived(tid);
        }
    }

    /// It has arrived, all parts of it: said outside the window as well.
    pub(super) fn say_arrived(&self, tid: TransferId) {
        let done = |t: &&Transfer| t.dir == Direction::In && t.phase == TransferPhase::Done && !t.goes_on();
        let Some(t) = find(&self.transfers, tid).filter(done) else { return };
        let (what, part, moved) = t.all_of_it();
        // The folder people know, not the one made for this delivery in it
        let dir = &self.store.settings().receive_dir;
        let place = dir.file_name().unwrap_or(dir.as_os_str()).to_string_lossy().into_owned();
        let together = t.put_away.as_ref().is_some_and(PutAway::together);
        self.news(News::Arrived { transfer: tid, from: t.peer_name.clone(), what, place, together, part, moved });
    }

    /// A send that ended before its time takes along what waited to go with it:
    /// Cancel was for all of it, and Send again sends all of it.
    pub(super) fn gather_ended(&mut self) {
        self.say_stopped();
        self.say_sent();
        let ended: Vec<TransferId> = self
            .transfers
            .iter()
            .filter(|t| t.dir == Direction::Out && !t.active() && t.phase != TransferPhase::Done && !t.gathered)
            .map(|t| t.tid)
            .collect();
        for tid in ended {
            let Some(t) = find_mut(&mut self.transfers, tid) else { continue };
            t.gathered = true;
            let peer = t.peer.clone();
            let paths = self.forget_waiting(&peer);
            if let Some(t) = find_mut(&mut self.transfers, tid) {
                t.paths.extend(paths);
            }
        }
    }

    /// One that ended before its time, and not by this person's hand, is said once,
    /// outside the window as well.
    fn say_stopped(&mut self) {
        let mut said = Vec::new();
        for t in self.transfers.iter_mut().filter(|t| !t.active() && !t.told) {
            t.told = true;
            let name = &t.peer_name;
            let why = match t.phase {
                TransferPhase::Declined => Some(format!("{name} declined, so nothing was sent")),
                TransferPhase::Blocked if t.block == Some(Block::NotAccepted) => {
                    Some(format!("{name} doesn’t accept files from this computer"))
                }
                TransferPhase::Failed => t.failure.clone(),
                TransferPhase::Cancelled if t.cancelled_by.is_some() => t.failure.clone(),
                _ => None,
            };
            let none = !t.missed.is_empty();
            said.extend(why.map(|why| match t.dir {
                Direction::Out if none => News::NothingSent { transfer: t.tid, why },
                Direction::In if none => News::NothingArrived { transfer: t.tid, why },
                _ => News::Stopped { transfer: t.tid, why },
            }));
        }
        said.into_iter().for_each(|news| self.news(news));
    }

    /// All of a send is there: said outside the window as well (Mission 12, item 11). One to several
    /// computers is one message, once none of them is under way any more: to those that have it.
    fn say_sent(&mut self) {
        let is_out = |t: &&Transfer| t.dir == Direction::Out;
        let there = |t: &&Transfer| t.phase == TransferPhase::Done && !t.goes_on();
        let fresh: Vec<TransferId> =
            self.transfers.iter().filter(is_out).filter(there).filter(|t| !t.said_sent).map(|t| t.tid).collect();
        for tid in fresh {
            let Some(t) = find(&self.transfers, tid).filter(|t| !t.said_sent) else { continue };
            let round = t.round;
            let of_it = |t: &&Transfer| t.tid == tid || (round.is_some() && t.round == round);
            let all: Vec<&Transfer> = self.transfers.iter().filter(is_out).filter(of_it).collect();
            // (one that was busy gets it after what it's getting; one that has gone away since isn't waited for)
            let waits = |n: &NextUp| n.round.is_some() && n.round == round && self.link_for(&n.peer).is_some();
            let mut next = self.next.items.iter().chain(&self.next.joining);
            if all.iter().any(|t| t.active() || t.goes_on()) || next.any(waits) {
                continue;
            }
            let done: Vec<&Transfer> = all.iter().copied().filter(|t| there(t) && !t.said_sent).collect();
            let to = done.iter().map(|t| t.peer_name.clone()).collect();
            // (the one with the most missing, and with nothing that only that computer got before:
            // what's said is true of each of them)
            let rank = |t: &&Transfer| (std::cmp::Reverse(t.missed_in_all().files), t.parts().len());
            let Some(t) = done.iter().copied().min_by_key(rank) else { continue };
            let (what, part, moved) = t.all_of_it();
            let each = done.iter().map(|t| t.tid).collect();
            let news = News::Sent { transfer: t.tid, each, to, what, part, moved };
            let tids: Vec<TransferId> = all.iter().map(|t| t.tid).collect();
            for t in self.transfers.iter_mut().filter(|t| tids.contains(&t.tid)) {
                t.said_sent = true;
            }
            self.news(news);
        }
    }

    /// Nothing waits for `peer` any more; what did.
    pub(super) fn forget_waiting(&mut self, peer: &DeviceId) -> Vec<PathBuf> {
        let paths: Vec<PathBuf> = self.waiting_for(peer).iter().flat_map(|n| n.paths.clone()).collect();
        self.next.listed.remove(peer);
        if !paths.is_empty() {
            self.next.items.retain(|n| &n.peer != peer);
            self.save_next(None);
            self.tell_next(peer);
            self.dirty = true;
        }
        paths
    }

    // ---- on the receiver -----------------------------------------------------

    /// `more` from the sender: what's shown counts it in.
    pub(super) fn on_more(&mut self, link: &Link, tid: TransferId, more: More) {
        let peer = &link.info().hello.id;
        if let Some(t) = find_mut(&mut self.transfers, tid).filter(|t| &t.peer == peer && t.dir == Direction::In) {
            Self::told_more(t, more);
            self.dirty = true;
        }
    }

    /// The offer grew. May the new ones come in with it?
    pub(super) fn on_may_grow(&mut self, tid: TransferId, offer: Offer, reply: oneshot::Sender<bool>) {
        let Some(t) = find(&self.transfers, tid).filter(|t| t.dir == Direction::In && t.active()) else { return };
        let (peer, name) = (t.peer.clone(), t.peer_name.clone());
        let had = t.offer.as_ref().map_or((0, 0), |o| (o.items.len(), o.total_bytes));
        let (items, bytes) =
            (offer.items.len() - had.0.min(offer.items.len()), offer.total_bytes.saturating_sub(had.1));
        let always = self.store.peer(&peer).is_some_and(|p| p.incoming == Incoming::Always);
        let room = self.free_space().is_none_or(|free| free.saturating_sub(self.reserved_incoming()) >= bytes);
        if always && room {
            if let Some(t) = find_mut(&mut self.transfers, tid) {
                t.added.joined_here(&offer, had);
                t.added.names_off().for_each(|thing| _ = t.off.thing(thing));
                t.offer = Some(offer);
                t.set_more(t.added.still());
            }
            // (none: something was added that can't be sent)
            if items > 0 {
                let what = plural(items as u64, "more item", "more items");
                self.say("offer", format!("{name} added {what}"), Some(size(bytes)), None);
            }
            self.dirty = true;
        }
        let _ = reply.send(always && room);
    }
}

/// In the order they were added, as they were listed.
fn plan_order(joining: &[NextUp]) -> impl Iterator<Item = &NextUp> {
    let mut sorted: Vec<&NextUp> = joining.iter().collect();
    sorted.sort_by_key(|n| (n.at, n.id));
    sorted.into_iter()
}

impl Transfer {
    /// What it was, all parts of it together, what of it isn't there (Mission 12 §37), and how
    /// long its bar moved: for a message about it.
    fn all_of_it(&self) -> (Arrived, Option<Part>, Duration) {
        let parts = self.parts();
        let mut items = Vec::new();
        for t in &parts {
            let there = |i: &&proto::OfferItem| !t.unsaved.contains(&i.name) && !t.missed.has(&i.name);
            items.extend(t.offer.iter().flat_map(|o| &o.items).filter(there));
        }
        let what = Arrived::of(items.iter().map(|i| (&*i.name, i.kind == ItemKind::Folder)));
        let (missed, came) = (self.missed_in_all(), self.with_earlier().files);
        let part = (!missed.is_empty()).then(|| Part {
            came,
            of: came.saturating_add(missed.files),
            first: missed.first().to_owned(),
        });
        let moved = parts.iter().filter_map(|t| t.first_byte).map(|at| at.elapsed()).max().unwrap_or_default();
        (what, part, moved)
    }

    /// It's done, but the rest of the same send is about to begin.
    pub(super) fn goes_on(&self) -> bool {
        self.phase == TransferPhase::Done && self.followed.is_some_and(|since| since.elapsed() < FOLLOWS_WITHIN)
    }

    /// This one and what went before it, counted together.
    pub(super) fn with_earlier(&self) -> EarlierView {
        let before = self.earlier.as_ref().map_or(EarlierView::default(), |e| e.with_earlier());
        let (files, bytes) = self.result.as_ref().map_or((0, 0), |r| (r.files, r.bytes));
        let there = |o: &Offer| o.items.iter().filter(|i| !self.missed.taken_off(&i.name)).count() as u64;
        let items = self.offer.as_ref().map_or(0, there);
        EarlierView { items: before.items + items, files: before.files + files, bytes: before.bytes + bytes }
    }

    /// What came of it, with what the parts before it had to say.
    pub(super) fn result_in_all(&self) -> Option<ResultView> {
        let last = self.result.clone()?;
        let before = self.earlier.as_ref().and_then(|e| e.result_in_all());
        Some(before.into_iter().fold(last, ResultView::after))
    }

    /// What of the whole send should have gone and didn't.
    pub(super) fn missed_in_all(&self) -> Missed {
        let before = self.earlier.as_ref().map_or(Missed::default(), |e| e.missed_in_all());
        before.and(self.missed.clone())
    }

    /// The same as the window lists it, with the reasons as they read here. (Only once it's over.)
    pub(super) fn missed_view(&self) -> Option<MissedView> {
        let missed = Some(self.missed_in_all()).filter(|m| !m.is_empty() && !self.active())?;
        let here = crate::model::Os::current().this_computer();
        let seen = match self.dir {
            Direction::Out => Seen::There { here, to: &self.peer_name },
            Direction::In => Seen::Here { from: &self.peer_name },
        };
        let of = self.with_earlier().files.saturating_add(missed.files);
        Some(MissedView { files: missed.files, of, items: missed.items(seen) })
    }

    /// What was saved here, of this one and of what came before it (for Copy).
    /// Together in a folder of their own: that folder.
    pub(super) fn saved_in_all(&self) -> Vec<PathBuf> {
        let each = || self.things_in_all().into_iter().map(|t| t.at).collect();
        self.put_away.as_ref().map_or_else(each, |p| p.whole())
    }

    /// The same, as they were when they landed.
    pub(super) fn things_in_all(&self) -> Vec<Thing> {
        self.parts().iter().flat_map(|t| t.things.iter().cloned()).collect()
    }

    /// Every part, from the first.
    fn parts(&self) -> Vec<&Transfer> {
        let mut parts = self.earlier.as_ref().map_or(Vec::new(), |e| e.parts());
        parts.push(self);
        parts
    }

    /// Their lines in History…
    pub(super) fn lines_in_all(&self) -> Vec<HistoryId> {
        self.parts().iter().filter_map(|t| t.line).collect()
    }

    /// …and the folders that were made for them because they were many.
    pub(super) fn own_folders_in_all(&self) -> Vec<PathBuf> {
        self.parts().iter().filter_map(|t| t.own_folder.clone()).collect()
    }

    /// The plan it goes by from now on.
    fn set_plan(&mut self, plan: Arc<Planned>) {
        self.offer = Some(plan.offer.clone());
        self.planned = Some(plan);
        self.set_more(More::default());
    }

    /// As it's saved while it runs, with this plan.
    pub(super) fn to_save(&self, plan: &Planned) -> OutState {
        OutState {
            bytes: self.moved_bytes(),
            pause_rev: self.manual_rev,
            pauses: Some(self.pauses()),
            began: self.began,
            offered: false,
            joined: self.joined.clone(),
            ..OutState::offered(plan, self.peer.clone(), self.peer_name.clone(), self.paths.clone())
        }
    }
}
