//! What's being typed for the Shelf and isn't kept on it yet (Mission 12,
//! item 27).
//!
//! It was only in the window's memory: ended in Task Manager, the text was
//! gone, and Quit had to ask. Now it's written down while it's typed, and it's
//! back in its box after any end: Quit, an update, a crash, End task.
//!
//! - **Never a private one.** The window hands over only what isn't private,
//!   and the change to an item that is, by what the Shelf says here, isn't
//!   taken; one that's locked on another computer leaves the draft at once. A
//!   note that gets its lock while it's typed is handed over as nothing, and
//!   nothing means that there's no file any more.
//! - **Never in neither of the two.** What goes to the Shelf stays here until
//!   the Shelf's own file is on the drive.
//! - **The old text or the new one, never half of one**, wherever a program
//!   that's ended by force was in its writing (`write_private_file`).
//! - **At rest** it's sealed as the Shelf is, under a key of its own: the
//!   Shelf's is made by another thread.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::desk::{Desk, Job, Unwanted};
use crate::ids::ShelfId;
use crate::shelf::{LOCKED, Seen, ShelfFiles, ShelfRecord};

const FILE: &str = "draft.sealed";
const SEALED_AS: &[u8] = b"ithmo-draft-1";

/// How long it rests after each time it was written, while somebody types on:
/// every time ends in a full flush.
pub const PAUSE: Duration = Duration::from_millis(250);

/// All that's typed and not kept.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Draft {
    /// The new note, in the Shelf's box.
    pub note: String,
    pub changes: Vec<Unsaved>,
}

/// A kept item's new text, not saved yet, and the version it was changed from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Unsaved {
    pub id: ShelfId,
    pub text: String,
    pub was: Seen,
}

impl Draft {
    fn is_empty(&self) -> bool {
        self.note.is_empty() && self.changes.is_empty()
    }
}

/// The newest one is all that has to be written.
struct Newest(Draft);

impl Job for Newest {
    fn join(&mut self, newer: Self) {
        *self = newer;
    }
}

/// A text as it's compared: the Shelf's can be long, and there are many.
fn print(text: &str) -> u64 {
    let mut h = DefaultHasher::new();
    text.trim().hash(&mut h);
    h.finish()
}

/// What the Shelf holds, as far as what's typed has to know it.
#[derive(Default)]
struct OnShelf {
    /// Each item: is it private, and its text's print.
    items: HashMap<ShelfId, (bool, u64)>,
    /// The newest state of its file that was asked for, and the newest that's
    /// on the drive: that can take a second or two.
    asked: u64,
    there: u64,
}

impl OnShelf {
    fn private(&self, id: &ShelfId) -> bool {
        self.items.get(id).is_some_and(|(private, _)| *private)
    }

    /// An item that isn't private says exactly this.
    fn says(&self, text: &str) -> bool {
        let p = print(text);
        self.items.values().any(|(private, t)| !private && *t == p)
    }

    fn is_there(&self) -> bool {
        self.there >= self.asked
    }
}

#[derive(Default)]
struct Held {
    draft: Draft,
    /// What has gone from it to the Shelf, whose file isn't on the drive yet:
    /// until then this is the only place where it's safe.
    notes: Vec<String>,
    changes: Vec<Unsaved>,
    shelf: OnShelf,
}

impl Held {
    /// All that has to be on the drive now.
    fn whole(&self) -> Draft {
        let notes = self.notes.iter().chain([&self.draft.note]).filter(|t| !t.is_empty());
        let note = notes.map(String::as_str).collect::<Vec<_>>().join("\n");
        let mut changes = self.draft.changes.clone();
        for c in &self.changes {
            if !changes.iter().any(|d| d.id == c.id) {
                changes.push(c.clone());
            }
        }
        Draft { note, changes }
    }

    /// `next` comes in its place. What has left it for the Shelf stays until
    /// the Shelf's file is there.
    fn becomes(&mut self, next: Draft) {
        let was = std::mem::replace(&mut self.draft, next);
        if self.shelf.is_there() {
            return;
        }
        // (what was typed on, while the Shelf took the first part, is still here)
        let gone = was.note.strip_suffix(self.draft.note.as_str()).unwrap_or(&was.note);
        if !gone.trim().is_empty() && self.shelf.says(gone) {
            self.notes.push(gone.to_owned());
        }
        let left = was.changes.into_iter().filter(|c| !self.draft.changes.iter().any(|d| d.id == c.id));
        self.changes.extend(left.filter(|c| self.shelf.says(&c.text)).collect::<Vec<_>>());
    }

    /// Nothing that's private by now stays in it.
    fn drop_private(&mut self) {
        let Self { draft, notes, changes, shelf } = self;
        notes.retain(|n| shelf.says(n));
        changes.retain(|c| !shelf.private(&c.id));
        draft.changes.retain(|c| !shelf.private(&c.id));
    }
}

pub struct Drafts {
    held: Mutex<Held>,
    desk: Desk<(), Newest>,
    /// The last one couldn't be written.
    failed: Arc<AtomicBool>,
    /// Something was taken out, or Ithmo ends: no rest now.
    hurry: Arc<AtomicBool>,
}

/// So often, and with this much between, the file is tried when it can't be
/// read: a virus scanner has it open for a moment.
const TRIES: u32 = 10;
const BETWEEN: Duration = Duration::from_millis(100);

impl Drafts {
    pub fn open(dir: &Path, pause: Duration) -> Self {
        let files = ShelfFiles { data: Self::file(dir), key: dir.join("draft.key") };
        tidy(dir);
        let draft = patiently(|| read(&files), BETWEEN).unwrap_or_else(|(e, for_good)| {
            tracing::warn!("couldn't read what was typed on the Shelf before the start: {e}");
            if for_good {
                // (with a key of its own that isn't good any more the next one couldn't be opened either)
                let _ = std::fs::remove_file(&files.data).and_then(|()| std::fs::remove_file(&files.key));
            }
            Draft::default()
        });
        let (failed, hurry): (Arc<AtomicBool>, Arc<AtomicBool>) = Default::default();
        let desk = {
            let (failed, hurry) = (failed.clone(), hurry.clone());
            // What the file holds
            let there = Mutex::new(draft.clone());
            Desk::new(move |(), Newest(draft): &Newest, _: &Unwanted| {
                let wrote = write(&files, draft, &mut there.lock().unwrap_or_else(|e| e.into_inner()));
                if let Err(e) = &wrote
                    && !failed.load(Ordering::SeqCst)
                {
                    tracing::warn!("couldn't write down what's typed on the Shelf: {e}");
                }
                failed.store(wrote.is_err(), Ordering::SeqCst);
                let until = Instant::now() + pause;
                while Instant::now() < until && !hurry.swap(false, Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_millis(5));
                }
            })
        };
        Self { held: Mutex::new(Held { draft, ..Held::default() }), desk, failed, hurry }
    }

    pub fn file(dir: &Path) -> PathBuf {
        dir.join(FILE)
    }

    fn lock(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The newest one, for a window that has just been loaded.
    pub fn now(&self) -> Draft {
        self.lock().draft.clone()
    }

    /// That's what's typed by now. It's written down at once, and nobody
    /// waits for that: the answer says whether it has worked so far. One that
    /// hasn't is tried again when it's handed over once more.
    pub fn keep(&self, mut draft: Draft) -> bool {
        let mut held = self.lock();
        // (the window may not have heard yet that an item is private now)
        draft.changes.retain(|c| !c.was.private && !held.shelf.private(&c.id));
        let worked = !self.failed.load(Ordering::SeqCst);
        if held.draft != draft || !worked {
            if draft.note.is_empty() || draft.changes.len() < held.draft.changes.len() {
                self.hurry.store(true, Ordering::SeqCst);
            }
            held.becomes(draft);
            self.desk.put((), Newest(held.whole()));
        }
        worked
    }

    /// The Shelf as it was read at the start. A text that's on it isn't in the
    /// box once more: Ithmo was ended after the one was written, and before
    /// the other was emptied.
    pub(crate) fn shelf_was<'a>(&self, items: impl Iterator<Item = &'a ShelfRecord>) {
        self.shelf_says(items, |held| {
            if held.shelf.says(&held.draft.note) {
                held.draft.note.clear();
            }
            let Held { draft, shelf, .. } = held;
            draft.changes.retain(|c| !shelf.says(&c.text));
        });
    }

    /// The Shelf has changed, and its file is on its way to the drive: once
    /// it's there [`Drafts::shelf_is_there`] hears this number.
    pub(crate) fn shelf_is<'a>(&self, items: impl Iterator<Item = &'a ShelfRecord>) -> u64 {
        self.shelf_says(items, |held| held.shelf.asked += 1)
    }

    fn shelf_says<'a>(&self, items: impl Iterator<Item = &'a ShelfRecord>, and: impl FnOnce(&mut Held)) -> u64 {
        let mut held = self.lock();
        let before = held.whole();
        held.shelf.items = items.map(|r| (r.id.clone(), (r.private, print(&r.text)))).collect();
        and(&mut held);
        held.drop_private();
        self.again(&held, before);
        held.shelf.asked
    }

    pub(crate) fn shelf_is_there(&self, asked: u64) {
        let mut held = self.lock();
        held.shelf.there = held.shelf.there.max(asked);
        if held.shelf.is_there() {
            let before = held.whole();
            held.notes.clear();
            held.changes.clear();
            self.again(&held, before);
        }
    }

    /// Something was taken out: written at once.
    fn again(&self, held: &Held, before: Draft) {
        let whole = held.whole();
        if whole != before {
            self.hurry.store(true, Ordering::SeqCst);
            self.desk.put((), Newest(whole));
        }
    }

    /// Waits until the newest one is there: false if it isn't.
    pub fn written(&self, within: Duration) -> bool {
        self.hurry.store(true, Ordering::SeqCst);
        self.desk.settle(within) && !self.failed.load(Ordering::SeqCst)
    }

    /// Ithmo ends: the newest one is written, and nothing after it.
    pub fn close(&self, within: Duration) {
        self.written(within);
        self.desk.close(Duration::ZERO);
    }
}

/// `read`, again and again for a second while it says no: a virus scanner has
/// a file open, or Windows can't unlock the key at the moment. If it still says
/// no after that: is it for good, and the files are to go? Not when they only
/// can't be read; at once when what's in them is no good.
fn patiently(mut read: impl FnMut() -> io::Result<Draft>, between: Duration) -> Result<Draft, (io::Error, bool)> {
    for _ in 1..TRIES {
        match read() {
            Ok(draft) => return Ok(draft),
            Err(e) if e.kind() == io::ErrorKind::InvalidData => return Err((e, true)),
            Err(_) => std::thread::sleep(between),
        }
    }
    read().map_err(|e| {
        let for_good = matches!(e.kind(), io::ErrorKind::InvalidData | LOCKED);
        (e, for_good)
    })
}

fn read(files: &ShelfFiles) -> io::Result<Draft> {
    let sealed = match std::fs::read(&files.data) {
        Ok(b) => b,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Draft::default()),
        Err(e) => return Err(e),
    };
    // Gone for a moment, as while something puts it back, or for good. Never made anew to read what another one sealed:
    // that one would be lost
    if !files.key.try_exists()? {
        return Err(io::Error::new(LOCKED, "its key isn't there"));
    }
    // (what's wrong with it may be said in its own words, and this ends up in the log: only that it is)
    let no_draft = |_| io::Error::new(io::ErrorKind::InvalidData, "it isn't a draft");
    files.unseal(SEALED_AS, &sealed).and_then(|b| serde_json::from_slice(&b).map_err(no_draft))
}

/// `there`: what the file holds, before and after.
fn write(files: &ShelfFiles, draft: &Draft, there: &mut Draft) -> io::Result<()> {
    let gone = || match std::fs::remove_file(&files.data) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    };
    let wrote = if draft.is_empty() {
        gone()
    } else {
        let body = serde_json::to_vec(draft).map_err(io::Error::other)?;
        files.seal_as(SEALED_AS, body).and_then(|b| portal_sys::fs::write_private_file(&files.data, &b))
    };
    // The one before stays as good as it was, unless it holds what was taken out since: that may be private by now
    let taken_out = |c: &Unsaved| !draft.changes.iter().any(|d| d.id == c.id);
    if wrote.is_ok() {
        *there = draft.clone();
    } else if (draft.note.is_empty() && !there.note.is_empty() || there.changes.iter().any(taken_out)) && gone().is_ok()
    {
        *there = Draft::default();
    }
    wrote
}

/// What a program that was ended by force was in the middle of writing.
fn tidy(dir: &Path) {
    let halves = [FILE, "draft.key"].map(|f| format!(".{f}.tmp-"));
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if halves.iter().any(|h| e.file_name().to_string_lossy().starts_with(h)) {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Windows that can't unlock the key for a moment cost the text at once.
    #[test]
    fn what_cant_be_read_is_tried_for_a_second_and_only_what_is_no_good_goes() {
        let milk = Draft { note: "Milk".into(), changes: vec![] };
        let asked = |kinds: &[io::ErrorKind]| {
            let mut tries = 0;
            let said = patiently(
                || {
                    tries += 1;
                    kinds.get(tries - 1).map_or(Ok(milk.clone()), |k| Err(io::Error::from(*k)))
                },
                Duration::ZERO,
            );
            (tries, said.map_err(|(_, for_good)| for_good))
        };
        for says_no in [LOCKED, io::ErrorKind::PermissionDenied] {
            assert_eq!(asked(&[says_no; 9]), (10, Ok(milk.clone())), "{says_no:?} for nine tries");
        }
        assert_eq!(asked(&[LOCKED; 10]), (10, Err(true)), "it can't be unlocked at all");
        assert_eq!(asked(&[io::ErrorKind::PermissionDenied; 10]), (10, Err(false)), "the files stay where they are");
        assert_eq!(asked(&[io::ErrorKind::InvalidData]), (1, Err(true)), "it's no draft of this computer's");
    }

    /// The error goes into the log, and serde quotes what it stumbled over.
    #[test]
    fn a_draft_of_another_shape_is_never_quoted() {
        let dir = tempfile::tempdir().unwrap();
        let files = ShelfFiles { data: Drafts::file(dir.path()), key: dir.path().join("draft.key") };
        let odd = br#"{ "note": "Milk", "changes": "violet-harbour-83" }"#;
        assert!(serde_json::from_slice::<Draft>(odd).unwrap_err().to_string().contains("violet-harbour-83"));
        std::fs::write(&files.data, files.seal_as(SEALED_AS, odd.to_vec()).unwrap()).unwrap();
        let said = read(&files).unwrap_err().to_string();
        assert_eq!(said, "it isn't a draft");
    }
}
