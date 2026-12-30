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
//! - `link_heard {about, ms, spare}`, on a link it can talk on: which one is in
//!   use *there*, and how long that one has been quiet there.
//! - `link_use`, the answer: "we talk here from now on". What was under way
//!   moves over the way it continues after any drop, so a transfer never runs
//!   over two links.
//! - `link_quiet {ms}`, from either side on the link in use: "I hear nothing
//!   from you", for the side that still hears everything.
//!
//! # What crosses on the way
//! Links have no order between them. A report can be about a link that has
//! just been replaced, and "we talk here" can be read after the link it was
//! said on has closed. When both sides closed links, each could close the one
//! that the other had just chosen, and there was none left. So:
//!
//! - **Only the side that decides closes a link that works**, and never the one
//!   in use. The other side closes nothing but what has gone silent.
//! - A report about another link than the one in use says nothing about the one
//!   in use; but if it still comes after a while, that one was never heard of
//!   over there.
//! - Nothing said on a link that's closed here decides anything, and a question
//!   about a transfer that's under way is answered only on the link in use
//!   (`talks_on`): it's asked again there. That one is over is said on any
//!   link: nobody asks again about it from here.
//! - While there are two, the report is repeated every second, so one that came
//!   too early, or got lost, is made good.
//!
//! # Two programs with one key (Mission 12 §35)
//! On 26 Dec five Ithmos ran on the owner's PC, each saying it was that PC, and
//! this computer went over to whichever connected last, back and forth: that
//! one knew nothing of the 10 GB that were on their way. So **nothing takes the
//! place of a connection that's alive at both ends, but the word of the program
//! that's at the other end of it.** (One that has gone silent is replaced within
//! two seconds, as before.) What tells one program from another is a link's
//! name, which only its two ends know:
//!
//! - The side that decides hears "this one is in use here" on another link than
//!   the one in use. The program on the one in use would say so there too, and
//!   is answered there; if it doesn't, that's another program, and it waits.
//! - The other side obeys "we talk here" when the one that says so has named
//!   the link it takes the place of (`Lane::kin`), or that one doesn't answer
//!   any more. A version before this one names nothing, but closes it at once.
//!
//! Older versions know neither message and close a second link themselves;
//! with them the old rules stay (`adopt_link`), only that a silent link never
//! again turns away the one that works.

use std::cmp::Ordering;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

use super::Node;
use crate::consts::APP_NAME;
use crate::events::{Tone, TransferPhase, WhyAway};
use crate::model::DeviceId;
use crate::net::link::{Link, LinkId};
use crate::net::networks;
use crate::proto::{ByeWhy, LinkName, Msg};
use crate::transfer::shown::{Facts, Shown};

/// One that's to take over must have spoken this recently.
const ANSWERS: Duration = Duration::from_millis(500);
/// After an outage the network counts as settling until it has been steady this long.
const SETTLING: Duration = Duration::from_secs(10);
/// While something is under way on a quiet link: a round of tries beside it this often…
const BESIDE_EVERY: Duration = Duration::from_secs(1);
/// …and beside an idle one when it has been quiet for this long.
const BESIDE_IDLE: [Duration; 3] = [Duration::from_secs(2), Duration::from_secs(4), Duration::from_secs(8)];
/// The same report about the same link isn't repeated faster than this…
const TELL_EVERY: Duration = Duration::from_millis(250);
/// …and while all is well with it, but there are two, this often.
const SAY_EVERY: Duration = Duration::from_secs(1);
/// So many names of links that have closed are remembered.
const PAST: usize = 8;
/// "I hear nothing from you" counts for this long.
const DEAF_FOR: Duration = Duration::from_secs(1);
/// A spare that couldn't be made is tried again after this long.
const SPARE_EVERY: Duration = Duration::from_secs(2);
/// A computer that's been quiet for this long isn't shown as there any more.
const OFF_AFTER: Duration = Duration::from_secs(5);
/// One whose connection broke counts as there for this long, if it had lasted.
const DROPPED_FOR: Duration = Duration::from_secs(2);
const LASTS: Duration = Duration::from_secs(3);
/// A transfer whose computer was heard this recently is watched ten times a second.
const WATCHED_FOR: Duration = Duration::from_secs(90);
/// A computer that isn't found on another network than usual may be on its way
/// there too: it's looked for this long before that is said (Mission 12 §12).
const LOOKED: Duration = Duration::from_secs(10);
/// A computer that was shown as away counts as there once its connection has
/// stayed this long (Mission 12 §21): a shut Mac wakes for a moment every few
/// minutes. Only on the screen: whatever waits for it goes at once.
const STAYS: Duration = Duration::from_secs(5);
/// After a goodbye the other computer may still let somebody in while it closes (every version
/// before this one does): a connection that ends without a word this soon after doesn't undo it.
const CLOSING: Duration = Duration::from_secs(3);
/// A Mac that's awake only for a moment sends a connection that nothing waits
/// for away after this long (shorter than what counts as a connection: `effort`).
const MOMENT: Duration = Duration::from_millis(1500);
/// Before it's shown as there, something can be pressed for it, once it has been heard from after this
/// long: longer than that moment, and than the three seconds that another one is awake for.
const ARRIVING: Duration = Duration::from_secs(3);
/// An offer is said to wait for an answer after this long (§3.1).
const UNANSWERED: Duration = Duration::from_secs(1);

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
    /// When the other side was last told how the link in use does here.
    told: Option<Instant>,
    /// It hears nothing from this side: since when, and when it last said so.
    deaf: Option<(Duration, Instant)>,
    /// The other side has been told so from here.
    said_deaf: bool,
    /// Since when it has been quiet for `OFF_AFTER`: shown as not there, though
    /// the link is still kept.
    off: Option<Instant>,
    /// Its last connection broke just now, and it was shown as there until then.
    dropped: Option<Instant>,
    /// It's connected since then, and was shown as away before: not on the
    /// screen yet (`STAYS`).
    hidden: Option<Instant>,
    /// When a spare was last dialled.
    spare: Option<Instant>,
    /// The program on this link has named the one in use: it's the same one.
    kin: Option<LinkId>,
    /// The name of the link in use, or of the one used last once that has gone.
    used: Option<LinkName>,
    /// The names of links to it that have closed, the last few.
    past: VecDeque<LinkName>,
    /// Without any link: when it was last heard, how long its answers took at
    /// most, and whether its last word was goodbye, and why.
    heard: Option<Instant>,
    limit: Option<Duration>,
    goodbye: Option<ByeWhy>,
    /// …and when it said goodbye last.
    went: Option<(ByeWhy, Instant)>,
    /// That goodbye is from before this Ithmo was started.
    before: bool,
    /// Somebody pressed Disconnect there.
    left: bool,
    /// Why it isn't there, as last shown.
    why: Option<WhyAway>,
    /// What happened since nothing comes from it any more, for the log.
    pub(super) away: Option<super::outage::Outage>,
}

impl Lane {
    /// Was the link in use one that lasts? One that's closed again at once is
    /// none: the other side may be turning this computer away every second.
    fn lasted(&self) -> bool {
        self.since.is_some_and(|t| t.elapsed() >= LASTS)
    }
}

/// What becomes of two links to one computer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Keep {
    New,
    Old,
    /// For now: the new one is the spare.
    Both,
    /// A report about the one in use is on its way, or this one is another program's.
    Wait,
}

/// The one in use, and another one that works.
#[derive(Clone, Copy, Debug)]
pub(super) struct Two {
    /// How long the one in use has been quiet here…
    pub here: Duration,
    /// …and there. None: over there another one is in use.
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
        _ if t.here.max(t.there.unwrap_or_default()) >= t.alive => Keep::New,
        // Too early to say; or it's another program over there that says so
        None => Keep::Wait,
        _ if t.settling => Keep::Both,
        _ if t.better && !t.busy => Keep::New,
        _ => Keep::Old,
    }
}

/// Is the new one's path the better one? It has two ends, and each side knows
/// only its own: to a computer with one cable in the wall, a laptop's Wi-Fi and
/// its dock are the same. `here`: the new one against the one in use by this
/// side's ranking (the kind, and all of it); `there`: what the other side says
/// about the kind, if it sees a difference.
pub(super) fn is_better((kind, all): (Ordering, Ordering), there: Option<bool>) -> bool {
    match there {
        Some(better) => better && kind != Ordering::Greater,
        None => all == Ordering::Less,
    }
}

/// Nothing heard on it for so long that it isn't alive.
fn silent(link: &Link) -> bool {
    link.quiet_for() >= link.alive_within()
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
    pub(super) fn other_links(&self, id: &DeviceId, but: LinkId) -> Vec<Link> {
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

    /// The two computers were paired on this link: it's the one in use from
    /// now on, and as old as it is. (One that breaks soon after and is back at
    /// once isn't shown as gone either: `Lane::lasted`.)
    pub(super) fn paired_on(&mut self, link: &Link) {
        let born = self.link_born.get(&link.id()).copied();
        self.lanes.entry(link.info().hello.id.clone()).or_default().since = born;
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
        // (is the one in use still alive? An idle one only shows it when it's asked)
        if let Some(used) = self.link_for(id) {
            used.ping();
        }
        if let Some(used) = self.link_for(id)
            && !self.leads(id)
        {
            self.say_how(id, &used, link, used.quiet_for());
        }
    }

    /// The one in use answers, and hears this side.
    fn both_hear(&self, used: &Link) -> bool {
        !used.is_closed() && !silent(used) && self.quiet_there(&used.info().hello.id).is_none()
    }

    /// Is this a link to that computer that this program has, or had? (Another
    /// one with the same key wouldn't know its name.)
    fn knows(&self, id: &DeviceId, name: LinkName) -> bool {
        let has = |l: &Link| l.info().name == name && &l.info().hello.id == id;
        self.links.values().any(has) || self.lanes.get(id).is_some_and(|l| l.past.contains(&name))
    }

    /// Says on `on` that `used` is in use here, and how long it has been quiet.
    fn say_how(&self, id: &DeviceId, used: &Link, on: &Link, quiet: Duration) {
        let spare = self.lanes.get(id).is_some_and(|l| l.settling.is_some());
        let (new, now) = (self.link_rank(on).0, self.link_rank(used).0);
        let better = (new != now).then_some(new < now);
        on.try_send(Msg::LinkHeard { about: used.info().name, ms: quiet.as_millis() as u64, spare, better });
    }

    /// The same on every link that answers: this side has taken one into use,
    /// or there are still two. (The side that decides has nothing to report.)
    pub(super) fn say_in_use(&mut self, id: &DeviceId) {
        let Some(used) = self.link_for(id).filter(|l| l.info().can_move && self.link_trusted(l)) else { return };
        if self.leads(id) {
            return;
        }
        for on in self.other_links(id, used.id()).iter().chain([&used]).filter(|l| !silent(l)) {
            self.say_how(id, &used, on, used.quiet_for());
        }
        self.lanes.entry(id.clone()).or_default().told = Some(Instant::now());
    }

    /// Is this the link the two computers talk on, as far as this side knows?
    /// (With an older version any open one will do.)
    pub(super) fn talks_on(&self, link: &Link) -> bool {
        let in_use = || self.link_for(&link.info().hello.id).is_some_and(|l| l.id() == link.id());
        !link.is_closed() && (!link.info().can_move || in_use())
    }

    /// `link_heard` on `link`: the other side has it too, and says which one
    /// is in use there, and how long that one has been quiet there.
    /// `better`: seen from there, the path of this one is better than that
    /// one's (false: worse).
    pub(super) fn on_link_heard(
        &mut self,
        link: &Link,
        about: LinkName,
        quiet: Duration,
        spare: bool,
        better: Option<bool>,
    ) {
        let id = link.info().hello.id.clone();
        // (one that's closed here: said before that, and decided since)
        if !link.info().can_move || link.is_closed() {
            return;
        }
        if !self.leads(&id) {
            // The one that decides says which link this one takes the place of: the one in use here.
            // (It may have closed by now: both sides close theirs, and links have no order between them.
            // Any other one isn't enough: a second program with the same key can name an earlier one of its own)
            let lane = self.lanes.entry(id).or_default();
            if link.info().name != about && lane.used == Some(about) {
                lane.kin = Some(link.id());
            }
            return;
        }
        let Some(used) = self.link_for(&id).filter(|l| l.id() != link.id()) else {
            if self.peers.get(&id).is_none_or(|p| p.link != Some(link.id())) {
                self.use_link(&id, link, "the other one is gone", false);
            } else if about != link.info().name {
                // It's the one in use here already; there an old one still
                // is, which here broke (or never was: both dialled at once)
                let quiet = self.lanes.get(&id).is_some_and(|l| l.ended == Some(link.id()));
                if self.knows(&id, about) {
                    link.try_send(Msg::LinkHeard { about, ms: 0, spare: false, better: None });
                }
                link.try_send(Msg::LinkUse { quiet });
            }
            return;
        };
        let busy = self.transfers.iter().any(|t| t.active() && t.link == Some(used.id()));
        // One spare is enough
        let another = self.other_links(&id, used.id()).iter().any(|l| l.id() != link.id() && !silent(l));
        let settling = self.lanes.get(&id).is_some_and(|l| l.settling.is_some());
        if spare && !settling && !another && self.under_way_with(&id) {
            self.lanes.entry(id.clone()).or_default().settling = Some(Instant::now() + SETTLING);
        }
        let two = Two {
            here: used.quiet_for(),
            there: (about == used.info().name).then_some(quiet),
            alive: used.alive_within(),
            settling: (settling || spare) && !another,
            busy,
            better: {
                let (new, now) = (self.link_rank(link), self.link_rank(&used));
                is_better((new.0.cmp(&now.0), new.cmp(&now)), better.filter(|_| about == used.info().name))
            },
        };
        match keep(two) {
            Keep::New => {
                let quiet = two.here.max(two.there.unwrap_or_default());
                let why = if quiet >= two.alive {
                    format!("the other one was quiet for {:.1} s", quiet.as_secs_f32())
                } else {
                    "it's the better path".into()
                };
                self.use_link(&id, link, &why, quiet >= two.alive);
            }
            Keep::Old => {
                link.try_send(Msg::Superseded);
                link.close();
            }
            Keep::Both => link.watch_closely(true),
            Keep::Wait => {}
        }
    }

    /// `link_use` on `link`: the other side decided (`quiet`: the other one
    /// had gone quiet).
    pub(super) fn on_link_use(&mut self, link: &Link, quiet: bool) {
        let id = link.info().hello.id.clone();
        // (one that's closed here: another one has been chosen since)
        if self.leads(&id) || !self.link_trusted(link) || link.is_closed() {
            return;
        }
        if self.peers.get(&id).is_some_and(|p| p.link == Some(link.id())) {
            return self.say_in_use(&id);
        }
        let kin = self.lanes.get(&id).is_some_and(|l| l.kin == Some(link.id()));
        // (another program's word, perhaps. If it isn't, the one in use closes in a moment)
        if !kin && self.link_for(&id).is_some_and(|used| self.both_hear(&used)) {
            return;
        }
        self.use_link(&id, link, "decided there", quiet);
    }

    /// From now on, this link. What was under way on the others continues
    /// here, and the side that decides closes them. `quiet`: because the other
    /// one had gone quiet (or broke: then `outage` says so already).
    pub(super) fn use_link(&mut self, id: &DeviceId, link: &Link, why: &str, quiet: bool) {
        let leads = self.leads(id);
        let Some(peer) = self.peers.get_mut(id) else { return };
        let before = peer.link.replace(link.id()).filter(|l| *l != link.id());
        self.dirty = true;
        let quiet = quiet || self.lanes.get(id).is_some_and(|l| l.outage);
        // Said before anything else on it: what's asked there is answered
        // only by one that knows it's in use
        if leads {
            if let Some(before) = before.and_then(|l| self.links.get(&l)) {
                let (about, ms) = (before.info().name, before.quiet_for().as_millis() as u64);
                link.try_send(Msg::LinkHeard { about, ms, spare: false, better: None });
            }
            link.try_send(Msg::LinkUse { quiet });
        } else {
            self.say_in_use(id);
        }
        self.tech(
            "link",
            format!("using the connection to {} at {} from here on: {why}", link.info().hello.name, link.info().remote),
        );
        for other in self.other_links(id, link.id()) {
            if leads || silent(&other) {
                other.close();
            } else {
                // It may be the very one that's being chosen over there: only
                // what runs on it ends, as if it had closed
                other.set_sink(None);
            }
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
        lane.used = Some(link.info().name);
        (lane.beside, lane.besides, lane.told, lane.spare, lane.deaf) = (None, 0, None, None, None);
        (lane.said_deaf, lane.off, lane.dropped, lane.kin) = (false, None, None, None);
        let pressed = std::mem::take(&mut lane.left);
        let outage = std::mem::take(&mut lane.outage);
        lane.ended = outage.then_some(link.id());
        // Shown as away: it has to stay first, unless something waits for it, or somebody
        // has just pressed Connect there
        let away = self.reach.is_unreachable(id) && !under_way && !pressed;
        lane.hidden = away.then(|| lane.hidden.unwrap_or_else(Instant::now));
        if away {
            link.watch_closely(true); // (one that goes silent again within the five seconds hasn't stayed)
        } else {
            lane.goodbye = None;
            self.reach.connected(id);
            self.store.set_went(id, None);
        }
        self.came_back(id, link, None);
        let lane = self.lanes.entry(id.clone()).or_default();
        if outage && under_way && link.info().can_move {
            lane.settling = Some(Instant::now() + SETTLING);
            link.watch_closely(true);
        }
        self.send_status(link);
        self.shelf_on_link(link);
        self.offers_on_link(id, link);
        self.after_a_hold(id);
        self.peer_back(id);
        self.tell_next_on_link(id);
        self.start_next();
    }

    /// Does anything need a look ten times a second? (Something under way
    /// with a computer that's there, or was a moment ago; a transfer waiting
    /// for one that's been away for longer has time.)
    pub(super) fn links_need_watching(&self) -> bool {
        self.lanes.values().any(|l| l.settling.is_some())
            || self.transfers.iter().any(|t| t.watched() && t.manual.is_none() && self.away_for(t) < WATCHED_FOR)
    }

    /// Is it there, as far as the window shows? A connection that broke a
    /// moment ago is usually back in half a second: "Connecting…" in between
    /// would only flicker (Mission 11 §13.3).
    pub(super) fn online(&self, id: &DeviceId) -> bool {
        let lane = self.lanes.get(id);
        let off = lane.is_some_and(|l| l.off.is_some() || l.hidden.is_some());
        if self.link_for(id).is_some() {
            return !off;
        }
        // (closed, and this core hasn't been told yet)
        let just_now = self.peers.get(id).and_then(|p| p.link).is_some_and(|l| self.links.contains_key(&l))
            && !off
            && lane.is_some_and(Lane::lasted);
        let dropped = lane.and_then(|l| l.dropped).is_some_and(|t| t.elapsed() < DROPPED_FOR);
        self.wants_link(id) && (just_now || dropped)
    }

    /// It's connected, and not shown as there yet (`STAYS`).
    pub(super) fn arriving(&self, id: &DeviceId) -> bool {
        let since = self.lanes.get(id).filter(|l| l.off.is_none()).and_then(|l| l.hidden);
        let Some((link, since)) = self.link_for(id).zip(since) else { return false };
        since.elapsed() >= ARRIVING && !silent(&link) && link.heard_since(since + ARRIVING)
    }

    /// Shown as there from now on: it has stayed, something is under way with
    /// it, or a person has pressed something for it.
    pub(super) fn show_now(&mut self, id: &DeviceId) {
        if let Some(lane) = self.lanes.get_mut(id).filter(|l| l.hidden.is_some()) {
            (lane.hidden, lane.goodbye) = (None, None);
            self.reach.connected(id);
            self.store.set_went(id, None);
            self.dirty = true;
            if let Some(link) = self.link_for(id).filter(|_| self.lanes.get(id).is_some_and(|l| l.settling.is_none())) {
                link.watch_closely(false);
            }
        }
    }

    /// Every second: who has stayed for long enough to count. One that goes silent
    /// meanwhile starts over (it may speak again on the same connection in its next
    /// wake), and it has to be heard from after the five seconds: that one is gone
    /// again isn't noticed at once.
    pub(super) fn show_who_stays(&mut self) {
        let hidden: Vec<(DeviceId, Instant)> =
            self.lanes.iter().filter_map(|(id, l)| Some((id.clone(), l.hidden?))).collect();
        for (id, since) in hidden {
            let Some(link) = self.link_for(&id) else { continue };
            if self.under_way_with(&id) {
                self.show_now(&id);
            } else if silent(&link) {
                self.lanes.entry(id).or_default().hidden = Some(Instant::now());
            } else if since.elapsed() >= STAYS && link.heard_since(since + STAYS) {
                self.show_now(&id);
            } else if since.elapsed() >= ARRIVING {
                self.dirty = true; // (the window hears of it: `arriving`)
            }
        }
    }

    /// Every second, while this Mac is awake only for a moment: a connection
    /// that nothing waits for would go silent any second. It hears "asleep" now;
    /// at the end of such a wake nobody tells this app (`system`).
    pub(super) fn send_away_while_half_awake(&mut self) {
        if !self.half_awake() {
            return;
        }
        for link in self.open_links() {
            let old = self.link_born.get(&link.id()).is_none_or(|t| t.elapsed() >= MOMENT);
            if old && !self.under_way_with(&link.info().hello.id) {
                link.close_saying(Some(ByeWhy::Asleep));
            }
        }
    }

    /// Those that didn't come back in time are shown as they are from now on.
    pub(super) fn let_go_of_dropped(&mut self) {
        for lane in self.lanes.values_mut() {
            if lane.dropped.is_some_and(|t| t.elapsed() >= DROPPED_FOR) {
                lane.dropped = None;
                self.dirty = true;
            }
        }
    }

    /// A link to it closed. Was that a goodbye (asleep, or closed there)?
    pub(super) fn note_closed(&mut self, id: &DeviceId, link: &Link) -> bool {
        let heard = Instant::now().checked_sub(link.quiet_for());
        let alone = self.link_for(id).is_none();
        let lane = self.lanes.entry(id.clone()).or_default();
        lane.past.push_back(link.info().name);
        if lane.past.len() > PAST {
            lane.past.pop_front();
        }
        lane.heard = lane.heard.max(heard);
        lane.limit = Some(link.quiet_limit());
        // (only what it said: 0.6.0-beta.4 says bye without a reason whenever it closes a connection,
        // and what a newer version may have for a reason isn't known here)
        let mut said = link.goodbye().flatten().filter(|why| *why != ByeWhy::Other);
        match said {
            Some(why) => lane.went = Some((why, Instant::now())),
            // (let in while it was closing: `CLOSING`)
            None if alone => said = lane.went.filter(|(_, t)| t.elapsed() < CLOSING).map(|(why, _)| why),
            None => {}
        }
        // (one that never got onto the screen: what it said before still stands)
        let hidden = lane.hidden.is_some();
        lane.goodbye = said.or(lane.goodbye.filter(|_| hidden));
        if said.is_some() {
            lane.before = false;
        }
        let (goodbye, since) = (said.is_some(), lane.heard.unwrap_or_else(Instant::now));
        let shown = lane.off.is_none() && !hidden;
        if alone {
            if let Some(lane) = self.lanes.get_mut(id) {
                lane.dropped = (shown && !goodbye && lane.lasted()).then(Instant::now);
            }
            self.went_away(id, since);
            if goodbye {
                self.went_with_goodbye(id);
                self.store.set_went(id, said);
            }
        }
        goodbye
    }

    /// Nothing heard from it on any link for this long, here or there (None:
    /// not since this app started).
    pub(super) fn silent_for(&self, id: &DeviceId) -> Option<Duration> {
        // (one that has closed counts until this core has read that it has, and why: in between
        // the computer would look as if it hadn't been heard for hours, Mission 12 §5)
        let open = self.links.values().filter(|l| &l.info().hello.id == id && self.link_trusted(l));
        let closed = self.lanes.get(id).and_then(|l| l.heard).map(|t| t.elapsed());
        let here = open.map(|l| l.quiet_for()).chain(closed).min();
        here.map(|here| here.max(self.quiet_there(id).unwrap_or_default()))
    }

    /// How long the computer of this transfer has said nothing: never since the
    /// start counts from when the transfer was begun, or picked up again.
    pub(super) fn away_for(&self, t: &super::xfer::Transfer) -> Duration {
        self.silent_for(&t.peer).unwrap_or_else(|| t.age())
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

    /// Somebody pressed Disconnect there: that's why it isn't there, and nothing has to be waited for.
    pub(super) fn left(&mut self, id: &DeviceId) {
        self.lanes.entry(id.clone()).or_default().left = true;
        self.reach.gone(id);
        self.dirty = true;
    }

    /// What it said last, before this Ithmo was started.
    pub(super) fn went_before(&mut self, id: &DeviceId, why: ByeWhy) {
        let lane = self.lanes.entry(id.clone()).or_default();
        (lane.goodbye, lane.before) = (Some(why), true);
    }

    /// Its last word was goodbye: asleep, or closed there.
    pub(super) fn said_goodbye(&self, id: &DeviceId) -> Option<ByeWhy> {
        self.lanes.get(id).and_then(|l| l.goodbye).filter(|_| !self.seen(id))
    }

    /// There's a connection to it that answers, and it's more than a moment's (`STAYS`).
    fn seen(&self, id: &DeviceId) -> bool {
        self.link_for(id).is_some() && self.lanes.get(id).is_none_or(|l| l.hidden.is_none() && l.off.is_none())
    }

    /// It went before it was ever shown as there: nothing begins anew for it.
    pub(super) fn went_unseen(&mut self, id: &DeviceId) -> bool {
        self.lanes.get_mut(id).is_some_and(|l| l.hidden.take().is_some())
    }

    /// This computer is on another network than the one where the two last met,
    /// and has been for long enough to have found it there too.
    fn on_another_network(&self, id: &DeviceId) -> bool {
        let now = Instant::now();
        now.saturating_duration_since(self.networks.since()) >= LOOKED
            && !self.seen(id)
            && self.store.peer(id).is_some_and(|t| networks::last_met_elsewhere(&t.known, self.networks.place(now)))
    }

    /// Why it isn't there: this computer first (without a network it knows nothing of
    /// any other), then the network (what it said last was said on the other one),
    /// then what it said when it went. That counts until it has been seen again.
    pub(super) fn why_away(&self, id: &DeviceId) -> WhyAway {
        match self.said_goodbye(id) {
            _ if self.offline() => WhyAway::Offline,
            _ if self.on_another_network(id) => WhyAway::OtherNetwork,
            _ if self.lanes.get(id).is_some_and(|l| l.left) => WhyAway::Disconnected,
            Some(ByeWhy::Asleep) => WhyAway::Asleep,
            Some(_) => WhyAway::Closed,
            None => WhyAway::NotFound,
        }
    }

    /// Every second: it's another reason than was shown last.
    pub(super) fn look_at_why_away(&mut self) {
        let away: Vec<(DeviceId, Option<WhyAway>)> =
            self.store.peers().iter().map(|t| (t.id.clone(), self.reach_view(&t.id).map(|r| r.why))).collect();
        for (id, why) in away {
            let lane = self.lanes.entry(id).or_default();
            if std::mem::replace(&mut lane.why, why) != why {
                self.dirty = true;
            }
        }
    }

    /// "Try again now" (Mission 12 §5): it's tried this moment, and whatever waits for it says so.
    pub(super) fn try_now(&mut self, id: &DeviceId) {
        let now = Instant::now();
        self.show_now(id);
        // (a connection that has gone quiet isn't given up for a while: "Reconnecting" is there before)
        let away = self.transfers.iter().any(|t| &t.peer == id && t.active() && t.showing.shown().away());
        let there = self.link_for(id).is_some() && self.online(id) && !away;
        if there || !self.wants_link(id) || !self.effort.press(id, now) {
            return;
        }
        self.reach.start(id, now);
        for t in self.transfers.iter_mut().filter(|t| &t.peer == id && t.active()) {
            t.showing.try_now(now);
            t.trying = t.showing.tries(now);
        }
        self.dirty = true;
        if let Some(name) = self.store.peer(id).map(|t| t.name.clone()) {
            self.say("link", format!("Trying {name} now"), None, None);
        }
        // (one that has gone quiet is tried beside, as it always is)
        if self.link_for(id).is_some() {
            self.dial_beside(id, now);
        }
        self.reach_out();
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
                    // (what it said before this Ithmo was started: only once it's been looked for)
                    goodbye: self.said_goodbye(&t.peer).filter(|_| {
                        self.lanes.get(&t.peer).is_none_or(|l| !l.before) || self.reach.is_unreachable(&t.peer)
                    }),
                    elsewhere: self.on_another_network(&t.peer),
                    offline,
                    bytes: t.moved_bytes(),
                    settled: matches!(t.phase, TransferPhase::Preparing | TransferPhase::Offered)
                        || t.moved_bytes() >= t.total()
                        // (files come from the cloud first, here or there: Mission 12 §36)
                        || t.from_cloud.comes(),
                };
                (t.tid, facts)
            })
            .collect();
        for (tid, facts) in looks {
            let Some(t) = super::xfer::find_mut(&mut self.transfers, tid) else { continue };
            // Offered, and a person there has to say yes: said after a second
            let asked = t.phase == TransferPhase::Offered
                && t.offered.is_some_and(|since| since.elapsed() >= UNANSWERED)
                && self.peers.get(&t.peer).and_then(|p| p.accepts) != Some(crate::model::Incoming::Always);
            if asked != t.unanswered {
                (t.unanswered, self.dirty) = (asked, true);
            }
            let was = t.showing.shown();
            let shown = t.showing.look(&facts, now);
            if std::mem::replace(&mut t.trying, t.showing.tries(now)) != t.trying {
                self.dirty = true;
            }
            if shown != was {
                self.dirty = true;
                self.say_shown(tid, was, shown);
            }
            let Some(t) = super::xfer::find_mut(&mut self.transfers, tid) else { continue };
            if t.cloud.look(shown, t.progress.fetching(), now) {
                self.dirty = true;
                if let Some(file) = t.cloud.name() {
                    let text = format!("“{file}” is only in the cloud; it goes on once it’s here");
                    self.say("stream", text, None, None);
                }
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
            Shown::Looking => self.say(
                "pause",
                format!("{name} can’t be reached; it carries on when it’s back"),
                Some(format!("at {pct} %")),
                Some(Tone::Warn),
            ),
            Shown::Asleep => self.say(
                "pause",
                format!("{name} is asleep; it carries on when it’s back"),
                Some(format!("at {pct} %")),
                None,
            ),
            Shown::Closed => self.say(
                "pause",
                format!("{APP_NAME} was closed on {name}; it carries on when it’s back"),
                Some(format!("at {pct} %")),
                None,
            ),
            Shown::OtherNetwork => self.say(
                "pause",
                format!("{name} is on another network; it carries on once both are on the same one"),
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
        let lane = self.lanes.entry(id.clone()).or_default();
        // Once it's off, only a word from it brings it back. How long it has been
        // quiet can get shorter without one: with the transfer cancelled the link
        // is an idle one, where only what comes after a question counts; and while
        // this computer itself stalls nobody is quiet
        let off = quiet >= OFF_AFTER.max(used.quiet_limit()) || lane.off.is_some_and(|since| !used.heard_since(since));
        if lane.off.is_some() != off {
            lane.off = off.then(Instant::now);
            self.dirty = true;
            if lane.hidden.is_some() {
                // (it isn't shown as there at all)
            } else if off {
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
                        self.say_how(id, &used, better, quiet);
                    }
                }
                return;
            }
        }

        // Two, and the one in use is fine. One that has gone silent is no
        // spare; about the others the side that decides hears again.
        if can_move && quiet < used.alive_within() && !others.is_empty() {
            others.iter().filter(|l| silent(l)).for_each(Link::close);
            let told = self.lanes.get(id).and_then(|l| l.told);
            if !leads && told.is_none_or(|t| now.duration_since(t) >= SAY_EVERY) {
                self.say_in_use(id);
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
        if here >= used.quiet_limit() || there.is_some() || off {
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
        if others.iter().all(silent) && can_move && used.info().dialer {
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

    /// A laptop gets docked, its Wi-Fi stays on: the computer with one cable in the wall saw no
    /// difference, kept the Wi-Fi, and both made a connection every ten seconds for good (review).
    #[test]
    fn a_path_is_as_good_as_both_its_ends_say() {
        use Ordering::{Equal, Greater, Less};
        assert!(is_better((Equal, Equal), Some(true)), "only the laptop can see that it's the dock now");
        assert!(is_better((Equal, Greater), Some(true)), "…also over the address that's second choice here");
        assert!(is_better((Less, Less), None), "only this one can");
        assert!(!is_better((Greater, Greater), Some(true)), "better there, worse here");
        assert!(!is_better((Less, Less), Some(false)), "better here, worse there");
        assert!(!is_better((Equal, Equal), None));
    }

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
        // …or has given it up, or never got to know of it: once it's silent here too
        assert_eq!(keep(Two { busy: true, there: None, here: ms(1000), ..TWO }), Keep::New);
    }

    /// Mission 12 §35 (it replaces Mission 11 §2.5's "over there it's this one", which took the
    /// connection over after a second): five Ithmos ran on one PC, and the newest took a 10 GB send away.
    /// Said before "we talk here" was heard over there, it decides nothing either.
    #[test]
    fn what_another_program_says_takes_nothing_from_a_link_that_answers() {
        for (busy, settling, better) in [(false, false, true), (true, false, true), (true, true, false)] {
            let two = Two { busy, settling, better, there: None, ..TWO };
            assert_eq!(keep(two), Keep::Wait);
            assert_eq!(keep(Two { here: ms(999), ..two }), Keep::Wait, "alive");
            assert_eq!(keep(Two { here: ms(1000), ..two }), Keep::New, "silent");
        }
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
