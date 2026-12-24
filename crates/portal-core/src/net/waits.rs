//! How long a link may be quiet before that means something (Mission 11 §2.5,
//! §2.8).
//!
//! Each side pings, and answers the other's pings, so something arrives at
//! least every half second while something is under way (`Inner::ping_every`).
//! With nothing under way it's the answers to the odd question that are timed.
//! On a good network hardly anything comes later than that, and two seconds of
//! nothing are an outage. On a poor one they aren't:
//!
//! - **It's far away.** A lost packet costs a round trip, one that's lost
//!   twice three. The round trip is known from the first ping.
//! - **It's often late** (a Wi-Fi that's scanning, or full). That is learned
//!   from what's *usual*: the fifth longest delay of the last half minute. A
//!   few hiccups change nothing. Nor does an outage: it says nothing about the
//!   network that comes back.
//!
//! (Measured on 1 Mbit/s with a 0.6 s round trip and 2 % loss, for five
//! minutes: ten delays of over 0.2 s in every half minute, a wait of 1.8 s now
//! and then, and one of 2.1 s.)

use std::collections::VecDeque;
use std::time::Duration;

use super::link::{QUIET, QUIET_MOST};

/// Later than this is late.
const LATE: Duration = Duration::from_millis(200);
const WINDOW: Duration = Duration::from_secs(30);
/// Of the delays in the window, the one that says what's usual.
const NTH: usize = 5;
/// Where this is usual, one over the limit isn't an outage either.
const SLOW: Duration = Duration::from_millis(500);
/// No more than this many are kept.
const MOST: usize = 64;

/// Is something that arrives `gap` after the last thing late, where one is
/// expected every `every`?
pub fn is_late(gap: Duration, every: Duration) -> bool {
    gap >= every + LATE
}

#[derive(Debug, Default)]
pub struct Waits {
    /// When (since any fixed moment) something was late, and by how much.
    late: VecDeque<(Duration, Duration)>,
    /// The shortest round trip seen: the way there and back, without what
    /// waited in line before it.
    trip: Option<Duration>,
}

impl Waits {
    /// Something arrived at `now`, `gap` after the last thing.
    pub fn note(&mut self, now: Duration, gap: Duration, every: Duration) {
        if !is_late(gap, every) {
            return;
        }
        let limit = self.limit(now);
        let late = if gap <= limit {
            gap - every
        } else if self.usual(now) >= SLOW {
            limit.saturating_sub(every)
        } else {
            return; // an outage
        };
        self.late.retain(|(at, _)| now.saturating_sub(*at) < WINDOW);
        if self.late.len() == MOST {
            self.late.pop_front();
        }
        self.late.push_back((now, late));
    }

    /// A ping was answered after this long.
    pub fn round_trip(&mut self, took: Duration) {
        self.trip = Some(self.trip.map_or(took, |t| t.min(took)));
    }

    /// How late things usually are.
    fn usual(&self, now: Duration) -> Duration {
        let mut late: Vec<Duration> =
            self.late.iter().filter(|(at, _)| now.saturating_sub(*at) < WINDOW).map(|(_, late)| *late).collect();
        late.sort_unstable();
        late.len().checked_sub(NTH).map_or(Duration::ZERO, |n| late[n])
    }

    /// What to allow on top of what's expected here.
    pub fn slack(&self, now: Duration) -> Duration {
        self.usual(now).max(self.trip.unwrap_or_default())
    }

    /// How long the link may be quiet before it's worth a second try beside it.
    pub fn limit(&self, now: Duration) -> Duration {
        (QUIET + self.slack(now) * 3).min(QUIET_MOST)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    const BUSY: Duration = ms(500);

    /// A link where these gaps follow each other (ms).
    fn after(gaps: &[u64]) -> (Waits, Duration) {
        let (mut waits, mut now) = (Waits::default(), Duration::ZERO);
        waits.round_trip(ms(3));
        for gap in gaps {
            now += ms(*gap);
            waits.note(now, ms(*gap), BUSY);
        }
        (waits, now)
    }

    fn limit(gaps: &[u64]) -> Duration {
        let (waits, now) = after(gaps);
        waits.limit(now)
    }

    /// Two seconds, give or take a round trip.
    fn two_seconds(limit: Duration) -> bool {
        limit >= QUIET && limit < ms(2100)
    }

    #[test]
    fn on_a_good_network_two_seconds_of_quiet_are_noticed() {
        assert!(two_seconds(limit(&[500; 100])));
        assert!(two_seconds(limit(&[3; 500])), "data that streams in");
        assert!(two_seconds(limit(&[640; 100])), "timers are never exact");
    }

    #[test]
    fn a_few_hiccups_change_nothing() {
        // What one 1.8 s stall did until now: the next outage took 2.7 s to notice
        assert!(two_seconds(limit(&[500, 500, 1900, 500, 500, 1700, 500, 1900, 500, 1100])));
        // …but five in half a minute say what kind of network it is
        assert!(limit(&[500, 1900, 500, 1700, 500, 1600, 500, 1500, 1600]) > ms(4500));
    }

    #[test]
    fn neither_do_outages_however_many() {
        // Ten cuts in a minute (Mission 11 §2.9, case 2): 1, 3, 2, 4 s…
        let mut gaps = Vec::new();
        for cut in [1000, 3000, 2000, 4000, 1000, 3000, 2000, 4000, 1000, 3000] {
            gaps.extend([500; 6]);
            gaps.push(cut + 200);
        }
        for n in 1..=gaps.len() {
            assert!(two_seconds(limit(&gaps[..n])), "after {n}");
        }
    }

    #[test]
    fn far_away_it_allows_for_a_packet_thats_lost_twice_from_the_first_ping_on() {
        let mut waits = Waits::default();
        waits.round_trip(ms(610));
        // Three round trips after the last thing that came, and a ping's turn
        assert!(waits.limit(ms(1000)) > ms(610 * 3 + 500 + 1000));
        assert!(waits.limit(ms(1000)) < ms(4000));
        // Under load a ping waits behind the file: that isn't the distance
        waits.round_trip(ms(2900));
        assert!(waits.limit(ms(1000)) < ms(4000));
    }

    #[test]
    fn on_a_poor_network_the_odd_very_long_wait_is_nothing() {
        // Measured (see the module notes): the long ones of half a minute
        let mut usual = Vec::new();
        for late in [1125, 1205, 920, 1275, 700, 1260, 850, 1100, 1205, 760] {
            usual.extend([500; 4]);
            usual.push(late);
        }
        let after_a_while = limit(&usual);
        assert!(after_a_while > ms(3500) && after_a_while < ms(5000), "{after_a_while:?}");
        // It gets worse: that's learned too, but only so far
        usual.extend([2700; 11]);
        assert_eq!(limit(&usual), QUIET_MOST);
    }

    #[test]
    fn half_a_minute_later_its_forgotten() {
        let (waits, now) = after(&[1200; 10]);
        assert!(waits.limit(now) > ms(4000));
        assert!(two_seconds(waits.limit(now + WINDOW)));
    }

    #[test]
    fn on_an_idle_link_an_answer_every_ten_seconds_isnt_late_when_it_comes_at_once() {
        let (mut waits, mut now) = (Waits::default(), Duration::ZERO);
        for _ in 0..60 {
            now += ms(10_000);
            waits.note(now, ms(40), Duration::ZERO);
        }
        assert_eq!(waits.limit(now), QUIET);
    }
}
