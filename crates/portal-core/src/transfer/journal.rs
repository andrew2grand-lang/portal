//! Paused transfers survive a restart: each transfer's state is a JSON file
//! in `<app data>/transfers/`, replaced atomically.
//!
//! - The sender keeps what it was sending (the file list as planned, with each
//!   file's size and modified time, so a changed file is noticed).
//! - The receiver keeps what has arrived and checks out: folder entries, the
//!   files that are done, and the next file's bytes with their BLAKE3. The
//!   files it counts as done are flushed before it's written, so it never
//!   claims bytes that aren't on disk.
//! - A transfer that ended leaves a short note (a tombstone) for a day, so a
//!   computer that comes back asking about it hears "cancelled" or "done",
//!   not "unknown".
//!
//! Writing is a [`Desk`]'s work: neither the core nor a transfer waits for a
//! drive that's busy with the very file that's coming in (Mission 11 §2.6).

use std::borrow::Cow;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::desk::{Desk, Job, PATIENCE, Unwanted, same};
use crate::fsafe::{Namer, Target};
use crate::ids::NextId;
use crate::model::DeviceId;
use crate::proto::{B32, DirEntry, Mtime, Offer, SkipNote, Summary, TransferId};
use crate::transfer::plan::{Before, Planned, PlannedFile};

/// How long a paused transfer waits for the other computer to come back.
pub const RESUME_FOR: Duration = Duration::from_secs(24 * 60 * 60);

/// Why a transfer stopped (Mission 05 §1.4), written when it stops, before
/// the app exits. Whatever it was, it goes on by itself (Mission 11 §2.7);
/// only a person's pause waits for a person. A saved state with none and no
/// pause stamp is a crash (it was running and nothing stopped it cleanly):
/// two of those in a row at the same place are what [`Began`] is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stopped {
    Quit,
    Crash,
    Network,
    Update,
    /// A person pressed Pause (Mission 07 §4.4.1): it waits for Resume, also
    /// after a quit (the next launch shows it paused, with Resume and Cancel).
    Paused,
    /// Nobody on the other computer knew it any more (Mission 12 §35): it's
    /// over on the screen, and what there is of it is kept for a day, in case
    /// the program that does know it asks to go on.
    Unknown,
}

impl Stopped {
    /// From a saved state: its reason, or crash if it was still running.
    pub fn of(stopped: Option<Stopped>, paused_at: Option<u64>) -> Stopped {
        match (stopped, paused_at) {
            (Some(s), _) => s,
            (None, None) => Stopped::Crash,
            // Saved by an older build: it paused on a drop or a quit, and
            // those always continued by themselves.
            (None, Some(_)) => Stopped::Network,
        }
    }
}

/// Where a run began (Mission 11 §2.7), saved before it does anything: if
/// Ithmo closes unexpectedly twice in a row at the same place, the third try
/// is the person's. Something there may be what brings it down.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Began {
    /// Bytes that had arrived.
    pub bytes: u64,
    /// The run before this one ended in a crash.
    pub after_crash: bool,
}

/// Less far on than this is the same place.
const NEAR: u64 = 64 * 1024 * 1024;

impl Began {
    /// This run crashed too, with this much there: twice at the same place?
    pub fn twice(self, bytes: u64) -> bool {
        self.after_crash && bytes.saturating_sub(self.bytes) < NEAR
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OutState {
    pub tid: TransferId,
    pub peer: DeviceId,
    pub peer_name: String,
    /// What was dropped (to send again, the same way).
    pub paths: Vec<PathBuf>,
    pub offer: Offer,
    pub dirs: Vec<DirEntry>,
    pub files: Vec<PlannedFile>,
    pub skipped: Vec<SkipNote>,
    /// Bytes sent when it paused (shown until the receiver says).
    pub bytes: u64,
    /// Unix seconds; None while it runs.
    pub paused_at: Option<u64>,
    /// Why it stopped; None while it runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stopped: Option<Stopped>,
    /// Pause and Resume presses known of (`Msg::Pause`), kept so a quit
    /// doesn't make this side's next press look older than the other's.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub pause_rev: u64,
    /// Who holds a pause (Mission 08 §2.2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pauses: Option<Pauses>,
    /// Where the last run began (None: at the start, or by an older version).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub began: Option<Began>,
    /// Nobody has said yes to it yet (Mission 11 §2.7): it's offered again.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub offered: bool,
    /// Files joined it on the way (Mission 11 §3.2): the last ones.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub joined: Option<Joined>,
}

/// The files that joined a send last. The receiver may not know of them yet, so
/// every run says so first; and if it can't take them, they go on their own.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Joined {
    /// What there was without them.
    pub before: Before,
    /// As what they had waited to go next, and what was picked: until that's
    /// saved too, a crash could leave them in both places.
    pub ids: Vec<NextId>,
    pub at: u64,
    pub paths: Vec<PathBuf>,
}

impl OutState {
    /// As it's saved just before it's offered.
    pub fn offered(planned: &Planned, peer: DeviceId, peer_name: String, paths: Vec<PathBuf>) -> Self {
        Self {
            tid: planned.offer.tid,
            peer,
            peer_name,
            paths,
            offer: planned.offer.clone(),
            dirs: planned.dirs.clone(),
            files: planned.files.clone(),
            skipped: planned.skipped.clone(),
            bytes: 0,
            paused_at: None,
            stopped: None,
            pause_rev: 0,
            pauses: None,
            began: None,
            offered: true,
            joined: None,
        }
    }
}

/// The file being received when it paused.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Partial {
    pub idx: u64,
    /// The sender's path, and where it goes in the staging folder.
    pub wire: Vec<String>,
    pub local: Vec<String>,
    pub size: u64,
    pub mtime: Option<Mtime>,
    /// Bytes on disk that the writer had written and hashed.
    pub written: u64,
    /// BLAKE3 of those bytes.
    pub hash: B32,
}

/// Mission 08 §2.2: a pause belongs to whoever pressed it. Each side's own,
/// and the other side's as last heard (with its count of changes).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pauses {
    pub here: bool,
    pub there: bool,
    pub rev_there: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct InState {
    pub tid: TransferId,
    pub peer: DeviceId,
    pub peer_name: String,
    pub offer: Offer,
    pub auto_accepted: bool,
    pub receive_dir: PathBuf,
    /// `<receive>/.ithmo-incoming/<transfer>`
    pub staging: PathBuf,
    pub target: Target,
    pub namer: Namer,
    pub dir_times: Vec<(Vec<String>, Mtime)>,
    /// Folder entries received.
    pub dirs: u64,
    /// Files received, checked and closed (in order).
    pub done: u64,
    /// Bytes of those files.
    pub bytes_done: u64,
    pub partial: Option<Partial>,
    pub paused_at: Option<u64>,
    /// Why it stopped; None while it runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stopped: Option<Stopped>,
    /// Who holds a pause (Mission 08 §2.2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pauses: Option<Pauses>,
    /// Pause and Resume presses known of (see `OutState::pause_rev`).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub pause_rev: u64,
    /// Keep the sender's file and folder dates (Mission 05 §4; off: dated
    /// when they arrive).
    #[serde(default)]
    pub keep_dates: bool,
    /// `receive_dir` is a numbered folder made for this delivery ("Ithmo
    /// 012 – from …"): removed again if nothing was saved in it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub made_dir: bool,
    /// …or the one folder for more than fifty at once (Mission 11 §4.5).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub own_folder: bool,
    /// Received files (staging paths) that are bundle streams, unpacked when
    /// everything has arrived (Mission 08 §1.5).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bundles: Vec<Vec<String>>,
    /// Where the last run began (see `OutState::began`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub began: Option<Began>,
    /// Left out by the sender on the way.
    #[serde(default, skip_serializing_if = "LeftOut::is_empty")]
    pub late: LeftOut,
    /// Arrived, and gone from the hidden folder before it could be saved, by the
    /// path it was sent under (`finish`; Mission 11 §13).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub missing: Vec<Vec<String>>,
    /// Arrived as they were read, but they were still being changed there.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changing: Vec<Vec<String>>,
}

/// What the sender couldn't read when its turn came (Mission 08 §1.3), named
/// at the end. These files count as received in `done` and `bytes_done`, so the
/// two still add up to the offer. (So do those that are `missing`.)
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LeftOut {
    pub notes: Vec<SkipNote>,
    pub files: u64,
    pub bytes: u64,
    /// Things that were taken off when all of them was out already, by the name they were sent under: what has
    /// come of them isn't put in place (Mission 12 §17).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub off: Vec<String>,
}

impl LeftOut {
    fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

impl InState {
    /// The folder files are received in, which the hidden one is in.
    /// (`receive_dir` can be one inside it, made when it's needed.)
    pub fn base(&self) -> &Path {
        self.staging.parent().and_then(Path::parent).unwrap_or(&self.staging)
    }

    /// Bytes that have arrived and are kept.
    pub fn bytes(&self) -> u64 {
        self.bytes_done.saturating_add(self.partial.as_ref().map_or(0, |p| p.written))
    }

    /// All of it was left out, and not because somebody wanted that (Mission 12 §37).
    pub fn nothing_came(&self) -> bool {
        self.done > 0 && self.done == self.late.files && self.late.notes.iter().any(super::left_out::wanted)
    }

    /// Where the partial file can pick up from (0: from the start).
    pub fn offset(&self) -> u64 {
        self.partial.as_ref().map_or(0, |p| p.written)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "how", rename_all = "snake_case")]
pub enum Ending {
    /// The receiver finished: its report, in case the sender missed it.
    Done {
        summary: Box<Summary>,
    },
    /// A person cancelled it, here or there.
    Cancelled,
    Expired,
    /// It ended without anybody cancelling it. (The other side is told that it
    /// isn't known here any more, never that somebody cancelled it.)
    Stopped,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Ended {
    pub tid: TransferId,
    pub peer: DeviceId,
    pub ending: Ending,
    pub at: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "side", rename_all = "snake_case")]
pub enum Saved {
    Out(Box<OutState>),
    In(Box<InState>),
    Ended(Box<Ended>),
}

impl Saved {
    pub fn tid(&self) -> TransferId {
        match self {
            Saved::Out(s) => s.tid,
            Saved::In(s) => s.tid,
            Saved::Ended(e) => e.tid,
        }
    }
}

pub fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// A change to a transfer's saved state. Applying the same ones again changes
/// nothing: what's read back while they wait may have some of them already.
#[derive(Clone, Copy, Debug)]
enum Change {
    Paused { at: u64, bytes: u64, why: Stopped },
    Why(Stopped),
    Pauses { rev: u64, pauses: Pauses },
    Running(Option<Began>),
}

impl Change {
    /// Whether it changed anything.
    fn apply(self, saved: &mut Saved) -> bool {
        match (self, saved) {
            // The first reason stays: a transfer paused by a drop and then
            // quit still continues by itself.
            (Change::Paused { at, bytes, why }, Saved::Out(s)) => {
                (s.paused_at, s.bytes) = (Some(at), bytes);
                s.stopped = Some(s.stopped.unwrap_or(why));
            }
            (Change::Paused { at, why, .. }, Saved::In(s)) => {
                s.paused_at = Some(at);
                s.stopped = Some(s.stopped.unwrap_or(why));
            }
            (Change::Why(why), Saved::Out(s)) if s.paused_at.is_some() => s.stopped = Some(why),
            (Change::Why(why), Saved::In(s)) if s.paused_at.is_some() => s.stopped = Some(why),
            (Change::Pauses { rev, pauses }, Saved::Out(s)) => (s.pause_rev, s.pauses) = (rev, Some(pauses)),
            (Change::Pauses { rev, pauses }, Saved::In(s)) => (s.pause_rev, s.pauses) = (rev, Some(pauses)),
            (Change::Running(began), Saved::Out(s))
                if s.offered || s.paused_at.is_some() || s.stopped.is_some() || s.began != began =>
            {
                (s.offered, s.paused_at, s.stopped, s.began) = (false, None, None, began);
            }
            _ => return false,
        }
        true
    }
}

/// What a transfer's file will hold.
#[derive(Clone)]
enum Base {
    /// What's there already.
    OnDrive,
    New(Arc<Saved>),
    Gone,
}

/// What's to be written about one transfer.
struct Pending {
    base: Base,
    /// Files that `base` counts as here: on the drive before it is.
    first: Vec<PathBuf>,
    changes: Vec<Change>,
    /// Who waits for it to be there.
    tell: Vec<mpsc::Sender<std::io::Result<()>>>,
}

impl Pending {
    fn new(base: Base) -> Self {
        Self { base, first: Vec::new(), changes: Vec::new(), tell: Vec::new() }
    }
}

impl Job for Pending {
    fn join(&mut self, newer: Self) {
        if !matches!(newer.base, Base::OnDrive) {
            (self.base, self.changes) = (newer.base, Vec::new());
        }
        self.changes.extend(newer.changes);
        self.first.extend(newer.first);
        self.tell.extend(newer.tell);
    }
}

/// The saved transfers. Everything but `save` returns at once: it's written
/// by a thread of its own (`desk`), and read back as it will be.
#[derive(Clone)]
pub struct Journal {
    dir: PathBuf,
    desk: Desk<TransferId, Pending>,
    /// Received files that couldn't be flushed: with the next save again.
    held: Arc<Mutex<HashMap<TransferId, Vec<PathBuf>>>>,
}

impl std::fmt::Debug for Journal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Journal").field(&self.dir).finish()
    }
}

impl Journal {
    /// `slow`: fault injection for tests, a drive that's busy with a big file.
    pub fn new(data_dir: &Path, slow: Option<Duration>) -> Self {
        let dir = data_dir.join("transfers");
        let held = Arc::<Mutex<HashMap<_, _>>>::default();
        let (to, unflushed) = (dir.clone(), held.clone());
        let desk = Desk::new(move |tid: &TransferId, job: &Pending, unwanted: &Unwanted| {
            if let Some(d) = slow {
                std::thread::sleep(d);
            }
            let wrote = write(&to, *tid, job, &unflushed, unwanted);
            if let Err(e) = &wrote {
                tracing::warn!("couldn't save transfer {tid}: {e}");
            }
            for t in &job.tell {
                let _ = t.send(wrote.as_ref().copied().map_err(same));
            }
        });
        Self { dir, desk, held }
    }

    /// Returns once it's on the drive, for what the other computer is told
    /// only when it's safe here (an offer, a yes). Never on the core's task.
    pub fn save(&self, saved: Saved) -> std::io::Result<()> {
        let (tell, told) = mpsc::channel();
        let tid = saved.tid();
        self.desk.put_first(tid, Pending { tell: vec![tell], ..Pending::new(Base::New(Arc::new(saved))) });
        told.recv_timeout(PATIENCE).unwrap_or_else(|_| Err(std::io::Error::other("it wasn't written")))
    }

    /// A receive so far; `first`: files it counts as here that haven't been
    /// flushed. If they can't be, what was saved before stays.
    pub fn checkpoint(&self, state: Box<InState>, first: Vec<PathBuf>) {
        self.desk.put(state.tid, Pending { first, ..Pending::new(Base::New(Arc::new(Saved::In(state)))) });
    }

    pub fn load(&self, tid: TransferId) -> Option<Saved> {
        let (base, changes) = self.desk.look(&tid, |now, waits| {
            let (mut base, mut changes) = (Base::OnDrive, Vec::new());
            for p in [now, waits].into_iter().flatten() {
                if !matches!(p.base, Base::OnDrive) {
                    (base, changes) = (p.base.clone(), Vec::new());
                }
                changes.extend(p.changes.iter().copied());
            }
            (base, changes)
        });
        let mut saved = match base {
            Base::OnDrive => read(&path(&self.dir, tid))?,
            Base::New(s) => (*s).clone(),
            Base::Gone => return None,
        };
        for c in changes {
            c.apply(&mut saved);
        }
        Some(saved)
    }

    pub fn remove(&self, tid: TransferId) {
        self.desk.put(tid, Pending::new(Base::Gone));
    }

    /// It's over, or about to be moved into place: what waits to be written
    /// about it isn't, and what's being written may stop. What's asked for
    /// after this is written as usual.
    pub fn take_back(&self, tid: TransferId) {
        self.desk.take_back(&tid);
    }

    /// The same, and waits until nothing here has a file of it open (Windows
    /// can't move or remove a folder with one in it). Never on the core's task.
    pub fn let_go(&self, tid: TransferId) {
        self.take_back(tid);
        self.idle(tid);
    }

    pub fn idle(&self, tid: TransferId) {
        self.desk.idle(&tid);
        lock(&self.held).remove(&tid);
    }

    /// Received files that couldn't be flushed so far: whoever takes them tries again.
    pub fn unflushed(&self, tid: TransferId) -> Vec<PathBuf> {
        lock(&self.held).remove(&tid).unwrap_or_default()
    }

    /// Waits until everything is on the drive (true), or this long: quitting.
    pub fn settle(&self, within: Duration) -> bool {
        self.desk.settle(within)
    }

    /// The same for one transfer. Never on the core's task.
    pub fn written(&self, tid: TransferId) -> bool {
        self.desk.settle_one(&tid, PATIENCE)
    }

    /// Nothing more is written (see `Desk::close`).
    pub fn close(&self, within: Duration) {
        self.desk.close(within);
    }

    /// Where it's noted what's being put in place (`finish`), until its end is.
    pub fn finish_note(&self, tid: TransferId) -> PathBuf {
        finish_note(&self.dir, tid)
    }

    /// Where it's noted that a delivery is being put somewhere else (`put_away`).
    pub fn moving_note(&self, tid: TransferId) -> PathBuf {
        self.dir.join(format!("{tid}.moving"))
    }

    /// Such notes that are left from the last time. Never on the core's task.
    pub fn moving_left(&self) -> Vec<PathBuf> {
        let all = std::fs::read_dir(&self.dir).into_iter().flatten().flatten().map(|e| e.path());
        all.filter(|p| p.extension().is_some_and(|x| x == "moving")).collect()
    }

    /// At the start: does something that's saved still need the hidden folder of
    /// this name? What isn't under way here can be waiting for its drive.
    pub fn needs(&self, folder: &str) -> bool {
        let saved = |x: &str| self.dir.join(format!("{folder}.{x}"));
        saved("finish").exists() || matches!(read(&saved("json")), Some(Saved::In(_)))
    }

    pub fn note_place(&self, tid: TransferId, bytes: u64) {
        let (path, tmp) = (place(&self.dir, tid), self.dir.join(format!("{tid}.place.tmp")));
        let _ = std::fs::write(&tmp, bytes.to_string()).and_then(|()| std::fs::rename(&tmp, &path));
    }

    pub fn noted_place(&self, tid: TransferId) -> Option<u64> {
        std::fs::read_to_string(place(&self.dir, tid)).ok()?.trim().parse().ok()
    }

    /// Replaces a transfer's state with a note of how it ended.
    pub fn end(&self, tid: TransferId, peer: &DeviceId, ending: Ending) {
        let ended = Saved::Ended(Box::new(Ended { tid, peer: peer.clone(), ending, at: now_secs() }));
        self.desk.put(tid, Pending::new(Base::New(Arc::new(ended))));
    }

    /// How a transfer that's no longer here ended, if it's remembered.
    pub fn ending(&self, tid: TransferId) -> Option<Ending> {
        match self.load(tid)? {
            Saved::Ended(e) => Some(e.ending),
            _ => None,
        }
    }

    fn change(&self, tid: TransferId, change: Change) {
        self.desk.put(tid, Pending { changes: vec![change], ..Pending::new(Base::OnDrive) });
    }

    /// Stamps a transfer as paused (and the sender's progress), and why.
    pub fn set_paused(&self, tid: TransferId, at: u64, bytes: u64, why: Stopped) {
        self.change(tid, Change::Paused { at, bytes, why });
    }

    /// Why a paused transfer waits, changed while it waits (Pause pressed on
    /// a transfer the network had paused, or Resume pressed).
    pub fn set_why(&self, tid: TransferId, why: Stopped) {
        self.change(tid, Change::Why(why));
    }

    /// Pause and Resume presses known of, and who holds a pause, for after a restart.
    pub fn set_pauses(&self, tid: TransferId, rev: u64, pauses: Pauses) {
        self.change(tid, Change::Pauses { rev, pauses });
    }

    /// A send runs from here on: it has its yes, and an earlier pause no
    /// longer counts towards the time limit.
    pub fn set_running(&self, tid: TransferId, began: Option<Began>) {
        self.change(tid, Change::Running(began));
    }

    /// Every saved transfer with its file's modified time (unix seconds), at
    /// start. Unreadable files are removed.
    pub fn load_all(&self) -> Vec<(Saved, u64)> {
        let Ok(entries) = std::fs::read_dir(&self.dir) else { return Vec::new() };
        let mut out = Vec::new();
        for e in entries.flatten() {
            let path = e.path();
            if path.extension().is_none_or(|x| x != "json") {
                // A note whose transfer is gone (made just as it ended), or a
                // file that was being written when Ithmo was ended
                let note = path.extension().is_some_and(|x| x == "place" || x == "finish");
                let orphan = note && !path.with_extension("json").exists();
                if orphan || e.file_name().to_string_lossy().contains(".tmp") {
                    let _ = std::fs::remove_file(&path);
                }
                continue;
            }
            let modified = e
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_secs());
            match read(&path) {
                Some(saved) => out.push((saved, modified)),
                None => {
                    tracing::warn!("removing unreadable transfer state {}", path.display());
                    let _ = std::fs::remove_file(&path);
                }
            }
        }
        out
    }
}

fn path(dir: &Path, tid: TransferId) -> PathBuf {
    dir.join(format!("{tid}.json"))
}

/// How far a send got, beside its state: that one lists every file, so it
/// isn't written again while it runs. (Not flushed to the drive: it only
/// has to outlive Ithmo.)
fn place(dir: &Path, tid: TransferId) -> PathBuf {
    dir.join(format!("{tid}.place"))
}

fn finish_note(dir: &Path, tid: TransferId) -> PathBuf {
    dir.join(format!("{tid}.finish"))
}

fn read(path: &Path) -> Option<Saved> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// On the desk's thread: one transfer's turn.
fn write(
    dir: &Path,
    tid: TransferId,
    job: &Pending,
    held: &Mutex<HashMap<TransferId, Vec<PathBuf>>>,
    unwanted: &Unwanted,
) -> std::io::Result<()> {
    let to = path(dir, tid);
    let new = match &job.base {
        Base::Gone => {
            for old in [to, place(dir, tid), finish_note(dir, tid)] {
                let _ = std::fs::remove_file(old);
            }
            return Ok(());
        }
        Base::New(saved) if matches!(**saved, Saved::In(_)) => {
            // Each received file handed to the drive, then one full flush for
            // them all: the state's own, written after them (Mission 08 §1.6)
            let mut first = lock(held).remove(&tid).unwrap_or_default();
            first.extend(job.first.iter().cloned());
            first.retain(|p| {
                let flush = || portal_sys::fs::flush_data(&std::fs::OpenOptions::new().write(true).open(p)?);
                !unwanted.load(Ordering::SeqCst) && flush().is_err()
            });
            if unwanted.load(Ordering::SeqCst) {
                return Ok(());
            }
            if first.is_empty() {
                Some(saved)
            } else {
                tracing::warn!("couldn't flush received files to disk; keeping the previous checkpoint");
                lock(held).insert(tid, first);
                None
            }
        }
        Base::New(saved) => {
            if matches!(**saved, Saved::Ended(_)) {
                let _ = std::fs::remove_file(place(dir, tid));
            }
            Some(saved)
        }
        Base::OnDrive => None,
    };
    let mut changed = new.is_some();
    let mut saved = match new {
        Some(s) => Cow::Borrowed(&**s),
        None => match read(&to) {
            Some(s) => Cow::Owned(s),
            None => return Ok(()),
        },
    };
    if !job.changes.is_empty() {
        let s = saved.to_mut();
        for c in &job.changes {
            changed |= c.apply(s);
        }
    }
    if !changed {
        return Ok(());
    }
    std::fs::create_dir_all(dir)?;
    portal_sys::fs::write_private_file(&to, &serde_json::to_vec(&*saved).map_err(std::io::Error::other)?)?;
    if matches!(*saved, Saved::Ended(_)) {
        let _ = std::fs::remove_file(finish_note(dir, tid));
    }
    Ok(())
}

fn is_zero(n: &u64) -> bool {
    *n == 0
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::model::Role;

    fn offer(tid: TransferId) -> Offer {
        let (items, skipped, chosen) = (Vec::new(), Vec::new(), Vec::new());
        Offer { tid, items, total_bytes: 100, file_count: 2, dir_count: 0, skipped, sender_role: Role::Both, chosen }
    }

    fn sending(tid: TransferId) -> Saved {
        let plan = Planned::new(offer(tid), Vec::new(), Vec::new(), Vec::new());
        Saved::Out(Box::new(OutState::offered(&plan, DeviceId::random(), "Desk PC".into(), Vec::new())))
    }

    pub(crate) fn receiving(tid: TransferId, done: u64) -> Box<InState> {
        Box::new(InState {
            tid,
            peer: DeviceId::random(),
            peer_name: "Desk PC".into(),
            offer: offer(tid),
            auto_accepted: false,
            receive_dir: PathBuf::new(),
            staging: PathBuf::new(),
            target: Target::Other,
            namer: Namer::new(Target::Other),
            dir_times: Vec::new(),
            dirs: 0,
            done,
            bytes_done: 50 * done,
            partial: None,
            paused_at: None,
            stopped: None,
            pauses: None,
            pause_rev: 0,
            keep_dates: false,
            made_dir: false,
            own_folder: false,
            bundles: Vec::new(),
            began: None,
            late: LeftOut::default(),
            missing: Vec::new(),
            changing: Vec::new(),
        })
    }

    const LONG: Duration = Duration::from_secs(10);
    const TAKES: Duration = Duration::from_millis(150);

    /// A journal in a folder of its own, on a drive that's busy.
    fn busy() -> (tempfile::TempDir, Journal) {
        let dir = tempfile::tempdir().unwrap();
        let journal = Journal::new(dir.path(), Some(TAKES));
        (dir, journal)
    }

    fn on_drive(j: &Journal, tid: TransferId) -> Option<Saved> {
        read(&path(&j.dir, tid))
    }

    /// As text: the states have no `==` of their own.
    fn text(s: Option<Saved>) -> String {
        serde_json::to_string(&s).unwrap()
    }

    #[test]
    fn nothing_waits_for_the_drive_and_its_read_back_as_it_will_be() {
        let (_dir, j) = busy();
        let tid = TransferId::random();
        j.save(sending(tid)).unwrap();
        assert!(on_drive(&j, tid).is_some(), "what's saved is there");
        let began = Began { bytes: 7, after_crash: true };
        let pauses = Pauses { here: true, there: false, rev_there: 2 };
        let started = std::time::Instant::now();
        j.set_running(tid, Some(began));
        j.set_paused(tid, 11, 42, Stopped::Network);
        j.set_why(tid, Stopped::Paused);
        j.set_pauses(tid, 5, pauses);
        let Some(Saved::Out(s)) = j.load(tid) else { panic!("it's there") };
        assert!(started.elapsed() < TAKES, "it waited for the drive");
        assert_eq!((s.began, s.paused_at, s.bytes, s.stopped), (Some(began), Some(11), 42, Some(Stopped::Paused)));
        assert_eq!((s.offered, s.pause_rev, s.pauses), (false, 5, Some(pauses)));
        assert!(matches!(on_drive(&j, tid), Some(Saved::Out(s)) if s.paused_at.is_none()), "the drive is still busy");
        assert!(j.settle(LONG));
        assert_eq!(text(on_drive(&j, tid)), text(Some(Saved::Out(s))));
        j.remove(tid);
        assert!(j.load(tid).is_none(), "gone, though its file isn't yet");
        assert!(on_drive(&j, tid).is_some());
        assert!(j.settle(LONG));
        assert!(on_drive(&j, tid).is_none());
    }

    /// While a change is being written it may be on the drive already, and is
    /// applied once more to what's read back.
    #[test]
    fn a_change_made_twice_is_made_once() {
        let (tid, began) = (TransferId::random(), Some(Began { bytes: 1, after_crash: false }));
        let pauses = Pauses { here: true, ..Pauses::default() };
        let paused = |why| Change::Paused { at: 3, bytes: 4, why };
        let orders: [&[Change]; 5] = [
            &[paused(Stopped::Network), Change::Why(Stopped::Paused)],
            &[paused(Stopped::Crash), Change::Running(began)],
            &[Change::Running(began), paused(Stopped::Quit), Change::Pauses { rev: 2, pauses }],
            &[paused(Stopped::Network), Change::Running(began), paused(Stopped::Paused)],
            &[Change::Pauses { rev: 1, pauses }, paused(Stopped::Paused), Change::Why(Stopped::Network)],
        ];
        for changes in orders {
            for mut once in [sending(tid), Saved::In(receiving(tid, 1))] {
                for c in changes {
                    c.apply(&mut once);
                }
                let mut twice = once.clone();
                for c in changes {
                    c.apply(&mut twice);
                }
                assert_eq!(text(Some(twice)), text(Some(once)), "{changes:?}");
            }
        }
    }

    #[test]
    fn files_that_cant_be_flushed_arent_counted_until_they_can() {
        let dir = tempfile::tempdir().unwrap();
        let (j, tid) = (Journal::new(dir.path(), None), TransferId::random());
        let done = |j: &Journal| match on_drive(j, tid) {
            Some(Saved::In(s)) => s.done,
            other => panic!("{other:?}"),
        };
        let (one, two) = (dir.path().join("1.txt"), dir.path().join("2.txt"));
        std::fs::write(&one, "1").unwrap();
        j.checkpoint(receiving(tid, 1), vec![one]);
        assert!(j.settle(LONG));
        assert_eq!(done(&j), 1);
        // The second isn't there (as if it couldn't be opened)…
        j.checkpoint(receiving(tid, 2), vec![two.clone()]);
        assert!(j.settle(LONG));
        assert_eq!(done(&j), 1, "it claims a file that isn't on the drive");
        // …and is by the next time
        std::fs::write(&two, "2").unwrap();
        j.checkpoint(receiving(tid, 3), Vec::new());
        assert!(j.settle(LONG));
        assert_eq!(done(&j), 3);
    }

    #[test]
    fn whats_taken_back_isnt_written_and_how_it_ended_is() {
        // (a second for each: a machine that stands still for a moment isn't what this is about)
        const TAKES: Duration = Duration::from_secs(1);
        let dir = tempfile::tempdir().unwrap();
        let j = Journal::new(dir.path(), Some(TAKES));
        let tid = TransferId::random();
        let file = dir.path().join("1.txt");
        std::fs::write(&file, "1").unwrap();
        j.note_place(tid, 9);
        j.checkpoint(receiving(tid, 1), vec![file.clone()]);
        // (begun, or still waiting: it makes no difference)
        std::thread::sleep(TAKES / 3);
        j.checkpoint(receiving(tid, 2), vec![file]);
        j.let_go(tid);
        assert!(on_drive(&j, tid).is_none(), "written though nobody wants it any more");
        j.end(tid, &DeviceId::random(), Ending::Cancelled);
        assert_eq!(j.ending(tid), Some(Ending::Cancelled));
        assert!(j.settle(LONG));
        assert!(matches!(on_drive(&j, tid), Some(Saved::Ended(e)) if e.ending == Ending::Cancelled));
        assert_eq!(j.noted_place(tid), None);
    }

    #[test]
    fn half_a_file_from_a_crash_is_swept_up_at_the_start() {
        let dir = tempfile::tempdir().unwrap();
        let (j, tid) = (Journal::new(dir.path(), None), TransferId::random());
        j.save(sending(tid)).unwrap();
        let half = j.dir.join(format!(".{tid}.json.tmp-123"));
        std::fs::write(&half, "{").unwrap();
        assert_eq!(j.load_all().len(), 1);
        assert!(!half.exists());
        assert!(path(&j.dir, tid).exists());
    }
}
