//! What the technical log says about dials to paired devices (Mission 10 §1.5).
//!
//! Before: nothing per attempt, and of a failed dial only the last address's
//! error reached the window. A long outage couldn't be read afterwards: which
//! addresses were tried, and why each failed.
//!
//! Now a dial's result gets one short line naming every address tried and
//! why each failed. A long outage mustn't flood the 500-line log, so a line
//! is written for the first attempt of a connecting period, whenever the
//! reasons change, and otherwise once every 30 s.
//!
//! That still was half of the log of 22 Dec (Mission 11 §12.7: 3,019 lines
//! for less than a day, 1,800 of them about two computers that weren't there).
//! So a computer that's been away for `LONG_GONE` gets one line an hour,
//! whatever wakes, networks and reasons come and go, and it says how many
//! tries it stands for.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::time::{Duration, Instant};

use crate::model::DeviceId;

/// With nothing new to say, a line this often.
pub const EVERY: Duration = Duration::from_secs(30);
/// Away for longer than this…
pub const LONG_GONE: Duration = Duration::from_secs(600);
/// …a line this often.
const SELDOM: Duration = Duration::from_secs(3600);
/// Addresses named in a line; the rest are counted.
const NAMED: usize = 4;

#[derive(Debug)]
struct Said {
    /// The first failure since it was last connected.
    since: Instant,
    period: u64,
    reasons: String,
    at: Instant,
    /// Tries since that line.
    more: u32,
}

#[derive(Debug, Default)]
pub(super) struct AttemptLog {
    said: HashMap<DeviceId, Said>,
}

impl AttemptLog {
    /// Is a result worth a line, and if so, how many tries went without one
    /// since the last? `period`: which connecting period (its start time);
    /// `reasons`: why the attempt failed, as words without addresses, so the
    /// same trouble reads the same each time.
    pub fn worth(&mut self, device: &DeviceId, period: u64, reasons: &str, now: Instant) -> Option<u32> {
        let new = || Said { since: now, period, reasons: reasons.to_owned(), at: now, more: 0 };
        let Some(s) = self.said.get_mut(device) else {
            self.said.insert(device.clone(), new());
            return Some(0);
        };
        let ago = now.duration_since(s.at);
        let quiet = if now.duration_since(s.since) >= LONG_GONE {
            ago < SELDOM
        } else {
            s.period == period && s.reasons == reasons && ago < EVERY
        };
        if quiet {
            s.more += 1;
            return None;
        }
        let more = s.more;
        *s = Said { since: s.since, ..new() };
        Some(more)
    }

    /// Has it been away for long? Then what's said about it is only repeats.
    pub fn long_gone(&self, device: &DeviceId, now: Instant) -> bool {
        self.said.get(device).is_some_and(|s| now.duration_since(s.since) >= LONG_GONE)
    }

    /// Connected: the next outage starts over with a line.
    pub fn forget(&mut self, device: &DeviceId) {
        self.said.remove(device);
    }
}

/// Lines that would say the same over and over (another version knocking every
/// few minutes, an address found again): each at most once an hour.
#[derive(Debug, Default)]
pub(super) struct Hourly {
    said: HashMap<String, Instant>,
}

impl Hourly {
    pub fn worth(&mut self, line: &str, now: Instant) -> bool {
        self.said.retain(|_, at| now.duration_since(*at) < SELDOM);
        if self.said.contains_key(line) || self.said.len() >= 512 {
            return false;
        }
        self.said.insert(line.to_owned(), now);
        true
    }
}

/// "192.168.1.5:47920 no answer, [fe80::1%5]:47920 refused (+2 more)"
pub fn describe(tried: &[(SocketAddr, String)]) -> String {
    let mut out: Vec<String> = tried.iter().take(NAMED).map(|(a, why)| format!("{a} {why}")).collect();
    if tried.len() > NAMED {
        out.push(format!("+{} more", tried.len() - NAMED));
    }
    out.join(", ")
}

/// The reasons alone, sorted and without repeats: "no answer, refused".
pub fn reasons(tried: &[(SocketAddr, String)]) -> String {
    let mut why: Vec<&str> = tried.iter().map(|(_, w)| w.as_str()).collect();
    why.sort_unstable();
    why.dedup();
    why.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tried(list: &[(&str, &str)]) -> Vec<(SocketAddr, String)> {
        list.iter().map(|(a, w)| (a.parse().unwrap(), (*w).to_owned())).collect()
    }

    #[test]
    fn the_first_attempt_of_a_period_is_said_and_the_same_trouble_is_not_said_again() {
        let (mut log, d) = (AttemptLog::default(), DeviceId::random());
        let t0 = Instant::now();
        assert!(log.worth(&d, 1, "no answer", t0).is_some(), "the first of the period");
        for secs in 1..30 {
            assert!(log.worth(&d, 1, "no answer", t0 + Duration::from_secs(secs)).is_none(), "{secs} s");
        }
    }

    #[test]
    fn a_change_of_reason_and_a_new_period_are_said_at_once() {
        let (mut log, d) = (AttemptLog::default(), DeviceId::random());
        let t0 = Instant::now();
        assert!(log.worth(&d, 1, "no answer", t0).is_some());
        assert!(log.worth(&d, 1, "refused", t0 + Duration::from_secs(1)).is_some(), "the reason changed");
        assert!(log.worth(&d, 1, "refused", t0 + Duration::from_secs(2)).is_none());
        assert_eq!(log.worth(&d, 2, "refused", t0 + Duration::from_secs(3)), Some(1), "a new period");
    }

    #[test]
    fn a_long_outage_gets_a_line_every_thirty_seconds() {
        let (mut log, d) = (AttemptLog::default(), DeviceId::random());
        let t0 = Instant::now();
        let said: Vec<u64> =
            (0..=125u64).filter(|s| log.worth(&d, 1, "no answer", t0 + Duration::from_secs(*s)).is_some()).collect();
        assert_eq!(said, [0, 30, 60, 90, 120], "five lines in two minutes of dialling every second");
    }

    /// The Mac's log of 22 Dec: awake every few minutes all evening, each time a new connecting
    /// period with two tries, and the reasons changing with the network's mood.
    #[test]
    fn a_computer_thats_long_gone_gets_a_line_an_hour_whatever_happens() {
        let (mut log, d) = (AttemptLog::default(), DeviceId::random());
        let t0 = Instant::now();
        let mut lines = Vec::new();
        for wake in 0..160u64 {
            for (n, why) in ["no route", "no answer"].iter().enumerate() {
                let at = Duration::from_secs(wake * 180 + n as u64 * 4);
                if let Some(more) = log.worth(&d, wake, why, t0 + at) {
                    lines.push((at.as_secs(), more));
                }
            }
        }
        let later = lines.iter().filter(|(at, _)| *at >= LONG_GONE.as_secs()).count();
        assert!((7..=8).contains(&later), "8 hours: {lines:?}");
        assert!(lines.len() <= 16, "{lines:?}");
        assert!(lines.last().unwrap().1 > 30, "the line says how many tries it stands for");
        assert!(log.long_gone(&d, t0 + Duration::from_secs(28_000)));
        // It was there again: the next time is a new story
        log.forget(&d);
        assert_eq!(log.worth(&d, 200, "no answer", t0 + Duration::from_secs(29_000)), Some(0));
        assert!(!log.long_gone(&d, t0 + Duration::from_secs(29_001)));
    }

    #[test]
    fn the_same_line_comes_once_an_hour() {
        let (mut log, t0) = (Hourly::default(), Instant::now());
        assert!(log.worth("a", t0) && log.worth("b", t0));
        assert!(!log.worth("a", t0 + Duration::from_secs(3599)));
        assert!(log.worth("a", t0 + Duration::from_secs(3600)));
        for n in 0..2000 {
            log.worth(&n.to_string(), t0 + Duration::from_secs(3600));
        }
        assert!(log.said.len() <= 512, "it never grows without end");
    }

    #[test]
    fn devices_are_kept_apart_and_connecting_starts_over() {
        let (mut log, a, b) = (AttemptLog::default(), DeviceId::random(), DeviceId::random());
        let t0 = Instant::now();
        assert!(log.worth(&a, 1, "no answer", t0).is_some());
        assert!(log.worth(&b, 1, "no answer", t0).is_some());
        assert!(log.worth(&a, 1, "no answer", t0 + Duration::from_secs(1)).is_none());
        log.forget(&a);
        assert!(log.worth(&a, 1, "no answer", t0 + Duration::from_secs(2)).is_some());
    }

    #[test]
    fn lines_name_a_few_addresses_and_count_the_rest() {
        let t = tried(&[
            ("192.168.1.5:47920", "no answer"),
            ("[fe80::1%5]:47920", "refused"),
            ("10.0.0.2:47920", "no answer"),
            ("10.0.0.3:47920", "no answer"),
            ("10.0.0.4:47920", "no answer"),
            ("10.0.0.5:47920", "no answer"),
        ]);
        assert_eq!(
            describe(&t),
            "192.168.1.5:47920 no answer, [fe80::1%5]:47920 refused, 10.0.0.2:47920 no answer, 10.0.0.3:47920 no answer, +2 more"
        );
        assert_eq!(reasons(&t), "no answer, refused");
        assert!(describe(&t).len() < 200);
    }
}
