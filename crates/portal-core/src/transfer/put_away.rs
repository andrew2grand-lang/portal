//! A delivery is put somewhere else after it has landed (Mission 11 §4.5, §8.2):
//! more than fifty things at once go into a folder of their own ("From Desk PC,
//! 22 Dec") and back again, and the first delivery ever goes along with what's
//! chosen for all that follow. A rename each, never a copy, and nothing is ever
//! replaced. Only the delivery's own things move: one that has been changed
//! since, or won't let itself be moved (open in another program), stays where it
//! is.
//!
//! What goes where is written down before the first one moves. If Ithmo or the
//! computer goes down in the middle, the next start does the rest: never half.

use std::collections::{HashMap, HashSet};
use std::io::{ErrorKind, Result};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};

use crate::fsafe::{self, Target};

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
#[derive(Clone, Copy, Debug, PartialEq)]
struct Was {
    folder: bool,
    /// Of a file. (What's in a folder is the person's to change: it's still the one that came.)
    file: Option<(u64, Option<SystemTime>)>,
    made: Option<SystemTime>,
}

impl Was {
    fn of(path: &Path) -> Option<Self> {
        let m = std::fs::symlink_metadata(path).ok()?;
        let file = m.is_file().then(|| (m.len(), m.modified().ok()));
        Some(Self { folder: m.is_dir(), file, made: m.created().ok() })
    }
}

impl Thing {
    /// Just put in its place.
    pub fn landed(path: &Path) -> Self {
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        Self { at: path.to_owned(), name, was: Was::of(path) }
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
struct Plan {
    /// Folders made for this delivery: each goes when nothing is in it at the end.
    made: Vec<PathBuf>,
    moves: Vec<(PathBuf, PathBuf)>,
}

impl Plan {
    /// On the drive before anything moves. Without it nothing does.
    fn write(&self, note: &Path) -> Result<()> {
        if let Some(dir) = note.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let file = std::fs::File::create(note)?;
        serde_json::to_writer(&file, self).map_err(std::io::Error::other)?;
        file.sync_data()
    }

    /// The moves that are made now, or were already; the others stay.
    fn carry_out(&self, slow: Option<Duration>) -> Vec<(PathBuf, PathBuf)> {
        let made = |(from, to): &&(PathBuf, PathBuf)| {
            slow.into_iter().for_each(std::thread::sleep);
            match portal_sys::fs::rename_noreplace(from, to) {
                Ok(()) => true,
                // (before Ithmo went down)
                Err(_) => std::fs::symlink_metadata(from).is_err() && std::fs::symlink_metadata(to).is_ok(),
            }
        };
        let done = self.moves.iter().filter(made).cloned().collect();
        for folder in &self.made {
            let _ = std::fs::remove_dir(folder); // (only an empty one goes)
        }
        done
    }
}

/// What came of it.
#[derive(Debug, Default, PartialEq)]
pub struct Moved {
    /// (where it was, where it is now)
    pub moved: Vec<(PathBuf, PathBuf)>,
    /// Still where it was: it has been worked on, or something has it open.
    pub stayed: Vec<PathBuf>,
}

/// Everything goes into `dir`, which is there already, by the name it landed
/// with; one that's taken there gets a number. Folders that were `made` for this
/// delivery go once they're empty. Blocking. The note stays until `forget`: where
/// everything is now is still to be saved elsewhere.
/// `slow`: fault injection for tests, before each it takes this long.
pub fn bring(things: &mut [Thing], dir: &Path, made: &[PathBuf], note: &Path, slow: Option<Duration>) -> Result<Moved> {
    let mut taken = HashSet::new();
    let outside = things.iter().filter(|t| t.at.parent() != Some(dir) && t.still_is());
    let moves = outside
        .filter_map(|t| {
            let to = free(dir, &t.name, t.is_folder(), &taken)?;
            taken.insert(to.clone());
            Some((t.at.clone(), to))
        })
        .collect();
    let plan = Plan { made: made.to_vec(), moves };
    plan.write(note)?;
    let moved = plan.carry_out(slow);
    let to: HashMap<&PathBuf, &PathBuf> = moved.iter().map(|(from, to)| (from, to)).collect();
    for t in things.iter_mut() {
        if let Some(to) = to.get(&t.at) {
            t.at = (*to).clone();
        }
    }
    let left = things.iter().map(|t| &t.at).filter(|at| at.parent() != Some(dir));
    let stayed = left.filter(|at| std::fs::symlink_metadata(at).is_ok()).cloned().collect();
    Ok(Moved { moved, stayed })
}

/// Ithmo went down in the middle: the rest of it, at the next start. All that
/// has moved, now or before. Blocking.
pub fn finish(note: &Path) -> Vec<(PathBuf, PathBuf)> {
    let plan = std::fs::read(note).ok().and_then(|b| serde_json::from_slice::<Plan>(&b).ok());
    plan.map(|p| p.carry_out(None)).unwrap_or_default()
}

/// Where everything is now is saved: nothing is left to finish.
pub fn forget(note: &Path) {
    let _ = std::fs::remove_file(note);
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
            bring(&mut self.things, folder, &[folder.to_owned()], &note, None)
        }
        /// …and out of it again.
        fn loosen(&mut self, folder: &Path) -> Result<Moved> {
            let (downloads, note) = (self.downloads(), self.note());
            bring(&mut self.things, &downloads, &[folder.to_owned()], &note, None)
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
        assert_eq!((kept.moved.len(), kept.stayed), (3, vec![c.at(1)]), "one that's gone hasn't stayed");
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
        let there = bring(&mut c.things, &shared, &[], &note, None).unwrap();
        assert_eq!((there.moved.len(), there.stayed.len()), (4, 0));
        assert_eq!(
            names(&shared),
            ["IMG_0000.jpg", "IMG_0001 (2).jpg", "IMG_0001.jpg", "IMG_0002.jpg", "Plans", "Plans (2)"]
        );
        assert_eq!(std::fs::read(shared.join("IMG_0001.jpg")).unwrap(), b"an older one");
        // On to another place: by the names they came with
        let next = make_folder(&c.downloads(), "Ithmo 001").unwrap();
        bring(&mut c.things, &next, std::slice::from_ref(&next), &note, None).unwrap();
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
        assert_eq!(c.keep(&folder).unwrap(), Moved::default());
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
        assert_eq!(c.keep(&folder).unwrap(), Moved { moved, stayed: vec![] });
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
        assert_eq!(finish(&note), kept.moved, "all that has moved, whenever");
        assert_eq!(names(&c.downloads()), ["From Desk PC, 22 Dec", "mine.txt"]);
        // Once more, with nothing left to do: the same answer
        assert_eq!(finish(&note), kept.moved);
        // The other way round
        let back = c.loosen(&folder).unwrap();
        std::fs::create_dir(&folder).unwrap();
        for (from, to) in &back.moved[..2] {
            std::fs::rename(to, from).unwrap();
        }
        assert_eq!(finish(&note), back.moved);
        assert_eq!(names(&c.downloads()), before);
        forget(&note);
        assert_eq!(finish(&note), []);
    }

    #[test]
    fn what_cant_be_written_down_doesnt_move() {
        let mut c = landed(2);
        let folder = c.folder();
        std::fs::write(c.root.path().join("data"), "a file where the folder should be").unwrap();
        assert!(c.keep(&folder).is_err());
        assert_eq!(names(&folder), Vec::<String>::new());
    }
}
