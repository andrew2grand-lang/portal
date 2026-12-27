//! History (Mission 07 §4.4.2): every delivered transfer, sent and received,
//! newest first. Kept on this computer only, at most `MAX_ENTRIES`, as names
//! and paths (never contents; clipboard and Shelf items never come here), in
//! `history.json` in the app's data folder. An unreadable file is an empty
//! history, never a failure.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::desk::Saves;
use crate::events::Direction;
use crate::ids::HistoryId;
use crate::model::DeviceId;

pub const MAX_ENTRIES: usize = 200;
const FILE: &str = "history.json";

/// One top-level item: its name, and where it is (sent: where it was sent
/// from; received: where it was saved).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub name: String,
    pub folder: bool,
    pub path: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    /// Its own, on this computer only: not the transfer's.
    pub id: HistoryId,
    /// When it was delivered (unix ms).
    pub at_ms: u64,
    pub direction: Direction,
    pub peer: DeviceId,
    pub peer_name: String,
    pub items: Vec<Item>,
    pub files: u64,
    /// So many more should have come along, and didn't (Mission 12 §37).
    #[serde(default, skip_serializing_if = "nothing")]
    pub missed: u64,
    pub bytes: u64,
}

fn nothing(n: &u64) -> bool {
    *n == 0
}

impl Entry {
    /// Sent: every item is still where it was (Send again may go).
    /// Received: something of it is still where it was saved.
    pub fn available(&self) -> bool {
        match self.direction {
            Direction::Out => !self.items.is_empty() && self.items.iter().all(|i| i.path.exists()),
            Direction::In => self.items.iter().any(|i| i.path.exists()),
        }
    }

    /// Received: the first item still there, to show in Finder / Explorer.
    pub fn reveal(&self) -> Option<&Path> {
        if self.direction != Direction::In {
            return None;
        }
        self.items.iter().map(|i| i.path.as_path()).find(|p| p.exists())
    }
}

/// See `History::moved`; also for entries that Undo may still put back.
pub fn moved_in(entries: &mut [Entry], ids: &[HistoryId], moved: &[(PathBuf, PathBuf)]) {
    let to: HashMap<&Path, &PathBuf> = moved.iter().map(|(from, to)| (&**from, to)).collect();
    for item in entries.iter_mut().filter(|e| ids.contains(&e.id)).flat_map(|e| &mut e.items) {
        if let Some(to) = to.get(&*item.path) {
            item.path = (*to).clone();
        }
    }
}

pub struct History {
    path: PathBuf,
    entries: Vec<Entry>,
    saves: Saves,
}

impl History {
    pub fn open(data_dir: &Path) -> History {
        let path = data_dir.join(FILE);
        let entries =
            std::fs::read(&path).ok().and_then(|b| serde_json::from_slice::<Vec<Entry>>(&b).ok()).unwrap_or_default();
        History { path, entries, saves: Saves::default() }
    }

    /// From here on it's written this way (the running core: later).
    pub(crate) fn save_with(&mut self, saves: Saves) {
        self.saves = saves;
    }

    /// Newest first.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn get(&self, id: HistoryId) -> Option<&Entry> {
        self.entries.iter().find(|e| e.id == id)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// What these entries are about is somewhere else now: (where it was, where
    /// it is). Only these: an older one may name a path that was free again.
    pub fn moved(&mut self, ids: &[HistoryId], moved: &[(PathBuf, PathBuf)]) -> std::io::Result<()> {
        moved_in(&mut self.entries, ids, moved);
        self.save()
    }

    /// Adds an entry at the top, keeping the newest `MAX_ENTRIES`.
    pub fn add(&mut self, entry: Entry) -> std::io::Result<()> {
        self.entries.insert(0, entry);
        self.entries.truncate(MAX_ENTRIES);
        self.save()
    }

    pub fn clear(&mut self) -> std::io::Result<()> {
        self.entries.clear();
        self.save()
    }

    /// Takes entries off the list (the ones named, or all), returning them
    /// for Undo. Only the list changes: the files stay where they are.
    pub fn remove(&mut self, ids: Option<&[HistoryId]>) -> std::io::Result<Vec<Entry>> {
        let (gone, kept): (Vec<Entry>, Vec<Entry>) =
            std::mem::take(&mut self.entries).into_iter().partition(|e| ids.is_none_or(|ids| ids.contains(&e.id)));
        self.entries = kept;
        self.save()?;
        Ok(gone)
    }

    /// Undo: removed entries back in their place, newest first (any delivered
    /// since stay), still at most `MAX_ENTRIES`.
    pub fn restore(&mut self, entries: Vec<Entry>) -> std::io::Result<()> {
        for e in entries {
            if !self.entries.iter().any(|x| x.id == e.id) {
                self.entries.push(e);
            }
        }
        self.entries.sort_by_key(|e| std::cmp::Reverse(e.at_ms));
        self.entries.truncate(MAX_ENTRIES);
        self.save()
    }

    fn save(&self) -> std::io::Result<()> {
        let bytes = serde_json::to_vec_pretty(&self.entries).map_err(std::io::Error::other)?;
        self.saves.write("History", &self.path, bytes)
    }
}
