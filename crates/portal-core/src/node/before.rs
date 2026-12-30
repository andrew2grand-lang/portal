//! What was on the clipboard before a private copy (Mission 11 §7.3).
//!
//! A dictation app types by way of the clipboard: it puts its text there,
//! marked private, and half a second to a second later what was there before.
//! Neither is a copy that a person made: the first isn't worth a note ("Not
//! shared"), the second isn't a new copy, whether it was sent the first time
//! or not. So what was there is remembered from the first look on, and a
//! private copy counts once it has stayed. The first can come and go between
//! two looks; then what's there is what was there before, though something has
//! changed more than once (Mission 12, item 3).

use std::collections::VecDeque;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::clip::{Contents, Print, Read, app_label, files_print, picture_print, words_print};
use portal_sys::clipboard::browser;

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
    /// Nothing, or not looked at.
    #[default]
    Unknown,
    Copy(Parts),
    Private,
}

impl There {
    pub(super) fn of(contents: &Contents, private: bool) -> Self {
        if private { Self::Private } else { Parts::of(contents).map_or(Self::Unknown, Self::Copy) }
    }

    fn found(read: &Read, parts: Option<Parts>) -> Self {
        match read {
            Read::Private { .. } => Self::Private,
            _ => parts.map_or(Self::Unknown, Self::Copy),
        }
    }
}

/// What a copy holds, each part by its fingerprint. A dictation app puts back what
/// it could take: of a file with its picture beside it, only the picture (the PC's
/// log of 26 December: three times it then went back to where it had come from).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Parts {
    words: Option<Print>,
    picture: Option<Print>,
    files: Option<Print>,
}

impl Parts {
    pub(super) fn of(c: &Contents) -> Option<Self> {
        let all = Self { words: words_print(c), picture: c.png.as_deref().map(picture_print), files: None };
        (all != Self::default()).then_some(all)
    }

    pub(super) fn of_files(paths: &[PathBuf]) -> Self {
        Self { files: Some(files_print(paths)), ..Default::default() }
    }

    pub(super) fn read(read: &Read) -> Option<Self> {
        match read {
            Read::Contents { contents, .. } => Self::of(contents),
            Read::Files(paths) => Some(Self::of_files(paths)),
            Read::Empty | Read::Busy | Read::Private { .. } => None,
        }
    }

    pub(super) fn files(&self) -> Option<Print> {
        self.files
    }

    /// The words, else the picture (`fingerprint`).
    pub(super) fn print(&self) -> Option<Print> {
        self.words.or(self.picture)
    }

    /// All of that one, or a part of it.
    fn is_from(&self, whole: &Parts) -> bool {
        let part = |mine: Option<Print>, theirs| mine.is_none() || mine == theirs;
        part(self.words, whole.words) && part(self.picture, whole.picture) && part(self.files, whole.files)
    }
}

/// A private copy nobody has been told of yet.
#[derive(Debug, PartialEq)]
pub(super) struct Fresh {
    at: Instant,
    /// What was there when it came was private too.
    over_private: bool,
    /// Some app made it, and no dictation put it back: see `known`.
    known: bool,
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
    /// The app that a person last made a private copy in, as far as that's sure (`known`, or it stayed). Never
    /// the one that somebody dictates into.
    private_app: Option<String>,
    /// The fingerprint of the private copy that's there, or was last, where Ithmo could read it, and that of
    /// the private one before it.
    private_print: Option<Print>,
    under: Option<Print>,
}

impl Before {
    /// What was there already when Ithmo began to look.
    pub(super) fn found(&mut self, read: &Read, parts: Option<Parts>) {
        let there = There::found(read, parts);
        let private_print = parts.and_then(|p| p.print()).filter(|_| there == There::Private);
        *self = Self { there, private_print, held: std::mem::take(&mut self.held), ..Default::default() };
        self.hold(read, parts);
    }

    /// Copied from a browser and held back, it can come back as a plain text like
    /// any other: a dictation app puts back the words, and not that they're from
    /// there; and Windows' clipboard history has it, too. It's still what it was.
    /// (From a web page they're the page's words, and the browser says so.)
    pub(super) fn still_held(&self, read: Read, parts: Option<Parts>) -> Read {
        let Read::Contents { ours: false, beside, .. } = &read else { return read };
        let print = parts.and_then(|p| p.print());
        match self.held.iter().find(|(held, _)| beside.page.is_none() && Some(*held) == print) {
            Some((_, marker)) => Read::Private { marker: marker.clone(), source: None },
            None => read,
        }
    }

    /// Somebody copies now what was held back only because it was there before Ithmo looked: from here on it's
    /// judged by itself. (`print`: the only change since the last look.) Not while it may be a dictation that puts
    /// it back: then something else that's private is there, or was a moment ago.
    pub(super) fn copied_anew(&mut self, print: Option<Print>, now: Instant) {
        let lately = self.before.is_some_and(|(_, at)| now.saturating_duration_since(at) < WENT_BACK);
        if !lately && (self.there != There::Private || self.private_print == print) {
            self.held.retain(|(held, marker)| Some(*held) != print || !browser::from_before(marker));
        }
    }

    /// What was held back lately.
    pub(super) fn held(&self) -> Vec<Print> {
        self.held.iter().map(|(print, _)| *print).collect()
    }

    /// Remembers one that was held back.
    fn hold(&mut self, read: &Read, parts: Option<Parts>) {
        if let (Read::Private { marker, .. }, Some(print)) = (read, parts.and_then(|p| p.print())) {
            self.held.retain(|(held, _)| *held != print);
            self.held.push_front((print, marker.clone()));
            self.held.truncate(HELD_KEPT);
        }
    }

    /// Ithmo put this there itself.
    pub(super) fn wrote(&mut self, there: There) {
        (self.there, self.fresh) = (there, None);
    }

    /// …and with that file this picture (which takes a moment to be known).
    pub(super) fn wrote_beside(&mut self, picture: Print) {
        let add = |there: &mut There| match there {
            There::Copy(parts) if parts.files.is_some() => parts.picture = Some(picture),
            _ => {}
        };
        add(&mut self.there);
        // (somebody has begun to dictate meanwhile)
        if let Some((there, _)) = &mut self.before {
            add(there);
        }
    }

    /// Did a person make this private copy? Yes, if its mark names the app (Windows always
    /// knows it), and if the app in front is the one of the private copy before it: somebody
    /// copies one password after the other there. What a dictation puts back is from no app,
    /// and somebody dictates into another one. (Review of Mission 12, item 23)
    ///
    /// `fresh`: the copy before it, that nobody has been told of yet. What came over no other
    /// private copy isn't put back by anybody.
    fn known(&self, fresh: Option<&Fresh>, source: Option<&str>, from: &FromApp) -> bool {
        let before = fresh.filter(|f| !f.over_private).and_then(|f| f.from.key(f.source.as_deref()));
        let same = |app| self.private_app.as_deref() == Some(app) || before == Some(app);
        source.is_some() || from.key(None).is_some_and(same)
    }

    /// A change, and what's there now; `alone`: the only one since the last
    /// look; `parts`: what it holds, where Ithmo could read it. True: it only went
    /// back to what was there before a private copy, whole or in part.
    pub(super) fn went_back(
        &mut self,
        read: &Read,
        parts: Option<Parts>,
        from: FromApp,
        alone: bool,
        now: Instant,
    ) -> bool {
        let fresh = self.fresh.take();
        let lately = |(_, at): &(There, Instant)| now.saturating_duration_since(*at) < WENT_BACK;
        let back = |there: &There| matches!((parts, there), (Some(now), There::Copy(all)) if now.is_from(all));
        // Before a private copy; or at the last look already, and something has come and gone
        // since: a private one, too quick to be seen. (Whatever `read` takes it for: somebody
        // dictates into a browser, and what comes back looks as if it were from there)
        let before = self.before.filter(lately).map(|(there, _)| there);
        if let Some(there) = before.into_iter().chain((!alone).then_some(self.there)).find(back) {
            // (all of it: the next time the rest may come back)
            (self.there, self.before) = (there, None);
            return true;
        }
        self.hold(read, parts);
        let there = There::found(read, parts);
        let was = std::mem::replace(&mut self.there, there);
        match read {
            Read::Private { marker, source } => {
                // (a password is there, and somebody dictates: it comes back as a private copy)
                let known = self.known(fresh.as_ref(), source.as_deref(), &from);
                let print = parts.and_then(|p| p.print());
                let same = print.is_some() && print == self.under;
                if fresh.is_some_and(|f| f.over_private) && (same || !known) {
                    self.private_print = print;
                    return true;
                }
                if known {
                    self.private_app = from.key(source.as_deref()).map(str::to_owned);
                }
                self.under = std::mem::replace(&mut self.private_print, print);
                let over_private = was == There::Private;
                let before = match self.before.take().filter(lately) {
                    Some((before, _)) if over_private => before,
                    _ => was,
                };
                self.before = Some((before, now));
                let (marker, source) = (marker.clone(), source.clone());
                self.fresh = Some(Fresh { at: now, over_private, known, alone, marker, source, from });
                false
            }
            Read::Contents { .. } => {
                self.before = None;
                false
            }
            Read::Empty | Read::Busy | Read::Files(_) => false,
        }
    }

    /// A copy like the last one, right after it: the same one reported again, one that
    /// somebody made once more, or a password put back over a dictation. The last can't
    /// be told from a private copy of no app that's known, so that one isn't said again.
    pub(super) fn again(&mut self, read: &Read, from: FromApp, now: Instant) {
        let Read::Private { marker, source } = read else { return };
        if !self.known(self.fresh.as_ref(), source.as_deref(), &from) {
            self.fresh.take_if(|f| f.over_private);
        } else if self.fresh.is_none() {
            let (marker, source) = (marker.clone(), source.clone());
            self.fresh = Some(Fresh { at: now, over_private: true, known: true, alone: true, marker, source, from });
        }
    }

    /// The private copy that's still there after a while: once for each. One
    /// from no app that's known, found where a private one was already, may be
    /// that one put back, by a dictation that came and went between two looks.
    /// (Not when it was the only change since the last one.)
    pub(super) fn stayed(&mut self, now: Instant) -> Option<Fresh> {
        let stayed = self
            .fresh
            .take_if(|f| now.saturating_duration_since(f.at) >= STAYED)
            .filter(|f| !f.over_private || f.alone || f.known)?;
        self.private_app = stayed.from.key(stayed.source.as_deref()).map(str::to_owned);
        Some(stayed)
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

    fn one(b: &mut Before, read: &Read, alone: bool, at: Instant) -> bool {
        b.went_back(read, Parts::read(read), FromApp::default(), alone, at)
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
        b.found(&there, Parts::read(&there));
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
        assert_eq!(play(&mut b, t0, &found), [false; 3], "files, and then words");
    }

    /// Mission 12, item 3: the words that were dictated are there for less time than
    /// passes between two looks.
    #[test]
    fn what_was_there_at_the_last_look_isnt_new_if_something_came_and_went_since() {
        let (mut b, t0) = (Before::default(), Instant::now());
        play(&mut b, t0, &[(0, copy("one"))]);
        assert!(one(&mut b, &copy("one"), false, t0 + 180_000 * MS), "two changes, and the same as before");
        assert!(!one(&mut b, &copy("two"), false, t0 + 190_000 * MS), "two changes, and another thing");
        assert!(!one(&mut b, &copy("two"), true, t0 + 200_000 * MS), "one change: somebody copied it again");
    }

    /// Copy on Received: the file, and its picture beside it.
    #[test]
    fn a_part_of_what_was_there_isnt_new_either() {
        let (mut b, t0) = (Before::default(), Instant::now());
        let picture = |n: u8| {
            let contents = Contents { png: Some(vec![n]), ..Default::default() };
            Read::Contents { contents, ours: false, beside: Default::default() }
        };
        let file = Read::Files(vec!["/Downloads/Screenshot.png".into()]);
        b.wrote(There::Copy(Parts::read(&file).unwrap()));
        b.wrote_beside(picture_print(&[7]));
        let found = [(5_000, private(None)), (5_500, picture(7)), (9_000, private(None)), (9_500, file.clone())];
        assert_eq!(play(&mut b, t0, &found), [false, true, false, true], "the picture, then all of it");
        assert!(one(&mut b, &picture(7), false, t0 + 180_000 * MS), "too quick to be seen");
        assert_eq!(play(&mut b, t0, &[(190_000, private(None)), (190_500, picture(8))]), [false; 2], "another picture");
        // It's known only after somebody has begun to dictate
        b.wrote(There::Copy(Parts::read(&file).unwrap()));
        play(&mut b, t0, &[(200_000, private(None))]);
        b.wrote_beside(picture_print(&[9]));
        assert_eq!(play(&mut b, t0, &[(200_900, picture(9))]), [true]);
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
        assert!(!b.went_back(&held, Parts::read(&password), FromApp::default(), true, t0));
        assert!(b.stayed(t0 + 1_500 * MS).is_some());
        for (after, back) in [(10_000, 10_600), (20_000, 29_000)] {
            play(&mut b, t0, &[(after, private(None))]);
            let read = b.still_held(password.clone(), Parts::read(&password));
            assert!(matches!(read, Read::Private { source: None, .. }), "{read:?}");
            b.went_back(&read, Parts::read(&password), FromApp::default(), after == 10_000, t0 + back * MS);
            assert_eq!(b.stayed(t0 + (back + 1_500) * MS), None, "nobody copied anything");
        }
        assert_eq!(b.held(), [Parts::read(&password).unwrap().print().unwrap()]);
        // Other things are copied, and then it comes out of Windows' clipboard history
        play(&mut b, t0, &[(40_000, copy("a shopping list")), (50_000, copy("an address"))]);
        assert!(matches!(b.still_held(password.clone(), Parts::read(&password)), Read::Private { .. }));
        // The same words from a web page are the page's
        let Read::Contents { contents, .. } = password else { unreachable!() };
        let beside = portal_sys::clipboard::browser::Beside { page: Some("https:".into()), native: false };
        let on_a_page = Read::Contents { contents, ours: false, beside };
        assert_eq!(b.still_held(on_a_page.clone(), Parts::read(&on_a_page)), on_a_page);
    }

    /// An ordinary copy that a dictation puts back while a browser is in front, on a Mac.
    #[test]
    fn an_ordinary_copy_put_back_into_a_browser_is_no_password() {
        let (mut b, t0) = (Before::default(), Instant::now());
        let was = copy("an ordinary copy");
        play(&mut b, t0, &[(0, was.clone()), (5_000, private(None))]);
        let as_it_looks = private(Some("com.google.Chrome"));
        assert!(b.went_back(&as_it_looks, Parts::read(&was), FromApp::default(), true, t0 + 5_600 * MS));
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
