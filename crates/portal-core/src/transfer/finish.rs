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
use std::time::{Duration, Instant};

use portal_sys::fs::patiently;

use serde::{Deserialize, Serialize};

use super::Failure;
use super::journal::InState;
use super::recv::{cleanup, join};
use crate::fsafe;
use crate::proto::{NotSent, SkipNote, SkipReason};

/// Where everything went.
#[derive(Debug, Default, PartialEq)]
pub struct Placed {
    /// Final top-level paths, in order.
    pub saved: Vec<PathBuf>,
    /// Top-level names that already existed: (wanted, saved as).
    pub numbered: Vec<(String, String)>,
    /// Bundles kept as `.tar` (not on a Mac; Mission 08 §1.5).
    pub archived: Vec<Archive>,
    /// Top-level names that weren't there any more when their turn came. (What
    /// was missing before the first one's turn is in `InState::missing`.)
    pub gone: Vec<String>,
}

/// A bundle kept as an archive: its path in the delivery, and the name of the archive.
#[derive(Clone, Debug, PartialEq)]
pub struct Archive {
    pub at: Vec<String>,
    pub kept: String,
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
    /// This top-level name is about to be moved there…
    Move(String, PathBuf),
    /// …and it was. (Without this one, something that's neither here nor there
    /// was never there.)
    Made(String),
    /// No: what was moved goes back.
    Back,
    /// All of it is back: whatever has such a name now is somebody else's.
    TakenBack,
}

/// The note, one line after the other. It has to outlive Ithmo, not a power
/// cut: it isn't flushed. A line that can't be written stops nothing.
struct Notes(Option<std::fs::File>);

impl Notes {
    fn begin(path: &Path, state: &InState) -> Self {
        let mut notes = Self(patiently(A_MOMENT, || std::fs::File::create(path)).ok());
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

/// A move that was noted: where to, and whether it's sure that it was made.
struct Move {
    to: PathBuf,
    made: bool,
}

type Moves = HashMap<String, Move>;

/// Ithmo went down while a delivery was being put in place: what its note says.
pub struct Left {
    pub state: InState,
    moves: Moves,
    /// It was being taken back.
    pub back: bool,
    taken_back: bool,
}

/// At the start: was this one being put in place? (A line cut short is skipped.)
pub fn left(note: &Path) -> Option<Left> {
    let text = std::fs::read_to_string(note).ok()?;
    let mut lines = text.lines();
    let Ok(Note::Here(state)) = serde_json::from_str(lines.next()?) else { return None };
    let mut left = Left { state: *state, moves: HashMap::new(), back: false, taken_back: false };
    for note in lines.filter_map(|l| serde_json::from_str(l).ok()) {
        match note {
            Note::Move(name, to) => {
                left.moves.insert(name, Move { to, made: false });
            }
            Note::Made(name) => {
                if let Some(m) = left.moves.get_mut(&name) {
                    m.made = true;
                }
            }
            Note::Back => left.back = true,
            Note::TakenBack => left.taken_back = true,
            Note::Here(_) => {}
        }
    }
    Some(left)
}

type Rename<'a> = &'a dyn Fn(&Path, &Path) -> std::io::Result<()>;

/// How long one thing is waited for that something else has open, before
/// it's looked whether somebody has cancelled…
const PATIENCE: Duration = Duration::from_secs(10);
/// …and how long altogether: without its place everything that has arrived would
/// be given up. (A scanner can take minutes over a folder of many files. Only
/// what Windows also says when it isn't allowed at all makes an end necessary.)
const AT_MOST: Duration = Duration::from_secs(600);
/// For what isn't worth more: a date, a note, a folder that the next start
/// removes otherwise.
const A_MOMENT: Duration = Duration::from_millis(500);

fn into_place(from: &Path, to: &Path) -> std::io::Result<()> {
    portal_sys::fs::rename_noreplace(from, to, PATIENCE)
}
type Stopped<'a> = &'a dyn Fn() -> bool;

/// Puts it all in place. Blocking. `stop`: somebody cancelled. `slow`: fault
/// injection for tests, before each item it takes this long.
pub fn place(state: &mut InState, note: &Path, stop: &AtomicBool, slow: Option<Duration>) -> Result<Placed, Undone> {
    without_what_was_taken_off(state);
    look_for_missing(state)?;
    let stopped = || {
        slow.into_iter().for_each(std::thread::sleep);
        stop.load(Ordering::SeqCst)
    };
    put(state, Notes::begin(note, state), &HashMap::new(), &stopped, &into_place, cfg!(unix))
}

impl Left {
    /// Does the rest of it, or takes the rest of it back. Blocking.
    /// `stopped`: somebody cancelled.
    pub fn go_on(&self, note: &Path, stopped: &dyn Fn() -> bool) -> Result<Placed, Undone> {
        self.go_on_where(note, stopped, cfg!(unix))
    }

    fn go_on_where(&self, note: &Path, stopped: Stopped, opens: bool) -> Result<Placed, Undone> {
        if let Some(name) = self.away() {
            return Err(Undone::Failed(Failure::Away(name)));
        }
        let rename = into_place;
        if self.back {
            if !self.taken_back && take_back(still_moved(&self.moves, &self.state.staging), &rename) {
                Notes::go_on(note).add(&Note::TakenBack);
            }
            return Err(Undone::Cancelled);
        }
        put(&self.state, Notes::go_on(note), &self.moves, stopped, &rename, opens)
    }
}

/// Things that were taken off the send when some of them, or all, had come already (Mission 12 §17): none of that is
/// put in place. (It goes with the hidden folder.)
fn without_what_was_taken_off(state: &mut InState) {
    let (staging, late) = (&state.staging, &mut state.late);
    let of_a_folder = |n: &&SkipNote| n.why == Some(NotSent::TakenOff) && n.path.len() > 1;
    let folders = late.notes.iter().filter(of_a_folder).map(|n| n.path[0].clone()).collect::<Vec<_>>();
    let sent: HashSet<String> = late.off.drain(..).chain(folders).collect();
    let things = if sent.is_empty() { return } else { state.namer.called_here(&sent) };
    let of_them = |path: &[String]| path.first().is_some_and(|name| things.contains(name));
    let had = state.namer.missing(|dir, name| {
        let here = of_them(dir) || dir.is_empty() && things.contains(name);
        let file = || std::fs::symlink_metadata(join(staging, dir).join(name)).ok().filter(|m| m.is_file());
        if let Some(m) = here.then(file).flatten() {
            (late.files, late.bytes) = (late.files + 1, late.bytes.saturating_add(m.len()));
            return false; // (named by the path it was sent under)
        }
        true
    });
    let note = |path| SkipNote { why: Some(NotSent::TakenOff), ..SkipNote::new(path, SkipReason::Unreadable) };
    late.notes.extend(had.into_iter().map(note));
    state.namer.take_out(&things);
    state.bundles.retain(|at| !of_them(at));
    state.dir_times.retain(|(at, _)| !of_them(at));
    state.changing.retain(|path| path.first().is_none_or(|name| !sent.contains(name)));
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
    if let Some(name) = super::away_by_now(state.base()) {
        return Err(Undone::Failed(Failure::Away(name)));
    }
    tracing::warn!("{} of what had arrived isn't there any more, {:?} first", missing.len(), missing.first());
    // What's left counts; the rest of it doesn't. (Only what came: a system puts
    // files of its own beside others.)
    let had = state.done.saturating_sub(state.late.files);
    let (mut files, mut bytes) = (0, 0);
    state.namer.missing(|dir, name| {
        if let Some(m) = std::fs::symlink_metadata(join(staging, dir).join(name)).ok().filter(|m| m.is_file()) {
            (files, bytes) = (files + 1, bytes + m.len());
        }
        true
    });
    if files == 0 && had > 0 {
        return Err(Undone::Failed(Failure::Vanished));
    }
    state.namer.top.retain(|(name, _)| there(&staging.join(name)));
    state.bundles.retain(|local| there(&join(staging, local)));
    state.late.files = state.done.saturating_sub(files);
    state.late.bytes = state.bytes_done.saturating_sub(bytes);
    state.missing = missing;
    Ok(())
}

impl Left {
    /// The folder it goes into isn't there.
    pub fn away(&self) -> Option<String> {
        super::away(self.state.base())
    }
}

/// (Only an answer counts as one: something that can't be asked about this moment
/// isn't gone.)
fn there(path: &Path) -> bool {
    use std::io::ErrorKind::{NotADirectory, NotFound};
    std::fs::symlink_metadata(path).map_or_else(|e| !matches!(e.kind(), NotFound | NotADirectory), |_| true)
}

/// True: all of them are back.
fn take_back(moved: impl IntoIterator<Item = (PathBuf, PathBuf)>, rename: Rename) -> bool {
    let mut all = true;
    for (to, from) in moved {
        if rename(&to, &from).is_err() {
            tracing::warn!("couldn't roll back {}", to.display());
            all = false;
        }
    }
    all
}

/// What an earlier try has moved, and is there: (where it is, where it was).
fn still_moved(moves: &Moves, staging: &Path) -> Vec<(PathBuf, PathBuf)> {
    let all = moves.iter().map(|(name, m)| (m.to.clone(), staging.join(name)));
    all.filter(|(to, from)| !there(from) && there(to)).collect()
}

/// Bundles become folders again, folders get their dates, and each top-level
/// item goes into place with a no-replace rename, numbered on collision.
/// `before`: moves noted by an earlier try, which may have been made. `opens`:
/// a Mac, where bundles are folders.
fn put(
    state: &InState,
    mut notes: Notes,
    before: &Moves,
    stopped: Stopped,
    rename: Rename,
    opens: bool,
) -> Result<Placed, Undone> {
    let (staging, receive_dir) = (&state.staging, &state.receive_dir);
    // Written down before the hidden folder is deleted: if Ithmo goes down in the
    // middle of that, the next start mustn't save what's left of it
    let undo = |notes: &mut Notes, moved: Vec<(PathBuf, PathBuf)>, why| {
        notes.add(&Note::Back);
        // (and what an earlier try had moved, that this one hasn't got to)
        let earlier = still_moved(before, staging);
        let earlier = earlier.into_iter().filter(|one| !moved.contains(one)).collect::<Vec<_>>();
        if take_back(moved.into_iter().rev().chain(earlier), rename) {
            notes.add(&Note::TakenBack);
        }
        Err(why)
    };
    // (made again here it would be a folder on another drive)
    if let Some(name) = super::away(state.base()) {
        return Err(Undone::Failed(Failure::Away(name)));
    }
    let mut top = state.namer.top.clone();
    let archived = match open_bundles(state, &mut top, before, stopped, rename, opens) {
        Ok(archived) => archived,
        Err(Undone::Cancelled) => return undo(&mut notes, Vec::new(), Undone::Cancelled),
        Err(Undone::Failed(f)) => match f.unless_away(state.base()) {
            f @ Failure::Away(_) => return Err(Undone::Failed(f)),
            f => return undo(&mut notes, Vec::new(), Undone::Failed(f)),
        },
    };
    let mut placed = Placed { archived, ..Default::default() };
    // A device's own folder may not be there yet (or was removed meanwhile)
    let _ = std::fs::create_dir_all(receive_dir);
    // (deepest first: a folder's date changes with what's put in it)
    let mut times: Vec<_> = state.dir_times.iter().collect();
    times.sort_by_key(|(p, _)| std::cmp::Reverse(p.len()));
    let dated = |path: &Path, t: &crate::proto::Mtime| {
        let date = filetime::FileTime::from_unix_time(t.s, t.ns);
        let _ = patiently(A_MOMENT, || filetime::set_file_mtime(path, date));
    };
    for (rel, t) in &times {
        dated(&join(staging, rel), t);
    }
    // (where it went, where it came from)
    let mut moved: Vec<(PathBuf, PathBuf)> = Vec::new();
    'each: for (name, is_dir) in &top {
        if stopped() {
            return undo(&mut notes, moved, Undone::Cancelled);
        }
        let src = staging.join(name);
        // (what isn't there may only be out of reach)
        if !there(&src)
            && before.get(name).is_none_or(|m| !there(&m.to))
            && let Some(name) = super::away_by_now(state.base())
        {
            return Err(Undone::Failed(Failure::Away(name)));
        }
        let (to, saved_as) = if there(&src) {
            let (mut n, began) = (1, Instant::now());
            loop {
                let candidate =
                    if n == 1 { name.clone() } else { fsafe::numbered_fitting(name, n, *is_dir, state.target) };
                let to = receive_dir.join(&candidate);
                notes.add(&Note::Move(name.clone(), to.clone()));
                match rename(&src, &to) {
                    Ok(()) => {
                        notes.add(&Note::Made(name.clone()));
                        break (to, candidate);
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && n < 10_000 => n += 1,
                    // Something still has it open: it's waited for as long as nobody cancels
                    Err(e) if portal_sys::fs::held(&e) && began.elapsed() < AT_MOST => {
                        if stopped() {
                            return undo(&mut notes, moved, Undone::Cancelled);
                        }
                    }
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
            // Moved before Ithmo went down, and perhaps by somebody since; or it
            // never was, and is gone from here
            let earlier = before.get(name);
            let Some(Move { to, .. }) = earlier.filter(|m| there(&m.to)) else {
                if !earlier.is_some_and(|m| m.made) {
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
/// extended attributes as sent), or stay archives named `<name>.tar`, elsewhere
/// (`opens` is false) and on a drive that can't hold one as a folder. Which did
/// (Mission 08 §1.5). One that's been done already, before Ithmo went down,
/// stays as it is.
fn open_bundles(
    state: &InState,
    top: &mut [(String, bool)],
    before: &Moves,
    stopped: Stopped,
    rename: Rename,
    opens: bool,
) -> Result<Vec<Archive>, Undone> {
    let mut archived: Vec<Archive> = Vec::new();
    for local in &state.bundles {
        if stopped() {
            return Err(Undone::Cancelled);
        }
        let file = join(&state.staging, local);
        let Some((name, dir)) = local.split_last() else { continue };
        let mut on_top = |change: &dyn Fn(&mut (String, bool))| {
            if dir.is_empty()
                && let Some(t) = top.iter_mut().find(|(n, _)| n == name)
            {
                change(t);
            }
        };
        // A name that nothing else that came has: "Tool.app.tar" may have come
        // too. (The same one each time: it doesn't depend on the disk.)
        let beside = |a: &Archive| a.at.split_last().is_some_and(|(_, d)| d == dir);
        let given = |x: &str| archived.iter().any(|a| beside(a) && fsafe::same(&a.kept, x));
        let kept = state.namer.free_in(dir, &format!("{name}.tar"), given);
        let archive = file.with_file_name(&kept);
        let was_kept = there(&archive) || (dir.is_empty() && before.contains_key(&kept));
        if opens && !was_kept && open_bundle(&file, local, &state.staging)? {
            on_top(&|t| t.1 = true);
            continue;
        }
        let began = Instant::now();
        while there(&file) {
            match rename(&file, &archive) {
                Ok(()) => break,
                Err(e) if portal_sys::fs::held(&e) && began.elapsed() < AT_MOST => {
                    if stopped() {
                        return Err(Undone::Cancelled);
                    }
                }
                Err(e) => return Err(Undone::Failed(Failure::from_io(&e, "saving"))),
            }
        }
        on_top(&|t| t.0 = kept.clone());
        archived.push(Archive { at: local.clone(), kept });
    }
    Ok(archived)
}

/// False: this drive can't hold it as a folder, or has no room for one beside the
/// archive (the second needs as much again), so it stays an archive.
fn open_bundle(file: &Path, local: &[String], staging: &Path) -> Result<bool, Undone> {
    let failed = |e: std::io::Error| Undone::Failed(Failure::from_io(&e, "unpacking"));
    let dir = super::bundle::unpacked_name(file);
    if !file.is_file() {
        // (Ithmo can go down between the two steps at the end)
        if !there(file) && dir.is_dir() {
            std::fs::rename(&dir, file).map_err(failed)?;
        }
        return Ok(true);
    }
    let _ = std::fs::remove_dir_all(&dir);
    let unpacked = super::bundle::unpack(file, &dir);
    #[cfg(test)]
    let unpacked = tests::FULL.get().map_or(unpacked, |code| Err(std::io::Error::from_raw_os_error(code)));
    if let Err(e) = unpacked {
        let no_links = || e.kind() != std::io::ErrorKind::InvalidData && !portal_sys::fs::keeps_links(staging);
        if super::is_disk_full(&e) || no_links() {
            let _ = std::fs::remove_dir_all(&dir);
            return Ok(false);
        }
        return Err(Undone::Failed(Failure::Corrupt(format!("{} ({e})", local.join("/")))));
    }
    std::fs::remove_file(file).and_then(|()| std::fs::rename(&dir, file)).map_err(failed)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fsafe::{Namer, Target};
    use crate::model::{DeviceId, Role};
    use crate::proto::{Mtime, Offer, TransferId};

    thread_local! {
        /// Unpacking finds the drive full: the system's own number for that.
        pub static FULL: std::cell::Cell<Option<i32>> = const { std::cell::Cell::new(None) };
    }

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
            chosen: vec![],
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
            changing: Vec::new(),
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
            left(&self.note()).expect("a note").go_on(&self.note(), &|| false)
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
            let run = || put(&self.state, notes, &HashMap::new(), &|| false, &crash, true);
            assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)).is_err());
        }
    }

    /// A bundle's stream has come too, and a file with the very name its archive would get.
    fn with_an_app() -> Case {
        let mut c = arrived();
        for name in ["Tool.app", "Tool.app.tar"] {
            let local = c.state.namer.map_file(&[name.to_owned()]);
            std::fs::write(join(&c.state.staging, &local), name).unwrap();
        }
        c.state.bundles.push(vec!["Tool.app".into()]);
        (c.state.done, c.state.offer.file_count) = (6, 6);
        c
    }

    #[test]
    fn an_archive_never_takes_the_place_of_a_file_with_its_name() {
        // Ithmo goes down after so many moves, too (6: not at all)
        for moves in 0..6 {
            let mut c = with_an_app();
            look_for_missing(&mut c.state).unwrap();
            let made = std::cell::Cell::new(0);
            let crash = |from: &Path, to: &Path| {
                assert!(made.get() < moves, "Ithmo goes down");
                made.set(made.get() + 1);
                into_place(from, to)
            };
            let notes = Notes::begin(&c.note(), &c.state);
            let run = || put(&c.state, notes, &HashMap::new(), &|| false, &crash, false);
            let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(run));
            let placed = match done {
                Ok(placed) => placed,
                Err(_) => left(&c.note()).unwrap().go_on_where(&c.note(), &|| false, false),
            }
            .unwrap();
            let kept = c.state.receive_dir.join("Tool.app (2).tar");
            let other = c.state.receive_dir.join("Tool.app.tar");
            assert_eq!(std::fs::read(&kept).unwrap(), b"Tool.app", "after {moves}: {:?}", c.files());
            assert_eq!(std::fs::read(&other).unwrap(), b"Tool.app.tar", "after {moves}");
            // …and each is found by the name it was sent under
            let got = super::super::recv::Received::of(&c.state, placed);
            let places = got.places();
            assert_eq!((places.of("Tool.app"), places.of("Tool.app.tar")), (Some(&*kept), Some(&*other)));
        }
    }

    const ALL: [&str; 4] = ["Photos/a.jpg", "Photos/b.jpg", "film.mov", "notes.txt"];

    #[test]
    fn everything_goes_into_place_and_nothing_is_replaced() {
        let mut c = arrived();
        std::fs::write(c.state.receive_dir.join("notes.txt"), "somebody else's").unwrap();
        let note = c.note();
        let placed = place(&mut c.state, &note, &AtomicBool::new(false), None).unwrap();
        assert_eq!(c.names(&placed), ["Photos", "notes (2).txt", "film.mov"]);
        assert_eq!(placed.numbered, [("notes.txt".to_owned(), "notes (2).txt".to_owned())]);
        assert_eq!(c.files(), ["Photos/a.jpg", "Photos/b.jpg", "film.mov", "notes (2).txt", "notes.txt"]);
        assert_eq!(std::fs::read_to_string(c.state.receive_dir.join("notes.txt")).unwrap(), "somebody else's");
        let dated = std::fs::metadata(c.state.receive_dir.join("Photos")).unwrap();
        assert_eq!(filetime::FileTime::from_last_modification_time(&dated).unix_seconds(), 1_700_000_000);
    }

    #[test]
    fn a_failed_move_takes_back_what_was_moved() {
        let c = arrived();
        let calls = std::cell::Cell::new(0);
        let flaky = |from: &Path, to: &Path| {
            calls.set(calls.get() + 1);
            if calls.get() == 2 {
                return Err(std::io::Error::other("disk went away"));
            }
            into_place(from, to)
        };
        let notes = Notes::begin(&c.note(), &c.state);
        let r = put(&c.state, notes, &HashMap::new(), &|| false, &flaky, true);
        assert!(matches!(r, Err(Undone::Failed(Failure::Io(_)))), "{r:?}");
        assert!(c.files().iter().all(|f| f.starts_with(".ithmo-incoming")), "{:?}", c.files());
        assert_eq!(c.files().len(), 4, "all of it is back, so the clean-up removes it");
    }

    #[test]
    fn a_cancel_takes_back_what_was_moved_until_the_last_one_is() {
        for after in 0..=3 {
            let c = arrived();
            let made = std::cell::Cell::new(0);
            let rename = |from: &Path, to: &Path| {
                made.set(made.get() + 1);
                into_place(from, to)
            };
            let notes = Notes::begin(&c.note(), &c.state);
            let r = put(&c.state, notes, &HashMap::new(), &|| made.get() >= after, &rename, true);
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
            let c = arrived();
            std::fs::write(c.state.receive_dir.join("film.mov"), "somebody else's").unwrap();
            c.goes_down_after(moves);
            let left = left(&c.note()).expect("it was being put in place");
            assert_eq!((left.state.tid, left.back), (c.state.tid, false));
            let placed = left.go_on(&c.note(), &|| false).unwrap();
            assert_eq!(c.names(&placed), ["Photos", "notes.txt", "film (2).mov"], "after {moves}");
            assert_eq!(c.files(), ["Photos/a.jpg", "Photos/b.jpg", "film (2).mov", "film.mov", "notes.txt"]);
        }
    }

    #[test]
    fn after_a_crash_at_the_very_end_it_only_says_where_everything_is() {
        let mut c = arrived();
        let note = c.note();
        let placed = place(&mut c.state, &note, &AtomicBool::new(false), None).unwrap();
        assert_eq!(c.goes_on(), Ok(placed));
        assert_eq!(c.files(), ALL);
        // Moved elsewhere by a person since: it's no longer ours to name
        std::fs::rename(c.state.receive_dir.join("notes.txt"), c.root.path().join("elsewhere.txt")).unwrap();
        assert_eq!(c.names(&c.goes_on().unwrap()), ["Photos", "film.mov"]);
    }

    #[test]
    fn after_a_crash_while_it_was_taken_back_the_rest_is_taken_back() {
        let c = arrived();
        c.goes_down_after(2);
        Notes::go_on(&c.note()).add(&Note::Back);
        assert_eq!(c.goes_on(), Err(Undone::Cancelled));
        assert!(c.files().iter().all(|f| f.starts_with(".ithmo-incoming")), "{:?}", c.files());
    }

    /// Unpacked, its stream gone already, and then Ithmo went down.
    #[test]
    fn a_crash_between_the_two_last_steps_of_unpacking_loses_nothing() {
        let c = with_an_app();
        Notes::begin(&c.note(), &c.state);
        let file = c.state.staging.join("Tool.app");
        std::fs::remove_file(&file).unwrap();
        std::fs::create_dir_all(super::super::bundle::unpacked_name(&file).join("Contents")).unwrap();
        let placed = left(&c.note()).unwrap().go_on_where(&c.note(), &|| false, true).unwrap();
        assert!(c.names(&placed).contains(&"Tool.app".to_owned()) && placed.gone.is_empty(), "{placed:?}");
        assert!(c.state.receive_dir.join("Tool.app/Contents").is_dir());
    }

    /// Something took them out of the hidden folder: they're not among what's saved.
    #[test]
    fn what_isnt_there_any_more_is_named_and_not_counted() {
        let mut c = arrived();
        std::fs::remove_file(c.state.staging.join("Photos/a.jpg")).unwrap();
        std::fs::remove_file(c.state.staging.join("film.mov")).unwrap();
        std::fs::write(c.state.staging.join("Photos/.DS_Store"), "the system's own").unwrap();
        let note = c.note();
        let placed = place(&mut c.state, &note, &AtomicBool::new(false), None).unwrap();
        assert_eq!(c.names(&placed), ["Photos", "notes.txt"]);
        let got = super::super::recv::Received::of(&c.state, placed);
        let there = "Photos/b.jpg".len() + "notes.txt".len();
        assert_eq!((got.summary.files, got.summary.bytes), (2, there as u64));
        let named = |p: &[&str]| p.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert_eq!(got.summary.missing.paths, [named(&["Photos", "a.jpg"]), named(&["film.mov"])]);
        // …also when it goes after the first look, or Ithmo goes down in between
        let c = arrived();
        c.goes_down_after(1);
        std::fs::remove_file(c.state.staging.join("film.mov")).unwrap();
        let rest = left(&c.note()).unwrap();
        let placed = rest.go_on(&c.note(), &|| false).unwrap();
        assert_eq!((c.names(&placed), &*placed.gone), (named(&["Photos", "notes.txt"]), &*named(&["film.mov"])));
        assert_eq!(super::super::recv::Received::of(&rest.state, placed).summary.files, 3);
        // All of it: nothing is called received
        let mut c = arrived();
        for file in ALL {
            std::fs::remove_file(c.state.staging.join(file)).unwrap();
        }
        let note = c.note();
        let r = place(&mut c.state, &note, &AtomicBool::new(false), None);
        assert_eq!(r, Err(Undone::Failed(Failure::Vanished)));
    }

    /// Cancelled, everything back, and Ithmo goes down while the hidden folder is being deleted. By
    /// the next start somebody has put a folder of their own there, by the same name.
    #[test]
    fn what_was_taken_back_is_never_looked_for_again() {
        let c = arrived();
        let made = std::cell::Cell::new(0);
        let count = |from: &Path, to: &Path| {
            made.set(made.get() + 1);
            into_place(from, to)
        };
        let r = put(&c.state, Notes::begin(&c.note(), &c.state), &HashMap::new(), &|| made.get() == 2, &count, true);
        assert_eq!(r, Err(Undone::Cancelled));
        std::fs::remove_dir_all(c.state.staging.join("Photos")).unwrap();
        let theirs = c.state.receive_dir.join("Photos/mine.jpg");
        std::fs::create_dir_all(theirs.parent().unwrap()).unwrap();
        std::fs::write(&theirs, "mine").unwrap();
        assert_eq!(c.goes_on(), Err(Undone::Cancelled));
        assert_eq!(std::fs::read(&theirs).unwrap(), b"mine");
    }

    /// Noted, and Ithmo goes down before it's moved; and then something takes it away.
    #[test]
    fn a_move_that_was_only_noted_is_no_proof() {
        let c = arrived();
        c.goes_down_after(1);
        std::fs::remove_file(c.state.staging.join("notes.txt")).unwrap();
        let placed = c.goes_on().unwrap();
        assert_eq!(
            (c.names(&placed), placed.gone.clone()),
            (vec!["Photos".into(), "film.mov".into()], vec!["notes.txt".to_owned()])
        );
        let got = super::super::recv::Received::of(&c.state, placed);
        assert_eq!((got.summary.files, got.summary.missing.paths), (3, vec![vec!["notes.txt".to_owned()]]));
    }

    /// After a restart Cancel is for all of it, also for what the first try had moved.
    #[test]
    fn a_cancel_after_a_restart_takes_everything_back() {
        for looks in 0..3 {
            let c = arrived();
            c.goes_down_after(2);
            let looked = std::cell::Cell::new(0);
            let stopped = || {
                looked.set(looked.get() + 1);
                looked.get() > looks
            };
            assert_eq!(left(&c.note()).unwrap().go_on(&c.note(), &stopped), Err(Undone::Cancelled));
            assert!(c.files().iter().all(|f| f.starts_with(".ithmo-incoming")), "after {looks}: {:?}", c.files());
            assert_eq!(c.files().len(), 4, "after {looks}");
        }
    }

    /// One kept as an archive is known by the name it was sent under.
    #[test]
    fn an_archive_that_vanished_is_named_too() {
        let c = with_an_app();
        let looked = std::cell::Cell::new(0);
        let stopped = || {
            looked.set(looked.get() + 1);
            if looked.get() == 2 {
                std::fs::remove_file(c.state.staging.join("Tool.app (2).tar")).unwrap();
            }
            false
        };
        let notes = Notes::begin(&c.note(), &c.state);
        let placed = put(&c.state, notes, &HashMap::new(), &stopped, &into_place, false).unwrap();
        let got = super::super::recv::Received::of(&c.state, placed);
        assert_eq!((got.summary.files, got.summary.missing.paths), (5, vec![vec!["Tool.app".to_owned()]]));
        assert!(got.archived.is_empty(), "and isn't said to be kept: {:?}", got.archived);
    }

    /// There's room for the archive, but not for the app beside it.
    #[test]
    fn a_drive_that_fills_up_while_unpacking_keeps_the_archive() {
        let c = with_an_app();
        FULL.set(Some(if cfg!(windows) { 112 } else { 28 }));
        let notes = Notes::begin(&c.note(), &c.state);
        let placed = put(&c.state, notes, &HashMap::new(), &|| false, &into_place, true);
        FULL.set(None);
        let placed = placed.unwrap();
        assert_eq!(placed.archived, [Archive { at: vec!["Tool.app".into()], kept: "Tool.app (2).tar".into() }]);
        assert_eq!(std::fs::read(c.state.receive_dir.join("Tool.app (2).tar")).unwrap(), b"Tool.app");
    }

    /// Longer than one wait for it: it's still waited for. And Cancel ends that.
    #[cfg(windows)]
    #[test]
    fn whats_open_for_longer_is_waited_for_until_somebody_cancels() {
        use std::os::windows::fs::OpenOptionsExt;
        let short = |from: &Path, to: &Path| portal_sys::fs::rename_noreplace(from, to, Duration::from_millis(200));
        for cancelled in [false, true] {
            let c = with_an_app();
            let open = |name: &str| {
                std::fs::OpenOptions::new().read(true).share_mode(1).open(c.state.staging.join(name)).unwrap()
            };
            // (one in a folder, and a bundle that becomes an archive)
            let held = [open("Photos/a.jpg"), open("Tool.app")];
            let began = Instant::now();
            let closes = std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(1500));
                drop(held);
            });
            let stopped = || cancelled && began.elapsed() > Duration::from_millis(500);
            let notes = Notes::begin(&c.note(), &c.state);
            let r = put(&c.state, notes, &HashMap::new(), &stopped, &short, false);
            if cancelled {
                assert_eq!(r, Err(Undone::Cancelled));
                assert!(began.elapsed() < Duration::from_millis(1400), "at once: {:?}", began.elapsed());
                assert!(c.files().iter().all(|f| f.starts_with(".ithmo-incoming")), "{:?}", c.files());
            } else {
                assert_eq!(r.unwrap().saved.len(), 5);
                assert!(began.elapsed() >= Duration::from_millis(1400));
            }
            closes.join().unwrap();
        }
    }

    #[test]
    fn a_cancel_while_bundles_are_opened_is_written_down() {
        let c = with_an_app();
        let notes = Notes::begin(&c.note(), &c.state);
        let r = put(&c.state, notes, &HashMap::new(), &|| true, &into_place, true);
        assert_eq!(r, Err(Undone::Cancelled));
        // Ithmo goes down while the hidden folder is being deleted
        std::fs::remove_file(c.state.staging.join("notes.txt")).unwrap();
        assert!(left(&c.note()).unwrap().back);
        assert_eq!(c.goes_on(), Err(Undone::Cancelled));
        assert!(c.files().iter().all(|f| f.starts_with(".ithmo-incoming")), "{:?}", c.files());
    }

    #[test]
    fn a_line_cut_short_is_no_line() {
        let c = arrived();
        c.goes_down_after(1);
        let mut file = std::fs::OpenOptions::new().append(true).open(c.note()).unwrap();
        file.write_all(br#"{"move":["film.mov","/Rec"#).unwrap();
        assert_eq!(c.names(&c.goes_on().unwrap()), ["Photos", "notes.txt", "film.mov"]);
        std::fs::write(c.note(), br#"{"here":{"tid":"#).unwrap();
        assert!(left(&c.note()).is_none(), "nothing was begun");
    }
}
