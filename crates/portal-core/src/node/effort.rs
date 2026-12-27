//! What this computer sends to find a computer that's away, and how often
//! (Mission 11 §2.3, §2.4). The one place that decides it: nothing else
//! starts a try, a broadcast, an mDNS question or a sweep. It has no clock and
//! no network of its own, so the tests below can live through an hour.
//!
//! # Tries, to every address known for a paired computer (`flights`)
//!
//! Counted from the last change: Ithmo started, the connection went, the
//! network changed or came back, the computer woke.
//!
//! |                             | a try                                                       |
//! |-----------------------------|-------------------------------------------------------------|
//! | a transfer waits for it     | every 1 s for a minute, 2 s up to 10 min, 15 s up to an hour, then every minute |
//! | the window is showing       | every 1 s for 20 s, after 2, 4 and 8 s more, then every 15 s; every 30 s after 5 min, every minute after 10 |
//! | neither                     | after 0, 1, 3, 7, 15, 30, 60 and 120 s, then every 5 min    |
//!
//! Opening the window starts the count again, and any sign of the computer (it
//! announced itself, it answered) starts a try at that address at once.
//!
//! **A connection that goes again within `BRIEF` was none:** the count goes on,
//! a second later at the earliest. (A computer that's about to sleep, or closes
//! every connection for another reason, was connected to a hundred times a
//! second: each connection started the count over.)
//!
//! # Beside them
//!
//! - A **broadcast** 0, 1, 3 and 10 s after a change (and every 10 s while a
//!   person looks for computers to pair with).
//! - An **mDNS question** 0, 1, 3, 7, 15, 30 and 60 s after a change, then one
//!   a minute (every 15 s for 10 minutes while a transfer waits), and none at
//!   all when nobody is missing.
//! - A **sweep** (the same announcement to each address of a small network, one
//!   after the other, 20 a second: some routers pass neither broadcast nor
//!   mDNS) **only while a person is looking at "Looking for computers"**, only
//!   when 5 s on this network brought nobody, once per opening, and it stops at
//!   the first answer, or when the network changes under it. "Look again"
//!   allows one more: for whoever isn't on the list yet. Never for a computer
//!   that's paired, never because the network changed or the computer woke.
//!   Until Mission 11 this ran in the background whenever every paired computer
//!   was away, which looks like a port scanner, and may be what made a router
//!   ignore the computer for two minutes after a drop.
//!
//! **A Mac asks around before it knocks** (Mission 12 §2): when nobody says which
//! hardware address belongs to an IP address, macOS asks five times and then
//! sends nothing there for 20 s ("host is down", 493 of 863 tries in the
//! owner's log). So right after a change of network, when that is most likely,
//! what needs no hardware address goes first (the broadcast and the mDNS
//! question), and an address is tried on a sign of the computer, or after
//! `ASK_FIRST`.
//!
//! **Quiet at night:** after a wake nothing goes out for `SETTLE`, so a
//! computer that wakes for a moment and sleeps again sends nothing. Only a
//! transfer that waits doesn't wait for that.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::model::DeviceId;

/// Nothing goes out this long after a wake.
pub const SETTLE: Duration = Duration::from_secs(3);
/// A computer that has just said it's asleep, and that nothing waits for, isn't tried for this
/// long: a shut Mac lets everybody in for the seconds it's awake (Mission 12 §21), and once it's
/// opened it connects by itself.
pub const ASLEEP: Duration = Duration::from_secs(30);
/// A Mac tries no address this long after its network changed, without a sign.
pub const ASK_FIRST: Duration = Duration::from_secs(3);
/// Nobody found for this long: ask the addresses one by one.
pub const SWEEP_AFTER: Duration = Duration::from_secs(5);
/// Looked at once a second or so: what's due within this is due now, so that
/// something booked for a second later doesn't miss its turn by a millisecond.
const EARLY: Duration = Duration::from_millis(250);
/// "Look again" pressed over and over is one press.
const AGAIN: Duration = Duration::from_secs(1);
/// Heard from again after this long: as good as a change.
const SILENCE: Duration = Duration::from_secs(60);
/// A connection has to last this long to count as one.
const BRIEF: Duration = Duration::from_secs(3);
/// A computer that keeps announcing itself and can't be reached: its signs
/// start tries for this long, then it's the schedule again.
const SIGNS: Duration = Duration::from_secs(120);

const fn s(n: u64) -> Duration {
    Duration::from_secs(n)
}

/// How much is at stake.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// A transfer waits for this computer.
    Waiting,
    /// The window is showing: someone may be looking at its tile.
    Showing,
    Quiet,
}

/// The time of the try after the one at `done` (both counted from the last
/// change). None: the first.
fn next_try(mode: Mode, done: Option<Duration>) -> Duration {
    let Some(done) = done else { return Duration::ZERO };
    match mode {
        Mode::Waiting => {
            done + s(if done < s(60) {
                1
            } else if done < s(600) {
                2
            } else if done < s(3600) {
                15
            } else {
                60
            })
        }
        Mode::Showing => {
            done + s(match done.as_secs() {
                0..20 => 1,
                20..22 => 2,
                22..26 => 4,
                26..34 => 8,
                34..300 => 15,
                300..600 => 30,
                _ => 60,
            })
        }
        Mode::Quiet => following(&[1, 3, 7, 15, 30, 60, 120], done, 300),
    }
}

/// The first of `marks` after `done`; after the last of them, every `then`.
fn following(marks: &[u64], done: Duration, then: u64) -> Duration {
    let last = s(*marks.last().expect("marks"));
    match marks.iter().map(|m| s(*m)).find(|m| *m > done) {
        Some(mark) => mark,
        None => last + s(then) * ((done - last).as_secs() / then + 1) as u32,
    }
}

/// The broadcasts after a change…
fn next_announce(looking: bool, done: Option<Duration>) -> Option<Duration> {
    let Some(done) = done else { return Some(Duration::ZERO) };
    // …and while someone looks for computers.
    if looking { Some(following(&[1, 3, 10], done, 10)) } else { [1, 3, 10].into_iter().map(s).find(|m| *m > done) }
}

fn next_ask(waiting: bool, done: Option<Duration>) -> Duration {
    let Some(done) = done else { return Duration::ZERO };
    if waiting && done >= s(15) && done < s(600) {
        return following(&[15], done, 15);
    }
    following(&[1, 3, 7, 15, 30, 60], done, 60)
}

/// Things that go out at set times after a moment.
#[derive(Debug, Default)]
struct Series {
    from: Option<Instant>,
    done: Option<Duration>,
}

impl Series {
    /// Whether one is due, counted from `from` (a new moment starts it over).
    /// `next`: the time after the one done last. Any that were missed count
    /// as this one.
    fn due(&mut self, from: Instant, now: Instant, next: impl Fn(Option<Duration>) -> Option<Duration>) -> bool {
        if self.from != Some(from) {
            (self.from, self.done) = (Some(from), None);
        }
        let Some(age) = (now + EARLY).checked_duration_since(from) else { return false };
        let before = self.done;
        while let Some(mark) = next(self.done).filter(|m| *m <= age) {
            self.done = Some(mark);
        }
        self.done != before
    }

    /// When the next one is due.
    fn at(&self, next: impl Fn(Option<Duration>) -> Option<Duration>) -> Option<Instant> {
        Some(self.from? + next(self.done)?)
    }
}

/// What to send now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Out {
    /// A round of tries at this computer, and a small UDP question to the same
    /// addresses.
    Try(DeviceId),
    /// One broadcast: "I'm here".
    Announce,
    /// One mDNS question.
    Ask,
    /// Nobody is missing: no more mDNS.
    Rest,
    /// Ask the addresses of this network, one after the other.
    Sweep,
    StopSweep,
}

/// A paired computer without a connection.
#[derive(Clone, Debug)]
pub struct Away {
    pub id: DeviceId,
    /// A transfer waits for it.
    pub waits: bool,
}

#[derive(Debug)]
struct One {
    from: Instant,
    waits: bool,
    tries: Series,
    /// Not before this (it told us not to connect, or a connection to it has
    /// just gone at once).
    held: Option<Instant>,
    /// Connected since then: the count is kept until that has lasted `BRIEF`.
    up: Option<Instant>,
    /// "Try again now" was pressed for it then.
    pressed: Option<Instant>,
}

impl One {
    fn new(now: Instant) -> Self {
        Self { from: now, waits: false, tries: Series::default(), held: None, up: None, pressed: None }
    }

    /// Its connection is too new to count.
    fn brief(&self, now: Instant) -> bool {
        self.up.is_some_and(|t| now.saturating_duration_since(t) < BRIEF)
    }
}

#[derive(Debug)]
struct Look {
    since: Instant,
    swept: bool,
    /// So many were on the list when the person asked to look again.
    known: usize,
}

#[derive(Debug)]
pub struct Effort {
    showing: bool,
    /// On a Mac: ask around first (`ASK_FIRST`), and until when.
    careful: bool,
    asks_first: Option<Instant>,
    change: Instant,
    /// After a wake: nothing before this.
    settled: Instant,
    each: HashMap<DeviceId, One>,
    /// When each was last heard from without a connection.
    heard: HashMap<DeviceId, Instant>,
    look: Option<Look>,
    /// A sweep is running, since then.
    sweeping: Option<Instant>,
    announces: Series,
    asks: Series,
    /// The last thing worth asking around for (a change, or someone went).
    ask_from: Instant,
    /// When a person last asked to look again.
    again: Option<Instant>,
    resting: bool,
}

impl Effort {
    /// Ithmo started.
    pub fn new(now: Instant) -> Self {
        Self {
            showing: true,
            careful: false,
            asks_first: None,
            change: now,
            settled: now,
            each: HashMap::new(),
            heard: HashMap::new(),
            look: None,
            sweeping: None,
            announces: Series::default(),
            asks: Series::default(),
            ask_from: now,
            again: None,
            resting: false,
        }
    }

    pub fn careful(self, careful: bool) -> Self {
        Self { careful, ..self }
    }

    /// The network changed or came back.
    pub fn moved(&mut self, now: Instant) {
        self.changed(now);
        self.asks_first = self.careful.then_some(now + ASK_FIRST);
    }

    /// As good as that: somebody wants to know now, or it's clearer where this is.
    pub fn changed(&mut self, now: Instant) {
        (self.change, self.ask_from, self.asks_first) = (now, now, None);
    }

    /// The computer woke up.
    pub fn woke(&mut self, now: Instant) {
        self.settled = now + SETTLE;
        self.changed(now);
    }

    /// There's a connection to this computer.
    pub fn connected(&mut self, id: &DeviceId, now: Instant) {
        self.one(id, now).up = Some(now);
    }

    /// The connection to this computer went (or a person connects it again).
    pub fn lost(&mut self, id: &DeviceId, now: Instant) {
        if let Some(one) = self.each.get_mut(id).filter(|one| one.brief(now)) {
            one.up = None;
            one.held = one.held.max(Some(now + s(1)));
            return;
        }
        self.each.insert(id.clone(), One::new(now));
        self.ask_from = now;
    }

    /// It told us not to connect: not for this long.
    pub fn hold(&mut self, id: &DeviceId, now: Instant, wait: Duration) {
        self.one(id, now).held = Some(now + wait);
    }

    /// A person asked to look again, with this many unpaired computers on the
    /// list. False: they had just asked.
    pub fn again(&mut self, now: Instant, strangers: usize) -> bool {
        if self.again.is_some_and(|t| now.duration_since(t) < AGAIN) {
            return false;
        }
        self.again = Some(now);
        self.changed(now);
        self.settled = now;
        if let Some(look) = &mut self.look {
            *look = Look { since: now, swept: false, known: strangers };
        }
        for one in self.each.values_mut() {
            one.held = None;
        }
        true
    }

    /// "Try again now" for this one (Mission 12 §5): it's tried at once, and as after a
    /// change from here on. False: that had just been pressed.
    pub fn press(&mut self, id: &DeviceId, now: Instant) -> bool {
        if self.one(id, now).pressed.is_some_and(|t| now.duration_since(t) < AGAIN) {
            return false;
        }
        self.changed(now);
        self.settled = now;
        let one = self.one(id, now);
        (one.from, one.held, one.tries, one.pressed) = (now, None, Series::default(), Some(now));
        true
    }

    /// The window was opened or closed.
    pub fn show(&mut self, on: bool, now: Instant) {
        if on && !self.showing {
            for one in self.each.values_mut() {
                one.from = now;
            }
            self.ask_from = now;
            // Someone is there: this isn't one of the short wakes at night
            self.settled = self.settled.min(now);
        }
        self.showing = on;
    }

    /// A person is looking at "Looking for computers", or not any more.
    pub fn look(&mut self, on: bool, now: Instant) {
        match (on, &self.look) {
            (true, None) => self.look = Some(Look { since: now, swept: false, known: 0 }),
            (false, _) => self.look = None,
            _ => {}
        }
    }

    fn one(&mut self, id: &DeviceId, now: Instant) -> &mut One {
        self.each.entry(id.clone()).or_insert_with(|| One::new(now))
    }

    /// A sign of a computer that's away. Whether to try the address it came
    /// from at once.
    pub fn sign(&mut self, id: &DeviceId, now: Instant) -> bool {
        let back = self.heard.insert(id.clone(), now).is_none_or(|t| now.duration_since(t) >= SILENCE);
        let change = self.change;
        let one = self.one(id, now);
        if one.held.is_some_and(|t| now < t) {
            return false;
        }
        if back && !one.waits {
            // It's there again: the first tries may still come too early
            // (its port may open later), so it counts as a change
            one.from = now;
            one.tries = Series { from: Some(now), done: Some(Duration::ZERO) };
        }
        let from = one.from.max(change);
        one.waits || now.saturating_duration_since(from) < SIGNS
    }

    /// When this one is tried next.
    pub fn next_try(&self, id: &DeviceId) -> Option<Instant> {
        let one = self.each.get(id)?;
        let mode = self.mode(one.waits);
        one.tries.at(|done| Some(next_try(mode, done)))
    }

    fn mode(&self, waits: bool) -> Mode {
        match (waits, self.showing) {
            (true, _) => Mode::Waiting,
            (_, true) => Mode::Showing,
            _ => Mode::Quiet,
        }
    }

    /// What goes out now. `online`: this computer has a network. `away`: the
    /// paired computers without a connection. `strangers`: how many computers
    /// that aren't paired are on the list right now.
    pub fn due(&mut self, now: Instant, online: bool, away: &[Away], strangers: usize) -> Vec<Out> {
        let mut out = Vec::new();
        self.each.retain(|id, one| one.brief(now) || away.iter().any(|a| &a.id == id));
        let looking = self.look.is_some() && self.showing;
        let found = self.look.as_ref().is_some_and(|l| strangers > l.known);
        // (After a change it would ask a network that may not be there any more)
        if self.sweeping.is_some_and(|began| !looking || found || !online || self.change > began) {
            self.sweeping = None;
            out.push(Out::StopSweep);
        }
        if !online {
            return out;
        }

        let waiting = away.iter().any(|a| a.waits);
        let asks_first = self.asks_first;
        for a in away {
            let (settled, change, mode) = (self.settled, self.change, self.mode(a.waits));
            let one = self.one(&a.id, now.min(change));
            if a.waits && !one.waits && now > one.from {
                // It begins to wait now, however long the computer's been away
                let begun = one.tries.done.is_some();
                if begun {
                    one.from = now;
                }
            }
            one.waits = a.waits;
            if one.held.max(asks_first).is_some_and(|t| now + EARLY < t) {
                continue;
            }
            let from = one.from.max(change);
            let from = if a.waits { from } else { from.max(settled) };
            if one.tries.due(from, now, |done| Some(next_try(mode, done))) {
                out.push(Out::Try(a.id.clone()));
            }
        }

        let settled = if waiting { self.change } else { self.settled };
        let since = self.look.as_ref().filter(|_| looking).map(|l| l.since);
        let from = since.map_or(self.change, |s| s.max(self.change)).max(settled);
        if self.announces.due(from, now, |done| next_announce(looking, done)) {
            out.push(Out::Announce);
        }

        // (Right after a change also with everyone there: a cable that was
        // just plugged in is a better way to a computer that's connected)
        let changing = now.saturating_duration_since(self.change.max(settled)) <= s(10);
        if looking || !away.is_empty() || changing {
            self.resting = false;
            let from = since.map_or(self.ask_from, |s| s.max(self.ask_from)).max(settled);
            if self.asks.due(from, now, |done| Some(next_ask(waiting, done))) {
                out.push(Out::Ask);
            }
        } else if !std::mem::replace(&mut self.resting, true) {
            out.push(Out::Rest);
        }

        if let Some(look) = &mut self.look
            && looking
            && !look.swept
            && !found
            && (now + EARLY).saturating_duration_since(look.since.max(self.change).max(self.settled)) >= SWEEP_AFTER
        {
            look.swept = true;
            self.sweeping = Some(now);
            out.push(Out::Sweep);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// A computer living through time in one-second steps, counting what it
    /// sends (as the node does: `Node::reach_out`).
    struct Life {
        effort: Effort,
        start: Instant,
        now: Instant,
        away: Vec<Away>,
        online: bool,
        strangers: usize,
        sent: Vec<(u64, Out)>,
    }

    impl Life {
        fn new(away: &[(&DeviceId, bool)]) -> Self {
            let now = Instant::now();
            Self {
                effort: Effort::new(now),
                start: now,
                now,
                away: away.iter().map(|(id, waits)| Away { id: (*id).clone(), waits: *waits }).collect(),
                online: true,
                strangers: 0,
                sent: Vec::new(),
            }
        }

        fn look_now(&mut self) {
            for o in self.effort.due(self.now, self.online, &self.away, self.strangers) {
                self.sent.push((self.now.duration_since(self.start).as_secs(), o));
            }
        }

        /// Lets this many seconds pass, looking once a second, a little late
        /// each time (as timers are).
        fn pass(&mut self, secs: u64) {
            for _ in 0..secs {
                self.look_now();
                self.now += s(1);
            }
        }

        fn times(&self, what: impl Fn(&Out) -> bool) -> Vec<u64> {
            self.sent.iter().filter(|(_, o)| what(o)).map(|(t, _)| *t).collect()
        }

        fn tries(&self) -> Vec<u64> {
            self.times(|o| matches!(o, Out::Try(_)))
        }

        fn count(&self) -> BTreeMap<&'static str, usize> {
            let mut n = BTreeMap::new();
            for (_, o) in &self.sent {
                let what = match o {
                    Out::Try(_) => "tries",
                    Out::Announce => "broadcasts",
                    Out::Ask => "questions",
                    Out::Sweep => "sweeps",
                    Out::Rest | Out::StopSweep => continue,
                };
                *n.entry(what).or_default() += 1;
            }
            n
        }
    }

    // ---- §2.3: the hour --------------------------------------------------

    /// The brief's proof: one hour with the window closed and the paired
    /// computer away, 20 short wakes, 5 network changes.
    #[test]
    fn an_hour_with_the_window_closed_and_the_computer_away_is_a_quiet_one() {
        let d = DeviceId::random();
        let mut life = Life::new(&[(&d, false)]);
        life.effort.show(false, life.now);
        life.pass(300);
        // 20 times it wakes for two seconds, and the Wi-Fi comes back in each
        let before = life.sent.len();
        for _ in 0..20 {
            life.effort.woke(life.now);
            life.pass(1);
            life.effort.changed(life.now);
            life.pass(2);
        }
        assert_eq!(life.sent.len(), before, "nothing from the short wakes: {:?}", &life.sent[before..]);
        // Then it's up, and the network changes five times
        for _ in 0..5 {
            life.effort.changed(life.now);
            life.pass(648);
        }
        assert_eq!(life.now.duration_since(life.start), s(3600));

        let sent = life.count();
        assert_eq!(sent.get("sweeps"), None, "no sweep at all");
        // After each change at most: 0, 1, 3, 7, 15, 30, 60, 120, 420 s
        assert_eq!(sent["tries"], 8 + 5 * 9, "{:?}", life.tries());
        assert_eq!(sent["broadcasts"], 6 * 4);
        // 0, 1, 3, 7, 15, 30, 60, then one a minute
        assert_eq!(sent["questions"], 7 + 3 + 5 * (7 + 9), "{:?}", life.times(|o| *o == Out::Ask));
    }

    #[test]
    fn with_the_window_closed_and_nothing_waiting_the_tries_thin_out_to_one_in_five_minutes() {
        let d = DeviceId::random();
        let mut life = Life::new(&[(&d, false)]);
        life.effort.show(false, life.now);
        life.pass(1100);
        assert_eq!(life.tries(), [0, 1, 3, 7, 15, 30, 60, 120, 420, 720, 1020]);
    }

    #[test]
    fn while_the_window_shows_it_tries_as_before() {
        let d = DeviceId::random();
        let mut life = Life::new(&[(&d, false)]);
        life.pass(110);
        let tries = life.tries();
        assert_eq!(tries[..=20], (0..=20).collect::<Vec<_>>());
        assert_eq!(tries[21..], [22, 26, 34, 49, 64, 79, 94, 109]);
        life.pass(900);
        let tries = life.tries();
        let gaps: Vec<u64> = tries.windows(2).map(|w| w[1] - w[0]).collect();
        assert!(gaps[28..].contains(&30) && *gaps.last().unwrap() == 60, "{gaps:?}");
    }

    #[test]
    fn opening_the_window_tries_at_once() {
        let d = DeviceId::random();
        let mut life = Life::new(&[(&d, false)]);
        life.effort.show(false, life.now);
        life.pass(200);
        let n = life.tries().len();
        life.effort.show(true, life.now);
        life.pass(3);
        assert_eq!(life.tries()[n..], [200, 201, 202]);
        // Showing it while it's showing is nothing new
        life.pass(100);
        let n = life.tries().len();
        life.effort.show(true, life.now);
        life.pass(1);
        assert_eq!(life.tries().len(), n);
    }

    // ---- §2.4: while a transfer waits ------------------------------------

    #[test]
    fn a_waiting_transfer_gets_a_try_every_second_then_every_two_then_fifteen_then_a_minute() {
        let d = DeviceId::random();
        let mut life = Life::new(&[(&d, true)]);
        // It makes no difference whether the window shows
        life.effort.show(false, life.now);
        life.pass(2 * 3600);
        let tries = life.tries();
        let gap_at = |t: u64| {
            let i = tries.iter().position(|x| *x >= t).unwrap();
            tries[i + 1] - tries[i]
        };
        assert_eq!([0, 30, 58].map(gap_at), [1, 1, 1]);
        assert_eq!([60, 300, 596].map(gap_at), [2, 2, 2]);
        assert_eq!([600, 1800, 3500].map(gap_at), [15, 15, 15]);
        assert_eq!([3600, 5000].map(gap_at), [60, 60]);
    }

    #[test]
    fn a_wake_or_a_network_change_starts_a_try_at_once_when_a_transfer_waits() {
        let d = DeviceId::random();
        let mut life = Life::new(&[(&d, true)]);
        life.pass(3000);
        for change in [Effort::woke, Effort::changed] {
            let (n, t) = (life.sent.len(), life.now.duration_since(life.start).as_secs());
            change(&mut life.effort, life.now);
            life.pass(3);
            let now: Vec<_> = life.sent[n..].to_vec();
            assert_eq!(
                now.iter().filter(|(_, o)| matches!(o, Out::Try(_))).map(|x| x.0).collect::<Vec<_>>(),
                [t, t + 1, t + 2]
            );
            assert!(now.contains(&(t, Out::Announce)) && now.contains(&(t, Out::Ask)), "{now:?}");
        }
    }

    /// Mission 12 §2: tries at an address nobody answers for make macOS send nothing there for 20 s.
    #[test]
    fn after_a_change_of_network_a_mac_asks_around_before_it_tries_an_address() {
        let d = DeviceId::random();
        let mut life = Life::new(&[(&d, true)]);
        life.effort = Effort::new(life.now).careful(true);
        life.pass(3);
        assert_eq!(life.tries(), [0, 1, 2], "at the start: at once, as ever");
        life.effort.moved(life.now);
        life.sent.clear();
        life.pass(6);
        assert_eq!(life.tries(), [6, 7, 8]);
        assert_eq!(life.times(|o| *o == Out::Announce), [3, 4, 6]);
        assert_eq!(life.times(|o| *o == Out::Ask), [3, 4, 6]);
        // A sign of it is worth a try at once, and so is a person's press
        life.effort.moved(life.now);
        assert!(life.effort.sign(&d, life.now));
        life.sent.clear();
        assert!(life.effort.press(&d, life.now));
        life.pass(1);
        assert_eq!(life.tries(), [9]);
        // Windows asks again each time: nothing to be careful about
        let mut life = Life::new(&[(&d, true)]);
        life.pass(3);
        life.effort.moved(life.now);
        life.pass(2);
        assert_eq!(life.tries(), [0, 1, 2, 3, 4]);
    }

    #[test]
    fn a_transfer_that_begins_to_wait_for_a_computer_long_gone_starts_the_count() {
        let d = DeviceId::random();
        let mut life = Life::new(&[(&d, false)]);
        life.effort.show(false, life.now);
        life.pass(1000);
        life.away[0].waits = true;
        life.pass(4);
        assert_eq!(life.tries()[life.tries().len() - 4..], [1000, 1001, 1002, 1003]);
    }

    #[test]
    fn a_waiting_transfer_does_not_make_the_others_loud() {
        let (d, other) = (DeviceId::random(), DeviceId::random());
        let mut life = Life::new(&[(&d, true), (&other, false)]);
        life.effort.show(false, life.now);
        life.pass(60);
        assert_eq!(life.times(|o| *o == Out::Try(other.clone())), [0, 1, 3, 7, 15, 30]);
        assert_eq!(life.times(|o| *o == Out::Try(d.clone())).len(), 60);
    }

    /// "Try again now": at once, and the count starts over. Trying by itself goes on just as often.
    #[test]
    fn a_press_tries_at_once_and_starts_the_count_over() {
        let (d, other) = (DeviceId::random(), DeviceId::random());
        let mut life = Life::new(&[(&d, true), (&other, false)]);
        life.effort.show(false, life.now);
        life.pass(700); // every 15 s by now
        assert_eq!(life.tries().last(), Some(&690), "{:?}", life.tries());
        let to = |life: &Life, id: &DeviceId| life.times(|o| *o == Out::Try(id.clone())).len();
        let before = to(&life, &d);
        assert!(life.effort.press(&d, life.now));
        life.pass(5);
        assert_eq!(to(&life, &d) - before, 5, "now, and every second again");
        assert!(life.sent.contains(&(700, Out::Announce)) && life.sent.contains(&(700, Out::Ask)));
        // One that told us not to connect: a person says otherwise
        life.effort.hold(&d, life.now, s(60));
        let before = to(&life, &d);
        assert!(life.effort.press(&d, life.now));
        life.pass(1);
        assert_eq!(to(&life, &d) - before, 1);
        // Pressed over and over it's one press
        let now = life.now;
        assert!(life.effort.press(&d, now) && !life.effort.press(&d, now + Duration::from_millis(900)));
        // …but each computer has its own, and "Look again" too
        assert!(life.effort.press(&other, now) && life.effort.again(now, 0) && life.effort.press(&d, now + s(1)));
    }

    // ---- signs of it -----------------------------------------------------

    #[test]
    fn a_sign_of_it_starts_a_try_at_once_and_the_count_over() {
        let d = DeviceId::random();
        let mut life = Life::new(&[(&d, false)]);
        life.effort.show(false, life.now);
        life.pass(1000);
        let n = life.tries().len();
        assert!(life.effort.sign(&d, life.now), "at that address, now");
        life.pass(20);
        assert_eq!(life.tries()[n..], [1001, 1003, 1007, 1015], "and again soon: its port may open later");
    }

    #[test]
    fn one_that_keeps_announcing_itself_but_cant_be_reached_doesnt_get_a_try_each_time_for_ever() {
        // Its firewall lets nothing in, say (beta.4 announces every 5 s)
        let d = DeviceId::random();
        let mut life = Life::new(&[(&d, false)]);
        life.effort.show(false, life.now);
        let mut tried = 0;
        for _ in 0..720 {
            tried += life.effort.sign(&d, life.now) as usize;
            life.pass(5);
        }
        assert_eq!(tried, 24, "for two minutes");
        // The first sign was the first try; then 1, 3, 7, 15, 30, 60 and 120 s, and every five minutes
        assert_eq!(life.tries().len(), 7 + 11);
    }

    #[test]
    fn one_that_told_us_not_to_connect_is_left_alone_whatever_we_hear() {
        let d = DeviceId::random();
        let mut life = Life::new(&[(&d, false)]);
        life.pass(1);
        life.effort.hold(&d, life.now, s(60));
        assert!(!life.effort.sign(&d, life.now));
        life.pass(58);
        assert_eq!(life.tries(), [0]);
        life.pass(4);
        assert_eq!(life.tries().len(), 2);
    }

    #[test]
    fn nothing_goes_out_without_a_network_and_everything_when_its_back() {
        let d = DeviceId::random();
        let mut life = Life::new(&[(&d, true)]);
        life.online = false;
        life.pass(600);
        assert!(life.sent.is_empty(), "{:?}", life.sent);
        life.online = true;
        life.effort.changed(life.now);
        life.pass(12);
        assert_eq!(life.tries(), (600..612).collect::<Vec<_>>());
        assert_eq!(life.times(|o| *o == Out::Announce), [600, 601, 603, 610]);
    }

    /// Case 8 of the outage table, 23 Dec: a computer that said it was asleep, and was still
    /// up for a moment, was connected to every 9 ms: each connection started the count again.
    #[test]
    fn a_connection_that_goes_again_at_once_is_none_and_the_count_goes_on() {
        let d = DeviceId::random();
        let mut effort = Effort::new(Instant::now());
        let start = Instant::now();
        let away = [Away { id: d.clone(), waits: true }];
        let mut tries = Vec::new();
        let mut since = None;
        for ms in (0..90_000).step_by(10) {
            let now = start + Duration::from_millis(ms);
            if since.take().is_some() {
                effort.lost(&d, now); // the node looks again at once
            }
            if effort.due(now, true, &away, 0).contains(&Out::Try(d.clone())) {
                tries.push(ms / 1000);
                effort.connected(&d, now);
                since = Some(now);
                assert!(!effort.due(now, true, &[], 0).contains(&Out::Try(d.clone())), "it's there");
            }
        }
        assert!((60..=62).contains(&tries.iter().filter(|t| **t < 60).count()), "once a second: {tries:?}");
        assert!((14..=16).contains(&tries.iter().filter(|t| **t >= 60).count()), "then every two: {tries:?}");
    }

    #[test]
    fn a_connection_that_lasted_starts_the_count_again_at_once() {
        let d = DeviceId::random();
        let mut life = Life::new(&[(&d, true)]);
        life.pass(100);
        life.effort.connected(&d, life.now);
        life.away.clear();
        life.pass(4);
        life.sent.clear();
        life.effort.lost(&d, life.now);
        life.away = vec![Away { id: d, waits: true }];
        life.pass(5);
        assert_eq!(life.tries(), [104, 105, 106, 107, 108]);
    }

    #[test]
    fn when_everyone_is_there_nothing_goes_out_at_all() {
        let mut life = Life::new(&[]);
        life.pass(3600);
        assert_eq!(life.times(|o| *o == Out::Announce), [0, 1, 3, 10], "at the start: it's here");
        assert_eq!(life.times(|o| *o == Out::Ask), [0, 1, 3, 7]);
        assert_eq!(life.times(|o| *o == Out::Rest), [11], "told once");
        // One goes: asked around at once
        let d = DeviceId::random();
        life.effort.lost(&d, life.now);
        life.away = vec![Away { id: d, waits: false }];
        life.pass(1);
        assert_eq!(life.sent[life.sent.len() - 2].0, 3600);
        assert!(life.sent.contains(&(3600, Out::Ask)));
    }

    // ---- sweeps ----------------------------------------------------------

    #[test]
    fn a_sweep_only_while_a_person_looks_after_five_seconds_with_nobody_found_and_once() {
        let mut life = Life::new(&[]);
        life.pass(60);
        assert_eq!(life.times(|o| *o == Out::Sweep), [0; 0], "nobody is looking");
        life.effort.look(true, life.now);
        life.pass(300);
        assert_eq!(life.times(|o| *o == Out::Sweep), [65]);
        assert_eq!(life.times(|o| *o == Out::Announce)[4..12], [60, 61, 63, 70, 80, 90, 100, 110]);
        // Look again: one more
        life.effort.again(life.now, 0);
        life.pass(300);
        assert_eq!(life.times(|o| *o == Out::Sweep), [65, 365]);
        // Leaving the screen and coming back is an opening of its own
        life.effort.look(false, life.now);
        life.pass(1);
        assert!(life.sent.contains(&(660, Out::StopSweep)));
        life.effort.look(true, life.now);
        life.pass(10);
        assert_eq!(life.times(|o| *o == Out::Sweep), [65, 365, 666]);
    }

    #[test]
    fn no_sweep_when_someone_was_found_and_the_first_answer_ends_one() {
        let mut life = Life::new(&[]);
        life.effort.look(true, life.now);
        life.pass(3);
        life.strangers = 1;
        life.pass(20);
        assert_eq!(life.count().get("sweeps"), None);
        // Not the one the person means: "Look again" asks for whoever's missing
        life.effort.again(life.now, 1);
        life.pass(7);
        life.strangers = 2;
        life.pass(20);
        assert_eq!(life.times(|o| *o == Out::Sweep), [23 + 5]);
        assert_eq!(life.times(|o| *o == Out::StopSweep), [23 + 7]);

        let mut life = Life::new(&[]);
        life.effort.look(true, life.now);
        life.pass(7);
        life.strangers = 1;
        life.pass(2);
        assert_eq!(life.times(|o| *o == Out::Sweep), [5]);
        assert_eq!(life.times(|o| *o == Out::StopSweep), [7]);
    }

    #[test]
    fn a_paired_computer_that_is_away_is_never_swept_for() {
        let d = DeviceId::random();
        let mut life = Life::new(&[(&d, true)]);
        for _ in 0..10 {
            life.effort.changed(life.now);
            life.pass(60);
            life.effort.woke(life.now);
            life.pass(60);
        }
        life.effort.show(false, life.now);
        life.pass(3600);
        assert_eq!(life.count().get("sweeps"), None);
    }

    /// Neither is a reason for one: the person who's looking is.
    #[test]
    fn a_network_change_or_a_wake_ends_a_sweep_and_never_starts_a_second_one() {
        for (change, settle) in [(Effort::changed as fn(&mut Effort, Instant), 0), (Effort::woke, 3)] {
            // Before it began: everyone on the new network gets their 5 s first
            let mut life = Life::new(&[]);
            life.effort.look(true, life.now);
            life.pass(3);
            change(&mut life.effort, life.now);
            life.pass(60);
            assert_eq!(life.times(|o| *o == Out::Sweep), [3 + settle + 5]);

            // While it runs, and after
            let mut life = Life::new(&[]);
            life.effort.look(true, life.now);
            life.pass(7);
            for _ in 0..5 {
                change(&mut life.effort, life.now);
                life.pass(60);
            }
            assert_eq!(life.times(|o| *o == Out::Sweep), [5]);
            assert_eq!(life.times(|o| *o == Out::StopSweep), [7]);

            // Nobody looking: none, however many
            let mut life = Life::new(&[]);
            for _ in 0..5 {
                change(&mut life.effort, life.now);
                life.pass(60);
            }
            assert_eq!(life.count().get("sweeps"), None);
        }
    }

    #[test]
    fn closing_the_window_ends_the_looking() {
        let mut life = Life::new(&[]);
        life.effort.look(true, life.now);
        life.pass(2);
        life.effort.show(false, life.now);
        life.pass(60);
        assert_eq!(life.count().get("sweeps"), None);
        assert_eq!(life.times(|o| *o == Out::Announce), [0, 1, 3, 10], "only what the start sends");
    }
}
