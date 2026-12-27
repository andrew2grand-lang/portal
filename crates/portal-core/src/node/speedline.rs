//! The "speed …: X MB/s over the last 10 s" line of the technical log
//! (Mission 08 §1.4), for each transfer that moves.
//!
//! Mission 10 §1.8: after a resume the first line read "0.0 MB/s over the
//! last 10 s". The mark it measured from was left over from before the pause
//! (minutes old), and the bytes the receiver already had were counted as if
//! they had just arrived. A line now measures only bytes that moved since the
//! transfer (re)started, and says nothing while none have: "Nothing has moved"
//! already tells that story.
//!
//! Mission 12 §43: a 10 GB send went at 3 MB/s for its first minute and at 20
//! half a minute later, and nothing said why. So the log also has what the
//! network card says of its connection when a run begins, and each time the
//! speed has doubled or halved ([`Pace`]).

use std::time::{Duration, Instant};

/// A line this often while bytes move.
pub const EVERY: Duration = Duration::from_secs(10);

/// The speed now is that of the last so many seconds…
const OVER: Duration = Duration::from_secs(3);
/// …and one that has changed has to stay there for as long: two times slower for
/// a moment is what Wi-Fi does all day.
const STAYS: Duration = Duration::from_secs(2);

/// Notices when a transfer has become twice as fast, or half as fast.
#[derive(Debug, Default)]
pub struct Pace {
    /// Of the last seconds: when, and how many bytes there were.
    last: std::collections::VecDeque<(Instant, u64)>,
    /// The speed that was written down last, in MB/s.
    said: Option<f64>,
    /// It's been twice or half that since.
    since: Option<Instant>,
}

impl Pace {
    pub fn restart(&mut self) {
        *self = Self::default();
    }

    /// Bytes moved so far, now. When it has doubled or halved: from, to.
    pub fn sample(&mut self, now: Instant, bytes: u64) -> Option<(f64, f64)> {
        if crate::was("43") {
            return None;
        }
        self.last.push_back((now, bytes));
        while self.last.get(1).is_some_and(|(at, _)| now.duration_since(*at) >= OVER) {
            self.last.pop_front();
        }
        let (at, was) = *self.last.front()?;
        let over = now.duration_since(at);
        if over < OVER {
            return None;
        }
        let speed = bytes.saturating_sub(was) as f64 / over.as_secs_f64() / 1e6;
        let Some(said) = self.said else {
            self.said = (speed > 0.0).then_some(speed);
            return None;
        };
        // (standing still is said elsewhere: "nothing has moved")
        if speed <= 0.0 || (speed < 2.0 * said && speed > said / 2.0) {
            self.since = None;
            return None;
        }
        if now.duration_since(*self.since.get_or_insert(now)) < STAYS {
            return None;
        }
        (self.said, self.since) = (Some(speed), None);
        Some((said, speed))
    }
}

#[derive(Debug, Default)]
pub struct SpeedLine {
    /// Where this run began: bytes at or below it were there already.
    from: u64,
    /// The last point measured from: when, and how many bytes.
    mark: Option<(Instant, u64)>,
}

impl SpeedLine {
    /// The transfer (re)starts with `bytes` already there.
    pub fn restart(&mut self, bytes: u64) {
        self.from = bytes;
        self.mark = None;
    }

    /// Bytes moved so far, now. The speed in MB/s when a line is due.
    pub fn sample(&mut self, now: Instant, bytes: u64) -> Option<f64> {
        match self.mark {
            // Nothing new since the (re)start: nothing to measure from yet.
            None if bytes <= self.from => None,
            None => {
                self.mark = Some((now, bytes));
                None
            }
            Some((at, was)) if now.duration_since(at) >= EVERY => {
                self.mark = Some((now, bytes));
                // A window in which nothing moved says no speed at all.
                (bytes > was).then(|| (bytes - was) as f64 / now.duration_since(at).as_secs_f64() / 1e6)
            }
            Some(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MB: u64 = 1_000_000;

    #[test]
    fn twice_as_fast_and_half_as_fast_are_noticed_once_each() {
        let (mut pace, t0) = (Pace::default(), Instant::now());
        let (mut bytes, mut seen) = (0, Vec::new());
        // The owner's 26 December: 3 MB/s, then 20, then a second of nothing, then 8
        for tenth in 0..600u64 {
            let mb = match tenth {
                0..200 => 3,
                200..400 => 20,
                400..410 => 0,
                _ => 8,
            };
            bytes += mb * MB / 10;
            if let Some((from, to)) = pace.sample(t0 + Duration::from_millis(tenth * 100), bytes) {
                seen.push((tenth / 10, from.round() as u64, to.round() as u64));
            }
        }
        assert_eq!(seen.len(), 2, "{seen:?}");
        let [up, down] = seen[..] else { unreachable!() };
        assert!((20..=25).contains(&up.0) && up.1 == 3 && up.2 >= 6, "{up:?}");
        assert!((41..=46).contains(&down.0) && down.2 <= 10, "{down:?}");
    }

    #[test]
    fn a_line_comes_every_ten_seconds_while_bytes_move() {
        let (mut line, t0) = (SpeedLine::default(), Instant::now());
        line.restart(0);
        assert_eq!(line.sample(t0, 0), None);
        assert_eq!(line.sample(t0 + Duration::from_millis(100), MB), None, "the first bytes start the window");
        assert_eq!(line.sample(t0 + Duration::from_secs(5), 40 * MB), None);
        let rate = line.sample(t0 + Duration::from_millis(10_100), 101 * MB).expect("a line");
        assert!((rate - 10.0).abs() < 0.01, "{rate}");
        assert_eq!(line.sample(t0 + Duration::from_secs(15), 150 * MB), None);
    }

    #[test]
    fn after_a_resume_no_line_says_zero_before_bytes_move() {
        let (mut line, t0) = (SpeedLine::default(), Instant::now());
        line.restart(0);
        line.sample(t0, 0);
        line.sample(t0 + Duration::from_millis(100), 100 * MB);
        line.sample(t0 + Duration::from_secs(9), 104 * MB);
        // The link drops and the transfer waits for minutes; then it resumes
        // with what the receiver kept. Before: the old mark was still there, 130 s old.
        let back = t0 + Duration::from_secs(140);
        line.restart(104_900_000);
        for secs in [0u64, 1, 5, 12, 30] {
            assert_eq!(line.sample(back + Duration::from_secs(secs), 104_900_000), None, "{secs} s, nothing moved");
        }
        // Bytes move again: measured from there.
        let moving = back + Duration::from_secs(31);
        assert_eq!(line.sample(moving, 105_000_000), None, "the first new bytes start the window");
        let rate = line.sample(moving + Duration::from_secs(10), 185_000_000).expect("a line");
        assert!((rate - 8.0).abs() < 0.01, "{rate}");
    }

    #[test]
    fn a_window_in_which_nothing_moved_is_not_a_zero_line() {
        let (mut line, t0) = (SpeedLine::default(), Instant::now());
        line.restart(0);
        line.sample(t0, 50 * MB);
        assert_eq!(line.sample(t0 + Duration::from_secs(11), 50 * MB), None, "stalled: said by 'nothing has moved'");
        assert!(line.sample(t0 + Duration::from_secs(22), 60 * MB).is_some_and(|r| r > 0.0), "and on again after");
    }
}
