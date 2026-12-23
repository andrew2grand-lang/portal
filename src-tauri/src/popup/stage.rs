//! What the pop-up shows, and when (Mission 11 §7.1): one message at a time,
//! small until somebody points at it. No window in here and no clock of its own:
//! whoever calls says what time it is and where the pointer is, and does what
//! comes back (`Act`). So every rule below can be tested to the millisecond.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use portal_core::news::{Does, Message, News};

/// Pointed at for this long, it opens (passing by doesn't count)…
const OPENS_AFTER: Duration = Duration::from_millis(90);
/// …and this long after the pointer has left it's small again.
const CLOSES_AFTER: Duration = Duration::from_millis(400);
/// Open under a pointer that hasn't moved for this long, it closes by itself.
const RESTING: Duration = Duration::from_secs(10);
/// Small again after it was open, it goes this much later.
const GOES_AFTER: Duration = Duration::from_secs(2);
/// Clicks go through it for this long after it has come up: they're meant for
/// what was there before. And for this long after it opens nothing on it takes one.
const GUARD: Duration = Duration::from_millis(400);
/// News that made way for a question sooner than this comes again after it.
const SEEN_AFTER: Duration = Duration::from_secs(2);
/// A pointer that moves less than this is resting.
const STILL: f64 = 2.0;
/// The page has this long to say how large a message is, and to take it away.
const PAGE_ANSWERS: Duration = Duration::from_secs(3);

/// How high it is, small and open (as in the page: `--pop-small`, `--pop-open`).
const HEIGHTS: (f64, f64) = (32.0, 54.0);

/// Where the pointer is, from the middle of the pop-up's lower edge: to the right, and up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// Is there somebody to see it?
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presence {
    Here,
    /// The screen is locked, nobody has touched the computer for a while, or a
    /// film, a game or a presentation is on: it waits.
    Away,
}

/// What the window has to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Show {
        id: u64,
        message: Box<Message>,
    },
    Open {
        id: u64,
        on: bool,
    },
    Leave {
        id: u64,
    },
    /// It takes the mouse from here on, or lets it through again.
    Catch(bool),
}

/// What was pressed on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Key(Does),
    /// Its ×.
    Close,
    /// The open card, beside its keys.
    Card,
    /// The small form (a finger, say: a pointer has opened it by then).
    Tap,
}

struct Showing {
    id: u64,
    news: News,
    message: Message,
    /// How wide it is, small and open, once the page has laid it out; and since when.
    up: Option<(f64, f64, Instant)>,
    asked: Instant,
    /// So much longer, while it's small. None: until it's answered.
    left: Option<Duration>,
    open: Option<Instant>,
    /// The pointer: where it was last, when it last moved, and since when it's on it or off it.
    at: Option<Point>,
    moved: Option<Instant>,
    on_since: Option<Instant>,
    off_since: Option<Instant>,
    leaving: Option<Instant>,
}

#[derive(Default)]
pub struct Stage {
    now: Option<Showing>,
    waiting: VecDeque<News>,
    /// What came while nobody was there: questions as they are, the rest counted.
    questions: Vec<News>,
    arrived: u64,
    stopped: u64,
    /// Set when it's that way: `Showing` is only half of the answer.
    away: bool,
    catching: bool,
    ids: u64,
    ticked: Option<Instant>,
}

/// These wait for somebody; of the others only what arrived and what stopped is told afterwards.
fn counts(news: &News) -> (u64, u64) {
    match news {
        News::Arrived { what, .. } => (what.count(), 0),
        News::Stopped { .. } => (0, 1),
        _ => (0, 0),
    }
}

impl Stage {
    /// Is there anything to look after? (When nothing shows and nothing waits, nothing looks.)
    pub fn busy(&self) -> bool {
        self.now.is_some() || !self.waiting.is_empty() || self.held()
    }

    /// Something waits for somebody to be there.
    pub fn held(&self) -> bool {
        !self.questions.is_empty() || self.arrived + self.stopped > 0
    }

    /// Is it on screen, so that the pointer matters?
    pub fn showing(&self) -> bool {
        self.now.is_some()
    }

    /// Something happened. `presence`: right now.
    pub fn tell(&mut self, news: News, presence: Presence, now: Instant) -> Vec<Act> {
        let kind = news.kind();
        if presence == Presence::Away || self.away {
            self.away = true;
            self.hold(news);
            return Vec::new();
        }
        // The same kind: the newer one takes the older one's place, at once and where it stands
        // (not the one somebody is just reading)
        self.waiting.retain(|n| n.kind() != kind || kind.asks());
        if let Some(s) = &mut self.now
            && s.message.kind == kind
            && !kind.asks()
            && s.leaving.is_none()
            && s.open.is_none()
        {
            return self.show(news, now);
        }
        // A question comes before the news, but behind the questions that wait already
        let at = if kind.asks() { self.waiting.iter().filter(|n| n.kind().asks()).count() } else { self.waiting.len() };
        self.waiting.insert(at, news);
        self.next(now)
    }

    fn hold(&mut self, news: News) {
        if news.kind().asks() {
            self.questions.push(news);
            return;
        }
        let (arrived, stopped) = counts(&news);
        self.arrived += arrived;
        self.stopped += stopped;
    }

    /// Answered somewhere else, taken back, or out of date: gone from here too.
    pub fn drop_if(&mut self, over: impl Fn(&News) -> bool, now: Instant) -> Vec<Act> {
        self.waiting.retain(|n| !over(n));
        self.questions.retain(|n| !over(n));
        match &self.now {
            Some(s) if over(&s.news) => self.leave(now),
            _ => Vec::new(),
        }
    }

    /// The page is there (again): the message it's to show, with its whole time.
    pub fn again(&mut self, now: Instant) -> Option<(u64, Message)> {
        let s = self.now.as_mut().filter(|s| s.leaving.is_none())?;
        (s.asked, s.up, s.open) = (now, None, None);
        Some((s.id, s.message.clone()))
    }

    /// Ithmo itself is in front now, and says it: everything that shows or waits
    /// leaves this stage.
    pub fn hand_over(&mut self, now: Instant) -> (Vec<News>, Vec<Act>) {
        let mut all: Vec<News> = self.now.iter().filter(|s| s.leaving.is_none()).map(|s| s.news.clone()).collect();
        all.extend(self.waiting.drain(..));
        all.append(&mut self.questions);
        (self.arrived, self.stopped, self.away) = (0, 0, false);
        (all, self.leave(now))
    }

    /// The page has laid it out: this wide, small and open. From here on it can be seen.
    pub fn sized(&mut self, id: u64, small: f64, open: f64, now: Instant) {
        if let Some(s) = self.now.as_mut().filter(|s| s.id == id && s.leaving.is_none()) {
            let since = s.up.map_or(now, |(.., since)| since);
            s.up = Some((small, open, since));
        }
    }

    /// The page has taken it away.
    pub fn gone(&mut self, id: u64, now: Instant) -> Vec<Act> {
        if self.now.as_ref().is_some_and(|s| s.id == id && s.leaving.is_some()) {
            self.now = None;
        }
        self.next(now)
    }

    /// Something was pressed on it. What to do about it, and what it was about.
    pub fn press(&mut self, id: u64, press: Press, now: Instant) -> (Option<(News, Press)>, Vec<Act>) {
        let Some(s) = self.now.as_mut().filter(|s| s.id == id && s.leaving.is_none()) else { return (None, vec![]) };
        let up = s.up.is_some_and(|(.., since)| now.saturating_duration_since(since) >= GUARD);
        match (press, s.open) {
            (Press::Tap, None) if up => (None, self.open(now)),
            // (nobody presses Accept by mistake: it has only just opened under the finger)
            (Press::Key(_) | Press::Close | Press::Card, Some(at)) if now.saturating_duration_since(at) >= GUARD => {
                let news = s.news.clone();
                let acts = self.leave(now);
                ((press != Press::Close).then_some((news, press)), acts)
            }
            _ => (None, vec![]),
        }
    }

    /// Many times a second while it shows; every few seconds while something waits.
    pub fn tick(&mut self, pointer: Option<Point>, presence: Presence, now: Instant) -> Vec<Act> {
        let passed = self.ticked.replace(now).map_or(Duration::ZERO, |t| now.saturating_duration_since(t));
        let mut acts = Vec::new();
        if self.away && presence == Presence::Here {
            acts.extend(self.back(now));
        }
        let Some(s) = &mut self.now else { return acts };
        // A page that doesn't answer isn't waited for
        let since = s.leaving.or(s.up.is_none().then_some(s.asked));
        if since.is_some_and(|t| now.saturating_duration_since(t) >= PAGE_ANSWERS) {
            self.now = None;
            acts.push(self.catch(false));
            acts.extend(self.next(now));
            return acts;
        }
        let Some((small, open, since)) = s.up.filter(|_| s.leaving.is_none()) else { return acts };
        // The pointer: moved? On it?
        let far = |a: Point, b: Point| (a.x - b.x).abs() > STILL || (a.y - b.y).abs() > STILL;
        match (s.at, pointer) {
            // (where it rests when the pop-up comes up doesn't count as pointing at it)
            (None, _) => s.at = pointer,
            (Some(was), Some(at)) if far(was, at) => (s.at, s.moved) = (Some(at), Some(now)),
            _ => {}
        }
        let (wide, high) = if s.open.is_some() { (open, HEIGHTS.1) } else { (small, HEIGHTS.0) };
        let on = pointer.is_some_and(|p| p.x.abs() <= wide / 2.0 && (0.0..=high).contains(&p.y));
        let points = on && s.moved.is_some();
        (s.on_since, s.off_since) =
            if points { (s.on_since.or(Some(now)), None) } else { (None, s.off_since.or(Some(now))) };
        let lasts = |since: Option<Instant>, d| since.is_some_and(|t| now.saturating_duration_since(t) >= d);
        if s.open.is_some() {
            if lasts(s.off_since, CLOSES_AFTER) || lasts(s.moved.or(s.open), RESTING) {
                acts.extend(self.close(now));
            }
        } else if lasts(s.on_since, OPENS_AFTER) {
            acts.extend(self.open(now));
        } else if let Some(left) = &mut s.left {
            // Its clock stands still while it's open
            *left = left.saturating_sub(passed);
            if left.is_zero() {
                acts.extend(self.leave(now));
            }
        }
        let caught = self.now.as_ref().is_some_and(|s| s.leaving.is_none()) && on && lasts(Some(since), GUARD);
        if caught != self.catching {
            acts.push(self.catch(caught));
        }
        acts
    }

    /// Somebody is there again: the questions, then what arrived and stopped, once and together.
    fn back(&mut self, now: Instant) -> Vec<Act> {
        self.away = false;
        self.waiting.extend(self.questions.drain(..));
        let (files, stopped) = (std::mem::take(&mut self.arrived), std::mem::take(&mut self.stopped));
        if files + stopped > 0 {
            self.waiting.push_back(News::WhileAway { files, stopped });
        }
        self.next(now)
    }

    fn catch(&mut self, on: bool) -> Act {
        self.catching = on;
        Act::Catch(on)
    }

    fn open(&mut self, now: Instant) -> Vec<Act> {
        let Some(s) = &mut self.now else { return vec![] };
        s.open = Some(now);
        s.moved = Some(now);
        s.off_since = None;
        vec![Act::Open { id: s.id, on: true }]
    }

    fn close(&mut self, _now: Instant) -> Vec<Act> {
        let Some(s) = &mut self.now else { return vec![] };
        (s.open, s.on_since, s.moved) = (None, None, None);
        s.left = s.left.map(|_| GOES_AFTER);
        vec![Act::Open { id: s.id, on: false }]
    }

    fn leave(&mut self, now: Instant) -> Vec<Act> {
        let Some(s) = self.now.as_mut().filter(|s| s.leaving.is_none()) else { return vec![] };
        s.leaving = Some(now);
        let mut acts = vec![Act::Leave { id: s.id }];
        if self.catching {
            acts.push(self.catch(false));
        }
        acts
    }

    fn show(&mut self, news: News, now: Instant) -> Vec<Act> {
        self.ids += 1;
        let message = news.message();
        let left = message.stays.map(Duration::from_millis);
        self.now = Some(Showing {
            id: self.ids,
            news,
            message: message.clone(),
            up: None,
            asked: now,
            left,
            open: None,
            at: None,
            moved: None,
            on_since: None,
            off_since: None,
            leaving: None,
        });
        let mut acts = vec![Act::Show { id: self.ids, message: Box::new(message) }];
        if self.catching {
            acts.push(self.catch(false));
        }
        acts
    }

    /// The next one, if its turn has come.
    fn next(&mut self, now: Instant) -> Vec<Act> {
        let Some(first) = self.waiting.front() else { return vec![] };
        let Some(s) = &self.now else {
            let news = self.waiting.pop_front().expect("the first one");
            return self.show(news, now);
        };
        // A question doesn't wait for news that nobody is looking at
        if first.kind().asks() && !s.message.kind.asks() && s.open.is_none() && s.leaving.is_none() {
            let seen = s.up.is_some_and(|(.., since)| now.saturating_duration_since(since) >= SEEN_AFTER);
            if !seen {
                let again = s.news.clone();
                self.waiting.insert(1, again);
            }
            return self.leave(now);
        }
        vec![]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use portal_core::ids::TransferId;
    use portal_core::news::Arrived;

    const MS: Duration = Duration::from_millis(1);
    /// On it, small and open; beside it.
    const ON: Point = Point { x: 10.0, y: 16.0 };
    const HIGH: Point = Point { x: 180.0, y: 50.0 };
    const OFF: Point = Point { x: 10.0, y: 80.0 };

    fn sent() -> News {
        News::ClipboardSent { to: vec!["Desk PC".into()], files: None }
    }
    fn stopped(n: u64) -> News {
        News::Stopped { transfer: TransferId::from_number(n), why: format!("reason {n}") }
    }
    fn arrived(n: u64, files: usize) -> News {
        let names: Vec<String> = (0..files).map(|i| format!("{i}.pdf")).collect();
        let what = Arrived::of(names.iter().map(|n| (&**n, false)));
        let (from, place) = ("Desk PC".into(), "Downloads".into());
        News::Arrived { transfer: TransferId::from_number(n), from, what, place, asks: false }
    }
    fn asks(n: u64) -> News {
        let what = "3 files, 24 MB".into();
        News::WantsToSend { transfer: TransferId::from_number(n), from: "Anna’s laptop".into(), laptop: true, what }
    }

    /// A stage with a clock and a page that answers at once.
    struct Play {
        stage: Stage,
        now: Instant,
        pointer: Option<Point>,
        presence: Presence,
        said: Vec<String>,
    }

    impl Play {
        fn new() -> Self {
            let (stage, now) = (Stage::default(), Instant::now());
            Self { stage, now, pointer: Some(Point { x: 900.0, y: 500.0 }), presence: Presence::Here, said: vec![] }
        }

        fn act(&mut self, acts: Vec<Act>) {
            for a in acts {
                match a {
                    Act::Show { id, message } => {
                        self.said.push(format!("show {}", message.title.whole()));
                        self.stage.sized(id, 150.0, 400.0, self.now);
                    }
                    Act::Open { on, .. } => self.said.push(if on { "open".into() } else { "small".into() }),
                    Act::Leave { id } => {
                        self.said.push("leave".into());
                        let more = self.stage.gone(id, self.now);
                        self.act(more);
                    }
                    Act::Catch(on) => {
                        self.said.push(if on { "takes the mouse".into() } else { "lets it through".into() })
                    }
                }
            }
        }

        fn tell(&mut self, news: News) -> &mut Self {
            let acts = self.stage.tell(news, self.presence, self.now);
            self.act(acts);
            self
        }

        /// So much time passes, looked at 30 times a second.
        fn wait(&mut self, ms: u64) -> &mut Self {
            let end = self.now + Duration::from_millis(ms);
            while self.now < end {
                self.now = (self.now + 33 * MS).min(end);
                let acts = self.stage.tick(self.pointer, self.presence, self.now);
                self.act(acts);
            }
            self
        }

        fn to(&mut self, p: Point) -> &mut Self {
            self.pointer = Some(p);
            self
        }

        fn press(&mut self, press: Press) -> Option<(News, Press)> {
            let id = self.stage.now.as_ref().map_or(0, |s| s.id);
            let (what, acts) = self.stage.press(id, press, self.now);
            self.act(acts);
            what
        }

        /// What it did since the last time.
        fn did(&mut self) -> Vec<String> {
            std::mem::take(&mut self.said)
        }
    }

    #[test]
    fn a_message_comes_stays_for_its_time_and_goes() {
        let mut p = Play::new();
        p.tell(sent()).wait(2400);
        assert_eq!(p.did(), ["show Clipboard sent"]);
        p.wait(200);
        assert_eq!(p.did(), ["leave"]);
        assert!(!p.stage.busy(), "and nothing looks any more");
    }

    #[test]
    fn pointed_at_it_opens_and_its_clock_stands_still() {
        let mut p = Play::new();
        p.tell(stopped(1)).wait(1000).to(ON).wait(60);
        assert_eq!(p.did(), ["show Transfer stopped", "takes the mouse"], "passing by doesn't open it");
        p.wait(80);
        assert_eq!(p.did(), ["open"]);
        // Read for a while, moving about on it: it's larger now
        for _ in 0..8 {
            p.to(HIGH).wait(1500).to(ON).wait(1500);
        }
        assert_eq!(p.did(), Vec::<String>::new(), "much longer than its eight seconds");
        p.to(OFF).wait(330);
        assert_eq!(p.did(), ["lets it through"]);
        p.to(ON).wait(100).to(OFF).wait(300);
        assert_eq!(p.did(), ["takes the mouse", "lets it through"], "back in time: still open");
        p.wait(150);
        assert_eq!(p.did(), ["small"]);
        p.wait(1900);
        assert_eq!(p.did(), Vec::<String>::new());
        p.wait(150);
        assert_eq!(p.did(), ["leave"], "two seconds after it was small again");
    }

    #[test]
    fn a_resting_pointer_doesnt_open_it_and_doesnt_keep_it_open() {
        let mut p = Play::new();
        p.to(ON).tell(stopped(1)).wait(3000);
        assert_eq!(p.did(), ["show Transfer stopped", "takes the mouse"], "it came up under a resting pointer");
        p.to(Point { x: 11.0, ..ON }).wait(300);
        assert_eq!(p.did(), Vec::<String>::new(), "a hand on the table");
        p.to(Point { x: 20.0, ..ON }).wait(150);
        assert_eq!(p.did(), ["open"], "now it's meant");
        p.wait(9700);
        assert_eq!(p.did(), Vec::<String>::new());
        p.wait(400);
        assert_eq!(p.did(), ["small"], "nobody has moved for ten seconds");
        p.wait(2100);
        assert_eq!(p.did(), ["leave", "lets it through"]);
    }

    #[test]
    fn a_click_in_the_first_moment_goes_to_what_was_there() {
        let mut p = Play::new();
        p.to(OFF).wait(50);
        p.tell(asks(1)).wait(40).to(ON).wait(260);
        assert_eq!(
            p.did(),
            ["show Anna’s laptop wants to send", "open"],
            "it's open already, and still lets clicks through"
        );
        p.wait(130);
        assert_eq!(p.did(), ["takes the mouse"]);
    }

    #[test]
    fn nothing_on_it_takes_a_click_right_after_it_opened() {
        let mut p = Play::new();
        p.tell(asks(1)).wait(1000).to(ON).wait(130);
        assert_eq!(p.did(), ["show Anna’s laptop wants to send", "takes the mouse", "open"]);
        let accept = Press::Key(Does::Accept);
        assert_eq!(p.press(accept), None, "a click that was on its way");
        p.wait(200);
        assert_eq!(p.press(accept), None);
        p.wait(300);
        assert_eq!(p.press(accept), Some((asks(1), accept)));
        assert_eq!(p.did(), ["leave", "lets it through"]);
        assert_eq!(p.press(accept), None, "once");
    }

    #[test]
    fn a_tap_opens_it_and_its_cross_only_closes() {
        let mut p = Play::new();
        p.tell(stopped(1));
        assert_eq!(p.press(Press::Tap), None);
        assert_eq!(p.did(), ["show Transfer stopped"], "too soon");
        p.wait(500);
        assert_eq!(p.press(Press::Tap), None);
        assert_eq!(p.did(), ["open"]);
        p.wait(390);
        assert_eq!(p.press(Press::Close), None);
        assert_eq!(p.did(), Vec::<String>::new());
        p.wait(20);
        assert_eq!(p.press(Press::Close), None, "nothing to do about it");
        assert_eq!(p.did(), ["leave"]);
    }

    #[test]
    fn a_question_stays_until_its_answered_or_taken_back() {
        let mut p = Play::new();
        p.tell(asks(1)).wait(120_000);
        assert_eq!(p.did(), ["show Anna’s laptop wants to send"]);
        // News waits for it, and so does the next question
        p.tell(sent()).tell(asks(2)).wait(5000);
        assert_eq!(p.did(), Vec::<String>::new());
        let first = |n: &News| *n == asks(1);
        let acts = p.stage.drop_if(first, p.now);
        p.act(acts);
        assert_eq!(p.did(), ["leave", "show Anna’s laptop wants to send"], "taken back over there: the second one");
        let acts = p.stage.drop_if(|n| *n == asks(2), p.now);
        p.act(acts);
        assert_eq!(p.did(), ["leave", "show Clipboard sent"]);
    }

    #[test]
    fn a_question_comes_before_news_that_nobody_is_reading() {
        let mut p = Play::new();
        p.tell(stopped(1)).wait(500).tell(asks(1));
        assert_eq!(p.did(), ["show Transfer stopped", "leave", "show Anna’s laptop wants to send"]);
        let acts = p.stage.drop_if(|n| n.kind().asks(), p.now);
        p.act(acts);
        assert_eq!(p.did(), ["leave", "show Transfer stopped"], "it was there for half a second: once more");
        p.wait(3000).tell(asks(2));
        let acts = p.stage.drop_if(|n| n.kind().asks(), p.now);
        p.act(acts);
        assert_eq!(p.did(), ["leave", "show Anna’s laptop wants to send", "leave"], "long enough: that was it");
        // Somebody is reading: it waits until they've done
        p.tell(stopped(3)).wait(500).to(ON).wait(200).tell(asks(3)).wait(3000);
        assert_eq!(p.did(), ["show Transfer stopped", "takes the mouse", "open"]);
        p.to(OFF).wait(500);
        assert_eq!(p.did(), ["lets it through", "small"]);
        p.wait(2100);
        assert_eq!(p.did(), ["leave", "show Anna’s laptop wants to send"]);
    }

    #[test]
    fn a_newer_one_of_the_same_kind_takes_its_place() {
        let mut p = Play::new();
        p.tell(stopped(1)).wait(5000).tell(stopped(2)).wait(5000);
        assert_eq!(p.did(), ["show Transfer stopped", "show Transfer stopped"], "with its whole time");
        assert_eq!(p.stage.now.as_ref().map(|s| s.message.line.clone()).as_deref(), Some("reason 2"));
        // Not while somebody reads the older one; of those that wait only the newest comes
        p.to(ON).wait(200).tell(stopped(3)).tell(stopped(4)).wait(500);
        assert_eq!(p.did(), ["takes the mouse", "open"]);
        p.to(OFF).wait(3000);
        assert_eq!(p.stage.now.as_ref().map(|s| s.message.line.clone()).as_deref(), Some("reason 4"));
        assert_eq!(p.did(), ["lets it through", "small", "leave", "show Transfer stopped"]);
    }

    #[test]
    fn different_ones_come_one_after_the_other() {
        let mut p = Play::new();
        p.tell(sent()).tell(arrived(1, 1)).tell(stopped(1)).wait(2600).wait(8100).wait(8100);
        assert_eq!(
            p.did(),
            ["show Clipboard sent", "leave", "show 0.pdf arrived", "leave", "show Transfer stopped", "leave"]
        );
    }

    /// The screen is locked, or a film is on: questions wait, what arrived is said once.
    #[test]
    fn what_came_while_nobody_was_there_is_said_together() {
        let mut p = Play::new();
        p.presence = Presence::Away;
        p.tell(arrived(1, 3)).tell(sent()).tell(asks(1)).tell(arrived(2, 2)).tell(stopped(3)).wait(60_000);
        assert_eq!(p.did(), Vec::<String>::new());
        assert!(p.stage.busy() && p.stage.held() && !p.stage.showing(), "asked about every few seconds, not more");
        p.presence = Presence::Here;
        p.wait(100);
        assert_eq!(p.did(), ["show Anna’s laptop wants to send"], "the question first; the sent clipboard is old news");
        let acts = p.stage.drop_if(|n| n.kind().asks(), p.now);
        p.act(acts);
        assert_eq!(p.did(), ["leave", "show 5 files arrived"]);
        assert_eq!(
            p.stage.now.as_ref().map(|s| s.message.line.clone()).as_deref(),
            Some("While you were away · 1 transfer stopped")
        );
        // From now on as usual
        p.wait(8100).tell(arrived(4, 1));
        assert_eq!(p.did(), ["leave", "show 0.pdf arrived"]);
    }

    #[test]
    fn with_ithmo_in_front_nothing_stays_here() {
        let mut p = Play::new();
        p.tell(asks(1)).tell(sent()).tell(stopped(1)).wait(500);
        let (left, acts) = p.stage.hand_over(p.now);
        assert_eq!(left, [asks(1), sent(), stopped(1)], "in the order they'd have come");
        p.act(acts);
        assert_eq!(p.did(), ["show Anna’s laptop wants to send", "leave"]);
        assert!(!p.stage.busy());
    }

    #[test]
    fn a_question_thats_answered_meanwhile_never_shows() {
        let mut p = Play::new();
        p.presence = Presence::Away;
        p.tell(asks(1)).wait(1000);
        let acts = p.stage.drop_if(|n| *n == asks(1), p.now);
        p.act(acts);
        p.presence = Presence::Here;
        p.wait(1000);
        assert_eq!(p.did(), Vec::<String>::new());
        assert!(!p.stage.busy());
    }

    /// The page doesn't answer (its process went, say): the next message has its turn all the same.
    #[test]
    fn a_page_that_doesnt_answer_isnt_waited_for() {
        let (mut stage, t0) = (Stage::default(), Instant::now());
        let show = stage.tell(stopped(1), Presence::Here, t0);
        assert!(matches!(show[..], [Act::Show { id: 1, .. }]));
        assert!(stage.tell(sent(), Presence::Here, t0).is_empty());
        assert!(stage.tick(None, Presence::Here, t0 + 2900 * MS).is_empty());
        let acts = stage.tick(None, Presence::Here, t0 + 3100 * MS);
        assert!(matches!(acts[..], [Act::Catch(false), Act::Show { id: 2, .. }]), "{acts:?}");
        // …nor one that doesn't take it away
        stage.sized(2, 100.0, 200.0, t0 + 3100 * MS);
        stage.tick(None, Presence::Here, t0 + 3200 * MS);
        let acts = stage.tick(None, Presence::Here, t0 + 6000 * MS);
        assert!(matches!(acts[..], [Act::Leave { id: 2 }]), "{acts:?}");
        stage.tick(None, Presence::Here, t0 + 9100 * MS);
        assert!(!stage.busy());
    }
}
