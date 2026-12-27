//! What was on the clipboard before a private copy (Mission 11 §7.3).
//!
//! A dictation app types by way of the clipboard: it puts its text there,
//! marked private, and half a second to a second later what was there before.
//! Neither is a copy that a person made: the first isn't worth a note ("Not
//! shared"), the second isn't a new copy, whether it was sent the first time
//! or not. So what was there is remembered from the first look on, and a
//! private copy counts once it has stayed.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use crate::clip::{Contents, Print, Read, app_label, fingerprint};

/// After a private copy, going back to what was there before it within this
/// long is no new copy (the owner's PC: 0.49 to 1.01 s, 35 times).
const WENT_BACK: Duration = Duration::from_secs(3);
/// A private copy that's still there after this long was made by a person.
/// (Looks are half a second apart: in practice 1.5 to 2 s.)
const STAYED: Duration = Duration::from_millis(1400);
/// So many held back are remembered (by their fingerprints, until Ithmo closes).
const HELD_KEPT: usize = 32;

/// What the clipboard holds, as far as it can be told again.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum There {
    /// Nothing, files, or not looked at.
    #[default]
    Unknown,
    /// A copy, by its fingerprint.
    Copy(Print),
    Private,
}

impl There {
    pub(super) fn of(contents: &Contents, private: bool) -> Self {
        if private { Self::Private } else { fingerprint(contents).map_or(Self::Unknown, Self::Copy) }
    }

    fn found(read: &Read) -> Self {
        match read {
            Read::Private { .. } => Self::Private,
            Read::Contents { contents, .. } => Self::of(contents, false),
            Read::Empty | Read::Busy | Read::Files(_) => Self::Unknown,
        }
    }
}

/// A private copy nobody has been told of yet.
#[derive(Debug, PartialEq)]
pub(super) struct Fresh {
    at: Instant,
    /// What was there when it came was private too.
    over_private: bool,
    /// It was the only change since the last look: nothing came and went in between.
    alone: bool,
    pub marker: String,
    pub source: Option<String>,
    pub from: FromApp,
}

/// The app in front when a private copy was found, for one whose mark doesn't
/// say (most don't): its id, and what people call the one that made the copy.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct FromApp {
    pub front: Option<String>,
    pub called: Option<String>,
}

impl FromApp {
    /// "Tor Browser". `source`: what its mark says.
    pub(super) fn name(&self, source: Option<&str>) -> Option<String> {
        self.called.clone().or_else(|| app_label(source.or(self.front.as_deref())))
    }

    /// What tells it from other apps.
    pub(super) fn key<'a>(&'a self, source: Option<&'a str>) -> Option<&'a str> {
        source.or(self.front.as_deref()).or(self.called.as_deref())
    }
}

#[derive(Debug, Default)]
pub(super) struct Before {
    there: There,
    /// The copies that Ithmo held back itself, newest first, and why: nothing on
    /// the clipboard says so (Mission 12, item 24).
    held: VecDeque<(Print, String)>,
    /// What was there before the last private copy (or before several in a
    /// row), and when that one came.
    before: Option<(There, Instant)>,
    fresh: Option<Fresh>,
}

impl Before {
    /// What was there already when Ithmo began to look.
    pub(super) fn found(&mut self, read: &Read, print: Option<Print>) {
        *self = Self { there: There::found(read), held: std::mem::take(&mut self.held), ..Default::default() };
        self.hold(read, print);
    }

    /// Copied from a browser and held back, it can come back as a plain text like
    /// any other: a dictation app puts back the words, and not that they're from
    /// there; and Windows' clipboard history has it, too. It's still what it was.
    /// (From a web page they're the page's words, and the browser says so.)
    pub(super) fn still_held(&self, read: Read, print: Option<Print>) -> Read {
        let Read::Contents { ours: false, beside, .. } = &read else { return read };
        match self.held.iter().find(|(held, _)| beside.page.is_none() && Some(*held) == print) {
            Some((_, marker)) => Read::Private { marker: marker.clone(), source: None },
            None => read,
        }
    }

    /// What was held back lately.
    pub(super) fn held(&self) -> Vec<Print> {
        self.held.iter().map(|(print, _)| *print).collect()
    }

    /// Remembers one that was held back.
    fn hold(&mut self, read: &Read, print: Option<Print>) {
        if let (Read::Private { marker, .. }, Some(print)) = (read, print) {
            self.held.retain(|(held, _)| *held != print);
            self.held.push_front((print, marker.clone()));
            self.held.truncate(HELD_KEPT);
        }
    }

    /// Ithmo put this there itself.
    pub(super) fn wrote(&mut self, there: There) {
        (self.there, self.fresh) = (there, None);
    }

    /// A change, and what's there now; `alone`: the only one since the last
    /// look; `print`: what it says, where Ithmo could read it. True: it only went
    /// back to what was there before a private copy.
    pub(super) fn went_back(
        &mut self,
        read: &Read,
        print: Option<Print>,
        from: FromApp,
        alone: bool,
        now: Instant,
    ) -> bool {
        let fresh = self.fresh.take();
        let lately = |(_, at): &(There, Instant)| now.saturating_duration_since(*at) < WENT_BACK;
        // (somebody dictates into a browser: an ordinary copy that comes back with that one in
        // front looks as if it were from there)
        if let Some(copy) = print.map(There::Copy)
            && self.before.as_ref().is_some_and(|b| b.0 == copy && lately(b))
        {
            (self.there, self.before) = (copy, None);
            return true;
        }
        self.hold(read, print);
        let there = There::found(read);
        let was = std::mem::replace(&mut self.there, there);
        match read {
            Read::Private { marker, source } => {
                // (a password is there, and somebody dictates: it comes back as a private copy)
                if fresh.is_some_and(|f| f.over_private) {
                    return true;
                }
                let over_private = was == There::Private;
                let before = match self.before.take().filter(lately) {
                    Some((before, _)) if over_private => before,
                    _ => was,
                };
                self.before = Some((before, now));
                let (marker, source) = (marker.clone(), source.clone());
                self.fresh = Some(Fresh { at: now, over_private, alone, marker, source, from });
                false
            }
            Read::Contents { .. } => {
                self.before = None;
                false
            }
            Read::Empty | Read::Busy | Read::Files(_) => false,
        }
    }

    /// A private copy like the last one, right after it: the same one reported
    /// again, or a password put back over a dictation. Which of the two can't
    /// be told when there was a private one before, so it isn't said again.
    pub(super) fn again(&mut self) {
        self.fresh.take_if(|f| f.over_private);
    }

    /// The private copy that's still there after a while: once for each. One
    /// from no app that's known, found where a private one was already, may be
    /// that one put back, by a dictation that came and went between two looks.
    /// (Not when it was the only change since the last one.)
    pub(super) fn stayed(&mut self, now: Instant) -> Option<Fresh> {
        self.fresh
            .take_if(|f| now.saturating_duration_since(f.at) >= STAYED)
            .filter(|f| !f.over_private || f.alone || f.source.is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: Duration = Duration::from_millis(1);

    fn copy(words: &str) -> Read {
        let contents = Contents { text: Some(words.into()), ..Default::default() };
        Read::Contents { contents, ours: false, beside: Default::default() }
    }

    fn private(app: Option<&str>) -> Read {
        Read::Private { marker: "mark".into(), source: app.map(Into::into) }
    }

    fn print(read: &Read) -> Option<Print> {
        if let Read::Contents { contents, .. } = read { fingerprint(contents) } else { None }
    }

    fn one(b: &mut Before, read: &Read, alone: bool, at: Instant) -> bool {
        b.went_back(read, print(read), FromApp::default(), alone, at)
    }

    /// Plays what's found, each this long after the start and each the only
    /// change since the last look; which of them only went back?
    fn play(b: &mut Before, t0: Instant, found: &[(u32, Read)]) -> Vec<bool> {
        found.iter().map(|(at, read)| one(b, read, true, t0 + *at * MS)).collect()
    }

    #[test]
    fn what_was_there_before_a_private_copy_and_comes_back_isnt_new() {
        let (mut b, t0) = (Before::default(), Instant::now());
        let there = copy("a screenshot from eleven minutes ago");
        b.found(&there, print(&there));
        let same = || copy("a screenshot from eleven minutes ago");
        let found = [(50_000, private(None)), (50_500, same()), (60_000, private(None)), (61_000, same())];
        assert_eq!(play(&mut b, t0, &found), [false, true, false, true]);
        assert_eq!(b.stayed(t0 + 70_000 * MS), None, "and nobody has to be told");
    }

    #[test]
    fn anything_else_after_a_private_copy_is_new() {
        let (mut b, t0) = (Before::default(), Instant::now());
        let found = [(0, copy("one")), (5_000, private(None)), (5_500, copy("two")), (5_900, copy("one"))];
        assert_eq!(play(&mut b, t0, &found), [false; 4], "back to one after two was copied: a person did that");
        let found = [(20_000, private(None)), (23_000, copy("one"))];
        assert_eq!(play(&mut b, t0, &found), [false; 2], "three seconds later it's a copy of its own");
        let mut b = Before::default();
        let found = [(0, Read::Files(vec!["/a".into()])), (5_000, private(None)), (5_500, copy("one"))];
        assert_eq!(play(&mut b, t0, &found), [false; 3], "files aren't told apart");
    }

    #[test]
    fn a_private_copy_counts_once_it_has_stayed_and_once_only() {
        let (mut b, t0) = (Before::default(), Instant::now());
        let found = [(0, copy("one")), (5_000, private(Some("keepassxc.exe")))];
        play(&mut b, t0, &found);
        assert_eq!(b.stayed(t0 + 6_000 * MS), None, "not yet");
        let stayed = b.stayed(t0 + 6_500 * MS).expect("it's still there");
        assert_eq!(stayed.source.as_deref(), Some("keepassxc.exe"));
        assert_eq!(b.stayed(t0 + 7_000 * MS), None, "once");
        // (a slow program puts it back only now)
        assert!(one(&mut b, &copy("one"), true, t0 + 7_900 * MS));
    }

    #[test]
    fn a_password_thats_put_back_isnt_a_second_private_copy() {
        let (mut b, t0) = (Before::default(), Instant::now());
        play(&mut b, t0, &[(0, copy("one")), (5_000, private(Some("keepassxc.exe")))]);
        assert!(b.stayed(t0 + 6_500 * MS).is_some());
        // dictated over the password, which comes back without its owner's name
        let found = [(20_000, private(Some("dictation.exe"))), (20_600, private(None))];
        assert_eq!(play(&mut b, t0, &found), [false, true]);
        assert_eq!(b.stayed(t0 + 30_000 * MS), None);
        // and once more
        assert_eq!(play(&mut b, t0, &[(40_000, private(None)), (41_000, private(None))]), [false, true]);
        assert_eq!(b.stayed(t0 + 50_000 * MS), None);
        // both between two looks: all that's found is the password, from nobody knows where
        assert!(!one(&mut b, &private(None), false, t0 + 50_000 * MS));
        assert_eq!(b.stayed(t0 + 51_500 * MS), None);
        // another password, a while later, is noted
        play(&mut b, t0, &[(60_000, private(Some("bitwarden.exe")))]);
        assert!(b.stayed(t0 + 61_500 * MS).is_some());
        // …and one from an app that has no name, if nothing can have been in between
        play(&mut b, t0, &[(70_000, private(None))]);
        assert!(b.stayed(t0 + 71_500 * MS).is_some());
    }

    #[test]
    fn several_private_ones_in_a_row_go_back_to_what_was_there_before_all_of_them() {
        let (mut b, t0) = (Before::default(), Instant::now());
        let found = [(0, copy("one")), (5_000, private(None)), (7_000, private(None)), (8_500, copy("one"))];
        assert_eq!(play(&mut b, t0, &found), [false, false, false, true]);
    }

    #[test]
    fn what_ithmo_puts_there_in_between_changes_nothing_about_that() {
        let (mut b, t0) = (Before::default(), Instant::now());
        play(&mut b, t0, &[(0, copy("one")), (5_000, private(None))]);
        let arrived = Contents { text: Some("from the Mac".into()), ..Default::default() };
        b.wrote(There::of(&arrived, false));
        assert_eq!(b.stayed(t0 + 9_000 * MS), None, "the private copy isn't there any more");
        assert!(one(&mut b, &copy("one"), true, t0 + 5_600 * MS), "the program puts back what it had found");
        // From then on it's what arrived that is put back
        b.wrote(There::of(&arrived, false));
        let found = [(20_000, private(None)), (20_600, copy("from the Mac"))];
        assert_eq!(play(&mut b, t0, &found), [false, true]);
    }

    /// Mission 12, item 24: Chrome says nothing of its own passwords, and what a
    /// dictation app puts back afterwards doesn't even say that it's from Chrome.
    #[test]
    fn what_was_held_back_is_still_that_however_it_comes_back() {
        let (mut b, t0) = (Before::default(), Instant::now());
        let (password, held) = (copy("hunter22"), private(Some("chrome.exe")));
        assert!(!b.went_back(&held, print(&password), FromApp::default(), true, t0));
        assert!(b.stayed(t0 + 1_500 * MS).is_some());
        for (after, back) in [(10_000, 10_600), (20_000, 29_000)] {
            play(&mut b, t0, &[(after, private(None))]);
            let read = b.still_held(password.clone(), print(&password));
            assert!(matches!(read, Read::Private { source: None, .. }), "{read:?}");
            b.went_back(&read, print(&password), FromApp::default(), after == 10_000, t0 + back * MS);
            assert_eq!(b.stayed(t0 + (back + 1_500) * MS), None, "nobody copied anything");
        }
        assert_eq!(b.held(), [print(&password).unwrap()]);
        // Other things are copied, and then it comes out of Windows' clipboard history
        play(&mut b, t0, &[(40_000, copy("a shopping list")), (50_000, copy("an address"))]);
        assert!(matches!(b.still_held(password.clone(), print(&password)), Read::Private { .. }));
        // The same words from a web page are the page's
        let Read::Contents { contents, .. } = password else { unreachable!() };
        let beside = portal_sys::clipboard::browser::Beside { page: Some("https:".into()), native: false };
        let on_a_page = Read::Contents { contents, ours: false, beside };
        assert_eq!(b.still_held(on_a_page.clone(), print(&on_a_page)), on_a_page);
    }

    /// An ordinary copy that a dictation puts back while a browser is in front, on a Mac.
    #[test]
    fn an_ordinary_copy_put_back_into_a_browser_is_no_password() {
        let (mut b, t0) = (Before::default(), Instant::now());
        let was = copy("an ordinary copy");
        play(&mut b, t0, &[(0, was.clone()), (5_000, private(None))]);
        let as_it_looks = private(Some("com.google.Chrome"));
        assert!(b.went_back(&as_it_looks, print(&was), FromApp::default(), true, t0 + 5_600 * MS));
        assert!(b.held().is_empty());
        assert_eq!(b.stayed(t0 + 9_000 * MS), None);
        // and the next sentence, too
        assert_eq!(play(&mut b, t0, &[(20_000, private(None)), (20_600, was)]), [false, true]);
    }

    #[test]
    fn the_clipboard_emptied_for_a_moment_doesnt_hide_it() {
        let (mut b, t0) = (Before::default(), Instant::now());
        let found = [(0, copy("one")), (5_000, private(None)), (5_500, Read::Empty), (5_900, copy("one"))];
        assert_eq!(play(&mut b, t0, &found), [false, false, false, true]);
    }
}
