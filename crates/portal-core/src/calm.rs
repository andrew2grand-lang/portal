//! The log file says a failure once (Mission 12 §42).
//!
//! On 26 December one error, 300 times in ten minutes, was 39 % of the PC's
//! technical log, so its half megabyte reached back less than four hours. Here
//! the same failure within ten minutes becomes a count: it's written the first
//! time, once more after 10, 100 and 1,000 times (nobody knows whether the ten
//! minutes will be waited for), and when they're over or Ithmo ends. That last
//! line has the time of the last one, and says how long after the first it came.
//!
//! Only errors, warnings, and tries that found nobody. What happens is written
//! each time, however often: that five connections came and went within 0.3 s
//! (26 Dec, 10:06:24) is what proved why a send was thrown away.

use std::collections::HashMap;
use std::io::{self, Write};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

/// The same line within this long is a count.
const SAME: Duration = Duration::from_secs(600);
/// So many different lines are kept in mind; beyond that each is written.
const MOST: usize = 512;

struct Seen {
    since: SystemTime,
    /// How often it came since, how often of that is written down, and when it came last: the
    /// time as the log has it, and by the clock.
    more: u32,
    told: u32,
    last: (String, SystemTime),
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

    /// Writes down how often these came, and forgets them.
    fn tell(&mut self, which: impl Fn(&Seen) -> bool) -> io::Result<()> {
        if !self.seen.values().any(&which) {
            return Ok(());
        }
        let mut gone: Vec<(String, Seen)> = self.seen.extract_if(|_, s| which(s)).collect();
        gone.retain(|(_, s)| s.more > s.told);
        gone.sort_by_key(|(_, s)| s.last.1);
        for (line, s) in gone {
            let over = s.last.1.duration_since(s.since).unwrap_or_default().as_secs();
            let over = if over < 60 { format!("{over} s") } else { format!("{} min {} s", over / 60, over % 60) };
            self.to.write_all(counted(&s.last.0, &line, s.more, &format!("over {over}")).as_bytes())?;
        }
        Ok(())
    }

    /// Ithmo ends: what's only counted so far is written down.
    pub fn end(&mut self) -> io::Result<()> {
        self.tell(|_| true)
    }
}

/// The line once more, with how often it came since: in the brackets at its end, if it has any.
fn counted(at: &str, line: &str, more: u32, how: &str) -> String {
    let count = format!("the same {more} more {} {how}", if more == 1 { "time" } else { "times" });
    match line.strip_suffix(')').filter(|l| l.contains(" (")) {
        Some(open) => format!("{at} {open}; {count})\n"),
        None => format!("{at} {line} ({count})\n"),
    }
}

/// May this become a count? Never what happens, only that something fails.
fn counts(line: &str) -> bool {
    let line = line.trim_start();
    ["ERROR ", "WARN ", "INFO portal: link dial "].iter().any(|from| line.starts_with(from))
}

impl<W: Write> Write for Calm<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let whole = String::from_utf8_lossy(bytes);
        let now = (self.now)();
        let Some((at, line)) = whole.trim_end_matches('\n').split_once(' ') else {
            return self.to.write_all(bytes).map(|()| bytes.len());
        };
        self.tell(|s| now.duration_since(s.since).unwrap_or_default() >= SAME)?;
        match self.seen.get_mut(line) {
            Some(s) => {
                s.more += 1;
                s.last = (at.to_owned(), now);
                if matches!(s.more, 10 | 100 | 1000) {
                    s.told = s.more;
                    let more = s.more;
                    self.to.write_all(counted(at, line, more, "so far").as_bytes())?;
                }
            }
            None => {
                if counts(line) && self.seen.len() < MOST {
                    let last = (at.to_owned(), now);
                    self.seen.insert(line.to_owned(), Seen { since: now, more: 0, told: 0, last });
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

/// One log for the subscriber, which writes to it, and for whoever ends it.
pub struct Shared<W: Write>(Arc<Mutex<Calm<W>>>);

impl<W: Write> Clone for Shared<W> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<W: Write> Shared<W> {
    pub fn new(calm: Calm<W>) -> Self {
        Self(Arc::new(Mutex::new(calm)))
    }

    pub fn end(&self) {
        let _ = self.0.lock().unwrap_or_else(|e| e.into_inner()).end();
    }
}

impl<W: Write> Write for Shared<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).write(bytes)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).flush()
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
        calm: Shared<File>,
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
            Log { now, file, calm: Shared::new(calm), raw: Default::default() }
        }

        pub fn pass(&self, d: Duration) {
            *self.now.lock().unwrap() += d;
        }

        pub fn say(&self, line: &str) {
            let since = self.now.lock().unwrap().duration_since(SystemTime::UNIX_EPOCH).unwrap();
            let line = format!("2026-12-26T{:020.6}Z {line}\n", since.as_secs_f64());
            *self.raw.lock().unwrap() += line.len();
            self.calm.clone().write_all(line.as_bytes()).unwrap();
        }

        pub fn text(&self) -> String {
            String::from_utf8(self.file.lock().unwrap().clone()).unwrap()
        }

        /// Ithmo ends.
        pub fn end(&self) {
            self.calm.end();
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
                format!("{BROKE} (the same 299 more times over 9 min 58 s)"),
                " INFO portal: net The network changed".to_owned(),
            ]
        );
        // What happens again later is news again
        log.say(BROKE);
        assert_eq!(log.lines().len(), 6);
    }

    /// The count has the time of the last one, whenever it's written, so both ends can be read from it.
    #[test]
    fn the_count_has_the_time_of_the_last_one() {
        let log = Log::new();
        let at = |n: u64| format!("{:020.6}Z", (1_800_000_000 + n) as f64);
        for _ in 0..4 {
            log.say(BROKE);
            log.pass(20 * S);
        }
        log.pass(5000 * S);
        log.say(" INFO portal: net The network changed");
        let text = log.text();
        let lines: Vec<&str> = text.lines().collect();
        assert!(lines[0].contains(&at(0)) && lines[1].contains(&at(60)) && lines[2].contains(&at(5080)), "{lines:?}");
        assert!(lines[1].ends_with("(the same 3 more times over 1 min 0 s)"), "{}", lines[1]);
    }

    #[test]
    fn what_is_only_counted_is_written_when_ithmo_ends() {
        let log = Log::new();
        for _ in 0..14 {
            log.say(BROKE);
            log.pass(S);
        }
        log.say("WARN only once");
        log.end();
        let lines = log.lines();
        assert_eq!(lines[lines.len() - 1], format!("{BROKE} (the same 13 more times over 13 s)"));
        assert_eq!(lines.len(), 4, "{lines:?}");
        log.end();
        assert_eq!(log.lines().len(), 4, "and only once");
    }

    #[test]
    fn a_line_with_brackets_keeps_the_count_in_them() {
        let log = Log::new();
        let tried = " INFO portal: link dial Desk PC: no link (no answer)";
        log.say(tried);
        log.pass(S);
        log.say(tried);
        log.end();
        assert_eq!(
            log.lines()[1],
            " INFO portal: link dial Desk PC: no link (no answer; the same 1 more time over 1 s)"
        );
    }

    /// 26 December, 10:06:24: five connections came and went within 0.3 s, and the log proved it.
    #[test]
    fn what_happens_is_written_each_time_with_its_time() {
        let log = Log::new();
        let happened = [
            " INFO portal: link Connected to Desk PC over Wi-Fi (192.168.1.10:47920, dialled, same clock)",
            " INFO portal: link The connection to Desk PC closed (the other side closed the connection)",
            " INFO portal: speed Desk PC: begins, over Wi-Fi (5 GHz, 866 Mbit/s)",
            " INFO key: send: done",
            " INFO portal: sent Sent 1 file (2.1 MB) to Desk PC",
        ];
        for _ in 0..15 {
            for line in happened {
                log.say(line);
                log.pass(Duration::from_millis(4));
            }
        }
        let text = log.text();
        assert_eq!(text.lines().count(), 75);
        let times: std::collections::HashSet<&str> = text.lines().map(|l| l.split_once(' ').unwrap().0).collect();
        assert_eq!(times.len(), 75, "each with its own time");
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
        assert!(log.calm.0.lock().unwrap().seen.len() <= MOST);
        assert_eq!(log.lines().len(), 5010);
    }
}
