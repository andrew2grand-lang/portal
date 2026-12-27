//! The log file says a thing once (Mission 12 §42).
//!
//! On 26 December one error, 300 times in ten minutes, was 39 % of the PC's
//! technical log, so its half megabyte reached back less than four hours. Here
//! the same line within ten minutes becomes a count: it's written the first
//! time, once more after 10, 100 and 1,000 times (nobody knows whether the ten
//! minutes will be waited for), and when they're over, with how often it came.
//!
//! What the starting of the app and its window say is left alone: those lines
//! are few, and the order they come in is what they're read for.

use std::collections::HashMap;
use std::io::{self, Write};
use std::time::{Duration, SystemTime};

/// The same line within this long is a count.
const SAME: Duration = Duration::from_secs(600);
/// So many different lines are kept in mind; beyond that each is written.
const MOST: usize = 512;

struct Seen {
    since: SystemTime,
    more: u32,
}

/// Each `write` is one line, as the subscriber writes them: its time, its level,
/// where it's from, and what it says.
pub struct Calm<W: Write> {
    to: W,
    now: Box<dyn Fn() -> SystemTime + Send>,
    seen: HashMap<String, Seen>,
}

impl<W: Write> Calm<W> {
    pub fn new(to: W) -> Self {
        Self::by(to, SystemTime::now)
    }

    /// By another clock (tests).
    pub fn by(to: W, now: impl Fn() -> SystemTime + Send + 'static) -> Self {
        Self { to, now: Box::new(now), seen: HashMap::new() }
    }

    /// Those whose ten minutes are over, with how often they came.
    fn over(&mut self, at: &str, now: SystemTime) -> io::Result<()> {
        let over = |s: &Seen| now.duration_since(s.since).unwrap_or_default() >= SAME;
        if !self.seen.values().any(over) {
            return Ok(());
        }
        let gone: Vec<(String, Seen)> = self.seen.extract_if(|_, s| over(s)).collect();
        for (line, s) in gone.iter().filter(|(_, s)| s.more > 0) {
            self.to.write_all(counted(at, line, s.more, "in ten minutes").as_bytes())?;
        }
        Ok(())
    }
}

/// The line once more, with how often it came since: in the brackets at its end, if it has any.
fn counted(at: &str, line: &str, more: u32, within: &str) -> String {
    let count = format!("the same {more} more {} {within}", if more == 1 { "time" } else { "times" });
    match line.strip_suffix(')').filter(|l| l.contains(" (")) {
        Some(open) => format!("{at} {open}; {count})\n"),
        None => format!("{at} {line} ({count})\n"),
    }
}

fn counts(line: &str) -> bool {
    let line = line.trim_start();
    ["ERROR ", "WARN ", "INFO portal: "].iter().any(|from| line.starts_with(from))
}

impl<W: Write> Write for Calm<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let whole = String::from_utf8_lossy(bytes);
        let now = (self.now)();
        if crate::was("42") {
            return self.to.write_all(bytes).map(|()| bytes.len());
        }
        let Some((at, line)) = whole.trim_end_matches('\n').split_once(' ') else {
            return self.to.write_all(bytes).map(|()| bytes.len());
        };
        self.over(at, now)?;
        match self.seen.get_mut(line) {
            Some(s) => {
                s.more += 1;
                if matches!(s.more, 10 | 100 | 1000) {
                    let more = s.more;
                    self.to.write_all(counted(at, line, more, "so far").as_bytes())?;
                }
            }
            None => {
                if counts(line) && self.seen.len() < MOST {
                    self.seen.insert(line.to_owned(), Seen { since: now, more: 0 });
                }
                self.to.write_all(bytes)?;
            }
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.to.flush()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::Mutex;

    /// A log in memory, and a clock that's set by hand.
    #[derive(Clone)]
    pub struct Log {
        pub now: Arc<Mutex<SystemTime>>,
        pub file: Arc<Mutex<Vec<u8>>>,
        calm: Arc<Mutex<Calm<File>>>,
        /// What it would have been, line by line.
        pub raw: Arc<Mutex<usize>>,
    }

    pub struct File(Arc<Mutex<Vec<u8>>>);

    impl Write for File {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().write(bytes)
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl Log {
        pub fn new() -> Self {
            let now = Arc::new(Mutex::new(SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000)));
            let file: Arc<Mutex<Vec<u8>>> = Default::default();
            let clock = now.clone();
            let calm = Calm::by(File(file.clone()), move || *clock.lock().unwrap());
            Log { now, file, calm: Arc::new(Mutex::new(calm)), raw: Default::default() }
        }

        pub fn pass(&self, d: Duration) {
            *self.now.lock().unwrap() += d;
        }

        pub fn say(&self, line: &str) {
            let since = self.now.lock().unwrap().duration_since(SystemTime::UNIX_EPOCH).unwrap();
            let line = format!("2026-12-26T{:020.6}Z {line}\n", since.as_secs_f64());
            *self.raw.lock().unwrap() += line.len();
            self.calm.lock().unwrap().write_all(line.as_bytes()).unwrap();
        }

        pub fn text(&self) -> String {
            String::from_utf8(self.file.lock().unwrap().clone()).unwrap()
        }

        /// Without their times.
        fn lines(&self) -> Vec<String> {
            self.text().lines().map(|l| l.split_once(' ').unwrap().1.to_owned()).collect()
        }
    }

    const S: Duration = Duration::from_secs(1);
    const BROKE: &str = "ERROR tauri_runtime_wry: WebView2 error: not in the correct state";

    #[test]
    fn three_hundred_times_in_ten_minutes_is_four_lines() {
        let log = Log::new();
        for _ in 0..300 {
            log.say(BROKE);
            log.pass(2 * S);
        }
        log.say(" INFO portal: net The network changed");
        assert_eq!(
            log.lines(),
            [
                BROKE.to_owned(),
                format!("{BROKE} (the same 10 more times so far)"),
                format!("{BROKE} (the same 100 more times so far)"),
                format!("{BROKE} (the same 299 more times in ten minutes)"),
                " INFO portal: net The network changed".to_owned(),
            ]
        );
        // What happens again later is news again
        log.say(BROKE);
        assert_eq!(log.lines().len(), 6);
    }

    #[test]
    fn a_line_with_brackets_keeps_the_count_in_them() {
        let log = Log::new();
        log.say(" INFO portal: net Woke from sleep (after about 3 min)");
        log.pass(S);
        log.say(" INFO portal: net Woke from sleep (after about 3 min)");
        log.pass(600 * S);
        log.say("WARN something else");
        assert_eq!(
            log.lines()[1],
            " INFO portal: net Woke from sleep (after about 3 min; the same 1 more time in ten minutes)"
        );
    }

    #[test]
    fn what_differs_and_what_the_app_says_of_itself_is_written_each_time() {
        let log = Log::new();
        for n in 0..5 {
            log.say(&format!(" INFO portal: speed Desk PC: {n} MB/s over the last 10 s, at 5 %"));
            log.say(" INFO launch: ready");
        }
        assert_eq!(log.lines().len(), 10);
        // It never grows without end
        for n in 0..5000 {
            log.say(&format!("WARN {n}"));
        }
        assert!(log.calm.lock().unwrap().seen.len() <= MOST);
        assert_eq!(log.lines().len(), 5010);
    }
}
