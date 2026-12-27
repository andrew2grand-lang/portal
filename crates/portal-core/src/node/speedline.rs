//! The "speed …: X MB/s over the last 10 s" line of the technical log
//! (Mission 08 §1.4), for each transfer that moves.
//!
//! Mission 10 §1.8: after a resume the first line read "0.0 MB/s over the
//! last 10 s". The mark it measured from was left over from before the pause
//! (minutes old), and the bytes the receiver already had were counted as if
//! they had just arrived. A line now measures only bytes that moved since the
//! transfer (re)started, and says nothing while none have: "Nothing has moved"
//! already tells that story.

use std::time::{Duration, Instant};

/// A line this often while bytes move.
pub const EVERY: Duration = Duration::from_secs(10);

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
