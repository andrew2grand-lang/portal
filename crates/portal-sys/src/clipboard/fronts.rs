//! Which apps were in front lately (Mission 12, the review of the whole). A Mac says
//! of a copy only which app is in front when it's looked at, up to half a second
//! later: whoever had copied a password in Chrome and gone on to another app by then
//! had copied it "in the other app", and it went across. The system tells of each
//! change by itself. Nothing is asked about windows, and nothing is kept but the
//! last few apps' ids.

use std::collections::VecDeque;
use std::time::Instant;

/// More than anybody goes through within half a second.
const KEPT: usize = 8;

/// The apps by id, newest first, and since when each was in front. The first still is.
#[derive(Debug, Default)]
pub struct Fronts(VecDeque<(Option<String>, Instant)>);

impl Fronts {
    /// This app has come to the front.
    pub fn came(&mut self, app: Option<String>, at: Instant) {
        self.0.push_front((app, at));
        self.0.truncate(KEPT);
    }

    /// All that were in front at some time since then, newest first.
    pub fn since(&self, then: Instant) -> Vec<String> {
        let until = std::iter::once(None).chain(self.0.iter().map(|(_, at)| Some(*at)));
        let there = self.0.iter().zip(until).take_while(|(_, until)| until.is_none_or(|until| until > then));
        there.filter_map(|((app, _), _)| app.clone()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn who_was_in_front_since_the_last_look() {
        let began = Instant::now();
        let at = |ms| began + Duration::from_millis(ms);
        let mut fronts = Fronts::default();
        assert_eq!(fronts.since(began), [""; 0]);
        for (app, ms) in [(Some("notes"), 0), (Some("chrome"), 1000), (None, 1300), (Some("mail"), 1400)] {
            fronts.came(app.map(Into::into), at(ms));
        }
        assert_eq!(fronts.since(at(1450)), ["mail"], "it still is");
        assert_eq!(fronts.since(at(1200)), ["mail", "chrome"], "(one without an id says nothing)");
        assert_eq!(fronts.since(at(1000)), ["mail", "chrome"], "notes had gone just then");
        assert_eq!(fronts.since(at(999)), ["mail", "chrome", "notes"]);
        for n in 0..100 {
            fronts.came(Some(n.to_string()), at(2000 + n));
        }
        assert_eq!(fronts.since(began).len(), KEPT);
    }
}
