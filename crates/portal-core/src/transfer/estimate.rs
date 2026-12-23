//! Speed and time left, calm and in one unit (Mission 11 §3.5; before that
//! Missions 04 and 05).
//!
//! Fed about ten times a second with what has arrived: on the sender what the
//! other side has confirmed, on the receiver what came in.
//!
//! - **Files cost time too.** Small ones go first (§3.4), and four hundred of
//!   them move few bytes a second. So there are two numbers, bytes per second
//!   and seconds per file, and each takes its share of what the last seconds
//!   took (`learn`). With bytes alone it would promise hours for the films at
//!   the end, and then collapse.
//! - **Nothing counts until something moves**, and an outage doesn't count:
//!   what was learned before it holds after it, so the words go on where they
//!   were.
//! - **The words** are the brief's table (`Eta`): never a number of seconds.
//!   They only go down; up only when it has been clearly worse for ten
//!   seconds, or when files were added. At most one change in five seconds,
//!   but for the last two.
//! - **The speed** is in steps a person can read (`readable`), one change a
//!   second at most, and there's none while nothing moves.

use std::collections::VecDeque;
use std::time::Duration;

use serde::Serialize;

use crate::events::LinkKind;

/// The speed is measured over this much of the latest time.
pub const WINDOW: Duration = Duration::from_secs(6);
/// The first words wait for this much, if its two halves agree…
const STEADY: Duration = Duration::from_secs(3);
/// …within this; at a full window they come whatever the halves say.
const STEADY_WITHIN: f64 = 0.35;
/// Nothing moved for this long: no speed is shown.
pub const STOPPED: Duration = Duration::from_secs(2);
/// The speed shown changes this often at most.
const SPEED_EVERY: Duration = Duration::from_secs(1);
/// The words change this often at most (not the last two).
const WORDS_EVERY: Duration = Duration::from_secs(5);
/// They go down once it has been that low for this long…
const LOWER_FOR: Duration = Duration::from_secs(1);
/// …and up once it has been clearly worse for this long.
const WORSE_FOR: Duration = Duration::from_secs(10);
/// What was learned follows the last seconds this slowly: a twentieth of the
/// time left, within these (seconds).
const FOLLOW: (f64, f64) = (3.0, 20.0);
/// Before anything is known: a file costs this much, in seconds.
const PER_FILE: f64 = 0.003;

/// Time left, in the words that are shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Eta {
    /// Nothing is said: the first seconds.
    #[default]
    Unknown,
    /// "About 1½ h left": half hours, 3 or more.
    HalfHours { n: u32 },
    /// "About 4 min left": each up to 10, then in steps of 5 up to 90.
    Minutes { n: u32 },
    /// "Less than a minute left" (10 to 60 s)
    UnderAMinute,
    /// "A few seconds left"
    FewSeconds,
    /// "Finishing…": everything is there, and it's checked and put in place.
    Finishing,
}

impl Eta {
    pub fn of(secs: f64) -> Eta {
        let steps = |of: f64| (secs / of).round() as u32;
        if secs >= 90.0 * 60.0 {
            Eta::HalfHours { n: steps(1800.0).max(3) }
        } else if secs >= 600.0 {
            Eta::Minutes { n: (steps(300.0) * 5).clamp(10, 90) }
        } else if secs >= 90.0 {
            Eta::Minutes { n: steps(60.0).clamp(2, 10) }
        } else if secs >= 60.0 {
            Eta::Minutes { n: 1 }
        } else if secs >= 10.0 {
            Eta::UnderAMinute
        } else {
            Eta::FewSeconds
        }
    }

    pub fn words(&self) -> String {
        match self {
            Eta::Unknown => String::new(),
            Eta::HalfHours { n } if n.is_multiple_of(2) => format!("About {} h left", n / 2),
            Eta::HalfHours { n } => format!("About {}½ h left", n / 2),
            Eta::Minutes { n } => format!("About {n} min left"),
            Eta::UnderAMinute => "Less than a minute left".into(),
            Eta::FewSeconds => "A few seconds left".into(),
            Eta::Finishing => "Finishing…".into(),
        }
    }

    /// The longest it can take while these words are right (seconds).
    fn most(self) -> f64 {
        match self {
            Eta::Unknown | Eta::Finishing => 0.0,
            Eta::HalfHours { n } => (n as f64 + 0.5) * 1800.0,
            Eta::Minutes { n: 1 } => 90.0,
            Eta::Minutes { n } if n < 10 => (n as f64 + 0.5) * 60.0,
            Eta::Minutes { n } => (n as f64 + 2.5) * 60.0,
            Eta::UnderAMinute => 60.0,
            Eta::FewSeconds => 10.0,
        }
    }
}

/// A speed as it's shown, in bytes per second: tenths of a MB/s under 10,
/// whole ones under 100, then tens. Something that moves is never "0.0".
pub fn readable(rate: f64) -> f64 {
    let mb = rate / 1e6;
    let step = step(mb);
    (mb / step).round().max(1.0) * step * 1e6
}

fn step(mb: f64) -> f64 {
    match mb {
        m if m < 9.95 => 0.1,
        m if m < 99.5 => 1.0,
        _ => 10.0,
    }
}

/// What a connection of this kind usually does, in bytes per second: the start
/// of the estimate while only small files have moved.
pub fn usual(kind: Option<LinkKind>) -> f64 {
    match kind {
        Some(LinkKind::Cable) => 500e6,
        Some(LinkKind::Ethernet) => 100e6,
        _ => 25e6,
    }
}

/// What to show now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    /// Bytes per second (`readable`); None at first, and while nothing moves.
    pub speed: Option<f64>,
    pub eta: Eta,
    /// The speed itself (for Details and the log).
    pub rate: f64,
}

/// What there is to move, or has moved.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Amount {
    pub bytes: u64,
    pub files: u64,
}

impl Amount {
    fn since(self, before: Amount) -> (f64, f64) {
        (self.bytes.saturating_sub(before.bytes) as f64, self.files.saturating_sub(before.files) as f64)
    }
}

#[derive(Debug)]
pub struct Estimator {
    total: Amount,
    /// The latest `WINDOW`, from just before the first thing that moved.
    samples: VecDeque<(Duration, Amount)>,
    /// How long things have been moving, all runs together.
    moved_for: Duration,
    /// Has anything moved since the (re)start, and when did it last?
    moving: bool,
    last_move: Duration,
    /// Learned: bytes per second, and seconds per file.
    rate: f64,
    per_file: f64,
    speed: Option<(Duration, f64)>,
    /// The words, and since when they've been shown…
    said: Eta,
    since: Duration,
    /// …and since when it has been less than they say, or clearly more.
    lower: Option<Duration>,
    worse: Option<Duration>,
}

impl Estimator {
    /// Starts measuring at `at`, with `there` already there. `guess`: what a
    /// connection like this usually does, in bytes per second.
    pub fn new(total: Amount, at: Duration, there: Amount, guess: f64) -> Self {
        Self {
            total,
            samples: VecDeque::from([(at, there)]),
            moved_for: Duration::ZERO,
            moving: false,
            last_move: at,
            rate: guess.max(1.0),
            per_file: PER_FILE,
            speed: None,
            said: Eta::Unknown,
            since: at,
            lower: None,
            worse: None,
        }
    }

    /// It runs again after an outage or a pause. What was learned holds, and
    /// so do the words.
    pub fn again(&mut self, at: Duration, there: Amount) {
        self.samples = VecDeque::from([(at, there)]);
        (self.moving, self.last_move, self.speed) = (false, at, None);
        (self.lower, self.worse) = (None, None);
    }

    /// There's more to move than before (files were added, or left out).
    pub fn set_total(&mut self, at: Duration, total: Amount) {
        let more = total.bytes > self.total.bytes || total.files > self.total.files;
        self.total = total;
        // The person did it, so the words may go up at once
        if more && self.said != Eta::Unknown {
            let there = self.samples.back().map_or(Amount::default(), |s| s.1);
            self.say(at, Eta::of(self.left(there)));
        }
    }

    pub fn total(&self) -> Amount {
        self.total
    }

    pub fn sample(&mut self, at: Duration, there: Amount) -> Shown {
        let (last_at, last) = *self.samples.back().expect("never empty");
        // A file that changed on the way comes once more, from its start
        if there.bytes < last.bytes {
            self.again(at, there);
            return Shown { speed: None, eta: self.eta(there), rate: 0.0 };
        }
        if there == last && !self.moving {
            // Nothing has moved since the (re)start: it begins here
            self.samples = VecDeque::from([(at, there)]);
            self.last_move = at;
            return Shown { speed: None, eta: self.eta(there), rate: 0.0 };
        }
        self.moving = true;
        if there != last {
            self.last_move = at;
        }
        self.samples.push_back((at, there));
        // (one sample at or just before the window's start)
        while self.samples.len() > 2 && at.saturating_sub(self.samples[1].0) >= WINDOW {
            self.samples.pop_front();
        }
        let (start, before) = self.samples[0];
        let span = at.saturating_sub(start);
        let (bytes, files) = there.since(before);
        let rate = if span.is_zero() { 0.0 } else { bytes / span.as_secs_f64() };
        let stopped = at.saturating_sub(self.last_move) >= STOPPED;

        if stopped {
            self.speed = None;
        } else {
            self.moved_for += at.saturating_sub(last_at);
            self.learn(span, bytes, files, at.saturating_sub(last_at), there);
            self.show_speed(at, span, rate);
            if self.said != Eta::Unknown || self.known(at, start, span) {
                self.consider(at, self.left(there));
            }
        }
        Shown { speed: self.speed.map(|(_, s)| s), eta: self.eta(there), rate }
    }

    fn eta(&self, there: Amount) -> Eta {
        if self.total.bytes > 0 && there.bytes >= self.total.bytes { Eta::Finishing } else { self.said }
    }

    /// Seconds left, by what was learned.
    fn left(&self, there: Amount) -> f64 {
        let (bytes, files) = self.total.since(there);
        bytes / self.rate + files * self.per_file
    }

    /// The last seconds took `span` for these bytes and files. Each of the two
    /// numbers takes its share of the difference from what they'd have said.
    fn learn(&mut self, span: Duration, bytes: f64, files: f64, tick: Duration, there: Amount) {
        let (for_bytes, for_files) = (bytes / self.rate, files * self.per_file);
        let said = for_bytes + for_files;
        if span < Duration::from_millis(500) || said <= 0.0 {
            return;
        }
        let off = span.as_secs_f64() / said;
        // At first at once; later the calmer, the more there's left
        let pace = if self.said == Eta::Unknown {
            1.0
        } else {
            let slow = (self.left(there) / 20.0).clamp(FOLLOW.0, FOLLOW.1);
            (tick.as_secs_f64() / slow).min(1.0)
        };
        self.rate = (self.rate / off.powf(pace * for_bytes / said)).max(1.0);
        self.per_file = (self.per_file * off.powf(pace * for_files / said)).clamp(1e-6, 60.0);
    }

    fn show_speed(&mut self, at: Duration, span: Duration, rate: f64) {
        if span < STOPPED || self.speed.is_some_and(|(t, _)| at.saturating_sub(t) < SPEED_EVERY) {
            return;
        }
        // One that's nearly the same stays: it doesn't go back and forth
        // between two steps
        let near = |shown: f64| (rate - shown).abs() / 1e6 < 0.75 * step(shown / 1e6);
        if !self.speed.is_some_and(|(_, shown)| near(shown)) {
            self.speed = Some((at, readable(rate)));
        }
    }

    /// Enough to say something for the first time?
    fn known(&self, at: Duration, start: Duration, span: Duration) -> bool {
        if self.moved_for < STEADY {
            return false;
        }
        let middle = start + span / 2;
        let half = self.samples.iter().rev().find(|(t, _)| *t <= middle).or(self.samples.front());
        let Some(&(mid, there)) = half else { return false };
        // (in seconds of work, so files count as well as bytes)
        let work = |a: Amount, b: Amount| {
            let (bytes, files) = a.since(b);
            bytes / self.rate + files * self.per_file
        };
        let first = work(there, self.samples[0].1) / mid.saturating_sub(start).as_secs_f64().max(0.1);
        let second =
            work(self.samples.back().expect("never empty").1, there) / at.saturating_sub(mid).as_secs_f64().max(0.1);
        (first - second).abs() <= STEADY_WITHIN * first.max(second) || self.moved_for >= WINDOW
    }

    fn consider(&mut self, at: Duration, left: f64) {
        let words = Eta::of(left);
        if self.said == Eta::Unknown {
            return self.say(at, words);
        }
        let due = at.saturating_sub(self.since) >= WORDS_EVERY;
        if words != self.said && left < self.said.most() {
            self.worse = None;
            let since = *self.lower.get_or_insert(at);
            let last = words == Eta::FewSeconds;
            if (due || last) && at.saturating_sub(since) >= LOWER_FOR {
                self.say(at, words);
            }
        } else if left > (self.said.most() * 1.2).max(self.said.most() + 5.0) {
            self.lower = None;
            let since = *self.worse.get_or_insert(at);
            if due && at.saturating_sub(since) >= WORSE_FOR {
                self.say(at, words);
            }
        } else {
            (self.lower, self.worse) = (None, None);
        }
    }

    fn say(&mut self, at: Duration, words: Eta) {
        if words != self.said {
            (self.said, self.since) = (words, at);
        }
        (self.lower, self.worse) = (None, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MB: f64 = 1e6;
    const TICK: f64 = 0.1;

    /// A tiny deterministic random source (no dependency).
    struct Rng(u64);
    impl Rng {
        /// Between -1 and 1
        fn next(&mut self) -> f64 {
            self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            2.0 * (self.0 >> 11) as f64 / (1u64 << 53) as f64 - 1.0
        }
    }

    /// The network over time: from this second on, this speed (0: away).
    type Air<'a> = &'a [(f64, f64)];

    struct Send {
        /// (when, what was shown, seconds really left)
        ticks: Vec<(f64, Shown, f64)>,
        end: f64,
    }

    impl Send {
        /// The words one after another, each with when it came.
        fn words(&self) -> Vec<(f64, Eta)> {
            let mut out: Vec<(f64, Eta)> = Vec::new();
            for (t, s, _) in &self.ticks {
                if out.last().is_none_or(|w| w.1 != s.eta) {
                    out.push((*t, s.eta));
                }
            }
            out
        }

        fn said(&self) -> Vec<String> {
            self.words().into_iter().map(|w| w.1.words()).filter(|w| !w.is_empty()).collect()
        }

        /// What §3.5 asks of every send. `ups`: how many times the words may go up.
        fn is_calm(&self, name: &str, ups: usize) {
            let words = self.words();
            let mut went_up = 0;
            for pair in words.windows(2) {
                let ((since, was), (at, now)) = (pair[0], pair[1]);
                let last = matches!(now, Eta::FewSeconds | Eta::Finishing);
                if was != Eta::Unknown {
                    assert!(last || at - since >= 4.95, "{name}: {was:?} for {:.1} s only, then {now:?}", at - since);
                    went_up += usize::from(!last && now.most() > was.most());
                }
                assert_ne!(now, Eta::Unknown, "{name}: the words went away at {at:.0} s");
            }
            assert!(went_up <= ups, "{name}: went up {went_up} times: {:?}", self.said());
            for w in self.said() {
                let number = w.chars().any(|c| c.is_ascii_digit());
                assert!(!number || w.ends_with("min left") || w.ends_with("h left"), "{name}: “{w}”");
            }
            let mut speeds: Vec<(f64, f64)> = Vec::new();
            for (t, s, _) in &self.ticks {
                if let Some(v) = s.speed.filter(|v| speeds.last().is_none_or(|x| x.1 != *v)) {
                    assert_eq!(v, readable(v), "{name}: {v}");
                    assert!(
                        speeds.last().is_none_or(|x| t - x.0 >= 0.95),
                        "{name}: the speed changed twice in a second"
                    );
                    speeds.push((*t, v));
                }
            }
        }

        /// The share of the time (from the first words on) in which they were
        /// right, or off by a third at most.
        fn right(&self) -> f64 {
            let told: Vec<_> =
                self.ticks.iter().filter(|t| !matches!(t.1.eta, Eta::Unknown | Eta::Finishing)).collect();
            let ok = told.iter().filter(|(_, s, left)| {
                let near = [0.75, 1.0, 1.33].map(|k| Eta::of(left * k));
                let (low, high) = (near[0].most(), near[2].most());
                (low..=high).contains(&s.eta.most())
            });
            ok.count() as f64 / told.len().max(1) as f64
        }
    }

    /// Sends `files` (sizes in bytes, one after another), each costing
    /// `per_file` seconds beside its bytes, with the speed jumping by up to
    /// `swing` every second.
    fn send(files: &[f64], per_file: f64, air: Air, swing: f64, seed: u64) -> Send {
        let total = Amount { bytes: files.iter().sum::<f64>().round() as u64, files: files.len() as u64 };
        let kind = if air[0].1 > 80.0 * MB { LinkKind::Ethernet } else { LinkKind::Wifi };
        let mut est = Estimator::new(total, Duration::ZERO, Amount::default(), usual(Some(kind)));
        let mut rng = Rng(seed);
        let (mut t, mut done, mut n, mut into, mut factor) = (0.0, 0.0, 0usize, 0.0, 1.0);
        let mut ticks = Vec::new();
        let mut away = false;
        while n < files.len() {
            t += TICK;
            if ((t * 10.0).round() as u64).is_multiple_of(10) {
                factor = 1.0 + swing * rng.next();
            }
            let rate = air.iter().rev().find(|a| a.0 <= t).map_or(0.0, |a| a.1) * factor;
            if rate == 0.0 {
                away = true;
                continue;
            }
            let there = |done: f64, n: usize| Amount { bytes: (done.round() as u64).min(total.bytes), files: n as u64 };
            if std::mem::take(&mut away) {
                est.again(Duration::from_secs_f64(t), there(done, n));
            }
            // This tick's time goes into bytes and into each file's end
            let mut time = TICK;
            while time > 0.0 && n < files.len() {
                let need = (files[n] - into) / rate;
                if need + per_file <= time {
                    (done, into, n) = (done + files[n] - into, 0.0, n + 1);
                    time -= need + per_file;
                } else {
                    let moved = (time * rate).min(files[n] - into);
                    (into, done) = (into + moved, done + moved);
                    // (the rest of the file's own cost, carried as time lost)
                    time = 0.0;
                }
            }
            ticks.push((t, est.sample(Duration::from_secs_f64(t), there(done, n)), 0.0));
        }
        // Seconds really left, without the time away
        let count = ticks.len();
        for (i, tick) in ticks.iter_mut().enumerate() {
            tick.2 = (count - 1 - i) as f64 * TICK;
        }
        Send { ticks, end: t }
    }

    /// A transfer as it was recorded between two computers, one of them
    /// through a drop (`tests/fixtures/traces`, made by `tests/traces.rs`).
    fn recorded(name: &str) -> Send {
        let path = format!("{}/tests/fixtures/traces/{name}.csv", env!("CARGO_MANIFEST_DIR"));
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
        let rows: Vec<(f64, u64, &str)> = text
            .lines()
            .map(|l| {
                let mut f = l.split(',');
                let ms: f64 = f.next().unwrap().parse().unwrap();
                (ms / 1000.0, f.next().unwrap().parse().unwrap(), f.next().unwrap())
            })
            .take_while(|r| r.2 != "d")
            .collect();
        let bytes = rows.iter().map(|r| r.1).max().unwrap();
        let there = |b: u64| Amount { bytes: b, files: u64::from(b == bytes) };
        let guess = usual(Some(LinkKind::Wifi));
        let mut est = Estimator::new(Amount { bytes, files: 1 }, Duration::ZERO, Amount::default(), guess);
        let (mut ticks, mut away) = (Vec::new(), false);
        for (t, b, phase) in rows {
            if phase == "p" {
                away = true;
                continue;
            }
            let at = Duration::from_secs_f64(t);
            if std::mem::take(&mut away) {
                est.again(at, there(b));
            }
            ticks.push((t, est.sample(at, there(b)), 0.0));
        }
        let end = ticks.iter().position(|(_, s, _)| s.eta == Eta::Finishing).unwrap_or(ticks.len());
        for (i, tick) in ticks.iter_mut().enumerate() {
            tick.2 = end.saturating_sub(i) as f64 * TICK;
        }
        Send { end: ticks[end - 1].0, ticks }
    }

    /// Half a gigabyte to 3.2 GB in one file.
    fn one(gb: f64) -> Vec<f64> {
        vec![gb * 1e9]
    }

    /// The owner's 3.2 GB of 22 December, ten seconds at a time as the log
    /// has them, with its two drops.
    const OWNERS_FILM: Air = &[
        (0.0, 22.2 * MB),
        (10.0, 20.5 * MB),
        (22.0, 0.0),
        (190.0, 20.2 * MB),
        (200.0, 21.3 * MB),
        (210.0, 19.2 * MB),
        (220.0, 0.0),
        (285.0, 8.2 * MB),
        (295.0, 12.3 * MB),
        (305.0, 10.8 * MB),
        (315.0, 16.0 * MB),
        (325.0, 17.3 * MB),
        (345.0, 16.3 * MB),
        (355.0, 19.3 * MB),
        (365.0, 17.0 * MB),
        (375.0, 18.8 * MB),
        (385.0, 17.6 * MB),
        (395.0, 18.5 * MB),
    ];

    /// 427 photos and clips, 633 MB in all, smallest first.
    fn owners_427() -> Vec<f64> {
        let mut rng = Rng(7);
        let mut files: Vec<f64> = (0..427).map(|_| 0.35e6 + 2.3e6 * (rng.next() + 1.0) / 2.0).collect();
        files.sort_by(f64::total_cmp);
        let scale = 633e6 / files.iter().sum::<f64>();
        files.iter().map(|f| f * scale).collect()
    }

    #[test]
    fn the_brief_s_table() {
        let min = 60.0;
        for (secs, words) in [
            (150.0 * min, "About 2½ h left"),
            (125.0 * min, "About 2 h left"),
            (90.0 * min, "About 1½ h left"),
            (89.0 * min, "About 90 min left"),
            (36.0 * min, "About 35 min left"),
            (10.0 * min, "About 10 min left"),
            (4.2 * min, "About 4 min left"),
            (90.0, "About 2 min left"),
            (89.0, "About 1 min left"),
            (60.0, "About 1 min left"),
            (59.0, "Less than a minute left"),
            (10.0, "Less than a minute left"),
            (9.0, "A few seconds left"),
        ] {
            assert_eq!(Eta::of(secs).words(), words, "{secs} s");
        }
        assert_eq!(Eta::Unknown.words(), "");
        assert_eq!(Eta::Finishing.words(), "Finishing…");
    }

    #[test]
    fn speeds_a_person_can_read() {
        for (rate, shown) in [(8.24, 8.2), (9.97, 10.0), (20.5, 21.0), (99.6, 100.0), (112.0, 110.0), (0.01, 0.1)] {
            assert!((readable(rate * MB) - shown * MB).abs() < 1.0, "{rate}: {}", readable(rate * MB));
        }
    }

    #[test]
    fn the_owners_sends_read_calmly() {
        for seed in 1..=10 {
            let film = send(&one(3.2), 0.0, OWNERS_FILM, 0.15, seed);
            film.is_calm("the film", 1);
            let photos = send(&owners_427(), 0.004, &[(0.0, 21.0 * MB)], 0.15, seed);
            photos.is_calm("427 items", 0);
            if seed == 1 {
                eprintln!("the film ({:.0} s): {:?}", film.end, film.said());
                eprintln!("427 items ({:.0} s): {:?}", photos.end, photos.said());
            }
            assert!(film.right() > 0.85, "the film: right {:.0} % of the time", film.right() * 100.0);
            assert!(photos.right() > 0.9, "427 items: right {:.0} % of the time", photos.right() * 100.0);
        }
    }

    #[test]
    fn recorded_transfers_read_calmly_on_both_sides() {
        for name in ["steady-4mbs", "resume-4mbs", "short-3mbs"] {
            for side in ["sender", "receiver"] {
                let name = format!("{name}-{side}");
                let s = recorded(&name);
                eprintln!("{name} ({:.0} s): right {:.0} %, {:?}", s.end, s.right() * 100.0, s.said());
                s.is_calm(&name, 0);
                assert!(s.right() > 0.85, "{name}: right {:.0} % of the time: {:?}", s.right() * 100.0, s.said());
            }
        }
    }

    #[test]
    fn four_hundred_photos_and_three_films_promise_no_hours() {
        for (rate, seed) in [(5.0, 1), (20.0, 2), (60.0, 3), (110.0, 4)] {
            let mut files: Vec<f64> = vec![2.5e6; 400];
            files.extend([1.5e9, 2.0e9, 3.0e9]);
            let s = send(&files, 0.006, &[(0.0, rate * MB)], 0.2, seed);
            let name = format!("photos and films at {rate} MB/s");
            s.is_calm(&name, 0);
            eprintln!("{name} ({:.0} s): right {:.0} %, {:?}", s.end, s.right() * 100.0, s.said());
            assert!(s.right() > 0.85, "{name}: right {:.0} % of the time: {:?}", s.right() * 100.0, s.said());
        }
    }

    #[test]
    fn five_thousand_tiny_files_before_a_film_promise_no_hours() {
        for (rate, seed) in [(20.0, 1), (60.0, 2), (110.0, 3)] {
            let mut files: Vec<f64> = vec![4e3; 5000];
            files.push(3e9);
            let s = send(&files, 0.004, &[(0.0, rate * MB)], 0.2, seed);
            let name = format!("tiny files and a film at {rate} MB/s");
            let first = s.words()[1];
            eprintln!("{name} ({:.0} s): right {:.0} %, {:?}", s.end, s.right() * 100.0, s.said());
            assert!(first.1.most() < 3.0 * s.end, "{name}: began with {:?} for {:.0} s", first.1, s.end);
            s.is_calm(&name, 1);
        }
    }

    #[test]
    fn wifi_that_swings_by_forty_percent_stays_calm_and_right() {
        let mut all = Vec::new();
        for seed in 1..=20 {
            let s = send(&one(10.0), 0.0, &[(0.0, 5.5 * MB)], 0.4, seed);
            s.is_calm(&format!("swings, seed {seed}"), 0);
            all.push(s.right());
        }
        let mean = all.iter().sum::<f64>() / all.len() as f64;
        eprintln!("swings of 40 %: right {:.1} % of the time", mean * 100.0);
        assert!(mean > 0.95, "right {:.1} % of the time", mean * 100.0);
    }

    #[test]
    fn a_drop_takes_no_words_away() {
        let s = send(&one(2.0), 0.0, &[(0.0, 10.0 * MB), (60.0, 0.0), (80.0, 10.0 * MB)], 0.2, 5);
        s.is_calm("a drop", 0);
        let before = s.ticks.iter().rfind(|t| t.0 < 60.0).unwrap().1.eta;
        let after = s.ticks.iter().find(|t| t.0 >= 80.0).unwrap().1.eta;
        assert_eq!(before, after, "it goes on with the same words");
    }

    #[test]
    fn when_it_really_gets_slow_the_words_go_up_after_ten_seconds() {
        let s = send(&one(2.0), 0.0, &[(0.0, 20.0 * MB), (40.0, 5.0 * MB)], 0.1, 6);
        s.is_calm("slower", 3);
        let words = s.words();
        let up = words.windows(2).find(|w| w[0].1 != Eta::Unknown && w[1].1.most() > w[0].1.most());
        let at = up.unwrap_or_else(|| panic!("never went up: {:?}", s.said()))[1].0;
        eprintln!("a quarter of the speed from 40 s on: up at {at:.0} s; {:?}", s.said());
        assert!((50.0..80.0).contains(&at), "up at {at:.0} s");
    }

    #[test]
    fn added_files_count_at_once() {
        let mut est = Estimator::new(Amount { bytes: 1e9 as u64, files: 1 }, Duration::ZERO, Amount::default(), 1.0);
        let at = |n: u64| Duration::from_millis(n * 100);
        let there = |n: u64| Amount { bytes: n * 2_000_000, files: 0 };
        for n in 1..300 {
            est.sample(at(n), there(n));
        }
        assert_eq!(est.sample(at(300), there(300)).eta, Eta::UnderAMinute);
        est.set_total(at(301), Amount { bytes: 5e9 as u64, files: 4 });
        assert_eq!(est.sample(at(302), there(302)).eta, Eta::Minutes { n: 4 });
    }

    #[test]
    fn nothing_moving_shows_no_speed_and_keeps_the_words() {
        let mut est = Estimator::new(Amount { bytes: 4e9 as u64, files: 1 }, Duration::ZERO, Amount::default(), 1e7);
        let at = |n: u64| Duration::from_millis(n * 100);
        let there = |n: u64| Amount { bytes: n * 2_000_000, files: 0 };
        let before = (1..=200).map(|n| est.sample(at(n), there(n))).last().unwrap();
        assert!(before.speed.is_some());
        let later = (201..260).map(|n| est.sample(at(n), there(200))).last().unwrap();
        assert_eq!((later.speed, later.eta), (None, before.eta));
    }

    #[test]
    fn everything_there_is_finishing() {
        let total = Amount { bytes: 100, files: 2 };
        let mut est = Estimator::new(total, Duration::ZERO, Amount::default(), 1e7);
        assert_eq!(est.sample(Duration::from_millis(100), Amount { bytes: 50, files: 1 }).eta, Eta::Unknown);
        assert_eq!(est.sample(Duration::from_millis(200), total).eta, Eta::Finishing);
    }
}
