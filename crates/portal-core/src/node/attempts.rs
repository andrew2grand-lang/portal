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

use std::collections::HashMap;
use std::net::SocketAddr;
use std::time::{Duration, Instant};

use crate::model::DeviceId;

/// With nothing new to say, a line this often.
pub const EVERY: Duration = Duration::from_secs(30);
/// Addresses named in a line; the rest are counted.
const NAMED: usize = 4;

#[derive(Debug)]
struct Said {
    period: u64,
    reasons: String,
    at: Instant,
}

#[derive(Debug, Default)]
pub(super) struct AttemptLog {
    said: HashMap<DeviceId, Said>,
}

impl AttemptLog {
    /// Is a result worth a line? `period`: which connecting period (its start
    /// time); `reasons`: why the attempt failed, as words without addresses,
    /// so the same trouble reads the same each time.
    pub fn worth(&mut self, device: &DeviceId, period: u64, reasons: &str, now: Instant) -> bool {
        let same = self
            .said
            .get(device)
            .is_some_and(|s| s.period == period && s.reasons == reasons && now.duration_since(s.at) < EVERY);
        if !same {
            self.said.insert(device.clone(), Said { period, reasons: reasons.to_owned(), at: now });
        }
        !same
    }

    /// Connected: the next outage starts over with a line.
    pub fn forget(&mut self, device: &DeviceId) {
        self.said.remove(device);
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
        assert!(log.worth(&d, 1, "no answer", t0), "the first of the period");
        for secs in 1..30 {
            assert!(!log.worth(&d, 1, "no answer", t0 + Duration::from_secs(secs)), "{secs} s");
        }
    }

    #[test]
    fn a_change_of_reason_and_a_new_period_are_said_at_once() {
        let (mut log, d) = (AttemptLog::default(), DeviceId::random());
        let t0 = Instant::now();
        assert!(log.worth(&d, 1, "no answer", t0));
        assert!(log.worth(&d, 1, "refused", t0 + Duration::from_secs(1)), "the reason changed");
        assert!(!log.worth(&d, 1, "refused", t0 + Duration::from_secs(2)));
        assert!(log.worth(&d, 2, "refused", t0 + Duration::from_secs(3)), "a new period");
    }

    #[test]
    fn a_long_outage_gets_a_line_every_thirty_seconds() {
        let (mut log, d) = (AttemptLog::default(), DeviceId::random());
        let t0 = Instant::now();
        let said: Vec<u64> =
            (0..=125u64).filter(|s| log.worth(&d, 1, "no answer", t0 + Duration::from_secs(*s))).collect();
        assert_eq!(said, [0, 30, 60, 90, 120], "five lines in two minutes of dialling every second");
    }

    #[test]
    fn devices_are_kept_apart_and_connecting_starts_over() {
        let (mut log, a, b) = (AttemptLog::default(), DeviceId::random(), DeviceId::random());
        let t0 = Instant::now();
        assert!(log.worth(&a, 1, "no answer", t0));
        assert!(log.worth(&b, 1, "no answer", t0));
        assert!(!log.worth(&a, 1, "no answer", t0 + Duration::from_secs(1)));
        log.forget(&a);
        assert!(log.worth(&a, 1, "no answer", t0 + Duration::from_secs(2)));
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
