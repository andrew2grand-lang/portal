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
//!
//! All of it by the clock on the wall. The other one stands still while a Mac
//! sleeps: with its lid shut it was awake for half a minute every three, "ten
//! minutes" were an hour and an hour was six, and half of its log were tries
//! again (26 Dec, Mission 12 §42).

use std::collections::HashMap;
use std::net::SocketAddr;
use std::time::{Duration, SystemTime};

use crate::model::DeviceId;

/// With nothing new to say, a line this often.
pub const EVERY: Duration = Duration::from_secs(30);
/// Away for longer than this…
pub const LONG_GONE: Duration = Duration::from_secs(600);
/// …a line this often.
const SELDOM: Duration = Duration::from_secs(3600);
/// Addresses named in a line; the rest are counted.
const NAMED: usize = 4;

/// (Nothing, if the clock was put back.)
fn from(then: SystemTime, now: SystemTime) -> Duration {
    now.duration_since(then).unwrap_or_default()
}

#[derive(Debug)]
struct Said {
    /// The first failure since it was last connected.
    since: SystemTime,
    period: u64,
    reasons: String,
    at: SystemTime,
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
    pub fn worth(&mut self, device: &DeviceId, period: u64, reasons: &str, now: SystemTime) -> Option<u32> {
        let new = || Said { since: now, period, reasons: reasons.to_owned(), at: now, more: 0 };
        let Some(s) = self.said.get_mut(device) else {
            self.said.insert(device.clone(), new());
            return Some(0);
        };
        let ago = from(s.at, now);
        let quiet = if from(s.since, now) >= LONG_GONE {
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
    pub fn long_gone(&self, device: &DeviceId, now: SystemTime) -> bool {
        self.said.get(device).is_some_and(|s| from(s.since, now) >= LONG_GONE)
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
    said: HashMap<String, SystemTime>,
}

impl Hourly {
    pub fn worth(&mut self, line: &str, now: SystemTime) -> bool {
        self.said.retain(|_, at| from(*at, now) < SELDOM);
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
        let t0 = SystemTime::now();
        assert!(log.worth(&d, 1, "no answer", t0).is_some(), "the first of the period");
        for secs in 1..30 {
            assert!(log.worth(&d, 1, "no answer", t0 + Duration::from_secs(secs)).is_none(), "{secs} s");
        }
    }

    #[test]
    fn a_change_of_reason_and_a_new_period_are_said_at_once() {
        let (mut log, d) = (AttemptLog::default(), DeviceId::random());
        let t0 = SystemTime::now();
        assert!(log.worth(&d, 1, "no answer", t0).is_some());
        assert!(log.worth(&d, 1, "refused", t0 + Duration::from_secs(1)).is_some(), "the reason changed");
        assert!(log.worth(&d, 1, "refused", t0 + Duration::from_secs(2)).is_none());
        assert_eq!(log.worth(&d, 2, "refused", t0 + Duration::from_secs(3)), Some(1), "a new period");
    }

    #[test]
    fn a_long_outage_gets_a_line_every_thirty_seconds() {
        let (mut log, d) = (AttemptLog::default(), DeviceId::random());
        let t0 = SystemTime::now();
        let said: Vec<u64> =
            (0..=125u64).filter(|s| log.worth(&d, 1, "no answer", t0 + Duration::from_secs(*s)).is_some()).collect();
        assert_eq!(said, [0, 30, 60, 90, 120], "five lines in two minutes of dialling every second");
    }

    /// The Mac's log of 22 Dec: awake every few minutes all evening, each time a new connecting
    /// period with two tries, and the reasons changing with the network's mood.
    #[test]
    fn a_computer_thats_long_gone_gets_a_line_an_hour_whatever_happens() {
        let (mut log, d) = (AttemptLog::default(), DeviceId::random());
        let t0 = SystemTime::now();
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

    /// A day like the owner's 26 December: one computer away for 20 hours and this one half awake every
    /// three minutes, the same error 300 times in ten minutes (five times that day), 1,200 files, and what else
    /// there is to say: 21 KB an hour for ten hours, as in the busiest log of that day (measured, without the
    /// repeats), and a third of it for the rest. The technical log carries half a megabyte.
    #[test]
    fn a_whole_day_fits_into_one_log_and_what_happened_once_is_still_there() {
        const ONE_LOG: usize = 512 * 1024;
        let log = crate::calm::tests::Log::new();
        let (mut attempts, mut hourly, d) = (AttemptLog::default(), Hourly::default(), DeviceId::random());
        let addrs = ["192.168.1.10:47920", "[fe80::9:9:9:9%5]:47920", "[fd00:1:2:3:4:5:6:7]:47920"];
        let now = || *log.now.lock().unwrap();
        log.say(" INFO portal: start Ithmo started as MacBook Pro (port 47920, protocol 6, version 0.6.0-beta.5)");
        let mut told = 0;
        for minute in 0..24 * 60u64 {
            // Away: tried in every wake, as beta.5 did
            if minute < 20 * 60 && minute % 3 == 0 {
                for (n, why) in ["no route (65)", "host is down (64)", "no answer", "no answer"].iter().enumerate() {
                    let failed: Vec<_> = addrs.map(|a| (a.parse().unwrap(), (*why).to_owned())).to_vec();
                    if let Some(more) = attempts.worth(&d, minute, &reasons(&failed), now()) {
                        told += 1;
                        let more =
                            if more > 0 { format!("; {more} more tries since the last line") } else { String::new() };
                        log.say(&format!(" INFO portal: link dial Desk PC: no link ({}){more}", describe(&failed)));
                    }
                    log.pass(Duration::from_secs(1 + n as u64));
                }
                if !attempts.long_gone(&d, now()) || hourly.worth("away", now()) {
                    log.say(" INFO portal: link Desk PC isn’t reachable; trying again by itself (No answer)");
                }
            }
            if minute % 288 == 100 {
                for _ in 0..300 {
                    log.say("ERROR tauri_runtime_wry: WebView2 error: WindowsError(Error { code: HRESULT(0x8007139F), message: \"The group or resource is not in the correct state to perform the requested operation.\" })");
                    log.pass(Duration::from_millis(1900));
                }
            }
            if minute == 700 {
                for n in 0..1200 {
                    log.say(&format!(
                        " INFO portal: rename Renamed a:{n}.jpg to a_{n}.jpg (names can’t have a colon here)"
                    ));
                }
            }
            for n in 0..(if (480..1080).contains(&minute) { 3 } else { 1 }) {
                log.say(&format!(
                    " INFO portal: clipboard Clipboard sent to Desk PC, copy {minute}.{n} (text, rich text, {} KB)",
                    minute + n
                ));
            }
            // Connections come and go in the middle of the day, and each is written
            if minute % 12 == 5 {
                log.say(" INFO portal: link Connected to Desk PC over Wi-Fi (192.168.1.10:47920, dialled, same clock)");
                log.say(" INFO portal: link The connection to Desk PC closed (the other side closed the connection)");
            }
            log.pass(Duration::from_secs(50));
        }
        log.end();
        let (text, raw) = (log.text(), *log.raw.lock().unwrap());
        eprintln!("a day: {} KB in the log, {} KB said", text.len() / 1024, raw / 1024);
        assert!(text.len() < ONE_LOG, "{} KB: a day doesn’t fit", text.len() / 1024);
        assert!(text.contains("start Ithmo started as MacBook Pro"), "what happened once");
        assert_eq!(text.matches("Connected to Desk PC").count(), 120, "and what happened again and again, each time");
        assert!(text.contains("the same 299 more times over 9 min 28 s"), "and how often what happened often did");
        assert!((21..=45).contains(&told), "20 hours away: {told} lines about the tries");
    }

    #[test]
    fn the_same_line_comes_once_an_hour() {
        let (mut log, t0) = (Hourly::default(), SystemTime::now());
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
        let t0 = SystemTime::now();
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
