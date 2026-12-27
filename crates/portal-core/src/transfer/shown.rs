//! What a transfer under way shows (Mission 11 §2.8): one table for the
//! window, the computer's tile, the list of several transfers, Details and
//! the menu. The word "Paused" is only ever about a person pressing Pause.
//!
//! | state        | when                                                       |
//! |--------------|------------------------------------------------------------|
//! | Moving       | it answers, and bytes are being confirmed                  |
//! | Waiting      | it answers, but nothing has moved for 5 s (or it asks the  |
//! |              | person there something, §2.7)                              |
//! | Reconnecting | nothing heard from it for 2 s (longer on a slow network)   |
//! | Looking      | the same, after 10 s: at rest, and tried as often as before |
//! | Asleep       | it said goodbye: it's asleep                               |
//! | Closed       | it said goodbye: Ithmo was closed there                    |
//! | OtherNetwork | this computer isn't where the two last met, and has looked |
//! |              | for it here for 10 s (Mission 12 §12)                      |
//! | Offline      | this computer has no network                               |
//! | Paused…      | a person pressed Pause, here or there                      |
//! | Asks         | it can't go on by itself and asks the person here (§2.7)   |
//!
//! And it's **steady**: a shorter silence shows nothing; one change of state
//! in a second and a half at most; back to Moving only once bytes have been
//! confirmed for half a second. Links come and go underneath without a trace
//! here. A person's own press shows at once: Pause, Resume, and "Try again now"
//! (Mission 12 §5), which is Reconnecting for as long as one try takes, and then
//! what it was before.

use std::time::{Duration, Instant};

use serde::Serialize;

use crate::events::PausedBy;
use crate::proto::ByeWhy;

/// It answers, but nothing has moved for this long: Waiting.
const STUCK: Duration = Duration::from_secs(5);
/// Nothing heard for this long: Looking.
const STILL: Duration = Duration::from_secs(10);
/// "Try again now" was pressed: it says that it tries for this long (one try's whole time).
const TRYING: Duration = Duration::from_secs(4);
/// A state stays at least this long.
const HOLD: Duration = Duration::from_millis(1500);
/// Bytes confirmed for this long: it really moves again.
const CONFIRMED: Duration = Duration::from_millis(500);
/// A longer break in the bytes than this ends the count towards it.
const BREAK: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Shown {
    #[default]
    Moving,
    Waiting,
    Reconnecting,
    Looking,
    Asleep,
    Closed,
    OtherNetwork,
    Offline,
    PausedHere,
    PausedThere,
    PausedBoth,
    Asks,
}

impl Shown {
    /// Not connected, whatever the reason.
    pub fn away(self) -> bool {
        self == Shown::Reconnecting || self == Shown::Offline || self.at_rest()
    }

    /// It isn't there, and it's known why, or that it can't be found.
    fn at_rest(self) -> bool {
        matches!(self, Shown::Looking | Shown::Asleep | Shown::Closed | Shown::OtherNetwork)
    }

    /// Paused by a person.
    pub fn paused(self) -> bool {
        matches!(self, Shown::PausedHere | Shown::PausedThere | Shown::PausedBoth)
    }
}

impl From<PausedBy> for Shown {
    fn from(who: PausedBy) -> Self {
        match who {
            PausedBy::Here => Shown::PausedHere,
            PausedBy::There => Shown::PausedThere,
            PausedBy::Both => Shown::PausedBoth,
        }
    }
}

/// What's known this moment.
#[derive(Clone, Copy, Debug)]
pub struct Facts {
    pub paused_by: Option<PausedBy>,
    /// It asks the person here something (`events::Asks`), or the one there.
    pub asks: bool,
    pub asks_there: bool,
    /// Nothing heard from the other computer for this long, on any link.
    pub silent: Duration,
    /// Its answers never take longer than this (2 s; more on a slow network).
    pub limit: Duration,
    /// Its last word was goodbye, and why.
    pub goodbye: Option<ByeWhy>,
    /// This computer is on another network than the one where the two last met,
    /// and has been for a while.
    pub elsewhere: bool,
    /// This computer has no network.
    pub offline: bool,
    /// Bytes that have arrived, as far as this side knows.
    pub bytes: u64,
    /// Nothing is meant to move: not accepted yet, or everything has arrived
    /// and is being checked and saved.
    pub settled: bool,
}

/// Waiting has two reasons on the sender: the other computer, or a file that's
/// only in the cloud and has to be fetched first (Mission 11 §13.7). Which file
/// takes the place of the usual line, for as long as that state shows: when it's
/// here, no other line comes for the moment until bytes move. And one name stays
/// for as long as a state does.
#[derive(Debug, Default)]
pub struct FromCloud(Option<(String, Instant)>);

impl FromCloud {
    pub fn name(&self) -> Option<&str> {
        self.0.as_ref().map(|(name, _)| name.as_str())
    }

    /// `fetching`: the file it waits for right now. True: another line now.
    pub fn look(&mut self, shown: Shown, fetching: Option<String>, now: Instant) -> bool {
        let next = match (&self.0, fetching) {
            _ if shown != Shown::Waiting => None,
            (Some((name, since)), Some(new)) if *name != new && now.duration_since(*since) >= HOLD => Some((new, now)),
            (None, Some(new)) => Some((new, now)),
            (same, _) => same.clone(),
        };
        let changed = next.as_ref().map(|n| &n.0) != self.0.as_ref().map(|n| &n.0);
        self.0 = next;
        changed
    }
}

/// One transfer's state on screen.
#[derive(Debug, Default)]
pub struct Showing {
    shown: Shown,
    /// When that state began (none yet: any change may come at once).
    since: Option<Instant>,
    /// It has been answering since.
    answers: Option<Instant>,
    /// What had arrived at the last look, when that last grew, and since when
    /// it has been growing without a break.
    bytes: u64,
    moved: Option<Instant>,
    flow: Option<Instant>,
    /// Reconnecting since.
    lost: Option<Instant>,
    /// "Try again now" was pressed then.
    pressed: Option<Instant>,
}

impl Showing {
    /// A transfer from before Ithmo was closed: it looks for the other
    /// computer from the first moment.
    pub fn from_before(now: Instant) -> Self {
        Self { shown: Shown::Reconnecting, since: Some(now), lost: Some(now), ..Self::default() }
    }

    pub fn shown(&self) -> Shown {
        self.shown
    }

    /// "Try again now": it shows that it tries. Nothing else changes, so afterwards it's what it was.
    pub fn try_now(&mut self, now: Instant) {
        if self.shown.away() && self.shown != Shown::Offline {
            self.pressed = Some(now);
            self.set(Shown::Reconnecting, now);
        }
    }

    /// …and it's being tried.
    pub fn tries(&self, now: Instant) -> bool {
        self.shown == Shown::Reconnecting && self.pressed.is_some_and(|t| now.saturating_duration_since(t) < TRYING)
    }

    /// Looks at the facts (a few times a second) and says what to show.
    pub fn look(&mut self, f: &Facts, now: Instant) -> Shown {
        let since = |t: Option<Instant>| t.map_or(Duration::MAX, |t| now.saturating_duration_since(t));
        if f.bytes != self.bytes {
            if since(self.moved) > BREAK || self.flow.is_none() {
                self.flow = Some(now);
            }
            self.bytes = f.bytes;
            self.moved = Some(now);
        }
        // Nothing was meant to move until now: that it doesn't counts from here
        if f.settled {
            self.moved = Some(now);
        }
        // Back only when bytes have been coming for a while, not on the first
        // sign (or when the count is put right as it continues)
        let flowing = since(self.moved) <= BREAK
            && self.flow.zip(self.moved).is_some_and(|(from, last)| last.duration_since(from) >= CONFIRMED);

        if let Some(who) = f.paused_by {
            self.lost = None;
            return self.set(who.into(), now);
        }
        if f.asks {
            self.lost = None;
            return self.set(Shown::Asks, now);
        }
        // Resumed, or answered: it counts from here, and shows at once how it is now
        // (nobody there: that, and not for a moment that it moves; Mission 12 §4)
        let pressed = self.shown.paused() || self.shown == Shown::Asks;
        if pressed {
            self.moved = Some(now);
            self.answers = None;
            self.shown = Shown::Moving;
        }

        let gone = f.goodbye.is_some() || f.silent >= f.limit;
        if gone {
            self.answers = None;
        } else if self.answers.is_none() {
            self.answers = Some(now);
        }
        // (somebody pressed "Try again now")
        let tried = gone && !f.offline && since(self.pressed) < TRYING;
        if !gone || f.offline {
            self.pressed = None;
        }
        if !gone || f.offline || ((f.goodbye.is_some() || f.elsewhere) && !tried) {
            // (what's on screen stays "still looking" through a brief answer)
            if self.shown != Shown::Looking {
                self.lost = None;
            }
        }
        // Answered this long after the last byte moved. (On a slow network a
        // few seconds without a word aren't an answer.)
        let still = since(self.answers).min(since(self.moved)).saturating_sub(f.silent);
        let want = if gone && f.offline {
            Shown::Offline
        } else if tried {
            Shown::Reconnecting
        } else if gone && f.elsewhere {
            Shown::OtherNetwork
        } else if let Some(why) = f.goodbye {
            if why == ByeWhy::Asleep { Shown::Asleep } else { Shown::Closed }
        } else if gone {
            // (a drop counts from the last word; after Resume, a goodbye or a start it's from now on)
            let dropped = !pressed && matches!(self.shown, Shown::Moving | Shown::Waiting) && f.silent < STILL;
            let from = now.checked_sub(f.silent).filter(|_| dropped).unwrap_or(now);
            let lost = *self.lost.get_or_insert(from);
            if now.duration_since(lost) >= STILL { Shown::Looking } else { Shown::Reconnecting }
        } else if f.asks_there {
            Shown::Waiting
        } else if self.shown.away() {
            if flowing || f.settled {
                Shown::Moving
            } else if since(self.answers) >= STUCK {
                Shown::Waiting
            } else {
                self.shown
            }
        } else if !f.settled && still >= STUCK {
            Shown::Waiting
        } else {
            Shown::Moving
        };
        // The Wi-Fi is back, or the other computer is: what follows is
        // usually Moving, a second later
        let rests = self.shown == Shown::Offline || (self.shown.at_rest() && self.shown != Shown::Looking);
        let back = rests && want == Shown::Reconnecting;
        let patience = if back { HOLD } else { Duration::ZERO };
        if pressed {
            (self.shown, self.since) = (want, Some(now));
        } else if want != self.shown && since(self.since) >= HOLD && since(self.lost) >= patience {
            self.set(want, now);
        }
        self.shown
    }

    fn set(&mut self, to: Shown, now: Instant) -> Shown {
        if to != self.shown {
            self.shown = to;
            self.since = Some(now);
        }
        to
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: Duration = Duration::from_millis(1);

    /// A transfer watched ten times a second, with everything well.
    struct Film {
        s: Showing,
        now: Instant,
        at: Duration,
        f: Facts,
        /// Bytes per look.
        speed: u64,
        /// Every state shown, and when it began.
        seen: Vec<(u64, Shown)>,
    }

    impl Film {
        fn new() -> Self {
            let f = Facts {
                paused_by: None,
                asks: false,
                asks_there: false,
                silent: Duration::ZERO,
                limit: Duration::from_secs(2),
                goodbye: None,
                elsewhere: false,
                offline: false,
                bytes: 0,
                settled: false,
            };
            let mut film =
                Film { s: Showing::default(), now: Instant::now(), at: Duration::ZERO, f, speed: 1, seen: vec![] };
            film.seen.push((0, Shown::Moving));
            film
        }

        /// This goes on for `ms`; when `silent`, nothing is heard meanwhile.
        fn run(&mut self, ms: u64, silent: bool) -> &mut Self {
            for _ in 0..ms / 100 {
                self.at += MS * 100;
                self.f.silent = if silent { self.f.silent + MS * 100 } else { Duration::ZERO };
                if !silent {
                    self.f.bytes += self.speed;
                }
                let shown = self.s.look(&self.f, self.now + self.at);
                if self.seen.last().unwrap().1 != shown {
                    self.seen.push((self.at.as_millis() as u64, shown));
                }
            }
            self
        }

        fn states(&self) -> Vec<Shown> {
            self.seen.iter().map(|s| s.1).collect()
        }
    }

    use Shown::*;

    #[test]
    fn a_silence_under_two_seconds_shows_nothing() {
        let mut f = Film::new();
        for _ in 0..10 {
            f.run(1500, false).run(1900, true);
        }
        assert_eq!(f.states(), [Moving]);
    }

    #[test]
    fn a_short_outage_is_two_changes_and_a_longer_one_three() {
        let mut f = Film::new();
        f.run(5000, false).run(20_000, true).run(5000, false);
        // Gone at 5 s; ten seconds after the last word it comes to rest (Mission 12 §5; it was a
        // minute); bytes again from 25.1 s, so back half a second later
        assert_eq!(f.seen, [(0, Moving), (7000, Reconnecting), (15_000, Looking), (25_600, Moving)]);
        let mut f = Film::new();
        f.run(5000, false).run(9000, true).run(5000, false);
        assert_eq!(f.seen, [(0, Moving), (7000, Reconnecting), (14_600, Moving)]);
    }

    #[test]
    fn reconnecting_stays_a_second_and_a_half_at_least() {
        let mut f = Film::new();
        f.run(5000, false).run(2100, true).run(5000, false);
        assert_eq!(f.seen, [(0, Moving), (7000, Reconnecting), (8500, Moving)]);
    }

    #[test]
    fn a_link_that_stumbles_after_the_return_shows_nothing_new() {
        let mut f = Film::new();
        f.run(5000, false).run(9000, true);
        // It answers and moves for 0.4 s, goes quiet for a second, twice; then it holds
        f.run(400, false).run(1100, true).run(400, false).run(1100, true).run(3000, false);
        assert_eq!(f.states(), [Moving, Reconnecting, Moving]);
    }

    #[test]
    fn it_answers_but_nothing_moves() {
        let mut f = Film::new();
        f.run(3000, false);
        f.speed = 0;
        f.run(8000, false);
        f.speed = 1;
        f.run(3000, false);
        assert_eq!(f.seen, [(0, Moving), (8000, Waiting), (11_100, Moving)]);
    }

    #[test]
    fn connected_again_with_nothing_moving_is_waiting_not_reconnecting_for_ever() {
        let mut f = Film::new();
        f.run(3000, false).run(5000, true);
        f.speed = 0;
        f.run(9000, false);
        assert_eq!(f.seen, [(0, Moving), (5000, Reconnecting), (13_100, Waiting)]);
    }

    /// Mission 12 §5 (it replaces Mission 11 §2.8's sixty seconds): the orb turned for a minute and a
    /// half for an app that somebody had closed.
    #[test]
    fn at_rest_after_ten_seconds_and_through_a_brief_answer() {
        let mut f = Film::new();
        f.run(3000, false).run(20_000, true);
        // (nothing heard since 3 s)
        assert_eq!(f.seen, [(0, Moving), (5000, Reconnecting), (13_000, Looking)]);
        f.speed = 0;
        f.run(500, false).run(4000, true);
        assert_eq!(f.states(), [Moving, Reconnecting, Looking]);
        f.speed = 1;
        f.run(3000, false);
        assert_eq!(f.states(), [Moving, Reconnecting, Looking, Moving]);
    }

    #[test]
    fn goodbye_shows_at_once_and_goes_straight_back_to_moving() {
        for (why, shown) in [(ByeWhy::Asleep, Asleep), (ByeWhy::Closed, Closed), (ByeWhy::Other, Closed)] {
            let mut f = Film::new();
            f.run(3000, false);
            f.f.goodbye = Some(why);
            f.run(600_000, true);
            f.f.goodbye = None;
            f.run(3000, false);
            assert_eq!(f.seen, [(0, Moving), (3100, shown), (603_600, Moving)]);
        }
    }

    /// Mission 12 §12: this computer was carried to another network. The other one may have come along, so
    /// that's said only once it has been looked for there; then before what it said last, somewhere else.
    #[test]
    fn on_another_network_is_said_once_its_looked_for_there() {
        for goodbye in [None, Some(ByeWhy::Asleep)] {
            let mut f = Film::new();
            f.run(3000, false);
            f.f.offline = true;
            f.run(5000, true);
            (f.f.offline, f.f.goodbye) = (false, goodbye);
            f.run(9000, true);
            f.f.elsewhere = true;
            f.run(60_000, true);
            let looking = if goodbye.is_some() { Asleep } else { Reconnecting };
            assert_eq!(f.states(), [Moving, Offline, looking, OtherNetwork]);
            // Home again
            (f.f.elsewhere, f.f.goodbye) = (false, None);
            f.run(1000, true).run(3000, false);
            assert_eq!(f.states().last(), Some(&Moving));
        }
    }

    /// "Try again now" (Mission 12 §5): it shows that it tries, at once and for as long as a try takes,
    /// whatever was on the screen; then it's what it was.
    #[test]
    fn a_press_on_try_again_shows_that_it_tries() {
        for (goodbye, rest) in [(None, Looking), (Some(ByeWhy::Closed), Closed), (Some(ByeWhy::Asleep), Asleep)] {
            let mut f = Film::new();
            f.run(3000, false);
            f.f.goodbye = goodbye;
            f.run(30_000, true);
            assert_eq!(f.states().last(), Some(&rest));
            f.seen.clear();
            f.s.try_now(f.now + f.at);
            assert!(f.s.tries(f.now + f.at + MS * 50), "it says so at once");
            f.seen.push((33_000, f.s.shown()));
            f.run(20_000, true);
            assert_eq!(f.seen, [(33_000, Reconnecting), (37_000, rest)]);
            // …and it answers: over at once
            f.s.try_now(f.now + f.at);
            f.f.goodbye = None;
            f.run(1500, false);
            assert_eq!(f.states().last(), Some(&Moving));
            assert!(!f.s.tries(f.now + f.at), "nothing is tried any more");
        }
        // While it reconnects anyway the count goes on; with a connection there's nothing to try
        let mut f = Film::new();
        f.run(3000, false).run(3000, true);
        f.s.try_now(f.now + f.at);
        assert!(f.s.tries(f.now + f.at));
        f.run(14_000, true);
        assert_eq!(f.seen, [(0, Moving), (5000, Reconnecting), (13_000, Looking)]);
        let mut f = Film::new();
        f.run(3000, false);
        f.s.try_now(f.now + f.at);
        assert_eq!((f.s.shown(), f.s.tries(f.now + f.at)), (Moving, false));
    }

    /// Mission 12 §4: "a little flicker of it continuing before going back to reconnecting".
    #[test]
    fn resume_without_an_answer_goes_straight_to_reconnecting() {
        let mut f = Film::new();
        f.run(3000, false).run(5000, true);
        assert_eq!(f.states(), [Moving, Reconnecting]);
        for apart in [200, 500, 1000, 2000, 3000] {
            f.f.paused_by = Some(PausedBy::Here);
            f.run(apart, true);
            f.f.paused_by = None;
            f.run(apart, true);
        }
        assert_eq!(f.states()[2..], [PausedHere, Reconnecting].repeat(5), "never Moving");
        // The same for what it asked, and for a computer that has said goodbye
        f.f.asks = true;
        f.run(1000, true);
        (f.f.asks, f.f.goodbye) = (false, Some(ByeWhy::Asleep));
        f.run(1000, true);
        assert_eq!(f.states()[12..], [Asks, Asleep]);
        // …and with an answer it moves at once
        (f.f.paused_by, f.f.goodbye) = (Some(PausedBy::Here), None);
        f.run(1000, false);
        f.f.paused_by = None;
        f.run(100, false);
        assert_eq!(f.states()[14..], [PausedHere, Moving]);
    }

    /// It's back, but the connection takes another second.
    #[test]
    fn back_from_a_goodbye_it_isnt_lost_while_it_connects() {
        let mut f = Film::new();
        f.run(3000, false);
        f.f.goodbye = Some(ByeWhy::Asleep);
        f.run(20_000, true);
        f.f.goodbye = None;
        f.run(1200, true).run(3000, false);
        assert_eq!(f.states(), [Moving, Asleep, Moving]);
        // …or much longer
        f.f.goodbye = Some(ByeWhy::Asleep);
        f.run(20_000, true);
        f.f.goodbye = None;
        f.run(10_000, true).run(3000, false);
        assert_eq!(f.states()[3..], [Asleep, Reconnecting, Moving]);
    }

    #[test]
    fn without_a_network_here_it_says_so_and_not_that_the_other_one_is_away() {
        let mut f = Film::new();
        f.run(3000, false);
        f.f.offline = true;
        f.run(20_000, true);
        f.f.offline = false;
        // The network is back; the other computer a second later
        f.run(1000, true).run(3000, false);
        assert_eq!(f.states(), [Moving, Offline, Moving]);
        // …or much later
        f.f.offline = true;
        f.run(20_000, true);
        f.f.offline = false;
        f.run(10_000, true).run(3000, false);
        assert_eq!(f.states()[3..], [Offline, Reconnecting, Moving]);
    }

    #[test]
    fn a_persons_press_shows_at_once_whatever_else_is_going_on() {
        let mut f = Film::new();
        f.run(3000, false);
        for who in [PausedBy::Here, PausedBy::Both, PausedBy::There] {
            f.f.paused_by = Some(who);
            f.run(100, false);
        }
        assert_eq!(f.seen[1..], [(3100, PausedHere), (3200, PausedBoth), (3300, PausedThere)]);
        // The connection dropping while it's paused changes nothing
        f.speed = 0;
        f.run(30_000, true);
        assert_eq!(f.states().last(), Some(&PausedThere));
        f.f.paused_by = None;
        f.speed = 1;
        f.run(3000, false);
        assert_eq!(f.seen[4..], [(33_400, Moving)]);
    }

    #[test]
    fn what_it_asks_shows_at_once_and_the_other_side_waits_for_it() {
        let mut f = Film::new();
        f.run(3000, false);
        f.speed = 0;
        f.f.asks = true;
        f.run(60_000, true);
        f.f.asks = false;
        f.speed = 1;
        f.run(3000, false);
        assert_eq!(f.seen, [(0, Moving), (3100, Asks), (63_100, Moving)]);
        // On the other computer: "Waiting for…", without the usual five seconds
        let mut f = Film::new();
        f.run(3000, false);
        f.speed = 0;
        f.f.asks_there = true;
        f.run(10_000, false);
        assert_eq!(f.seen, [(0, Moving), (3100, Waiting)]);
        // …and not when it isn't there at all
        f.run(5000, true);
        assert_eq!(f.states(), [Moving, Waiting, Reconnecting]);
    }

    #[test]
    fn after_a_restart_it_reconnects_from_the_first_moment() {
        let mut f = Film::new();
        (f.s, f.seen) = (Showing::from_before(f.now), vec![(0, Reconnecting)]);
        f.f.silent = Duration::from_secs(3600);
        f.run(3000, true).run(3000, false);
        assert_eq!(f.seen, [(0, Reconnecting), (3600, Moving)]);
        let mut f = Film::new();
        (f.s, f.seen) = (Showing::from_before(f.now), vec![(0, Reconnecting)]);
        f.f.silent = Duration::from_secs(3600);
        f.run(20_000, true);
        assert_eq!(f.states(), [Reconnecting, Looking]);
    }

    #[test]
    fn on_a_slow_network_answers_may_take_longer() {
        let mut f = Film::new();
        f.f.limit = Duration::from_secs(6);
        for _ in 0..5 {
            f.run(2000, false).run(5000, true);
        }
        assert_eq!(f.states(), [Moving]);
    }

    #[test]
    fn while_the_last_file_is_checked_and_saved_nothing_has_to_move() {
        let mut f = Film::new();
        f.run(3000, false);
        f.speed = 0;
        f.f.settled = true;
        f.run(30_000, false);
        assert_eq!(f.states(), [Moving]);
        f.run(5000, true).run(2000, false);
        assert_eq!(f.states(), [Moving, Reconnecting, Moving]);
    }

    #[test]
    fn a_file_from_the_cloud_is_named_while_it_waits_and_only_then() {
        let (mut c, start) = (FromCloud::default(), Instant::now());
        let mut at = |ms: u32, shown, file: Option<&str>| {
            let changed = c.look(shown, file.map(str::to_owned), start + MS * ms);
            (changed, c.name().map(str::to_owned))
        };
        let a = || Some("a.jpg".to_owned());
        assert_eq!(at(0, Moving, Some("a.jpg")), (false, None), "it may come at once");
        assert_eq!(at(5000, Waiting, Some("a.jpg")), (true, a()));
        assert_eq!(at(5500, Waiting, Some("b.jpg")), (false, a()), "no flicker from one to the next");
        assert_eq!(at(5600, Waiting, None), (false, a()), "it's here, and nothing moves yet");
        assert_eq!(at(6600, Waiting, Some("b.jpg")), (true, Some("b.jpg".to_owned())));
        assert_eq!(at(7000, Moving, None), (true, None));
        assert_eq!(at(9000, Waiting, None), (false, None), "it waits for the other computer");
    }

    #[test]
    fn never_two_changes_within_a_second_and_a_half() {
        // Whatever the network does, short of a person's press
        let mut x = 7u32;
        let mut next = |n: u32| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x % n
        };
        let mut f = Film::new();
        for _ in 0..4000 {
            f.speed = u64::from(next(3) > 0);
            f.f.offline = next(8) == 0;
            f.f.goodbye = (next(12) == 0).then_some(ByeWhy::Closed);
            let gone = f.f.goodbye.is_some() || f.f.offline;
            let (ms, silent) = (100 * u64::from(1 + next(60)), next(2) == 0 || gone);
            f.run(ms, silent);
        }
        assert!(f.seen.len() > 200, "it did change: {}", f.seen.len());
        for w in f.seen.windows(2).skip(1) {
            assert!(w[1].0 - w[0].0 >= 1500, "{w:?}");
        }
    }
}
