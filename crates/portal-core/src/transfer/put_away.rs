//! A delivery is put somewhere else after it has landed (Mission 11 §4.5, §8.2):
//! more than fifty things at once go into a folder of their own ("From Desk PC,
//! 22 Dec") and back again, and the first delivery ever goes along with what's
//! chosen for all that follow. A rename each, never a copy, and nothing is ever
//! replaced. Only the delivery's own things move: one that has been changed
//! since, or won't let itself be moved (open in another program), stays where it
//! is.
//!
//! What goes where, and how each of them was, is written down before the first
//! one moves. If Ithmo or the computer goes down in the middle, the next start
//! does the rest: never half, and never with another file that has the name by
//! then.

use std::collections::{HashMap, HashSet};
use std::io::{ErrorKind, Result, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::fsafe::{self, Target};
use crate::ids::HistoryId;

/// More than this many at once are offered a folder.
pub const MANY: usize = 50;

/// One of a delivery's own top-level things.
#[derive(Clone, Debug, PartialEq)]
pub struct Thing {
    /// Where it is, as far as Ithmo knows.
    pub at: PathBuf,
    /// Its name when it landed.
    name: String,
    was: Option<Was>,
}

/// How it was when it landed: enough to see that it still is.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct Was {
    folder: bool,
    /// Of a file: its size, and when it was changed. (What's in a folder is the
    /// person's to change: it's still the one that came.)
    file: Option<(u64, Option<i64>)>,
    made: Option<i64>,
}

impl Was {
    fn of(path: &Path) -> Option<Self> {
        let m = std::fs::symlink_metadata(path).ok()?;
        let file = m.is_file().then(|| (m.len(), m.modified().ok().map(nanos)));
        Some(Self { folder: m.is_dir(), file, made: m.created().ok().map(nanos) })
    }
}

/// From 1970 on, or before it: files keep the dates they came with, and serde
/// can't write a `SystemTime` that's older.
fn nanos(t: SystemTime) -> i64 {
    match t.duration_since(UNIX_EPOCH) {
        Ok(after) => i64::try_from(after.as_nanos()).unwrap_or(i64::MAX),
        Err(before) => i64::try_from(before.duration().as_nanos()).map_or(i64::MIN, |n| -n),
    }
}

impl Thing {
    /// Just put in its place.
    pub fn landed(path: &Path) -> Self {
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        Self { at: path.to_owned(), name, was: Was::of(path) }
    }

    /// Its name when it landed.
    pub fn landed_as(&self) -> &str {
        &self.name
    }

    /// (its name when it landed, its name now), if it had to get a number since.
    pub fn numbered(&self) -> Option<(String, String)> {
        let now = self.at.file_name()?.to_string_lossy();
        (now != self.name).then(|| (self.name.clone(), now.into_owned()))
    }

    pub fn is_folder(&self) -> bool {
        self.was.is_some_and(|w| w.folder)
    }

    fn still_is(&self) -> bool {
        self.was.is_some() && Was::of(&self.at) == self.was
    }
}

/// "From Desk PC, 22 Dec": safe on every system.
pub fn folder_name(from: &str, (_, month, day): (i32, u32, u32)) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let month = MONTHS[(month.clamp(1, 12) - 1) as usize];
    let from = if from.trim().is_empty() { "another computer" } else { from.trim() };
    format!("From {}, {day} {month}", fsafe::sanitize(from, Target::Windows).name)
}

/// That name in `base`, or with the first number that's free there.
fn free(base: &Path, name: &str, is_dir: bool, not: &HashSet<PathBuf>) -> Option<PathBuf> {
    let numbered = |n| fsafe::numbered_fitting(name, n, is_dir, Target::current());
    let named = |n| base.join(if n == 1 { name.to_owned() } else { numbered(n) });
    (1..10_000).map(named).find(|p| std::fs::symlink_metadata(p).is_err() && !not.contains(p))
}

/// What a folder of that name would be called in `base`.
pub fn free_name(base: &Path, name: &str) -> String {
    let path = free(base, name, true, &HashSet::new());
    path.as_deref().and_then(Path::file_name).map_or_else(|| name.to_owned(), |n| n.to_string_lossy().into_owned())
}

/// Makes the folder in `base`, with a number if there's one with that name already.
pub fn make_folder(base: &Path, name: &str) -> Result<PathBuf> {
    for _ in 0..100 {
        let dir = free(base, name, true, &HashSet::new()).ok_or(ErrorKind::AlreadyExists)?;
        match std::fs::create_dir(&dir) {
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {} // (somebody was faster)
            made => return made.map(|()| dir),
        }
    }
    Err(ErrorKind::AlreadyExists.into())
}

/// What's about to move, as it's written down.
#[derive(Debug, Serialize, Deserialize)]
pub struct Plan {
    /// Folders made for this delivery: each goes when nothing is in it at the end.
    made: Vec<PathBuf>,
    moves: Vec<Step>,
    /// Its own lines in History, which follow.
    lines: Vec<HistoryId>,
    at_ms: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Step {
    from: PathBuf,
    to: PathBuf,
    was: Was,
}

/// A note that something is still open in after this long is given up: the
/// drive it's about isn't coming back.
const GIVEN_UP: Duration = Duration::from_secs(30 * 24 * 3600);

/// What the systems' own file windows leave in a folder that somebody looked
/// into. In one that's only there for the delivery, that's nothing. (Not
/// `desktop.ini`: a folder somebody gave a picture of its own has one.)
const LEFT_BY_A_LOOK: [&str; 2] = [".DS_Store", "Thumbs.db"];

/// A folder made for the delivery goes again, if nothing is in it.
fn tidy(folder: &Path) {
    let Ok(left) = std::fs::read_dir(folder) else { return };
    let left: Vec<PathBuf> = left.flatten().map(|e| e.path()).collect();
    let looked = |p: &PathBuf| p.file_name().is_some_and(|n| LEFT_BY_A_LOOK.iter().any(|x| n.eq_ignore_ascii_case(x)));
    if left.iter().all(looked) {
        left.iter().for_each(|p| drop(std::fs::remove_file(p)));
        let _ = std::fs::remove_dir(folder); // (only an empty one goes)
    }
}

fn there(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok()
}

/// The folder it's in can't be reached: its drive isn't there, say.
fn away(p: &Path) -> bool {
    p.parent().is_none_or(|dir| !dir.is_dir())
}

/// The folder that was `made` for them is gone, and the one it was in is there: it was moved or deleted (or
/// tidied up here, when nothing was left in it), and they with it.
fn gone_with_its_folder(p: &Path, made: &[PathBuf]) -> bool {
    p.parent().is_some_and(|dir| made.iter().any(|m| m == dir) && !dir.is_dir() && !away(dir))
}

impl Plan {
    /// On the drive before anything moves. Without it nothing does.
    fn write(&self, note: &Path) -> Result<()> {
        if let Some(dir) = note.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let words = serde_json::to_vec(self).map_err(std::io::Error::other)?;
        let mut file = std::fs::File::create(note)?;
        file.write_all(&words)?;
        file.sync_data()
    }

    /// (from, to) of what moves now, or had already; and what may still move
    /// another time. Everything else has settled: it stays where it is.
    fn carry_out(&self, slow: Option<Duration>) -> (Vec<(PathBuf, PathBuf)>, Vec<Step>) {
        let (mut moved, mut left) = (Vec::new(), Vec::new());
        for s in &self.moves {
            slow.into_iter().for_each(std::thread::sleep);
            // Still the one that came? (Nobody asked for another one with its name)
            if Was::of(&s.from) != Some(s.was) {
                if !there(&s.from) && Was::of(&s.to) == Some(s.was) {
                    moved.push((s.from.clone(), s.to.clone())); // (before Ithmo went down)
                } else if away(&s.from) && away(&s.to) {
                    left.push(s.clone());
                }
                continue;
            }
            match s.make() {
                Ok(to) => moved.push((s.from.clone(), to)),
                Err(_) if away(&s.to) => {} // (the folder has gone: nobody wants it there any more)
                Err(_) => left.push(s.clone()),
            }
        }
        self.made.iter().for_each(|f| tidy(f));
        (moved, left)
    }
}

impl Step {
    /// Where it went: if somebody was faster with that name, with the next number.
    fn make(&self) -> Result<PathBuf> {
        let mut to = self.to.clone();
        for _ in 0..100 {
            // (something that stays open, in Word say, stays where it is and is counted: no long wait for each)
            match portal_sys::fs::rename_noreplace(&self.from, &to, Duration::from_millis(400)) {
                Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                    let (dir, name) = (self.to.parent(), self.to.file_name());
                    let next = dir
                        .zip(name)
                        .and_then(|(d, n)| free(d, &n.to_string_lossy(), self.was.folder, &HashSet::new()));
                    to = next.ok_or(e)?;
                }
                made => return made.map(|()| to),
            }
        }
        Err(ErrorKind::AlreadyExists.into())
    }
}

/// What came of it.
#[derive(Debug, Default, PartialEq)]
pub struct Moved {
    /// (where it was, where it is now)
    pub moved: Vec<(PathBuf, PathBuf)>,
    /// Still where it was: it has been worked on, or something has it open.
    pub stayed: Vec<PathBuf>,
    /// So many are neither there nor here: somebody moved or deleted them.
    pub gone: usize,
}

/// Everything goes into `dir`, which is there already, by the name it landed
/// with; one that's taken there gets a number. Folders that were `made` for this
/// delivery go once they're empty. Blocking. The note stays until `forget`: where
/// everything is now is still to be saved elsewhere (`lines`: in History).
/// `slow`: fault injection for tests, before each it takes this long.
pub fn bring(
    things: &mut [Thing],
    dir: &Path,
    made: &[PathBuf],
    lines: &[HistoryId],
    note: &Path,
    slow: Option<Duration>,
) -> Result<Moved> {
    let mut taken = HashSet::new();
    let outside = things.iter().filter(|t| t.at.parent() != Some(dir) && t.still_is());
    let moves = outside
        .filter_map(|t| {
            let to = free(dir, &t.name, t.is_folder(), &taken)?;
            taken.insert(to.clone());
            Some(Step { from: t.at.clone(), to, was: t.was? })
        })
        .collect();
    let plan = Plan { made: made.to_vec(), moves, lines: lines.to_vec(), at_ms: crate::util::now_ms() };
    if let Err(e) = plan.write(note) {
        made.iter().for_each(|f| tidy(f));
        return Err(e);
    }
    let (moved, _) = plan.carry_out(slow);
    let to: HashMap<&PathBuf, &PathBuf> = moved.iter().map(|(from, to)| (from, to)).collect();
    for t in things.iter_mut() {
        if let Some(to) = to.get(&t.at) {
            t.at = (*to).clone();
        }
    }
    let outside = things.iter().map(|t| t.at.clone()).filter(|at| at.parent() != Some(dir));
    let (stayed, gone): (Vec<_>, Vec<_>) =
        outside.partition(|at| there(at) || (away(at) && !gone_with_its_folder(at, made)));
    Ok(Moved { moved, stayed, gone: gone.len() })
}

/// What a start did about a move that Ithmo went down in.
#[derive(Debug, Default)]
pub struct Finished {
    /// All that has moved, now or before.
    pub moved: Vec<(PathBuf, PathBuf)>,
    pub lines: Vec<HistoryId>,
    /// What couldn't be done yet, for the next start (`settle`).
    pub left: Option<Plan>,
}

/// Ithmo went down in the middle: the rest of it, at the next start. Blocking.
pub fn finish(note: &Path) -> Finished {
    let Some(plan) = std::fs::read(note).ok().and_then(|b| serde_json::from_slice::<Plan>(&b).ok()) else {
        return Finished::default();
    };
    let (moved, moves) = plan.carry_out(None);
    let old = Duration::from_millis(crate::util::now_ms().saturating_sub(plan.at_ms)) > GIVEN_UP;
    let left = (!old && !moves.is_empty()).then(|| Plan { made: plan.made, moves, lines: plan.lines.clone(), ..plan });
    Finished { moved, lines: plan.lines, left }
}

/// Where everything is now is saved: the note goes, or says only what's left.
pub fn settle(note: &Path, left: Option<&Plan>) {
    if left.is_none_or(|plan| plan.write(note).is_err()) {
        let _ = std::fs::remove_file(note);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Case {
        root: tempfile::TempDir,
        things: Vec<Thing>,
    }

    /// So many files (and a folder) have landed in Downloads, beside one that was there before.
    fn landed(files: usize) -> Case {
        let root = tempfile::tempdir().unwrap();
        let downloads = root.path().join("Downloads");
        std::fs::create_dir_all(downloads.join("Plans/old")).unwrap();
        std::fs::write(downloads.join("mine.txt"), "mine").unwrap();
        let mut paths = vec![downloads.join("Plans")];
        for i in 0..files {
            paths.push(downloads.join(format!("IMG_{i:04}.jpg")));
            std::fs::write(paths.last().unwrap(), format!("picture {i}")).unwrap();
        }
        let things = paths.iter().map(|p| Thing::landed(p)).collect();
        Case { root, things }
    }

    impl Case {
        fn downloads(&self) -> PathBuf {
            self.root.path().join("Downloads")
        }
        fn note(&self) -> PathBuf {
            self.root.path().join("data/7.moving")
        }
        fn folder(&self) -> PathBuf {
            make_folder(&self.downloads(), "From Desk PC, 22 Dec").unwrap()
        }
        fn at(&self, n: usize) -> PathBuf {
            self.downloads().join(format!("IMG_{n:04}.jpg"))
        }
        /// Into the folder made for them…
        fn keep(&mut self, folder: &Path) -> Result<Moved> {
            let note = self.note();
            bring(&mut self.things, folder, &[folder.to_owned()], &[HistoryId::from_number(7)], &note, None)
        }
        /// …and out of it again.
        fn loosen(&mut self, folder: &Path) -> Result<Moved> {
            let (downloads, note) = (self.downloads(), self.note());
            bring(&mut self.things, &downloads, &[folder.to_owned()], &[], &note, None)
        }
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut names: Vec<_> =
            std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    }

    #[test]
    fn its_named_after_the_computer_and_the_day() {
        assert_eq!(folder_name("Desk PC", (2026, 12, 22)), "From Desk PC, 22 Dec");
        assert_eq!(folder_name("Studio: 3/4 ", (2027, 1, 1)), "From Studio_ 3_4, 1 Jan");
        assert_eq!(folder_name("  ", (2027, 5, 30)), "From another computer, 30 May");
    }

    #[test]
    fn a_name_thats_taken_gets_a_number() {
        let c = landed(0);
        let name = |p: PathBuf| p.file_name().unwrap().to_string_lossy().into_owned();
        assert_eq!(free_name(&c.downloads(), "From Desk PC, 22 Dec"), "From Desk PC, 22 Dec");
        assert_eq!(name(c.folder()), "From Desk PC, 22 Dec");
        assert_eq!(name(c.folder()), "From Desk PC, 22 Dec (2)");
        std::fs::write(c.downloads().join("From Desk PC, 22 Dec (3)"), "a file").unwrap();
        assert_eq!(free_name(&c.downloads(), "From Desk PC, 22 Dec"), "From Desk PC, 22 Dec (4)");
        assert_eq!(name(c.folder()), "From Desk PC, 22 Dec (4)");
    }

    /// 51, 427 and 5,000 things, there and back, twice: nothing else moves,
    /// and at the end everything is where it was.
    #[test]
    fn there_and_back_twice() {
        for files in [50, 426, 4_999] {
            let mut c = landed(files);
            let (before, at) = (names(&c.downloads()), c.things.clone());
            let started = std::time::Instant::now();
            for _ in 0..2 {
                let folder = c.folder();
                let kept = c.keep(&folder).unwrap();
                assert_eq!((kept.moved.len(), kept.stayed.len()), (files + 1, 0));
                assert_eq!(names(&c.downloads()), ["From Desk PC, 22 Dec", "mine.txt"]);
                assert_eq!(names(&folder).len(), files + 1);
                assert!(c.things.iter().all(|t| t.at.parent() == Some(&folder)));
                let back = c.loosen(&folder).unwrap();
                assert_eq!((back.moved.len(), back.stayed.len()), (files + 1, 0));
                assert_eq!(names(&c.downloads()), before, "the folder is gone again too");
                assert_eq!(c.things, at);
            }
            println!("{} things there and back twice: {:?}", files + 1, started.elapsed());
        }
    }

    #[test]
    fn only_its_own_things_move_and_only_as_they_came() {
        let mut c = landed(5);
        std::fs::remove_file(c.at(0)).unwrap(); // thrown away
        std::fs::write(c.at(1), "a better picture").unwrap(); // worked on
        std::fs::rename(c.at(2), c.downloads().join("holiday.jpg")).unwrap(); // renamed
        std::fs::write(c.downloads().join("Plans/new.txt"), "in the folder that came").unwrap();
        let folder = c.folder();
        let kept = c.keep(&folder).unwrap();
        assert_eq!((kept.moved.len(), kept.stayed, kept.gone), (3, vec![c.at(1)], 2), "one that's gone hasn't stayed");
        assert_eq!(names(&folder), ["IMG_0003.jpg", "IMG_0004.jpg", "Plans"]);
        assert_eq!(names(&c.downloads()), ["From Desk PC, 22 Dec", "IMG_0001.jpg", "holiday.jpg", "mine.txt"]);
        // Back: something else has taken a name meanwhile, and keeps it; one was worked on in the folder
        std::fs::write(c.at(3), "another one").unwrap();
        std::fs::write(folder.join("IMG_0004.jpg"), "worked on there").unwrap();
        let back = c.loosen(&folder).unwrap();
        assert_eq!((back.moved.len(), back.stayed), (2, vec![folder.join("IMG_0004.jpg")]));
        assert_eq!(names(&folder), ["IMG_0004.jpg"], "the folder stays with what's in it");
        assert_eq!(std::fs::read(c.at(3)).unwrap(), b"another one");
        assert_eq!(std::fs::read(c.downloads().join("IMG_0003 (2).jpg")).unwrap(), b"picture 3");
        assert!(c.downloads().join("Plans/new.txt").exists());
    }

    /// Into a folder that's older than the delivery: what's there keeps its
    /// name, and the folder stays when the delivery leaves it.
    #[test]
    fn a_folder_with_other_things_in_it() {
        let mut c = landed(3);
        let shared = c.downloads().join("Ithmo");
        std::fs::create_dir_all(shared.join("Plans")).unwrap();
        std::fs::write(shared.join("IMG_0001.jpg"), "an older one").unwrap();
        let note = c.note();
        let there = bring(&mut c.things, &shared, &[], &[], &note, None).unwrap();
        assert_eq!((there.moved.len(), there.stayed.len()), (4, 0));
        assert_eq!(
            names(&shared),
            ["IMG_0000.jpg", "IMG_0001 (2).jpg", "IMG_0001.jpg", "IMG_0002.jpg", "Plans", "Plans (2)"]
        );
        assert_eq!(std::fs::read(shared.join("IMG_0001.jpg")).unwrap(), b"an older one");
        // On to another place: by the names they came with
        let next = make_folder(&c.downloads(), "Ithmo 001").unwrap();
        bring(&mut c.things, &next, std::slice::from_ref(&next), &[], &note, None).unwrap();
        assert_eq!(names(&next), ["IMG_0000.jpg", "IMG_0001.jpg", "IMG_0002.jpg", "Plans"]);
        assert_eq!(names(&shared), ["IMG_0001.jpg", "Plans"]);
    }

    /// Nothing is left of it: no empty folder stays behind.
    #[test]
    fn a_folder_nothing_could_go_into_goes_again() {
        let mut c = landed(2);
        for t in &c.things {
            let _ = std::fs::remove_file(&t.at).or_else(|_| std::fs::remove_dir_all(&t.at));
        }
        let folder = c.folder();
        assert_eq!(c.keep(&folder).unwrap(), Moved { gone: 3, ..Default::default() });
        assert_eq!(names(&c.downloads()), ["mine.txt"]);
    }

    /// On Windows a file that's open in another program can't be moved.
    #[cfg(windows)]
    #[test]
    fn one_thats_open_in_another_program_stays() {
        use std::os::windows::fs::OpenOptionsExt;
        let mut c = landed(3);
        let open = c.at(1);
        let held = std::fs::OpenOptions::new().read(true).share_mode(1).open(&open).unwrap(); // (FILE_SHARE_READ)
        let folder = c.folder();
        let kept = c.keep(&folder).unwrap();
        assert_eq!((kept.moved.len(), kept.stayed), (3, vec![open.clone()]));
        drop(held);
        // Asked again, it goes with the others
        let moved = vec![(open.clone(), folder.join("IMG_0001.jpg"))];
        assert_eq!(c.keep(&folder).unwrap(), Moved { moved, ..Default::default() });
    }

    #[test]
    fn ended_in_the_middle_the_next_start_does_the_rest() {
        let mut c = landed(4);
        let before = names(&c.downloads());
        let (folder, note) = (c.folder(), c.note());
        let kept = c.keep(&folder).unwrap();
        // As it was half-way: two are there, the others aren't yet
        for (from, to) in &kept.moved[..3] {
            std::fs::rename(to, from).unwrap();
        }
        for _ in 0..2 {
            // (the second time there's nothing left to do: the same answer)
            let done = finish(&note);
            assert_eq!(done.moved, kept.moved, "all that has moved, whenever");
            assert_eq!((done.lines, done.left.is_none()), (vec![HistoryId::from_number(7)], true));
            assert_eq!(names(&c.downloads()), ["From Desk PC, 22 Dec", "mine.txt"]);
        }
        // The other way round
        let back = c.loosen(&folder).unwrap();
        std::fs::create_dir(&folder).unwrap();
        for (from, to) in &back.moved[..2] {
            std::fs::rename(to, from).unwrap();
        }
        assert_eq!(finish(&note).moved, back.moved);
        assert_eq!(names(&c.downloads()), before);
        settle(&note, None);
        assert!(!note.exists() && finish(&note).moved.is_empty());
    }

    /// Between the crash and the next start the person went on working: a file
    /// that has the name of one of the delivery's by then is theirs.
    #[test]
    fn the_next_start_only_moves_what_came_with_the_delivery() {
        let mut c = landed(3);
        let (folder, note) = (c.folder(), c.note());
        let kept = c.keep(&folder).unwrap();
        for (from, to) in &kept.moved {
            std::fs::rename(to, from).unwrap();
        }
        std::fs::remove_file(c.at(0)).unwrap();
        std::fs::write(c.at(0), "a newer one of theirs, with the same name").unwrap();
        std::fs::write(c.at(1), "worked on").unwrap();
        let done = finish(&note);
        assert_eq!((done.moved.len(), done.left.is_none()), (2, true), "the folder and the third picture");
        assert_eq!(names(&c.downloads()), ["From Desk PC, 22 Dec", "IMG_0000.jpg", "IMG_0001.jpg", "mine.txt"]);
        assert_eq!(std::fs::read(c.at(0)).unwrap(), b"a newer one of theirs, with the same name");
    }

    /// The drive isn't there yet at the next start: the note waits for it.
    #[test]
    fn a_note_about_a_drive_thats_away_waits_for_it() {
        let mut c = landed(3);
        let (folder, note) = (c.folder(), c.note());
        let kept = c.keep(&folder).unwrap();
        for (from, to) in &kept.moved[1..] {
            std::fs::rename(to, from).unwrap();
        }
        let away = c.root.path().join("another drive");
        std::fs::rename(c.downloads(), &away).unwrap();
        let done = finish(&note);
        assert_eq!(done.moved, []);
        settle(&note, done.left.as_ref());
        std::fs::rename(&away, c.downloads()).unwrap();
        let done = finish(&note);
        assert_eq!((done.moved, done.left.is_none()), (kept.moved, true));
    }

    /// What has moved isn't in the note any more: somebody may put it back by hand.
    #[test]
    fn a_note_thats_kept_says_only_whats_left() {
        let mut c = landed(3);
        let (folder, note) = (c.folder(), c.note());
        let kept = c.keep(&folder).unwrap();
        // One of them is on a drive that isn't there
        let mut plan: Plan = serde_json::from_slice(&std::fs::read(&note).unwrap()).unwrap();
        plan.moves[1].from = c.root.path().join("away/IMG_0000.jpg");
        plan.moves[1].to = c.root.path().join("away/folder/IMG_0000.jpg");
        plan.write(&note).unwrap();
        let done = finish(&note);
        assert_eq!(done.moved.len(), 3);
        settle(&note, done.left.as_ref());
        for (from, to) in &kept.moved {
            std::fs::rename(to, from).unwrap();
        }
        assert_eq!(finish(&note).moved, []);
        assert!(c.at(2).exists(), "where the person put it");
        // For a month at most
        plan = serde_json::from_slice(&std::fs::read(&note).unwrap()).unwrap();
        plan.at_ms -= GIVEN_UP.as_millis() as u64 + 60_000;
        plan.write(&note).unwrap();
        assert!(finish(&note).left.is_none());
    }

    /// The name was free when it was written down, and isn't any more.
    #[test]
    fn a_name_somebody_was_faster_with_gets_the_next_number() {
        let mut c = landed(2);
        let (folder, note) = (c.folder(), c.note());
        let kept = c.keep(&folder).unwrap();
        for (from, to) in &kept.moved {
            std::fs::rename(to, from).unwrap();
        }
        std::fs::write(folder.join("IMG_0000.jpg"), "somebody else's").unwrap();
        let done = finish(&note);
        assert_eq!(done.moved[1], (c.at(0), folder.join("IMG_0000 (2).jpg")));
        assert!(done.left.is_none());
        assert_eq!(std::fs::read(folder.join("IMG_0000.jpg")).unwrap(), b"somebody else's");
    }

    /// The folder was thrown away before the next start: what's still loose stays loose.
    #[test]
    fn a_folder_that_was_thrown_away_isnt_waited_for() {
        let mut c = landed(2);
        let (folder, note) = (c.folder(), c.note());
        let kept = c.keep(&folder).unwrap();
        for (from, to) in &kept.moved {
            std::fs::rename(to, from).unwrap();
        }
        std::fs::remove_dir(&folder).unwrap();
        let done = finish(&note);
        assert_eq!((done.moved, done.left.is_none()), (vec![], true));
        assert_eq!(names(&c.downloads()), ["IMG_0000.jpg", "IMG_0001.jpg", "Plans", "mine.txt"]);
    }

    /// A photo dated before 1970 (from a scanner whose clock was never set, say).
    #[test]
    fn older_than_1970() {
        let mut c = landed(1);
        let before = UNIX_EPOCH - Duration::from_millis(86_400_500);
        std::fs::File::options().write(true).open(c.at(0)).unwrap().set_modified(before).unwrap();
        c.things[1] = Thing::landed(&c.at(0));
        let (folder, note) = (c.folder(), c.note());
        let kept = c.keep(&folder).unwrap();
        assert_eq!(kept.moved.len(), 2);
        assert_eq!(finish(&note).moved, kept.moved, "as it's read back");
        assert_eq!([nanos(before), nanos(UNIX_EPOCH)], [-86_400_500_000_000, 0]);
    }

    /// Finder and Explorer leave files of their own in a folder somebody looked into.
    #[test]
    fn a_look_into_the_folder_doesnt_keep_it() {
        let mut c = landed(2);
        let folder = c.folder();
        c.keep(&folder).unwrap();
        std::fs::write(folder.join(".DS_Store"), "Finder's").unwrap();
        c.loosen(&folder).unwrap();
        assert!(!folder.exists());
        // …but anything of the person's does
        let folder = c.folder();
        c.keep(&folder).unwrap();
        for (name, whose) in [(".DS_Store", "Finder's"), ("desktop.ini", "their own picture for the folder")] {
            std::fs::write(folder.join(name), whose).unwrap();
        }
        c.loosen(&folder).unwrap();
        assert_eq!(names(&folder), [".DS_Store", "desktop.ini"]);
    }

    #[test]
    fn what_cant_be_written_down_doesnt_move() {
        let mut c = landed(2);
        let folder = c.folder();
        std::fs::write(c.root.path().join("data"), "a file where the folder should be").unwrap();
        assert!(c.keep(&folder).is_err());
        assert!(!folder.exists(), "and leaves no empty folder behind");
        assert_eq!(c.things.iter().filter(|t| t.still_is()).count(), 3);
    }
}
