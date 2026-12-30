//! What was added to a send that's under way can be taken off again, thing by thing or all of it, on either
//! computer, until it's through (Mission 12 §17). The send that's under way goes on.
//!
//! The sender keeps the list of what waits, and tells the receiver each time it changes (`Msg::Added`): a version
//! that can't take anything off isn't told. When they join the send (`join`) both know which item each thing became.
//! What's taken off here goes from the list at once; on the receiver that's a word to the sender (`Msg::TakeOff`),
//! and the next list answers it. If the connection is gone, it's said on the next.
//!
//! Of one that's a part of the send already, what isn't out yet stays here, also when it's just being sent, and the
//! receiver throws away its part of it. Up to 20 MB are out before they're there: it throws those away, too.

use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::join::More;
use super::next::NextUp;
use super::xfer::{Transfer, find, find_mut, plural};
use super::{Internal, Node};
use crate::events::{AddedThingView, AddedView, Direction, TakenOffView, TransferPhase};
use crate::model::DeviceId;
use crate::net::link::Link;
use crate::proto::{self, AddedThing, ItemKind, Msg, NotSent, Offer, TransferId};
use crate::transfer::estimate::Amount;
use crate::transfer::journal::Saved;
use crate::transfer::plan::{Behind, Planned};

/// So many of each kind are kept of what another computer says: about as many as fit into an offer. One that's broken
/// can't fill this one's memory.
const MOST: usize = 65_536;

/// What was added to a send, on either side.
#[derive(Default)]
pub(super) struct Added {
    /// Each thing that waits, once it's listed…
    pub things: Vec<AddedThing>,
    /// …and so many more that a message had no room for.
    unnamed: u64,
    /// These are a part of the send by now.
    joined: Vec<Joined>,
    /// Receiver: how much the sender says there is. What's shown is less, by what was taken off here since.
    told: More,
    /// Receiver: these were taken off here (or all of it), and the sender hasn't answered yet.
    asked: BTreeSet<u64>,
    asked_all: bool,
    /// Receiver: these went from the list, or were taken off by the sender, when it had joined them there already
    /// and that wasn't heard here yet: a list goes ahead of what's on its way.
    gone: Vec<AddedThing>,
    off_there: HashSet<u64>,
    /// Sender: how many the other computer took off.
    by_them: u64,
}

struct Joined {
    /// (by the name it has there)
    thing: AddedThing,
    /// Which item it became, and where that ends, in bytes of the whole send.
    item: usize,
    ends: u64,
    off: bool,
}

impl Joined {
    /// Until so many bytes are through it can be taken off. (An empty folder can't be: it's there with the rest.)
    fn goes_until(&self) -> u64 {
        if self.thing.files > 0 { self.ends } else { 0 }
    }
}

impl Added {
    /// They wait no longer: they're a part of it now, in this order, from this item and this byte on.
    pub fn join(&mut self, mut things: Vec<AddedThing>, offer: &Offer, (items, bytes): (usize, u64)) {
        let mut ends = bytes;
        for (item, at) in offer.items.iter().enumerate().skip(items) {
            ends = ends.saturating_add(at.bytes);
            // (by its name, unless it got another one: then it's the first that's the same otherwise)
            let same = |t: &AddedThing| (t.kind, t.bytes, t.files) == (at.kind, at.bytes, at.files);
            let named = things.iter().position(|t| t.name == at.name && same(t));
            let Some(n) = named.or_else(|| things.iter().position(same)) else { continue };
            let thing = AddedThing { name: at.name.clone(), ..things.remove(n) };
            let off = self.asked_all || self.asked.contains(&thing.id) || self.off_there.contains(&thing.id);
            self.joined.push(Joined { thing, item, ends, off });
        }
        (self.things, self.unnamed, self.told) = (things, 0, More::default());
        self.asked_all = false;
    }

    /// Receiver: the same. What it was told since then still waits.
    pub fn joined_here(&mut self, offer: &Offer, had: (usize, u64)) {
        let waits: HashSet<u64> = self.things.iter().map(|t| t.id).collect();
        let (unnamed, told) = (self.unnamed, self.told);
        let known = std::mem::take(&mut self.gone).into_iter().chain(std::mem::take(&mut self.things)).collect();
        self.join(known, offer, had);
        self.things.retain(|t| waits.contains(&t.id));
        let ahead = !waits.is_empty() && self.things.len() == waits.len();
        (self.unnamed, self.told) = if ahead { (unnamed, told) } else { (0, sum(self.things.iter())) };
    }

    /// …or not after all.
    pub fn stay(&mut self, before: usize) {
        self.joined.retain(|j| j.item < before);
    }

    /// Those that can still be taken off, once so many bytes are through.
    fn there(&self, through: u64, those: impl Fn(u64) -> bool) -> impl Iterator<Item = &Joined> {
        self.joined.iter().filter(move |j| !j.off && j.goes_until() > through && those(j.thing.id))
    }

    /// Receiver: how much still waits, without what was taken off here a moment ago.
    pub fn still(&self) -> More {
        if self.asked_all {
            return More::default();
        }
        let off = sum(self.things.iter().filter(|t| self.asked.contains(&t.id)));
        More {
            items: self.told.items.saturating_sub(off.items),
            amount: Amount {
                bytes: self.told.amount.bytes.saturating_sub(off.amount.bytes),
                files: self.told.amount.files.saturating_sub(off.amount.files),
            },
        }
    }

    /// What the window lists: what waits; and what has joined, while something of that isn't through.
    pub fn view(&self, more: More, asks: bool, through: u64) -> Option<AddedView> {
        let on_the_way = self.there(through, |_| true).next().is_some();
        let view = |t: &AddedThing, ends| AddedThingView {
            id: t.id,
            name: t.name.clone(),
            folder: t.kind == ItemKind::Folder,
            bytes: t.bytes,
            files: t.files,
            ends,
        };
        let waits = self.things.iter().filter(|t| !self.asked_all && !self.asked.contains(&t.id));
        let joined = self.joined.iter().filter(|j| on_the_way && !j.off);
        (more.items > 0 || on_the_way).then(|| AddedView {
            items: more.items,
            files: more.amount.files,
            bytes: more.amount.bytes,
            asks,
            things: waits.map(|t| view(t, None)).collect(),
            joined: joined.map(|j| view(&j.thing, Some(j.goes_until()))).collect(),
        })
    }

    /// What has joined and was taken off again, by the name it has there.
    pub fn names_off(&self) -> impl Iterator<Item = &str> {
        self.joined.iter().filter(|j| j.off).map(|j| j.thing.name.as_str())
    }

    /// Which items were taken off again.
    pub fn items_off(&self) -> HashSet<usize> {
        self.joined.iter().filter(|j| j.off).map(|j| j.item).collect()
    }

    pub fn taken_off(&self) -> Option<TakenOffView> {
        (self.by_them > 0).then_some(TakenOffView { items: self.by_them })
    }
}

/// How much these are. (Numbers from the other computer: they never wrap round.)
pub(super) fn sum<'a>(things: impl Iterator<Item = &'a AddedThing>) -> More {
    things.fold(More::default(), |m, t| More {
        items: m.items + 1,
        amount: Amount { bytes: m.amount.bytes.saturating_add(t.bytes), files: m.amount.files.saturating_add(t.files) },
    })
}

/// The things in a list, by the numbers of what was picked for it.
pub(super) fn things_of(picked: &[u64], plan: &Planned) -> Vec<AddedThing> {
    let one = |(item, p): (&proto::OfferItem, &usize)| {
        let id = *picked.get(*p)?;
        Some(AddedThing { id, name: item.name.clone(), kind: item.kind, bytes: item.bytes, files: item.files })
    };
    plan.offer.items.iter().zip(&plan.picked).filter_map(one).collect()
}

fn added(n: u64) -> String {
    plural(n, "added item", "added items")
}

/// On Sent, once, for all of them.
fn by_them_words(name: &str, n: u64) -> String {
    format!("{name} took {} off.", added(n))
}

impl Node {
    /// × on something that was added, or on all of it (`None`), on this computer.
    pub(super) fn cmd_take_off(&mut self, tid: TransferId, ids: Option<Vec<u64>>) -> Result<(), String> {
        const GONE: &str = "That isn’t waiting any more.";
        let Some(t) = find_mut(&mut self.transfers, tid).filter(|t| t.active()) else { return Err(GONE.into()) };
        let (peer, name) = (t.peer.clone(), t.peer_name.clone());
        if t.dir == Direction::Out {
            let n = self.take_off(tid, ids);
            if n == 0 {
                return Err(GONE.into());
            }
            self.say("next", format!("Took {} off what goes to {name}", added(n)), None, None);
            return Ok(());
        }
        let (before, through) = (t.more.items, t.moved_bytes());
        let ids: Option<HashSet<u64>> = ids.map(|ids| ids.into_iter().collect());
        let those = |id: u64| ids.as_ref().is_none_or(|ids| ids.contains(&id));
        // (named one by one, as far as there are names: something added this very moment isn't meant)
        t.added.asked_all |= ids.is_none() && t.added.unnamed > 0;
        t.added.asked.extend(t.added.things.iter().map(|t| t.id).filter(|id| those(*id)));
        let mut n = 0;
        for j in t.added.joined.iter_mut().filter(|j| !j.off && j.goes_until() > through && those(j.thing.id)) {
            if t.off.thing(&j.thing.name) {
                (j.off, n) = (true, n + 1);
                t.added.asked.insert(j.thing.id);
            }
        }
        t.set_more(t.added.still());
        n += before - t.more.items.min(before);
        if n == 0 {
            return Err(GONE.into());
        }
        self.say("next", format!("Took {} off what comes from {name}", added(n)), None, None);
        self.tell_taken_off(&peer);
        self.dirty = true;
        Ok(())
    }

    /// Receiver: what was taken off here, to the sender. (On every new connection, until it has answered.)
    pub(super) fn tell_taken_off(&self, peer: &DeviceId) {
        let Some(link) = self.link_for(peer).filter(|l| l.info().can_take_off) else { return };
        for t in self.transfers.iter().filter(|t| &t.peer == peer && t.dir == Direction::In && t.active()) {
            if t.added.asked_all {
                link.try_send(Msg::TakeOff { tid: t.tid, ids: None });
            } else if !t.added.asked.is_empty() {
                link.try_send(Msg::TakeOff { tid: t.tid, ids: Some(t.added.asked.iter().copied().collect()) });
            }
        }
    }

    /// Receiver: `added` from the sender, all there is. (Before the yes it's nobody's business: the sender says it again
    /// when it begins.)
    pub(super) fn on_added(&mut self, link: &Link, tid: TransferId, mut things: Vec<AddedThing>, unnamed: u64) {
        let peer = &link.info().hello.id;
        let mine = |t: &&mut Transfer| &t.peer == peer && t.dir == Direction::In && t.has_begun();
        let Some(t) = find_mut(&mut self.transfers, tid).filter(mine) else { return };
        if unnamed == 0 {
            t.added.told = sum(things.iter());
        }
        let unnamed = unnamed.saturating_add(things.len().saturating_sub(MOST) as u64);
        things.truncate(MOST);
        let there: HashSet<u64> = things.iter().map(|t| t.id).collect();
        let was = std::mem::take(&mut t.added.things).into_iter();
        let room = MOST.saturating_sub(t.added.gone.len());
        t.added.gone.extend(was.filter(|t| !there.contains(&t.id)).take(room));
        t.added.asked.retain(|id| there.contains(id));
        t.added.asked_all &= !things.is_empty();
        (t.added.things, t.added.unnamed) = (things, unnamed);
        t.set_more(t.added.still());
        self.dirty = true;
    }

    /// Receiver: `more` from the sender. True: what's shown changes.
    pub(super) fn told_more(t: &mut Transfer, more: More) {
        t.added.told = more;
        t.set_more(t.added.still());
    }

    /// `take_off` from the other computer's person. (From the sender: these had joined already.)
    pub(super) fn on_take_off(&mut self, link: &Link, tid: TransferId, ids: Option<Vec<u64>>) {
        let peer = link.info().hello.id.clone();
        let comes = |t: &&mut Transfer| t.peer == peer && t.dir == Direction::In && t.has_begun();
        if let Some(t) = find_mut(&mut self.transfers, tid).filter(comes) {
            let room = MOST.saturating_sub(t.added.off_there.len());
            t.added.off_there.extend(ids.into_iter().flatten().take(room));
            for j in t.added.joined.iter_mut().filter(|j| !j.off && t.added.off_there.contains(&j.thing.id)) {
                j.off = t.off.thing(&j.thing.name);
            }
            self.dirty = true;
            return;
        }
        let mine = |t: &&Transfer| t.peer == peer && t.dir == Direction::Out && t.active();
        let Some(name) = find(&self.transfers, tid).filter(mine).map(|t| t.peer_name.clone()) else { return };
        let n = self.take_off(tid, ids);
        if n > 0 {
            if let Some(t) = find_mut(&mut self.transfers, tid) {
                let said = by_them_words(&name, t.added.by_them);
                t.added.by_them += n;
                t.notes.retain(|note| *note != said);
                t.notes.push(by_them_words(&name, t.added.by_them));
            }
            self.say("next", format!("{name} took {} off what goes there", added(n)), None, None);
            self.dirty = true;
        }
        // (also when there was nothing to take off any more: that's the answer)
        self.tell_added(&peer);
    }

    /// Sender: these don't go, or all that was added doesn't. How many things that were.
    fn take_off(&mut self, tid: TransferId, ids: Option<Vec<u64>>) -> u64 {
        let Some(t) = find(&self.transfers, tid) else { return 0 };
        let peer = t.peer.clone();
        let ids: Option<HashSet<u64>> = ids.map(|ids| ids.into_iter().collect());
        let those = |thing: u64| ids.as_ref().is_none_or(|ids| ids.contains(&thing));
        let late: Vec<usize> = t.added.there(t.moved_bytes(), those).map(|j| j.item).collect();
        let mut n = self.leave_behind(tid, &late);
        for next in self.next.items.iter_mut().filter(|n| n.peer == peer) {
            n += next.take_off(&those) as u64;
        }
        if n == 0 {
            return 0;
        }
        self.next.items.retain(|n| !n.paths.is_empty());
        if let Some(t) = find_mut(&mut self.transfers, tid) {
            t.added.things.retain(|t| !those(t.id));
        }
        self.tell_added(&peer);
        self.next_changed(&peer);
        n
    }

    /// These items have joined already: what isn't out of them stays here, and what is isn't put in place there.
    fn leave_behind(&mut self, tid: TransferId, items: &[usize]) -> u64 {
        let link = find(&self.transfers, tid).and_then(|t| self.link_for(&t.peer));
        let told = link.is_some_and(|l| l.info().can_take_off);
        let Some(t) = find_mut(&mut self.transfers, tid) else { return 0 };
        let Some(planned) = t.planned.clone().filter(|_| !items.is_empty()) else { return 0 };
        let names: HashSet<&str> =
            items.iter().filter_map(|i| planned.offer.items.get(*i)).map(|i| i.name.as_str()).collect();
        if t.phase != TransferPhase::Running {
            // (what was on its way when it stopped goes once more)
            t.off.begins(planned.files_within(t.progress.acked()));
        }
        // (an older version keeps what's out of it: there it's too late for one that's out to its end)
        let mut whose: HashSet<&str> = names.iter().copied().filter(|name| told && t.off.thing(name)).collect();
        let mut rest = (*planned).clone();
        for (at, f) in rest.files.iter_mut().enumerate() {
            let Some(name) = f.rel.first().and_then(|n| names.get(n.as_str())) else { continue };
            let stays = t.off.add(at as u64);
            if stays || told && whose.contains(name) {
                whose.insert(*name);
                f.behind = Some(Behind { why: Some(NotSent::TakenOff), cloud: None });
            }
        }
        if whose.is_empty() {
            return 0;
        }
        for j in t.added.joined.iter_mut().filter(|j| items.contains(&j.item)) {
            j.off = whose.contains(j.thing.name.as_str());
        }
        // Send again doesn't bring them back. One entry goes for each, the last one: the same file can have been chosen
        // twice. (Those that joined last stand at the end of all, and in a list of their own.)
        let from = planned.sources();
        let forget = |paths: &mut Vec<PathBuf>, within: usize, path: &Path| {
            if let Some(n) = paths[..within].iter().rposition(|p| p == path) {
                paths.remove(n);
            }
        };
        for item in items {
            let name = planned.offer.items.get(*item).map(|i| i.name.as_str()).filter(|n| whose.contains(n));
            let Some(path) = name.and_then(|n| from.get(n).copied()) else { continue };
            let all = t.paths.len();
            match &mut t.joined {
                Some(j) if *item >= j.before.items => {
                    let n = j.paths.len();
                    forget(&mut j.paths, n, path);
                    forget(&mut t.paths, all, path);
                }
                Some(j) => {
                    let before_those = all.saturating_sub(j.paths.len());
                    forget(&mut t.paths, before_those, path);
                }
                None => forget(&mut t.paths, all, path),
            }
        }
        let rest = Arc::new(rest);
        t.planned = Some(rest.clone());
        let (journal, internal, state) = (self.journal.clone(), self.internal_tx.clone(), t.to_save(&rest));
        tokio::task::spawn_blocking(move || {
            if let Err(e) = journal.save(Saved::Out(Box::new(state))) {
                let _ = internal.blocking_send(Internal::JoinedSaved(Vec::new(), Some(e.to_string())));
            }
        });
        whose.len() as u64
    }

    /// Sender: the list, to the receiver, and what was taken off that isn't on it any more.
    pub(super) fn tell_added(&self, peer: &DeviceId) {
        let Some(link) = self.link_for(peer).filter(|l| l.info().can_take_off) else { return };
        let out = |t: &&Transfer| &t.peer == peer && t.dir == Direction::Out && t.active();
        let Some(t) = self.transfers.iter().find(out) else { return };
        let mut things = t.added.things.clone();
        let mut more = 0;
        loop {
            let msg = Msg::Added { tid: t.tid, things: things.clone(), more };
            if proto::fits(&msg) {
                link.try_send(msg);
                break;
            }
            let half = things.len() / 2;
            more += (things.len() - half) as u64;
            things.truncate(half);
        }
        // (of what has joined, only what's off again)
        let off: Vec<u64> = t.added.joined.iter().filter(|j| j.off).map(|j| j.thing.id).collect();
        if !off.is_empty() {
            link.try_send(Msg::TakeOff { tid: t.tid, ids: Some(off) });
        }
    }
}

/// Every thing that waits, by its number, in the order they're listed in.
pub(super) fn numbers(waiting: &[&NextUp]) -> Vec<u64> {
    waiting.iter().flat_map(|n| n.things().map(|(thing, _)| thing)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Role;
    use crate::proto::OfferItem;

    fn thing(id: u64, name: &str, bytes: u64) -> AddedThing {
        AddedThing { id, name: name.into(), kind: ItemKind::File, bytes, files: 1 }
    }

    fn offer(items: &[(&str, u64)]) -> Offer {
        let item = |(name, bytes): &(&str, u64)| OfferItem {
            name: (*name).into(),
            kind: ItemKind::File,
            bytes: *bytes,
            files: 1,
        };
        Offer {
            tid: TransferId::from_number(1),
            items: items.iter().map(item).collect(),
            total_bytes: items.iter().map(|(_, bytes)| bytes).sum(),
            file_count: items.len() as u64,
            dir_count: 0,
            skipped: vec![],
            sender_role: Role::Both,
            chosen: vec![],
        }
    }

    fn joined(a: &Added) -> Vec<(u64, &str, u64, bool)> {
        a.joined.iter().map(|j| (j.thing.id, j.thing.name.as_str(), j.ends, j.off)).collect()
    }

    /// A list goes ahead of what's on its way: the next one is here before the offer that has the first ones.
    #[test]
    fn a_list_that_comes_before_the_offer_loses_nothing() {
        let grown = offer(&[("film.mov", 100), ("a.txt", 10), ("b (2).txt", 20)]);
        let mut a = Added { gone: vec![thing(1, "a.txt", 10), thing(2, "b.txt", 20)], ..Added::default() };
        a.things = vec![thing(3, "later.txt", 5)];
        (a.told, a.off_there) = (sum(a.things.iter()), [2].into());
        a.joined_here(&grown, (1, 100));
        assert_eq!(joined(&a), [(1, "a.txt", 110, false), (2, "b (2).txt", 130, true)]);
        assert_eq!((a.things.as_slice(), a.still().items), (&[thing(3, "later.txt", 5)][..], 1));
    }

    /// In its turn the offer has all that was listed; what was taken off here meanwhile is off there, too.
    #[test]
    fn what_was_listed_has_joined() {
        let mut a = Added { things: vec![thing(1, "a.txt", 10), thing(2, "b.txt", 20)], ..Added::default() };
        (a.told, a.asked) = (sum(a.things.iter()), [1].into());
        a.joined_here(&offer(&[("film.mov", 100), ("a.txt", 10), ("b.txt", 20)]), (1, 100));
        assert_eq!(joined(&a), [(1, "a.txt", 110, true), (2, "b.txt", 130, false)]);
        assert_eq!((a.things.len(), a.still().items, a.names_off().collect::<Vec<_>>()), (0, 0, vec!["a.txt"]));
        assert!(a.view(More::default(), false, 105).is_some_and(|v| v.joined.len() == 1));
        assert_eq!(a.view(More::default(), false, 130), None);
    }

    /// An empty folder is there with the rest: its × isn't offered, or it would promise too much.
    #[test]
    fn an_empty_folder_that_has_joined_cant_be_taken_off() {
        let mut a = Added::default();
        let (mut grown, empty) = (offer(&[("film.mov", 100), ("Empty", 0)]), thing(1, "Empty", 0));
        (grown.items[1].kind, grown.items[1].files) = (ItemKind::Folder, 0);
        a.join(vec![AddedThing { kind: ItemKind::Folder, files: 0, ..empty }], &grown, (1, 100));
        assert_eq!((a.joined.len(), a.there(50, |_| true).count()), (1, 0));
    }
}
