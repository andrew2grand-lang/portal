//! The last step of a receive: everything has arrived and checked out, and
//! goes from the hidden staging folder into the receive folder, replacing
//! nothing there. All of it or nothing (Mission 11 §3.8): when a move fails, or
//! somebody cancels before the last one, what was moved goes back.
//!
//! What it does is noted first, beside the saved transfers (`<transfer>.finish`):
//! what arrived, then each move before it's made. If Ithmo or the computer goes
//! down in the middle, the next start does the rest (`Left`). Without the note
//! it would take what had been moved for missing, receive it again and save it
//! a second time as "name (2)".
//!
//! If the receive folder's drive goes away in the middle, everything stays as it
//! is, and so does the note: the rest is done when it's back (Mission 11 §13).

use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::Failure;
use super::journal::InState;
use super::recv::{cleanup, join};
use crate::fsafe;

/// Where everything went.
#[derive(Debug, Default, PartialEq)]
pub struct Placed {
    /// Final top-level paths, in order.
    pub saved: Vec<PathBuf>,
    /// Top-level names that already existed: (wanted, saved as).
    pub numbered: Vec<(String, String)>,
    /// Bundles kept as `.tar` (not on a Mac), by name (Mission 08 §1.5).
    pub archived: Vec<String>,
    /// Top-level names that weren't there any more when their turn came. (What
    /// was missing before the first one's turn is in `InState::missing`.)
    pub gone: Vec<String>,
}

/// Why it stopped before it was done; everything is back in staging.
#[derive(Debug, PartialEq)]
pub enum Undone {
    Cancelled,
    Failed(Failure),
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Note {
    /// The first line: all of it is here.
    Here(Box<InState>),
    /// This top-level name is about to be moved there.
    Move(String, PathBuf),
    /// No: what was moved goes back.
    Back,
}

/// The note, one line after the other. It has to outlive Ithmo, not a power
/// cut: it isn't flushed. A line that can't be written stops nothing.
struct Notes(Option<std::fs::File>);

impl Notes {
    fn begin(path: &Path, state: &InState) -> Self {
        let mut notes = Self(std::fs::File::create(path).ok());
        notes.add(&Note::Here(Box::new(state.clone())));
        notes
    }

    fn go_on(path: &Path) -> Self {
        let mut file = std::fs::OpenOptions::new().append(true).open(path).ok();
        // (the last line may have been cut short)
        if let Some(f) = &mut file {
            let _ = f.write_all(b"\n");
        }
        Self(file)
    }

    fn add(&mut self, note: &Note) {
        let Some(file) = &mut self.0 else { return };
        let line = serde_json::to_vec(note).map_err(std::io::Error::other).map(|mut l| {
            l.push(b'\n');
            l
        });
        if let Err(e) = line.and_then(|l| file.write_all(&l)) {
            tracing::warn!("couldn't note where a delivery goes: {e}");
        }
    }
}

/// Ithmo went down while a delivery was being put in place: what its note says.
pub struct Left {
    pub state: InState,
    moves: HashMap<String, PathBuf>,
    /// It was being taken back.
    pub back: bool,
}

/// At the start: was this one being put in place? (A line cut short is skipped.)
pub fn left(note: &Path) -> Option<Left> {
    let text = std::fs::read_to_string(note).ok()?;
    let mut lines = text.lines();
    let Ok(Note::Here(state)) = serde_json::from_str(lines.next()?) else { return None };
    let mut left = Left { state: *state, moves: HashMap::new(), back: false };
    for note in lines.filter_map(|l| serde_json::from_str(l).ok()) {
        match note {
            Note::Move(name, to) => {
                left.moves.insert(name, to);
            }
            Note::Back => left.back = true,
            Note::Here(_) => {}
        }
    }
    Some(left)
}

type Rename<'a> = &'a dyn Fn(&Path, &Path) -> std::io::Result<()>;

/// How long one thing is waited for that something else has open: without its
/// place everything that has arrived would be given up.
const PATIENCE: Duration = Duration::from_secs(10);

fn into_place(from: &Path, to: &Path) -> std::io::Result<()> {
    portal_sys::fs::rename_noreplace(from, to, PATIENCE)
}
type Stopped<'a> = &'a dyn Fn() -> bool;

/// Puts it all in place. Blocking. `stop`: somebody cancelled. `slow`: fault
/// injection for tests, before each item it takes this long.
pub fn place(state: &mut InState, note: &Path, stop: &AtomicBool, slow: Option<Duration>) -> Result<Placed, Undone> {
    look_for_missing(state)?;
    let stopped = || {
        slow.into_iter().for_each(std::thread::sleep);
        stop.load(Ordering::SeqCst)
    };
    put(state, Notes::begin(note, state), &HashMap::new(), &stopped, &into_place)
}

impl Left {
    /// Does the rest of it, or takes the rest of it back. Blocking.
    pub fn go_on(&self, note: &Path) -> Result<Placed, Undone> {
        if let Some(name) = self.away() {
            return Err(Undone::Failed(Failure::Away(name)));
        }
        let rename = into_place;
        if self.back {
            let moved = self.moves.iter().map(|(name, to)| (to.clone(), self.state.staging.join(name)));
            take_back(moved.filter(|(to, from)| !there(from) && there(to)), &rename);
            return Err(Undone::Cancelled);
        }
        put(&self.state, Notes::go_on(note), &self.moves, &|| false, &rename)
    }
}

/// Is everything still there that has arrived? In a long transfer something, a
/// virus scanner say, may have taken a file out of the hidden folder. It isn't
/// called received then: it's counted and named, on both sides. (Before
/// anything moves, so that the note knows it too.)
fn look_for_missing(state: &mut InState) -> Result<(), Undone> {
    let staging = &state.staging;
    let mut seen: Option<(Vec<String>, HashSet<String>)> = None;
    let missing = state.namer.missing(|dir, name| {
        if seen.as_ref().is_none_or(|(of, _)| of != dir) {
            let names = std::fs::read_dir(join(staging, dir)).into_iter().flatten().flatten();
            let names = names.map(|e| fsafe::fold(&e.file_name().to_string_lossy())).collect();
            seen = Some((dir.to_vec(), names));
        }
        // (a drive that writes some names another way still knows them by this one)
        seen.as_ref().is_some_and(|(_, names)| names.contains(&fsafe::fold(name)))
            || there(&join(staging, dir).join(name))
    });
    if missing.is_empty() {
        return Ok(());
    }
    if let Some(name) = super::away(state.base()) {
        return Err(Undone::Failed(Failure::Away(name)));
    }
    tracing::warn!("{} of what had arrived isn't there any more, {:?} first", missing.len(), missing.first());
    // What's left counts; the rest of it doesn't
    let had = state.done - state.late.files;
    let (files, bytes) = whats_in(staging);
    if files == 0 && had > 0 {
        return Err(Undone::Failed(Failure::Vanished));
    }
    state.namer.top.retain(|(name, _)| there(&staging.join(name)));
    state.late.files = state.done.saturating_sub(files);
    state.late.bytes = state.bytes_done.saturating_sub(bytes);
    state.missing = missing;
    Ok(())
}

/// The files under it, and their bytes.
fn whats_in(dir: &Path) -> (u64, u64) {
    let (mut files, mut bytes) = (0, 0);
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        match e.metadata() {
            Ok(m) if m.is_dir() => {
                let (f, b) = whats_in(&e.path());
                (files, bytes) = (files + f, bytes + b);
            }
            Ok(m) if m.is_file() => (files, bytes) = (files + 1, bytes + m.len()),
            _ => {}
        }
    }
    (files, bytes)
}

impl Left {
    /// The folder it goes into isn't there.
    pub fn away(&self) -> Option<String> {
        super::away(self.state.base())
    }
}

fn there(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok()
}

fn take_back(moved: impl IntoIterator<Item = (PathBuf, PathBuf)>, rename: Rename) {
    for (to, from) in moved {
        if rename(&to, &from).is_err() {
            tracing::warn!("couldn't roll back {}", to.display());
        }
    }
}

/// Bundles become folders again, folders get their dates, and each top-level
/// item goes into place with a no-replace rename, numbered on collision.
/// `before`: moves noted by an earlier try, which may have been made.
fn put(
    state: &InState,
    mut notes: Notes,
    before: &HashMap<String, PathBuf>,
    stopped: Stopped,
    rename: Rename,
) -> Result<Placed, Undone> {
    let (staging, receive_dir) = (&state.staging, &state.receive_dir);
    let mut top = state.namer.top.clone();
    let mut placed =
        Placed { archived: open_bundles(staging, &state.bundles, &mut top, stopped)?, ..Default::default() };
    // A device's own folder may not be there yet (or was removed meanwhile)
    let _ = std::fs::create_dir_all(receive_dir);
    // (deepest first: a folder's date changes with what's put in it)
    let mut times: Vec<_> = state.dir_times.iter().collect();
    times.sort_by_key(|(p, _)| std::cmp::Reverse(p.len()));
    let dated = |path: &Path, t: &crate::proto::Mtime| {
        let _ = filetime::set_file_mtime(path, filetime::FileTime::from_unix_time(t.s, t.ns));
    };
    for (rel, t) in &times {
        dated(&join(staging, rel), t);
    }
    // (where it went, where it came from)
    let mut moved: Vec<(PathBuf, PathBuf)> = Vec::new();
    let undo = |notes: &mut Notes, moved: Vec<(PathBuf, PathBuf)>, why| {
        notes.add(&Note::Back);
        take_back(moved.into_iter().rev(), rename);
        Err(why)
    };
    'each: for (name, is_dir) in &top {
        if stopped() {
            return undo(&mut notes, moved, Undone::Cancelled);
        }
        let src = staging.join(name);
        // (what isn't there may only be out of reach)
        if !there(&src)
            && let Some(name) = super::away(state.base())
        {
            return Err(Undone::Failed(Failure::Away(name)));
        }
        let (to, saved_as) = if there(&src) {
            let mut n = 1;
            loop {
                let candidate =
                    if n == 1 { name.clone() } else { fsafe::numbered_fitting(name, n, *is_dir, state.target) };
                let to = receive_dir.join(&candidate);
                notes.add(&Note::Move(name.clone(), to.clone()));
                match rename(&src, &to) {
                    Ok(()) => break (to, candidate),
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && n < 10_000 => n += 1,
                    // Gone this very moment: the others are still to be saved
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound && !there(&src) => {
                        placed.gone.push(name.clone());
                        continue 'each;
                    }
                    Err(e) => {
                        let why = Failure::from_io(&e, "moving into place").unless_away(state.base());
                        // (nothing can be taken back now, and its note says how far it got)
                        if matches!(why, Failure::Away(_)) {
                            return Err(Undone::Failed(why));
                        }
                        return undo(&mut notes, moved, Undone::Failed(why));
                    }
                }
            }
        } else {
            // Moved before Ithmo went down, and perhaps by somebody since; or it's
            // gone from here
            let Some(to) = before.get(name).filter(|to| there(to)) else {
                if !before.contains_key(name) {
                    placed.gone.push(name.clone());
                }
                continue;
            };
            (to.clone(), to.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
        };
        if saved_as != *name {
            placed.numbered.push((name.clone(), saved_as));
        }
        if *is_dir && let Some((_, t)) = times.iter().find(|(p, _)| p.len() == 1 && &p[0] == name) {
            dated(&to, t);
        }
        moved.push((to.clone(), src));
        placed.saved.push(to);
    }
    if placed.saved.is_empty() && !placed.gone.is_empty() {
        return undo(&mut notes, moved, Undone::Failed(Failure::Vanished));
    }
    cleanup(staging);
    Ok(placed)
}

/// Bundle streams become their folders again (a Mac: links, modes and
/// extended attributes as sent), or stay archives named `<name>.tar`
/// elsewhere; the names kept as archives (Mission 08 §1.5). One that's been
/// done already, before Ithmo went down, stays as it is.
fn open_bundles(
    staging: &Path,
    bundles: &[Vec<String>],
    top: &mut [(String, bool)],
    stopped: Stopped,
) -> Result<Vec<String>, Undone> {
    let failed = |e: std::io::Error, what: &str| Undone::Failed(Failure::from_io(&e, what));
    let mut archived = Vec::new();
    for local in bundles {
        if stopped() {
            return Err(Undone::Cancelled);
        }
        let file = join(staging, local);
        let Some(name) = local.last().cloned() else { continue };
        let on_top = |top: &mut [(String, bool)], change: &dyn Fn(&mut (String, bool))| {
            if local.len() == 1
                && let Some(t) = top.iter_mut().find(|(n, _)| *n == name)
            {
                change(t);
            }
        };
        if cfg!(unix) {
            if file.is_file() {
                let damaged =
                    |e: std::io::Error| Undone::Failed(Failure::Corrupt(format!("{} ({e})", local.join("/"))));
                let dir = super::bundle::unpacked_name(&file);
                let _ = std::fs::remove_dir_all(&dir);
                super::bundle::unpack(&file, &dir).map_err(damaged)?;
                std::fs::remove_file(&file).map_err(|e| failed(e, "unpacking"))?;
                std::fs::rename(&dir, &file).map_err(|e| failed(e, "unpacking"))?;
            }
            on_top(top, &|t| t.1 = true);
        } else {
            let kept = format!("{name}.tar");
            if there(&file) {
                std::fs::rename(&file, file.with_file_name(&kept)).map_err(|e| failed(e, "saving"))?;
            }
            on_top(top, &|t| t.0 = kept.clone());
            archived.push(name.clone());
        }
    }
    Ok(archived)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fsafe::{Namer, Target};
    use crate::model::{DeviceId, Role};
    use crate::proto::{Mtime, Offer, TransferId};

    struct Case {
        root: tempfile::TempDir,
        state: InState,
    }

    /// Photos (two files), notes.txt and film.mov have arrived.
    fn arrived() -> Case {
        let root = tempfile::tempdir().unwrap();
        let tid = TransferId::from_number(7);
        let receive_dir = root.path().join("Received");
        let staging = receive_dir.join(".ithmo-incoming").join(tid.to_string());
        let mut namer = Namer::new(Target::Mac);
        namer.map_dir(&["Photos".into()]);
        for file in ["Photos/a.jpg", "Photos/b.jpg", "notes.txt", "film.mov"] {
            let local = namer.map_file(&file.split('/').map(str::to_owned).collect::<Vec<_>>());
            let path = join(&staging, &local);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, file).unwrap();
        }
        let offer = Offer {
            tid,
            items: Vec::new(),
            total_bytes: 40,
            file_count: 4,
            dir_count: 1,
            skipped: Vec::new(),
            sender_role: Role::Both,
        };
        let state = InState {
            tid,
            peer: DeviceId::random(),
            peer_name: "Desk PC".into(),
            offer,
            auto_accepted: true,
            receive_dir,
            staging,
            target: Target::Mac,
            namer,
            dir_times: vec![(vec!["Photos".into()], Mtime { s: 1_700_000_000, ns: 0 })],
            dirs: 1,
            done: 4,
            bytes_done: 40,
            partial: None,
            paused_at: None,
            stopped: None,
            pauses: None,
            pause_rev: 0,
            keep_dates: true,
            made_dir: false,
            own_folder: false,
            bundles: Vec::new(),
            began: None,
            late: Default::default(),
            missing: Vec::new(),
        };
        Case { root, state }
    }

    impl Case {
        fn note(&self) -> PathBuf {
            self.root.path().join("7.finish")
        }

        /// Everything under the receive folder that isn't a folder.
        fn files(&self) -> Vec<String> {
            fn walk(dir: &Path, base: &Path, out: &mut Vec<String>) {
                for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                    if e.path().is_dir() {
                        walk(&e.path(), base, out);
                    } else {
                        out.push(e.path().strip_prefix(base).unwrap().display().to_string().replace('\\', "/"));
                    }
                }
            }
            let mut out = Vec::new();
            walk(&self.state.receive_dir, &self.state.receive_dir, &mut out);
            out.sort();
            out
        }

        fn names(&self, placed: &Placed) -> Vec<String> {
            placed
                .saved
                .iter()
                .map(|p| p.strip_prefix(&self.state.receive_dir).unwrap().display().to_string())
                .collect()
        }

        /// The next start.
        fn goes_on(&self) -> Result<Placed, Undone> {
            left(&self.note()).expect("a note").go_on(&self.note())
        }

        /// Ithmo goes down after this many moves; the last one is noted but not made.
        fn goes_down_after(&self, moves: usize) {
            let made = std::cell::Cell::new(0);
            let crash = |from: &Path, to: &Path| {
                assert!(made.get() < moves, "Ithmo goes down");
                made.set(made.get() + 1);
                into_place(from, to)
            };
            let notes = Notes::begin(&self.note(), &self.state);
            let run = || put(&self.state, notes, &HashMap::new(), &|| false, &crash);
            assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)).is_err());
        }
    }

    const ALL: [&str; 4] = ["Photos/a.jpg", "Photos/b.jpg", "film.mov", "notes.txt"];

    #[test]
    fn everything_goes_into_place_and_nothing_is_replaced() {
        let mut c = arrived();
        std::fs::write(c.state.receive_dir.join("notes.txt"), "somebody else's").unwrap();
        let placed = place(&mut c.state, &c.note(), &AtomicBool::new(false), None).unwrap();
        assert_eq!(c.names(&placed), ["Photos", "notes (2).txt", "film.mov"]);
        assert_eq!(placed.numbered, [("notes.txt".to_owned(), "notes (2).txt".to_owned())]);
        assert_eq!(c.files(), ["Photos/a.jpg", "Photos/b.jpg", "film.mov", "notes (2).txt", "notes.txt"]);
        assert_eq!(std::fs::read_to_string(c.state.receive_dir.join("notes.txt")).unwrap(), "somebody else's");
        let dated = std::fs::metadata(c.state.receive_dir.join("Photos")).unwrap();
        assert_eq!(filetime::FileTime::from_last_modification_time(&dated).unix_seconds(), 1_700_000_000);
    }

    #[test]
    fn a_failed_move_takes_back_what_was_moved() {
        let mut c = arrived();
        let calls = std::cell::Cell::new(0);
        let flaky = |from: &Path, to: &Path| {
            calls.set(calls.get() + 1);
            if calls.get() == 2 {
                return Err(std::io::Error::other("disk went away"));
            }
            into_place(from, to)
        };
        let notes = Notes::begin(&c.note(), &c.state);
        let r = put(&c.state, notes, &HashMap::new(), &|| false, &flaky);
        assert!(matches!(r, Err(Undone::Failed(Failure::Io(_)))), "{r:?}");
        assert!(c.files().iter().all(|f| f.starts_with(".ithmo-incoming")), "{:?}", c.files());
        assert_eq!(c.files().len(), 4, "all of it is back, so the clean-up removes it");
    }

    #[test]
    fn a_cancel_takes_back_what_was_moved_until_the_last_one_is() {
        for after in 0..=3 {
            let mut c = arrived();
            let made = std::cell::Cell::new(0);
            let rename = |from: &Path, to: &Path| {
                made.set(made.get() + 1);
                into_place(from, to)
            };
            let notes = Notes::begin(&c.note(), &c.state);
            let r = put(&c.state, notes, &HashMap::new(), &|| made.get() >= after, &rename);
            if after < 3 {
                assert_eq!(r, Err(Undone::Cancelled), "after {after}");
                assert!(c.files().iter().all(|f| f.starts_with(".ithmo-incoming")), "after {after}: {:?}", c.files());
            } else {
                assert!(r.is_ok(), "it was all there already");
                assert_eq!(c.files(), ALL);
            }
        }
    }

    #[test]
    fn after_a_crash_in_the_middle_the_rest_goes_into_place_and_nothing_twice() {
        for moves in 0..3 {
            let mut c = arrived();
            std::fs::write(c.state.receive_dir.join("film.mov"), "somebody else's").unwrap();
            c.goes_down_after(moves);
            let left = left(&c.note()).expect("it was being put in place");
            assert_eq!((left.state.tid, left.back), (c.state.tid, false));
            let placed = left.go_on(&c.note()).unwrap();
            assert_eq!(c.names(&placed), ["Photos", "notes.txt", "film (2).mov"], "after {moves}");
            assert_eq!(c.files(), ["Photos/a.jpg", "Photos/b.jpg", "film (2).mov", "film.mov", "notes.txt"]);
        }
    }

    #[test]
    fn after_a_crash_at_the_very_end_it_only_says_where_everything_is() {
        let mut c = arrived();
        let placed = place(&mut c.state, &c.note(), &AtomicBool::new(false), None).unwrap();
        assert_eq!(c.goes_on(), Ok(placed));
        assert_eq!(c.files(), ALL);
        // Moved elsewhere by a person since: it's no longer ours to name
        std::fs::rename(c.state.receive_dir.join("notes.txt"), c.root.path().join("elsewhere.txt")).unwrap();
        assert_eq!(c.names(&c.goes_on().unwrap()), ["Photos", "film.mov"]);
    }

    #[test]
    fn after_a_crash_while_it_was_taken_back_the_rest_is_taken_back() {
        let mut c = arrived();
        c.goes_down_after(2);
        Notes::go_on(&c.note()).add(&Note::Back);
        assert_eq!(c.goes_on(), Err(Undone::Cancelled));
        assert!(c.files().iter().all(|f| f.starts_with(".ithmo-incoming")), "{:?}", c.files());
    }

    #[test]
    fn a_line_cut_short_is_no_line() {
        let mut c = arrived();
        c.goes_down_after(1);
        let mut file = std::fs::OpenOptions::new().append(true).open(c.note()).unwrap();
        file.write_all(br#"{"move":["film.mov","/Rec"#).unwrap();
        assert_eq!(c.names(&c.goes_on().unwrap()), ["Photos", "notes.txt", "film.mov"]);
        std::fs::write(c.note(), br#"{"here":{"tid":"#).unwrap();
        assert!(left(&c.note()).is_none(), "nothing was begun");
    }
}
