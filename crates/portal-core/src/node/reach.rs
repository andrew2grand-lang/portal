//! Where each paired device's connection stands (Mission 04 §1.1, Mission 10 §1).
//!
//! A *connecting period* starts when the app starts, wakes, moves networks,
//! on Try again, Try now or Connect, and when a link drops. It ends when the
//! device is connected.
//!
//! # The schedule (Mission 10)
//!
//! Gaps between one dial starting and the next, by the age of the period:
//!
//! | age of the period | gap between dials                                |
//! |-------------------|--------------------------------------------------|
//! | 0 – 20 s          | 1 s                                              |
//! | 20 s – 5 min      | 2, 4, 8, then 15 s                               |
//! | 5 – 10 min        | doubling on to 30 s                              |
//! | over 10 min       | doubling on to 60 s                              |
//!
//! While a transfer is paused waiting for the device (and this computer has
//! a network) the gap never grows past **5 s**: 1 s for the first 20 s, then
//! 2, 4, 5, 5, 5 …
//!
//! After this computer's network changed or came back (`network_changed`):
//! a dial at about **1, 2, 4, 8 and 15 s** after it, even if an earlier dial
//! is still waiting for its answer (the network it started on may be gone),
//! on top of the schedule above, which starts over.
//!
//! Alongside the schedule: a fresh sighting (mDNS, broadcast) dials at once
//! at any address not already being dialled, and "Try now" starts a new
//! period and dials at once. See `flights` for what "already being dialled"
//! means.
//!
//! The UI shows "Connecting to …" until the period is older than the grace
//! **and** at least `MIN_FAILURES` real attempts failed; only then "isn't
//! reachable". It never decides this from timers of its own.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::events::{ReachState, ReachStep, ReachView};
use crate::model::DeviceId;
use crate::util::now_ms;

/// Dial every second for this long after a connecting period starts.
pub const BURST: Duration = Duration::from_secs(20);
/// "Isn't reachable" no sooner than this after a period starts (the default
/// of `Config::reach_grace`).
pub const GRACE: Duration = Duration::from_secs(20);
/// …and only after this many attempts failed.
pub const MIN_FAILURES: u32 = 2;
const FAST: Duration = Duration::from_secs(1);
/// The longest gap for the first minutes of a period…
const MAX_RETRY: Duration = Duration::from_secs(15);
/// …then 30 s from this age…
const LATER_AFTER: Duration = Duration::from_secs(5 * 60);
const LATER_RETRY: Duration = Duration::from_secs(30);
/// …and 60 s from this one.
const LONG_AFTER: Duration = Duration::from_secs(10 * 60);
const LONG_RETRY: Duration = Duration::from_secs(60);
/// The longest gap while a transfer waits for the device.
pub const WAITING_RETRY: Duration = Duration::from_secs(5);
/// Dials at these times after the network changed (see the top of this file).
pub const NET_BACK: [Duration; 5] = [
    Duration::from_secs(1),
    Duration::from_secs(2),
    Duration::from_secs(4),
    Duration::from_secs(8),
    Duration::from_secs(15),
];
/// With no address to try, "not found" counts as a failed attempt this often.
const LOOK_EVERY: Duration = Duration::from_secs(5);

/// The longest gap between dials for a period this old.
pub fn longest_gap(age: Duration, waiting: bool) -> Duration {
    if waiting {
        WAITING_RETRY
    } else if age >= LONG_AFTER {
        LONG_RETRY
    } else if age >= LATER_AFTER {
        LATER_RETRY
    } else {
        MAX_RETRY
    }
}

/// How long after a dial starts the next one is due: every second at first,
/// then the gap doubles (from `prev`) up to the longest for this age.
///
/// `burst` is how long the one-second stretch lasts (`BURST`; tests shorten
/// it with `Config::reach_burst`).
pub fn gap_after(burst: Duration, age: Duration, prev: Duration, waiting: bool) -> Duration {
    if age < burst { FAST } else { (prev * 2).clamp(FAST * 2, longest_gap(age, waiting)) }
}

#[derive(Debug)]
struct Reach {
    since: Instant,
    since_ms: u64,
    attempts: u32,
    failures: u32,
    last_failure: Option<String>,
    last_look: Option<Instant>,
    next: Instant,
    delay: Duration,
    step: ReachStep,
    /// Details has said "isn't reachable" for this connecting period.
    told: bool,
    /// The network changed at this time, and how many of the dials at
    /// `NET_BACK` have been made since.
    changed: Option<Instant>,
    marks_done: usize,
}

impl Reach {
    fn new(now: Instant) -> Self {
        Self {
            since: now,
            since_ms: now_ms(),
            attempts: 0,
            failures: 0,
            last_failure: None,
            last_look: None,
            next: now,
            delay: Duration::ZERO,
            step: ReachStep::Looking,
            told: false,
            changed: None,
            marks_done: 0,
        }
    }

    /// How many of the `NET_BACK` times have come by.
    fn marks_passed(&self, now: Instant) -> usize {
        self.changed.map_or(0, |at| {
            let since = now.saturating_duration_since(at);
            NET_BACK.iter().filter(|m| since >= **m).count()
        })
    }
}

#[derive(Debug)]
pub(super) struct Reaches {
    map: HashMap<DeviceId, Reach>,
    grace: Duration,
    burst: Duration,
}

impl Reaches {
    pub fn new(grace: Duration) -> Self {
        Self { map: HashMap::new(), grace, burst: BURST }
    }

    /// With a shorter first stretch of one-second dials (tests).
    pub fn with_burst(mut self, burst: Duration) -> Self {
        self.burst = burst;
        self
    }

    fn entry(&mut self, id: &DeviceId, now: Instant) -> &mut Reach {
        self.map.entry(id.clone()).or_insert_with(|| Reach::new(now))
    }

    /// A new connecting period for one device (Connect, a dropped link).
    pub fn start(&mut self, id: &DeviceId, now: Instant) {
        self.map.insert(id.clone(), Reach::new(now));
    }

    /// A new connecting period for every device that isn't connected
    /// (start, wake, a network change, Try again).
    pub fn start_all(&mut self, now: Instant) {
        for r in self.map.values_mut() {
            *r = Reach::new(now);
        }
    }

    /// This computer's network changed or came back: a new period for every
    /// device, with dials at `NET_BACK` after it.
    pub fn network_changed(&mut self, now: Instant) {
        for r in self.map.values_mut() {
            *r = Reach::new(now);
            r.changed = Some(now);
        }
    }

    /// "Try now" for one device: a new period, dialled at once.
    pub fn try_now(&mut self, id: &DeviceId, now: Instant) {
        self.map.insert(id.clone(), Reach::new(now));
    }

    /// Connected: nothing to report until it drops.
    pub fn connected(&mut self, id: &DeviceId) {
        self.map.remove(id);
    }

    pub fn forget(&mut self, id: &DeviceId) {
        self.map.remove(id);
    }

    /// Time to dial again?
    pub fn due(&self, id: &DeviceId, now: Instant) -> bool {
        self.map.get(id).is_none_or(|r| now >= r.next || r.marks_done < r.marks_passed(now))
    }

    /// Is this dial one of those after a network change (so an earlier dial
    /// still waiting doesn't count as being tried)?
    pub fn mark_due(&self, id: &DeviceId, now: Instant) -> bool {
        self.map.get(id).is_some_and(|r| r.marks_done < r.marks_passed(now))
    }

    /// A dial is starting: count it and book the next one. `waiting`: a
    /// transfer is paused waiting for this device (the gaps stay short).
    pub fn dialing(&mut self, id: &DeviceId, now: Instant, step: ReachStep, waiting: bool) {
        let burst = self.burst;
        let r = self.entry(id, now);
        r.attempts += 1;
        r.step = step;
        r.marks_done = r.marks_passed(now);
        r.delay = gap_after(burst, now.duration_since(r.since), r.delay, waiting);
        r.next = now + r.delay;
    }

    /// When the connecting period began (unix ms), to tell one period's
    /// attempts from the next's.
    pub fn period(&self, id: &DeviceId) -> Option<u64> {
        self.map.get(id).map(|r| r.since_ms)
    }

    pub fn failed(&mut self, id: &DeviceId, why: String) {
        let now = Instant::now();
        let r = self.entry(id, now);
        r.failures += 1;
        r.last_failure = Some(why);
    }

    /// No address to try: looking. Counts as a failed attempt now and then,
    /// so a device that's nowhere to be found ends up "isn't reachable" too.
    pub fn looking(&mut self, id: &DeviceId, now: Instant) {
        let r = self.entry(id, now);
        r.step = ReachStep::Looking;
        if r.last_look.is_none_or(|t| now.duration_since(t) >= LOOK_EVERY) {
            r.last_look = Some(now);
            if now.duration_since(r.since) >= LOOK_EVERY {
                r.failures += 1;
                r.last_failure = Some("Not found on this network".into());
            }
        }
    }

    /// Seen on the network just now: dial at the next chance.
    pub fn soon(&mut self, id: &DeviceId, now: Instant) {
        self.entry(id, now).next = now;
    }

    /// Don't dial for a while (it said it disconnected from us).
    pub fn hold(&mut self, id: &DeviceId, now: Instant, wait: Duration) {
        let r = self.entry(id, now);
        r.next = now + wait;
        r.delay = MAX_RETRY;
    }

    /// Devices that just became "isn't reachable", with why: each once per
    /// connecting period, for Details.
    pub fn newly_unreachable(&mut self) -> Vec<(DeviceId, Option<String>)> {
        let grace = self.grace;
        self.map
            .iter_mut()
            .filter(|(_, r)| !r.told && r.since.elapsed() >= grace && r.failures >= MIN_FAILURES)
            .map(|(id, r)| {
                r.told = true;
                (id.clone(), r.last_failure.clone())
            })
            .collect()
    }

    pub fn view(&self, id: &DeviceId) -> Option<ReachView> {
        let r = self.map.get(id)?;
        let unreachable = r.since.elapsed() >= self.grace && r.failures >= MIN_FAILURES;
        Some(ReachView {
            state: if unreachable { ReachState::Unreachable } else { ReachState::Connecting },
            since_ms: r.since_ms,
            attempts: r.attempts,
            last_failure: r.last_failure.clone(),
            next_try_ms: (r.next > Instant::now())
                .then(|| now_ms() + r.next.saturating_duration_since(Instant::now()).as_millis() as u64),
            step: r.step,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id() -> DeviceId {
        DeviceId::random()
    }

    #[test]
    fn dials_every_second_for_the_first_twenty_seconds_then_backs_off() {
        let mut r = Reaches::new(GRACE);
        let d = id();
        let t0 = Instant::now();
        r.start(&d, t0);
        let mut at = t0;
        let mut gaps = Vec::new();
        for _ in 0..26 {
            assert!(r.due(&d, at));
            r.dialing(&d, at, ReachStep::TryingKnown, false);
            let next = r.map[&d].next;
            gaps.push(next.duration_since(at).as_secs());
            at = next;
        }
        assert!(gaps[..20].iter().all(|g| *g == 1), "{gaps:?}");
        assert_eq!(&gaps[20..], [2, 4, 8, 15, 15, 15]);
    }

    #[test]
    fn isnt_reachable_only_after_the_grace_and_two_failures() {
        let mut r = Reaches::new(Duration::from_millis(50));
        let d = id();
        r.start(&d, Instant::now());
        assert_eq!(r.view(&d).unwrap().state, ReachState::Connecting);
        r.failed(&d, "Nothing answered".into());
        r.failed(&d, "Nothing answered".into());
        assert_eq!(r.view(&d).unwrap().state, ReachState::Connecting, "too early");
        std::thread::sleep(Duration::from_millis(60));
        assert_eq!(r.view(&d).unwrap().state, ReachState::Unreachable);
        r.start_all(Instant::now());
        assert_eq!(r.view(&d).unwrap().state, ReachState::Connecting, "a new period starts over");
        assert_eq!(r.view(&d).unwrap().attempts, 0);
    }

    #[test]
    fn a_sighting_dials_at_once_without_starting_over() {
        let mut r = Reaches::new(GRACE);
        let d = id();
        let t0 = Instant::now();
        r.start(&d, t0);
        r.dialing(&d, t0, ReachStep::TryingKnown, false);
        r.failed(&d, "x".into());
        let later = t0 + Duration::from_millis(300);
        assert!(!r.due(&d, later));
        r.soon(&d, later);
        assert!(r.due(&d, later));
        assert_eq!(r.view(&d).unwrap().attempts, 1, "same period");
    }

    /// Every dial of one period, in seconds from its start, as the schedule
    /// books them (each made the moment it is due, none in flight).
    fn dial_times(waiting: bool, until: Duration) -> Vec<u64> {
        let mut r = Reaches::new(GRACE);
        let d = id();
        let t0 = Instant::now();
        r.start(&d, t0);
        let mut at = t0;
        let mut out = Vec::new();
        while at.duration_since(t0) <= until {
            assert!(r.due(&d, at));
            out.push(at.duration_since(t0).as_secs());
            r.dialing(&d, at, ReachStep::TryingKnown, waiting);
            at = r.map[&d].next;
        }
        out
    }

    #[test]
    fn the_schedule_by_age_is_one_second_for_twenty_then_two_four_eight_fifteen() {
        let t = dial_times(false, Duration::from_secs(120));
        assert_eq!(&t[..20], &(0..20).collect::<Vec<u64>>()[..], "every second at first");
        assert_eq!(&t[20..25], [20, 22, 26, 34, 49], "then 2, 4, 8, 15");
        assert_eq!(&t[25..28], [64, 79, 94], "and 15 s on");
    }

    #[test]
    fn the_longest_gap_grows_with_the_age_of_the_period() {
        let age = |s| Duration::from_secs(s);
        assert_eq!(longest_gap(age(30), false), age(15));
        assert_eq!(longest_gap(age(299), false), age(15));
        assert_eq!(longest_gap(age(300), false), age(30));
        assert_eq!(longest_gap(age(599), false), age(30));
        assert_eq!(longest_gap(age(600), false), age(60));
        assert_eq!(longest_gap(age(3600), false), age(60));
        // gaps double on to the new longest: 15 → 30 → 60
        assert_eq!(gap_after(BURST, age(310), age(15), false), age(30));
        assert_eq!(gap_after(BURST, age(700), age(30), false), age(60));
        assert_eq!(gap_after(BURST, age(5000), age(60), false), age(60));
    }

    #[test]
    fn a_transfer_waiting_for_the_device_retries_every_five_seconds_at_most() {
        let t = dial_times(true, Duration::from_secs(70));
        assert_eq!(&t[20..], [20, 22, 26, 31, 36, 41, 46, 51, 56, 61, 66], "2, 4, then 5 s however long it takes");
        let gaps: Vec<u64> = t.windows(2).map(|w| w[1] - w[0]).collect();
        assert!(gaps.iter().all(|g| *g <= 5), "{gaps:?}");
        // Even after ten minutes of waiting
        assert_eq!(longest_gap(Duration::from_secs(3600), true), WAITING_RETRY);
    }

    #[test]
    fn after_the_network_changed_dials_come_due_at_1_2_4_8_and_15_seconds() {
        let mut r = Reaches::new(GRACE);
        let d = id();
        let t0 = Instant::now();
        r.start(&d, t0);
        // Waiting out a long gap…
        r.hold(&d, t0, Duration::from_secs(60));
        assert!(!r.due(&d, t0), "nothing due in the middle of a 60 s gap");
        // …until the network comes back.
        r.network_changed(t0);
        assert!(r.due(&d, t0), "a new period dials at once");
        r.dialing(&d, t0, ReachStep::TryingKnown, false);
        let ms = Duration::from_millis;
        let mut marks = Vec::new();
        let mut at = t0;
        while at.duration_since(t0) < Duration::from_secs(20) {
            at += ms(100);
            if r.mark_due(&d, at) {
                marks.push(at.duration_since(t0).as_millis());
                r.dialing(&d, at, ReachStep::TryingKnown, false);
            }
        }
        assert_eq!(marks, [1000, 2000, 4000, 8000, 15000]);
        assert!(!r.mark_due(&d, at + Duration::from_secs(60)), "five and no more");
    }

    #[test]
    fn a_network_change_starts_every_device_over_but_try_now_only_one() {
        let mut r = Reaches::new(GRACE);
        let (a, b) = (id(), id());
        let t0 = Instant::now();
        r.start(&a, t0);
        r.start(&b, t0);
        r.dialing(&a, t0, ReachStep::TryingKnown, false);
        r.dialing(&b, t0, ReachStep::TryingKnown, false);
        let later = t0 + Duration::from_millis(300);
        r.try_now(&a, later);
        assert!(r.due(&a, later) && !r.due(&b, later));
        assert_eq!(r.view(&a).unwrap().attempts, 0, "a new period");
        assert_eq!(r.view(&b).unwrap().attempts, 1);
    }
}
