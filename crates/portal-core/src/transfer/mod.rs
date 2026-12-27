//! Moving files: sender and receiver pipelines (brief §6.4).
//!
//! Disk reads, hashing and writes run on their own threads; bounded channels
//! give backpressure all the way from the receiver's disk to the sender's.
//! Files never pass through memory whole: 1 MiB at a time.

pub mod bundle;
pub mod cloud;
pub mod cover;
pub mod estimate;
pub mod finish;
pub mod journal;
pub mod left_out;
pub mod plan;
pub mod put_away;
pub mod recv;
pub mod send;
pub mod shown;

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::proto::{Named, SkipNote};

/// Bytes per data frame.
pub const CHUNK: usize = 1024 * 1024;
/// No message or data from the other side for this long pauses the transfer.
pub const STALL: Duration = Duration::from_secs(60);
/// The receiver saves what has arrived this often (and when it pauses).
pub const CHECKPOINT_EVERY: Duration = Duration::from_secs(1);
/// Receiver progress reports (also the sender's heartbeat).
pub const REPORT_EVERY: Duration = Duration::from_millis(250);
/// Free-space margin on top of the transfer's size.
pub const SPACE_MARGIN: u64 = 64 * 1024 * 1024;
/// How many skipped or renamed items a done screen and Details name.
pub const LISTED: usize = 50;

/// What a computer answers about a transfer it knows nothing of, and one that ended there
/// without anybody cancelling it.
pub const UNKNOWN: &str = "unknown";

/// Why a transfer ended without delivering.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The person on this side pressed Cancel.
    CancelledHere,
    /// The other side cancelled (or reported an error with this code).
    CancelledThere {
        code: Option<String>,
        msg: String,
    },
    /// The connection dropped or went silent: the transfer pauses.
    Lost,
    /// Whoever answers there knows nothing of it. That can be another program with
    /// the same key (Mission 12 §35), so it's no end: it's asked again for a while.
    Unknown,
    DiskFull,
    /// Writing was refused (permissions, Controlled Folder Access).
    AccessDenied(String),
    /// A file's BLAKE3 didn't match.
    Corrupt(String),
    /// A file on the sender couldn't be read or changed while sending.
    ReadFailed(String),
    /// The other side broke the protocol.
    Protocol(String),
    Io(String),
    /// Everything had arrived, and nothing of it was there any more when it was
    /// to be saved (Mission 11 §13).
    Vanished,
    /// The receive folder isn't there any more (its drive was pulled out): what
    /// arrived stays, and it waits for this one (Mission 11 §13).
    Away(String),
    /// These didn't come from the cloud, by their place in the plan: the person here is asked, and
    /// nothing has gone yet (Mission 12 §36).
    NotHere(Vec<(usize, plan::Behind)>),
}

impl Failure {
    /// Code sent in `cancel { why: error }` so the other side can explain it.
    pub fn code(&self) -> &'static str {
        match self {
            Failure::CancelledHere | Failure::CancelledThere { .. } => "cancelled",
            Failure::Lost => "lost",
            Failure::Unknown => UNKNOWN,
            Failure::DiskFull => "disk_full",
            Failure::AccessDenied(_) => "access_denied",
            Failure::Corrupt(_) => "corrupt",
            Failure::ReadFailed(_) => "read_failed",
            Failure::Protocol(_) => "protocol",
            Failure::Io(_) => "io",
            Failure::Vanished => "vanished",
            Failure::Away(_) => "away",
            Failure::NotHere(_) => "not_here",
        }
    }

    pub fn detail(&self) -> String {
        match self {
            Failure::AccessDenied(s)
            | Failure::Corrupt(s)
            | Failure::ReadFailed(s)
            | Failure::Protocol(s)
            | Failure::Io(s)
            | Failure::Away(s) => s.clone(),
            Failure::CancelledThere { msg, .. } => msg.clone(),
            _ => String::new(),
        }
    }

    /// The other side ended it: a person, or a failure there.
    pub(crate) fn there(reason: crate::proto::CancelReason) -> Failure {
        match reason {
            crate::proto::CancelReason::User => Failure::CancelledThere { code: None, msg: String::new() },
            crate::proto::CancelReason::Error { code, .. } if code == UNKNOWN => Failure::Unknown,
            crate::proto::CancelReason::Error { code, msg } => Failure::CancelledThere { code: Some(code), msg },
        }
    }

    /// Something went wrong in the folder files are received in, `base`:
    /// because that isn't there any more?
    pub(crate) fn unless_away(self, base: &Path) -> Failure {
        let away = match self {
            Failure::Io(_) | Failure::Vanished => away_by_now(base),
            // (these have their own reason)
            _ => away(base),
        };
        away.map_or(self, Failure::Away)
    }

    pub(crate) fn from_io(e: &std::io::Error, what: &str) -> Failure {
        if is_disk_full(e) {
            return Failure::DiskFull;
        }
        if e.kind() == std::io::ErrorKind::PermissionDenied {
            return Failure::AccessDenied(what.to_owned());
        }
        Failure::Io(format!("{what}: {e}"))
    }
}

/// This folder can't be reached: it's on a drive that isn't there, or somebody
/// has moved it away. What of it is missing, by name: "Stick", of
/// `/Volumes/Stick/Received`. (Asks the drive.)
pub fn away(dir: &Path) -> Option<String> {
    // (not allowed to look isn't gone, and a file in its place isn't either)
    let gone = |p: &Path| std::fs::metadata(p).is_err_and(|e| e.kind() != std::io::ErrorKind::PermissionDenied);
    let top = dir.ancestors().take_while(|p| gone(p)).last()?;
    Some(top.file_name().map_or_else(|| top.display().to_string(), |n| n.to_string_lossy().into_owned()))
}

/// The same, when something has just gone wrong in it: a system can answer for a
/// drive for some seconds after it was pulled out. Whoever took its word would give
/// up everything that had arrived.
pub(crate) fn away_by_now(dir: &Path) -> Option<String> {
    const STILL_ANSWERS: Duration = if cfg!(test) { Duration::from_secs(2) } else { Duration::from_secs(5) };
    let began = std::time::Instant::now();
    loop {
        match away(dir) {
            None if began.elapsed() < STILL_ANSWERS => std::thread::sleep(Duration::from_millis(50)),
            answer => return answer,
        }
    }
}

pub fn is_disk_full(e: &std::io::Error) -> bool {
    if e.kind() == std::io::ErrorKind::StorageFull || e.kind() == std::io::ErrorKind::QuotaExceeded {
        return true;
    }
    // ENOSPC / EDQUOT (unix), ERROR_DISK_FULL / ERROR_HANDLE_DISK_FULL (Windows)
    matches!(e.raw_os_error(), Some(code) if (cfg!(unix) && (code == 28 || code == 69 || code == 122)) || (cfg!(windows) && (code == 112 || code == 39)))
}

/// Shared between a transfer task and the node, which reads it for snapshots
/// and throttled progress events.
#[derive(Debug, Default)]
pub struct ProgressState {
    pub bytes: AtomicU64,
    /// Sender: bytes the receiver says it has (its `progress` reports), what
    /// speed and time left are measured from. Bytes merely queued for the
    /// network (up to 8 MiB) don't count as moved.
    pub acked: AtomicU64,
    /// Receiver: files that are here whole, or were left out.
    files: AtomicU64,
    /// Receiver: this run has heard from the sender since it started (after
    /// that, the `resume_from` that started it is out of date).
    pub started: std::sync::atomic::AtomicBool,
    pub current: Mutex<String>,
    /// Sentences for Details and the done screen (a file that changed while
    /// paused, say), collected by the node.
    notes: Mutex<Vec<String>>,
    /// Sender: files that were still being changed when they had been read to
    /// their end. (The receiver says so in its report; an older version doesn't.)
    changing: Mutex<Vec<Vec<String>>>,
    /// Sender: these stayed here, by their place in the plan, and why. (The receiver's report names the first ones only,
    /// and an older version says no reasons.)
    stayed: Mutex<BTreeMap<u64, SkipNote>>,
    /// Sender: this file is only in the cloud, and is being fetched.
    fetching: Mutex<Option<String>>,
    /// …and all that is, before anything goes (Mission 12 §36): how far that has come.
    coming: Mutex<Option<cloud::Coming>>,
}

impl ProgressState {
    pub fn add(&self, n: u64) {
        self.bytes.fetch_add(n, Ordering::Relaxed);
    }

    pub fn set(&self, n: u64) {
        self.bytes.store(n, Ordering::Relaxed);
    }

    pub fn note(&self, text: String) {
        self.notes.lock().unwrap_or_else(|e| e.into_inner()).push(text);
    }

    pub fn take_notes(&self) -> Vec<String> {
        std::mem::take(&mut *self.notes.lock().unwrap_or_else(|e| e.into_inner()))
    }

    pub fn set_fetching(&self, name: Option<&str>) {
        *self.fetching.lock().unwrap_or_else(|e| e.into_inner()) = name.map(str::to_owned);
    }

    pub fn fetching(&self) -> Option<String> {
        self.fetching.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn set_coming(&self, coming: Option<cloud::Coming>) {
        *self.coming.lock().unwrap_or_else(|e| e.into_inner()) = coming;
    }

    pub fn coming(&self) -> Option<cloud::Coming> {
        *self.coming.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn note_changing(&self, path: &[String]) {
        self.changing.lock().unwrap_or_else(|e| e.into_inner()).push(path.to_vec());
    }

    /// This file stays here; or (`None`) it goes after all: it could be read this time.
    pub fn note_stayed(&self, idx: u64, note: Option<SkipNote>) {
        let mut stayed = self.stayed.lock().unwrap_or_else(|e| e.into_inner());
        match note {
            Some(note) => stayed.insert(idx, note),
            None => stayed.remove(&idx),
        };
    }

    pub fn stayed(&self) -> BTreeMap<u64, SkipNote> {
        self.stayed.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn changing(&self) -> Named {
        Named::of(&self.changing.lock().unwrap_or_else(|e| e.into_inner()))
    }

    pub fn bytes(&self) -> u64 {
        self.bytes.load(Ordering::Relaxed)
    }

    pub fn acked(&self) -> u64 {
        self.acked.load(Ordering::Relaxed)
    }

    pub fn set_acked(&self, n: u64) {
        self.acked.store(n, Ordering::Relaxed);
    }

    pub fn files(&self) -> u64 {
        self.files.load(Ordering::Relaxed)
    }

    pub fn set_files(&self, n: u64) {
        self.files.store(n, Ordering::Relaxed);
    }

    pub fn add_file(&self) {
        self.files.fetch_add(1, Ordering::Relaxed);
    }

    pub fn set_current(&self, name: &str) {
        *self.current.lock().unwrap_or_else(|e| e.into_inner()) = name.to_owned();
    }

    pub fn current(&self) -> String {
        self.current.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

pub type Progress = Arc<ProgressState>;

/// The first three by name: "“a.txt”, “b.txt”, “c.txt” and 4 more".
pub(crate) fn named(files: &Named) -> Option<String> {
    let mut names: Vec<String> = files.paths.iter().take(3).map(|p| format!("“{}”", p.join("/"))).collect();
    let more = files.count.saturating_sub(names.len() as u64);
    names.extend((more > 0).then(|| format!("{more} more")));
    match names.as_slice() {
        [] => None,
        [one] => Some(one.clone()),
        [rest @ .., last] => Some(format!("{} and {last}", rest.join(", "))),
    }
}

/// Of files that were still being written, a screen recording say: what
/// arrived is how they were read, and that may be neither the old nor the new.
pub(crate) fn changing_words(files: &Named) -> Option<String> {
    let names = named(files)?;
    Some(match files.paths.as_slice() {
        [one] if files.count == 1 => {
            let file = one.join("/");
            format!("“{file}” was still changing while it was sent. Send it again when it’s finished.")
        }
        _ => format!("{names} were still changing while they were sent. Send them again when they’re finished."),
    })
}

/// Resolves once `cancel` turns true (holds no lock across awaits). A switch
/// that's gone isn't a press on it: the core has ended because Ithmo is being
/// closed, and what was under way goes on at the next start.
pub(crate) async fn cancelled(cancel: &mut tokio::sync::watch::Receiver<bool>) {
    if cancel.wait_for(|c| *c).await.is_err() {
        std::future::pending::<()>().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drive_thats_still_answered_for_is_asked_again() {
        let dir = tempfile::tempdir().unwrap();
        let (stick, base) = (dir.path().join("Stick"), dir.path().join("Stick/Received"));
        std::fs::create_dir_all(&base).unwrap();
        let broken = || Failure::Io("writing: it broke".into());
        assert_eq!(broken().unless_away(&base), broken(), "it's there, and stays there");
        let apart = dir.path().join("in a pocket");
        let pulled = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(150));
            std::fs::rename(stick, apart).unwrap();
        });
        assert_eq!(broken().unless_away(&base), Failure::Away("Stick".into()));
        pulled.join().unwrap();
    }

    #[tokio::test]
    async fn only_a_press_on_cancel_is_one() {
        let soon = Duration::from_millis(50);
        let (switch, mut pressed) = tokio::sync::watch::channel(false);
        switch.send_replace(true);
        assert!(tokio::time::timeout(soon, cancelled(&mut pressed)).await.is_ok());
        // The core has ended (Ithmo is being closed), and nobody has pressed it
        let (switch, mut pressed) = tokio::sync::watch::channel(false);
        drop(switch);
        assert!(tokio::time::timeout(soon, cancelled(&mut pressed)).await.is_err());
    }
}
