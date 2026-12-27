//! What the window says about a paired computer that isn't connected
//! (Mission 04 §1.1): "Connecting to …", then "isn't reachable".
//!
//! A *connecting period* starts when the app starts, wakes, moves networks,
//! on Try again or Connect, and when a link drops. It ends when the device is
//! connected. The UI shows "Connecting to …" until the period is older than
//! the grace **and** at least `MIN_FAILURES` real attempts failed; only then
//! "isn't reachable". It never decides this from timers of its own.
//!
//! When it's tried is decided in `effort`.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::events::{ReachState, ReachStep, ReachView, WhyAway};
use crate::model::DeviceId;
use crate::util::now_ms;

/// "Isn't reachable" no sooner than this after a period starts (the default
/// of `Config::reach_grace`): when a transfer that waits for it comes to rest,
/// too (Mission 12 §5), and the window's own limit (`buildWorld.ts`).
pub const GRACE: Duration = Duration::from_secs(10);
/// …and only after this many attempts failed.
pub const MIN_FAILURES: u32 = 2;
/// With no address to try, "not found" counts as a failed attempt this often.
const LOOK_EVERY: Duration = Duration::from_secs(5);

#[derive(Debug)]
struct Reach {
    since: Instant,
    since_ms: u64,
    attempts: u32,
    failures: u32,
    last_failure: Option<String>,
    last_look: Option<Instant>,
    step: ReachStep,
    /// Details has said "isn't reachable" for this connecting period.
    told: bool,
    /// It said goodbye: not reachable, without waiting to find out.
    gone: bool,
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
            step: ReachStep::Looking,
            told: false,
            gone: false,
        }
    }
}

#[derive(Debug)]
pub(super) struct Reaches {
    map: HashMap<DeviceId, Reach>,
    grace: Duration,
}

impl Reaches {
    pub fn new(grace: Duration) -> Self {
        Self { map: HashMap::new(), grace }
    }

    fn entry(&mut self, id: &DeviceId, now: Instant) -> &mut Reach {
        self.map.entry(id.clone()).or_insert_with(|| Reach::new(now))
    }

    /// A new connecting period for one device (Connect, a dropped link).
    pub fn start(&mut self, id: &DeviceId, now: Instant) {
        self.map.insert(id.clone(), Reach::new(now));
    }

    /// A new connecting period for every device that isn't connected
    /// (wake, a network change, Try again).
    pub fn start_all(&mut self, now: Instant) {
        for r in self.map.values_mut() {
            *r = Reach::new(now);
        }
    }

    /// Connected: nothing to report until it drops.
    pub fn connected(&mut self, id: &DeviceId) {
        self.map.remove(id);
    }

    /// Its last word was that it's going (asleep, or closed there).
    pub fn gone(&mut self, id: &DeviceId) {
        let r = self.entry(id, Instant::now());
        (r.gone, r.told) = (true, true);
    }

    pub fn forget(&mut self, id: &DeviceId) {
        self.map.remove(id);
    }

    /// A round of tries is starting.
    pub fn dialing(&mut self, id: &DeviceId, now: Instant, step: ReachStep) {
        let r = self.entry(id, now);
        r.attempts += 1;
        r.step = step;
    }

    /// When the connecting period began (unix ms), to tell one period's
    /// attempts from the next's.
    pub fn period(&self, id: &DeviceId) -> Option<u64> {
        self.map.get(id).map(|r| r.since_ms)
    }

    pub fn failed(&mut self, id: &DeviceId, why: String) {
        let r = self.entry(id, Instant::now());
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

    /// The window shows it as away by now, and not that it's connecting.
    pub fn is_unreachable(&self, id: &DeviceId) -> bool {
        self.map.get(id).is_some_and(|r| r.gone || (r.since.elapsed() >= self.grace && r.failures >= MIN_FAILURES))
    }

    /// `next`: when it's tried next (`effort`).
    pub fn view(&self, id: &DeviceId, next: Option<Instant>) -> Option<ReachView> {
        let r = self.map.get(id)?;
        let unreachable = self.is_unreachable(id);
        Some(ReachView {
            state: if unreachable { ReachState::Unreachable } else { ReachState::Connecting },
            why: WhyAway::NotFound, // (`Node::why_away` knows better)
            since_ms: r.since_ms,
            attempts: r.attempts,
            last_failure: r.last_failure.clone(),
            next_try_ms: next
                .and_then(|t| t.checked_duration_since(Instant::now()))
                .map(|left| now_ms() + left.as_millis() as u64),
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
    fn isnt_reachable_only_after_the_grace_and_two_failures() {
        let mut r = Reaches::new(Duration::from_millis(50));
        let d = id();
        r.start(&d, Instant::now());
        assert_eq!(r.view(&d, None).unwrap().state, ReachState::Connecting);
        r.failed(&d, "Nothing answered".into());
        r.failed(&d, "Nothing answered".into());
        assert_eq!(r.view(&d, None).unwrap().state, ReachState::Connecting, "too early");
        std::thread::sleep(Duration::from_millis(60));
        assert_eq!(r.view(&d, None).unwrap().state, ReachState::Unreachable);
        r.start_all(Instant::now());
        assert_eq!(r.view(&d, None).unwrap().state, ReachState::Connecting, "a new period starts over");
        assert_eq!(r.view(&d, None).unwrap().attempts, 0);
    }

    #[test]
    fn it_says_when_the_next_try_is_only_while_thats_ahead() {
        let mut r = Reaches::new(GRACE);
        let (d, now) = (id(), Instant::now());
        r.start(&d, now);
        r.dialing(&d, now, ReachStep::TryingKnown);
        let ahead = r.view(&d, Some(now + Duration::from_secs(5))).unwrap();
        assert_eq!(ahead.attempts, 1);
        assert!(ahead.next_try_ms.is_some_and(|t| t.abs_diff(now_ms() + 5000) < 100), "{ahead:?}");
        assert_eq!(r.view(&d, Some(now - Duration::from_secs(1))).unwrap().next_try_ms, None);
        assert_eq!(r.view(&d, None).unwrap().next_try_ms, None);
    }

    #[test]
    fn nowhere_to_be_found_counts_as_failed_every_five_seconds() {
        let mut r = Reaches::new(Duration::ZERO);
        let (d, t0) = (id(), Instant::now());
        r.start(&d, t0);
        for s in 0..=9 {
            r.looking(&d, t0 + Duration::from_secs(s));
        }
        assert_eq!(r.view(&d, None).unwrap().state, ReachState::Connecting, "once so far");
        r.looking(&d, t0 + Duration::from_secs(10));
        let v = r.view(&d, None).unwrap();
        assert_eq!((v.state, v.last_failure.as_deref()), (ReachState::Unreachable, Some("Not found on this network")));
    }
}
