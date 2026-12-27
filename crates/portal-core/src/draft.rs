//! What's being typed for the Shelf and isn't kept on it yet (Mission 12,
//! item 27).
//!
//! It was only in the window's memory: ended in Task Manager, the text was
//! gone, and Quit had to ask. Now it's written down while it's typed, and it's
//! back in its box after any end: Quit, an update, a crash, End task.
//!
//! - **Never a private one.** The window hands over only what isn't private,
//!   and [`Drafts::keep`] refuses the change to an item that was. A note that
//!   gets its lock while it's typed is handed over as nothing, and nothing
//!   means that there's no file any more.
//! - **The old text or the new one, never half of one**, wherever a program
//!   that's ended by force was in its writing (`write_private_file`).
//! - **At rest** it's sealed as the Shelf is, under a key of its own: the
//!   Shelf's is made by another thread.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::desk::{Desk, Job, Unwanted};
use crate::ids::ShelfId;
use crate::shelf::{Seen, ShelfFiles};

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

pub struct Drafts {
    now: Mutex<Draft>,
    desk: Desk<(), Newest>,
    /// The last one couldn't be written.
    failed: Arc<AtomicBool>,
    /// Something was taken out, or Ithmo ends: no rest now.
    hurry: Arc<AtomicBool>,
}

impl Drafts {
    pub fn open(dir: &Path, pause: Duration) -> Self {
        let files = ShelfFiles { data: Self::file(dir), key: dir.join("draft.key") };
        tidy(dir);
        let now = read(&files).unwrap_or_else(|e| {
            tracing::warn!("couldn't read what was typed on the Shelf before the start: {e}");
            Draft::default()
        });
        let (failed, hurry): (Arc<AtomicBool>, Arc<AtomicBool>) = Default::default();
        let desk = {
            let (failed, hurry) = (failed.clone(), hurry.clone());
            Desk::new(move |(), Newest(draft): &Newest, _: &Unwanted| {
                let wrote = write(&files, draft);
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
        Self { now: Mutex::new(now), desk, failed, hurry }
    }

    pub fn file(dir: &Path) -> PathBuf {
        dir.join(FILE)
    }

    fn lock(&self) -> MutexGuard<'_, Draft> {
        self.now.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The newest one, for a window that has just been loaded.
    pub fn now(&self) -> Draft {
        self.lock().clone()
    }

    /// That's what's typed by now. It's written down at once, and nobody
    /// waits for that: the answer says whether it has worked so far. One that
    /// hasn't is tried again when it's handed over once more.
    pub fn keep(&self, mut draft: Draft) -> bool {
        draft.changes.retain(|c| !c.was.private);
        let mut now = self.lock();
        let worked = !self.failed.load(Ordering::SeqCst);
        if *now != draft || !worked {
            if draft.note.is_empty() || draft.changes.len() < now.changes.len() {
                self.hurry.store(true, Ordering::SeqCst);
            }
            *now = draft.clone();
            self.desk.put((), Newest(draft));
        }
        worked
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

fn read(files: &ShelfFiles) -> io::Result<Draft> {
    let sealed = match std::fs::read(&files.data) {
        Ok(b) => b,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Draft::default()),
        Err(e) => return Err(e),
    };
    // (what's wrong with it may be said in its own words, and this ends up in the log: only that it is)
    let read = files
        .unseal(SEALED_AS, &sealed)
        .and_then(|b| serde_json::from_slice(&b).map_err(|_| io::Error::other("it isn't a draft")));
    if read.is_err() {
        // Nobody can open it any more. (With a key of its own that isn't good any more the next one couldn't be either)
        let _ = std::fs::remove_file(&files.data).and_then(|()| std::fs::remove_file(&files.key));
    }
    read
}

fn write(files: &ShelfFiles, draft: &Draft) -> io::Result<()> {
    let gone = || match std::fs::remove_file(&files.data) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    };
    if draft.is_empty() {
        return gone();
    }
    let body = serde_json::to_vec(draft).map_err(io::Error::other)?;
    let wrote = files.seal_as(SEALED_AS, body).and_then(|b| portal_sys::fs::write_private_file(&files.data, &b));
    if wrote.is_err() {
        // The one before may hold what was taken out since, or is private by now
        let _ = gone();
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
