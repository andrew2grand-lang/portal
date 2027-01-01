//! Receiver pipeline: validate every path, write into a hidden staging
//! folder on the same volume, verify BLAKE3 per file, and only when the whole
//! transfer checks out move each item into place (`finish`). Until the last one
//! is, a cancel leaves nothing behind (Mission 11 §3.8).
//!
//! What has arrived is saved every second: the writer thread says what it is
//! (it knows which bytes are in the files), and the journal writes it in its
//! own time. When the connection drops, the staging folder is kept and the
//! next run carries on: from memory while the app is open (`Carried`), from
//! the saved state after a restart (`restore`).

use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use portal_sys::fs::{self, Stamp};
use tokio::sync::{mpsc, oneshot, watch};
use unicode_normalization::UnicodeNormalization;

use super::finish::{self, Archive, Placed, Undone};
use super::journal::{InState, Journal, Partial, Saved};
use super::left_out::{self, Left};
use super::put_away::{self, Thing};
use super::send::Off;
use super::{CHECKPOINT_EVERY, Failure, LISTED, Progress, REPORT_EVERY};
use crate::fsafe::{self, Rename, Target};
use crate::net::link::{Inbound, Link};
use crate::proto::{
    B32, CancelReason, DirEntry, Msg, Mtime, Named, NotSent, Offer, RenameNote, SkipNote, SkipReason, Summary,
    TransferId,
};

pub struct RecvCtx {
    pub link: Link,
    pub inbound: mpsc::Receiver<Inbound>,
    pub cancel: watch::Receiver<bool>,
    pub progress: Progress,
    /// Where the state is saved.
    pub journal: Journal,
    /// The first run since Ithmo was opened (see `Began`).
    pub first: bool,
    /// Straight into the folder, but more than fifty at once into one of their own (Mission 11 §4.5):
    /// a new one, or the one that an earlier part of the same send is in.
    pub keep_many: bool,
    pub into: Option<PathBuf>,
    /// The transfer so far: fresh, left by the last run, or read back by `restore`.
    pub from: Carried,
    /// Fault injection for tests: writing beyond this many bytes fails as "disk full".
    pub write_limit: Option<u64>,
    /// …and after so many bytes the drive stands still once, for so long.
    pub write_pause: Option<(u64, std::time::Duration)>,
    /// Hearing nothing from the sender for this long pauses the transfer.
    pub stall: std::time::Duration,
    /// Fault injection for tests: the last check takes this much longer, and
    /// each item's move into place.
    pub finish_delay: Option<std::time::Duration>,
    pub move_delay: Option<std::time::Duration>,
    pub may_grow: MayGrow,
    /// What was taken off again, here or there: until all of it is here, that counts.
    pub off: Off,
    /// Tests: a version before beta.6, which reads no reason why something was left out.
    pub older: bool,
}

/// Asks the core whether files may join: this is the offer with them.
pub type MayGrow = Box<dyn Fn(Offer, oneshot::Sender<bool>) + Send + Sync>;

#[derive(Debug, Default)]
pub struct Received {
    pub summary: Summary,
    pub left: Left,
    /// The folder the files were saved in.
    pub saved_in: PathBuf,
    /// Final top-level paths, in order.
    pub saved: Vec<PathBuf>,
    pub renames: Vec<Rename>,
    /// Top-level names that already existed: (wanted, saved as).
    pub numbered: Vec<(String, String)>,
    /// Saved paths longer than 260 characters (Windows).
    pub long: Vec<PathBuf>,
    /// Bundles kept as `.tar` (not on a Mac; Mission 08 §1.5).
    pub archived: Vec<Archive>,
    /// The same as `saved`, as they were when they landed (`put_away`).
    pub things: Vec<Thing>,
    /// Many at once, and the setting says one folder: the one made for them.
    pub own_folder: Option<PathBuf>,
    /// What a folder of their own is called, or would be.
    pub folder_name: String,
}

impl Received {
    /// All there is to say about a delivery that's in place. Blocking.
    pub fn of(state: &InState, placed: Placed) -> Self {
        // Paths over 260 characters: some Windows apps can't open them.
        let long = if state.target == Target::Windows { long_paths(&placed.saved) } else { Vec::new() };
        let (late, renames) = (&state.late, &state.namer.renames);
        let note = |r: &Rename| RenameNote { from: r.from.clone(), to: r.to.clone(), reason: r.reason.clone() };
        // (one that was to be kept as an archive has another name by then)
        let on_top = |a: &&Archive| a.at.len() == 1;
        let sent_as = |name: &str| placed.archived.iter().filter(on_top).find(|a| a.kept == name).map(|a| &*a.at[0]);
        let gone = placed.gone.iter().flat_map(|name| state.namer.files_of(sent_as(name).unwrap_or(name)));
        let missing: Vec<Vec<String>> = state.missing.iter().cloned().chain(gone).collect();
        let summary = Summary {
            files: (state.done - late.files).saturating_sub((missing.len() - state.missing.len()) as u64),
            bytes: state.bytes_done.saturating_sub(late.bytes),
            renamed: renames.len() as u64,
            skipped: (state.offer.skipped.len() + late.notes.len()) as u64,
            long_paths: long.len() as u64,
            saved_in: Some(state.receive_dir.display().to_string()),
            renames: renames.iter().take(LISTED).map(note).collect(),
            skips: left_out::first_ones(&late.notes),
            missing: Named::of(&missing),
            changing: Named::of(&state.changing),
            taken_off: left_out::taken_off(&late.notes),
        };
        let folder_name = put_away::folder_name(&state.peer_name, portal_sys::host::today());
        Received {
            summary,
            left: Left { notes: late.notes.clone(), gone: missing, off: Vec::new() },
            things: placed.saved.iter().map(|p| Thing::landed(p)).collect(),
            own_folder: state.own_folder.then(|| state.receive_dir.clone()),
            folder_name: put_away::free_name(&state.receive_dir, &folder_name),
            saved_in: state.receive_dir.clone(),
            saved: placed.saved,
            renames: renames.clone(),
            numbered: placed.numbered,
            long,
            archived: placed
                .archived
                .into_iter()
                .filter(|a| a.at.len() > 1 || !placed.gone.contains(&a.kept))
                .collect(),
        }
    }

    /// Where each item was saved, by the name it was sent under: as that, or
    /// changed because this system can't have it, kept as an archive, or
    /// numbered because it was taken.
    pub fn places(&self) -> Places<'_> {
        Places {
            changed: self.renames.iter().filter(|r| r.from.len() == 1).map(|r| (&*r.from[0], &*r.to[0])).collect(),
            archived: self.archived.iter().filter(|a| a.at.len() == 1).map(|a| (&*a.at[0], &*a.kept)).collect(),
            numbered: self.numbered.iter().map(|(wanted, got)| (&**wanted, &**got)).collect(),
            saved: self.saved.iter().filter_map(|p| Some((p.file_name()?.to_str()?, p.as_path()))).collect(),
        }
    }
}

pub struct Places<'a> {
    changed: HashMap<&'a str, &'a str>,
    archived: HashMap<&'a str, &'a str>,
    numbered: HashMap<&'a str, &'a str>,
    saved: HashMap<&'a str, &'a Path>,
}

impl Places<'_> {
    pub fn of(&self, name: &str) -> Option<&Path> {
        // (what's saved is in the short form: é, not e and an accent)
        let here: String = self.changed.get(name).map_or_else(|| name.nfc().collect(), |n| n.to_string());
        let here = self.archived.get(&*here).copied().unwrap_or(&here);
        let here = self.numbered.get(here).copied().unwrap_or(here);
        self.saved.get(here).copied()
    }
}

/// Something else has a file of ours open for a moment (Windows): so long it's waited for.
const HELD: Duration = Duration::from_secs(10);

enum WriteCmd {
    Dir(PathBuf),
    /// A link inside the folder sent (Mission 08 §1.5).
    Link {
        path: PathBuf,
        target: String,
    },
    Open {
        path: PathBuf,
    },
    /// A partial file from before the pause: keep its first `keep` bytes.
    Reopen {
        path: PathBuf,
        keep: u64,
        hasher: Box<blake3::Hasher>,
    },
    /// A partial file that won't be continued: it's gone on the other computer.
    Drop {
        path: PathBuf,
    },
    Data(Vec<u8>),
    Close {
        expect: [u8; 32],
        name: String,
        mtime: Option<Mtime>,
    },
    /// Save the transfer's state; the writer adds the open file's bytes and hash.
    Checkpoint(Box<InState>),
    /// The connection went: the same (`save`: unless it was saved already),
    /// and the writer ends, handing back what the next run carries on from.
    /// `untouched`: this run never got to the partial file.
    Leave {
        state: Box<InState>,
        untouched: Option<Box<(Option<blake3::Hasher>, Option<Stamp>)>>,
        save: bool,
    },
    Finish,
}

enum WriteEvent {
    Failed(Failure),
    Finished,
}

/// Runs until it's done, or can't go on. When the connection went (`Lost`),
/// or whoever answered there didn't know the transfer (`Unknown`), it also
/// returns what the next run needs to carry on without reading anything back.
pub async fn run(ctx: RecvCtx) -> (Result<Received, Failure>, Option<Box<Carried>>) {
    let (tid, staging, journal) = (ctx.from.state.tid, ctx.from.state.staging.clone(), ctx.journal.clone());
    let link = ctx.link.clone();
    let mut carried = None;
    let abort = Arc::new(AtomicBool::new(false));
    let (wtx, wrx) = mpsc::channel::<WriteCmd>(16);
    let (etx, erx) = mpsc::channel::<WriteEvent>(64);
    let writer = {
        let (abort, faults, journal) = (abort.clone(), (ctx.write_limit, ctx.write_pause), journal.clone());
        let base = ctx.from.state.base().to_owned();
        std::thread::spawn(move || writer(wrx, etx, faults, &journal, &abort, &base, tid))
    };
    let result = receive(ctx, wtx, erx).await;
    match &result {
        // The writer finishes what's queued and says where it got to. (That
        // reaches the drive in its own time: the next run doesn't need it.)
        Err(Failure::Lost | Failure::Unknown) => {
            carried = tokio::task::spawn_blocking(move || writer.join()).await.ok().and_then(|w| w.ok()).flatten();
        }
        // What's there stays, and what's saved about it: it's waited for
        Err(Failure::Away(_)) => {
            abort.store(true, Ordering::SeqCst);
            let _ = tokio::task::spawn_blocking(move || drop(writer.join())).await;
        }
        Err(f) => {
            // Stop the writer before deleting anything, or a queued command
            // could recreate the staging folder after it's gone.
            abort.store(true, Ordering::SeqCst);
            let _ = tokio::task::spawn_blocking(move || {
                let _ = writer.join();
                journal.let_go(tid);
                cleanup(&staging);
                let _ = std::fs::remove_file(journal.finish_note(tid));
            })
            .await;
            // Cancelled there: it's gone here too. (It may have come at the
            // very end, and then it's waited for whether it was in time.)
            if matches!(f, Failure::CancelledThere { .. }) && link.info().can_move {
                link.try_send(Msg::Cancel { tid, reason: CancelReason::User });
            }
        }
        Ok(_) => {}
    }
    (result, carried.map(Box::new))
}

/// Nobody takes `.ithmo-incoming` away while somebody else is setting up in it.
static AREA: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Makes a transfer's staging folder, and `.ithmo-incoming` around it. One that's
/// over takes that one away when it's empty (`drop_area`), and could do so between
/// the two. (As it was: "couldn't write to" the folder, for something that was
/// sent the moment after a cancel.)
pub fn make_staging(staging: &Path) -> std::io::Result<()> {
    use std::io::ErrorKind::{NotFound, PermissionDenied};
    let mut tries = 0;
    loop {
        let made = {
            let _area = AREA.lock().unwrap_or_else(|e| e.into_inner());
            std::fs::create_dir_all(staging)
        };
        match made {
            // (Windows says "access denied" about a folder that's just going)
            Err(e) if tries < 50 && matches!(e.kind(), NotFound | PermissionDenied) => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(2));
            }
            done => return done,
        }
    }
}

/// Takes `.ithmo-incoming` away, if it's empty.
pub fn drop_area(area: &Path) {
    let _area = AREA.lock().unwrap_or_else(|e| e.into_inner());
    let _ = std::fs::remove_dir(area);
}

/// Removes a transfer's staging folder, and `.ithmo-incoming` if it's empty. (If
/// something in it stays open, the next start does.)
pub fn cleanup(staging: &Path) {
    let _ = fs::patiently(Duration::from_secs(1), || match std::fs::remove_dir_all(staging) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        done => done,
    });
    if let Some(area) = staging.parent() {
        drop_area(area);
    }
}

/// Where a run starts: a new transfer, or what the last run left in memory
/// when its connection went (Mission 11 §2.6), so nothing has to be read back.
pub struct Carried {
    pub state: InState,
    /// The partial file's hash so far, and the file as this app left it.
    pub hasher: Option<blake3::Hasher>,
    pub stamp: Option<Stamp>,
}

impl Carried {
    /// A new transfer, or one read back from disk (`restore`).
    pub fn from_disk(state: InState, hasher: Option<blake3::Hasher>) -> Self {
        Self { state, hasher, stamp: None }
    }

    /// Nobody has touched what's there since: it can go on from memory.
    pub fn still_good(&self) -> bool {
        if !self.state.staging.is_dir() {
            return false;
        }
        match self.state.partial.as_ref().filter(|p| p.written > 0) {
            None => true,
            Some(p) => {
                self.hasher.is_some()
                    && self.stamp.is_some()
                    && fs::stamp(&join(&self.state.staging, &p.local)).ok() == self.stamp
            }
        }
    }
}

/// Before resuming after a restart: checks the partial file still holds exactly the bytes
/// that were saved (re-hashing them), and returns the hash to continue with.
/// A partial file that changed on disk, or a staging folder that's gone, is
/// started again; the returned note says so.
pub fn restore(state: &mut InState) -> (Option<blake3::Hasher>, Option<String>) {
    if !state.staging.is_dir() {
        let note = (state.bytes() > 0).then(|| {
            "The part that had arrived was gone from the receive folder, so it’s being received again.".to_owned()
        });
        // From the very start: the sender says once more what it leaves out, too
        state.namer = fsafe::Namer::new(state.target);
        state.dir_times.clear();
        state.bundles.clear();
        state.changing.clear();
        state.late = Default::default();
        (state.dirs, state.done, state.bytes_done, state.partial) = (0, 0, 0, None);
        let _ = make_staging(&state.staging);
        return (None, note);
    }
    let Some(p) = state.partial.as_mut().filter(|p| p.written > 0) else { return (None, None) };
    let path = join(&state.staging, &p.local);
    let verified = (|| -> std::io::Result<Option<blake3::Hasher>> {
        let mut file = fs::patiently(Duration::from_secs(2), || std::fs::File::open(&path))?;
        if file.metadata()?.len() < p.written {
            return Ok(None);
        }
        let mut hasher = blake3::Hasher::new();
        let mut left = p.written;
        let mut buf = vec![0u8; super::CHUNK];
        while left > 0 {
            let n = left.min(buf.len() as u64) as usize;
            file.read_exact(&mut buf[..n])?;
            hasher.update(&buf[..n]);
            left -= n as u64;
        }
        Ok((hasher.finalize().as_bytes() == &p.hash.0).then_some(hasher))
    })();
    match verified {
        Ok(Some(hasher)) => (Some(hasher), None),
        _ => {
            let name = p.wire.join("/");
            p.written = 0;
            (None, Some(format!("“{name}” changed on disk while paused, so it’s being received again from the start.")))
        }
    }
}

/// The file being received: index, size, bytes so far, display name, time,
/// and its sender and local paths (for checkpoints).
struct Current {
    idx: u64,
    size: u64,
    got: u64,
    name: String,
    mtime: Option<Mtime>,
    wire: Vec<String>,
    local: Vec<String>,
    bundle: bool,
}

impl Current {
    /// As it's saved (the writer adds the bytes there are, and their hash).
    fn partial(&self) -> Partial {
        Partial {
            idx: self.idx,
            wire: self.wire.clone(),
            local: self.local.clone(),
            size: self.size,
            mtime: self.mtime,
            written: 0,
            hash: B32([0; 32]),
        }
    }
}

/// A receive while it runs. `state` is what has arrived, as it's saved.
struct Run {
    link: Link,
    state: InState,
    /// The file that's coming in. `state` doesn't have it yet.
    current: Option<Current>,
    /// Of `state.partial`, which waits for the sender to go on with it: its
    /// hash so far, and the file as this app left it.
    hasher: Option<blake3::Hasher>,
    stamp: Option<Stamp>,
    progress: Progress,
    writer: mpsc::Sender<WriteCmd>,
    reported: Instant,
    saved: Instant,
    /// Something arrived that isn't saved yet
    unsaved: bool,
    may_grow: MayGrow,
    off: Off,
    older: bool,
    links: Option<bool>,
}

async fn receive(
    ctx: RecvCtx,
    wtx: mpsc::Sender<WriteCmd>,
    mut erx: mpsc::Receiver<WriteEvent>,
) -> Result<Received, Failure> {
    let RecvCtx { link, mut inbound, mut cancel, progress, journal, first, from, stall, keep_many, into, .. } = ctx;
    let (finish_delay, move_delay, may_grow, off) = (ctx.finish_delay, ctx.move_delay, ctx.may_grow, ctx.off);
    let Carried { state, hasher, stamp } = from;
    off.begins(0);
    state.late.off.iter().for_each(|thing| _ = off.thing(thing));
    let tid = state.tid;
    let now = Instant::now();
    let mut run = Run {
        link,
        state,
        current: None,
        hasher,
        stamp,
        progress,
        writer: wtx,
        reported: now,
        saved: now,
        unsaved: false,
        may_grow,
        off,
        older: ctx.older,
        links: None,
    };
    // It goes on: that it runs again, and from where, is written down. After
    // a launch that's on the drive before anything can bring it down
    // (`journal::Began`); after a drop nothing waits for that.
    if run.state.began.is_some() {
        journal.checkpoint(run.to_save(), Vec::new());
        let written = tokio::task::spawn_blocking({
            let journal = journal.clone();
            move || {
                if first {
                    journal.written(tid);
                }
            }
        });
        tokio::select! {
            _ = super::cancelled(&mut cancel) => return Err(run.over(Failure::CancelledHere)),
            _ = written => {}
        }
    }

    loop {
        let all_here = tokio::select! {
            biased;
            _ = super::cancelled(&mut cancel) => Err(Failure::CancelledHere),
            Some(WriteEvent::Failed(f)) = erx.recv() => Err(f),
            m = tokio::time::timeout(stall, inbound.recv()) => match m {
                Err(_) | Ok(None) => {
                    run.leave().await;
                    return Err(Failure::Lost);
                }
                Ok(Some(m)) => run.take(m).await,
            },
            // Nothing more came for a while: saved now, so there's nothing left
            // to save when a new connection takes over
            _ = tokio::time::sleep_until((run.saved + CHECKPOINT_EVERY).into()), if run.unsaved => {
                run.save().await;
                Ok(false)
            }
        };
        match all_here {
            Ok(false) => {}
            Ok(true) => break,
            Err(Failure::Unknown) => {
                run.leave().await;
                return Err(Failure::Unknown);
            }
            Err(f) => return Err(run.over(f)),
        }
    }

    // From here on the connection isn't needed any more.
    let total = run.state.offer.total_bytes;
    run.progress.set(total);
    let _ = run.writer.send(WriteCmd::Finish).await;
    run.off.over();
    let state = run.to_save();
    let (stop, moving) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
    let work = async {
        // Every file flushed and checked
        match erx.recv().await {
            Some(WriteEvent::Finished) => {}
            Some(WriteEvent::Failed(f)) => return Err(Undone::Failed(f)),
            None => return Err(Undone::Failed(Failure::Io("writer stopped".into()))),
        }
        if let Some(d) = finish_delay {
            tokio::time::sleep(d).await;
        }
        moving.store(true, Ordering::SeqCst);
        let (stop, note, slow) = (stop.clone(), journal.finish_note(tid), move_delay);
        let put = move || {
            journal.let_go(tid);
            let mut state = state;
            // Nothing came of all that was to (Mission 12 §37): no empty folder is left for it either
            if state.nothing_came() {
                cleanup(&state.staging);
                if state.made_dir {
                    let _ = std::fs::remove_dir(&state.receive_dir); // (only an empty one goes)
                }
                return Ok(Received::of(&state, Placed::default()));
            }
            // Many at once go into one folder, if the person has said so: never loose, not for a moment
            let into = into.filter(|dir| dir.is_dir());
            if keep_many && !state.own_folder && (into.is_some() || state.offer.items.len() > put_away::MANY) {
                let (made, name) = (into.is_none(), put_away::folder_name(&state.peer_name, portal_sys::host::today()));
                if let Some(folder) = into.or_else(|| put_away::make_folder(&state.receive_dir, &name).ok()) {
                    let belong = |s: &mut InState| {
                        (s.receive_dir, s.made_dir, s.own_folder) = (folder.clone(), made, true);
                    };
                    // It's saved before anything is in it: however this goes on, or after a crash, it's
                    // this one, and it goes again if nothing comes of it. (With what's known to be on the
                    // drive: `state` counts files that haven't been flushed.)
                    if let Some(Saved::In(mut saved)) = journal.load(tid) {
                        belong(&mut saved);
                        let _ = journal.save(Saved::In(saved));
                        journal.idle(tid);
                    }
                    belong(&mut state);
                }
            }
            let placed = finish::place(&mut state, &note, &stop, slow);
            if placed.is_err() && state.own_folder && state.made_dir {
                let _ = std::fs::remove_dir(&state.receive_dir); // (only an empty one goes)
            }
            placed.map(|placed| Received::of(&state, placed))
        };
        let failed = |_| Err(Undone::Failed(Failure::Io("finishing".into())));
        tokio::task::spawn_blocking(put).await.unwrap_or_else(failed)
    };
    tokio::pin!(work);
    let (mut by, mut listens) = (None, true);
    // (says that all of it is here, too: the sender stops measuring speed)
    let mut still_here = tokio::time::interval(stall / 4);
    let done = loop {
        let cancelled = tokio::select! {
            biased;
            r = &mut work => break r,
            _ = super::cancelled(&mut cancel), if by.is_none() => Failure::CancelledHere,
            m = inbound.recv(), if listens => match m {
                Some(Inbound::Msg(Msg::Cancel { reason, .. })) if by.is_none() => match Failure::there(reason) {
                    // (all of it is here: nobody there has to know it any more)
                    Failure::Unknown => continue,
                    f => f,
                },
                Some(_) => continue,
                // It hears how it ended when it's back
                None => {
                    listens = false;
                    continue;
                }
            },
            _ = still_here.tick() => {
                run.link.try_send(Msg::Progress { tid, bytes: total });
                continue;
            }
        };
        if !moving.load(Ordering::SeqCst) {
            return Err(run.over(cancelled));
        }
        stop.store(true, Ordering::SeqCst);
        by = Some(cancelled);
    };
    match done {
        Ok(received) => {
            run.link.try_send(Msg::Complete { tid, summary: received.summary.clone() });
            Ok(received)
        }
        Err(Undone::Cancelled) => Err(run.over(by.unwrap_or(Failure::CancelledHere))),
        Err(Undone::Failed(f)) => Err(run.over(f)),
    }
}

fn protocol(what: impl Into<String>) -> Failure {
    Failure::Protocol(what.into())
}

impl Run {
    /// It ends here: the other side hears why (it knows, if that's where it ended).
    fn over(&self, f: Failure) -> Failure {
        let reason = match &f {
            // (it isn't over: it hears that this computer waits)
            Failure::CancelledThere { .. } | Failure::Unknown | Failure::Away(_) => return f,
            Failure::CancelledHere => CancelReason::User,
            other => CancelReason::Error { code: other.code().into(), msg: other.detail() },
        };
        self.link.try_send(Msg::Cancel { tid: self.state.tid, reason });
        f
    }

    /// What has arrived, with the part of the file that's coming in.
    fn bytes(&self) -> u64 {
        self.state.bytes() + self.current.as_ref().map_or(0, |c| c.got)
    }

    /// What has arrived, for the writer to save (it adds the open file's bytes).
    /// A partial file still waiting for the sender to go on with it is kept as
    /// it was, or the next resume would start it again under a new name.
    fn to_save(&self) -> Box<InState> {
        let mut s = self.state.clone();
        s.late.off = self.off.things();
        if let Some(c) = &self.current {
            s.partial = Some(c.partial());
        }
        Box::new(s)
    }

    async fn write(&self, cmd: WriteCmd) {
        let _ = self.writer.send(cmd).await; // (its end is heard as an event)
    }

    async fn save(&mut self) {
        (self.saved, self.unsaved) = (Instant::now(), false);
        self.write(WriteCmd::Checkpoint(self.to_save())).await;
    }

    /// The connection went: saves where it got to (the writer drains first).
    async fn leave(&mut self) {
        let state = self.to_save();
        let waiting = self.current.is_none() && self.state.partial.is_some();
        let untouched = waiting.then(|| Box::new((self.hasher.take(), self.stamp.take())));
        self.write(WriteCmd::Leave { state, untouched, save: self.unsaved }).await;
    }

    /// After each piece: now and then the sender hears how far it is, and it's saved.
    async fn note(&mut self) {
        if self.reported.elapsed() >= REPORT_EVERY {
            self.report();
        }
        if self.saved.elapsed() >= CHECKPOINT_EVERY {
            self.save().await;
        }
    }

    fn report(&mut self) {
        self.reported = Instant::now();
        self.link.try_send(Msg::Progress { tid: self.state.tid, bytes: self.bytes() });
    }

    /// One message, or a piece of a file. True: that was all of it.
    async fn take(&mut self, m: Inbound) -> Result<bool, Failure> {
        let msg = match m {
            Inbound::Data(chunk) => {
                let Some(c) = self.current.as_mut() else { return Err(protocol("data outside a file")) };
                c.got += chunk.len() as u64;
                if c.got > c.size {
                    return Err(protocol("more data than announced"));
                }
                self.unsaved = true;
                self.progress.set(self.bytes());
                self.write(WriteCmd::Data(chunk)).await;
                self.note().await;
                return Ok(false);
            }
            Inbound::Msg(msg) => msg,
        };
        match msg {
            Msg::Dirs { entries, .. } => {
                for e in entries {
                    self.folder(e).await?;
                }
            }
            Msg::File { idx, path, size, mtime, from, bundle, .. } => {
                if self.current.as_ref().is_some_and(|c| c.idx != idx || from > 0) || idx != self.state.done {
                    return Err(protocol("file out of order"));
                }
                fsafe::validate_components(&path).map_err(|e| protocol(format!("refused file path: {e}")))?;
                // It changed while it was sent: once more, from its start
                if let Some(c) = self.current.take_if(|c| c.idx == idx && from == 0) {
                    self.state.partial = Some(c.partial());
                    self.hasher = None;
                }
                let name = path.join("/");
                self.progress.set_current(path.last().map(String::as_str).unwrap_or_default());
                let local = self.open(idx, &path, from).await?;
                self.current = Some(Current { idx, size, got: from, name, mtime, wire: path, local, bundle });
            }
            Msg::FileEnd { idx, blake3, changing, .. } => {
                let Some(c) = self.current.take() else { return Err(protocol("file end without a file")) };
                if c.idx != idx || c.got != c.size {
                    return Err(protocol("file ended early"));
                }
                self.state.done += 1;
                self.state.bytes_done = self.state.bytes_done.saturating_add(c.size);
                if c.bundle {
                    self.state.bundles.push(c.local.clone());
                }
                if changing {
                    self.state.changing.push(c.wire.clone());
                }
                let mtime = c.mtime.filter(|_| self.state.keep_dates);
                self.write(WriteCmd::Close { expect: blake3.0, name: c.name, mtime }).await;
                self.progress.add_file();
                // Many small files: here too (data alone may be too short to)
                self.unsaved = true;
                self.note().await;
                return Ok(false);
            }
            // Something that's all here already: somebody there took it off when it was on its way (Mission 12 §17)
            Msg::Skip { idx, path, why: Some(NotSent::TakenOff), .. } if idx < self.state.done => {
                // (only what was offered: whatever else is named there isn't kept, nor saved)
                let offered = |thing: &&String| self.state.offer.items.iter().any(|i| i.name == **thing);
                path.first().filter(offered).into_iter().for_each(|thing| _ = self.off.thing(thing));
            }
            Msg::Skip { idx, path, size, reason, why, cloud, .. } => {
                let (why, cloud) = if self.older { (None, None) } else { (why, cloud) };
                // (more of them than there are files, and each would be kept with its name)
                let beyond = idx >= self.state.offer.file_count;
                if self.current.as_ref().is_some_and(|c| c.idx != idx) || idx != self.state.done || beyond {
                    return Err(protocol("skip out of order"));
                }
                // Part of it was here already: gone there meanwhile (Mission 11 §2.7), or
                // it couldn't be read to its end
                let coming = self.current.take().map(|c| c.partial());
                if let Some(p) = coming.or_else(|| self.state.partial.take_if(|p| p.idx == idx)) {
                    self.state.namer.forget(&p.local);
                    self.write(WriteCmd::Drop { path: join(&self.state.staging, &p.local) }).await;
                }
                // Counted as moved, so the bar still ends at 100 %.
                self.state.done += 1;
                self.state.bytes_done = self.state.bytes_done.saturating_add(size);
                self.state.late.files += 1;
                self.state.late.bytes = self.state.late.bytes.saturating_add(size);
                self.state.late.notes.push(SkipNote { path, reason, why, cloud });
                self.progress.add_file();
            }
            Msg::Grown(offer) => self.grow(offer).await?,
            Msg::Done { .. } => {
                if self.current.is_some() || self.state.done != self.state.offer.file_count {
                    return Err(protocol("transfer ended early"));
                }
                return Ok(true);
            }
            // The sender is re-reading what's here: answer, so it doesn't
            // take the quiet for a stall either.
            Msg::Progress { .. } => {
                self.report();
                return Ok(false);
            }
            Msg::Cancel { reason, .. } => return Err(Failure::there(reason)),
            _ => return Ok(false),
        }
        self.progress.started.store(true, Ordering::Relaxed);
        self.progress.set(self.bytes());
        self.unsaved = true;
        Ok(false)
    }

    /// Files join (Mission 11 §3.2), if they may: its offer is this one from
    /// now on. Heard again after a drop, there's nothing new in it.
    async fn grow(&mut self, offer: Offer) -> Result<(), Failure> {
        let ours = &self.state.offer;
        if offer != *ours {
            let goes_on = offer.items.starts_with(&ours.items)
                && offer.file_count >= ours.file_count
                && offer.dir_count >= ours.dir_count
                && offer.total_bytes >= ours.total_bytes;
            if self.current.is_some() || !goes_on {
                return Err(protocol("it grew into something else"));
            }
            let (tx, rx) = oneshot::channel();
            (self.may_grow)(offer.clone(), tx);
            if rx.await.unwrap_or(false) {
                self.state.offer = offer;
            }
        }
        self.link.try_send(Msg::Takes { tid: self.state.tid, files: self.state.offer.file_count });
        Ok(())
    }

    async fn folder(&mut self, e: DirEntry) -> Result<(), Failure> {
        fsafe::validate_components(&e.path).map_err(|e| protocol(format!("refused folder path: {e}")))?;
        self.state.dirs += 1;
        // A link inside the folder (Mission 08 §1.5): made here only if it
        // stays inside, on a system with links.
        let cmd = match e.link {
            Some(target) => {
                let inside = e.path.len() > 1 && super::bundle::link_stays_inside(&e.path[1..], &target);
                if !(cfg!(unix) && inside && self.keeps_links().await) {
                    self.state.late.notes.push(SkipNote::new(e.path, SkipReason::Symlink));
                    return Ok(());
                }
                WriteCmd::Link { path: join(&self.state.staging, &self.state.namer.map_file(&e.path)), target }
            }
            None => {
                let local = self.state.namer.map_dir(&e.path);
                let cmd = WriteCmd::Dir(join(&self.state.staging, &local));
                // Dated on arrival unless "Keep original dates" (Mission 05 §4)
                if let Some(t) = e.mtime.filter(|_| self.state.keep_dates) {
                    self.state.dir_times.push((local, t));
                }
                cmd
            }
        };
        self.write(cmd).await;
        Ok(())
    }

    /// Can the drive it's saved on hold links? (Looked at once; exFAT and FAT can't.)
    async fn keeps_links(&mut self) -> bool {
        if self.links.is_none() {
            let dir = self.state.staging.clone();
            self.links = tokio::task::spawn_blocking(move || fs::keeps_links(&dir)).await.ok();
        }
        self.links.unwrap_or(false)
    }

    /// Opens the file that's coming: a new one, or the one that was arriving
    /// when it paused, in the same place. Its path in the staging folder.
    async fn open(&mut self, idx: u64, wire: &[String], from: u64) -> Result<Vec<String>, Failure> {
        let wrong_place = || protocol("resumed at the wrong place");
        let Some(p) = self.state.partial.take() else {
            if from != 0 {
                return Err(wrong_place());
            }
            let local = self.state.namer.map_file(wire);
            self.write(WriteCmd::Open { path: join(&self.state.staging, &local) }).await;
            return Ok(local);
        };
        // (0: it changed, and starts again)
        if p.idx != idx || (from != 0 && from != p.written) {
            return Err(wrong_place());
        }
        let hasher = self.hasher.take().filter(|_| from > 0).unwrap_or_default();
        let path = join(&self.state.staging, &p.local);
        self.write(WriteCmd::Reopen { path, keep: from, hasher: Box::new(hasher) }).await;
        Ok(p.local)
    }
}

pub(super) fn join(base: &Path, parts: &[String]) -> PathBuf {
    let mut p = base.to_path_buf();
    for part in parts {
        p.push(part);
    }
    p
}

/// The file being written: handle, hash so far, path, bytes in it.
struct OpenFile {
    file: std::fs::File,
    hasher: blake3::Hasher,
    path: PathBuf,
    written: u64,
    /// As this app's last write left it (a Mac: others can write to it too).
    #[cfg(unix)]
    left: Option<Stamp>,
}

impl OpenFile {
    fn new(file: std::fs::File, hasher: blake3::Hasher, path: PathBuf, written: u64) -> Self {
        let mut f = Self {
            file,
            hasher,
            path,
            written,
            #[cfg(unix)]
            left: None,
        };
        f.wrote();
        f
    }

    /// After every write: how the file looks now.
    fn wrote(&mut self) {
        #[cfg(unix)]
        {
            self.left = fs::stamp_of(&self.file).ok();
        }
    }

    /// Closes it: the hash so far, and its stamp if nobody else wrote to it.
    fn leave(self) -> (blake3::Hasher, Option<Stamp>) {
        #[cfg(unix)]
        let ours = self.left.is_some() && fs::stamp_of(&self.file).ok() == self.left;
        #[cfg(not(unix))]
        let ours = true;
        drop(self.file);
        let stamp = fs::stamp(&self.path).ok().filter(|s| ours && s.len == self.written);
        (self.hasher, stamp)
    }
}

/// The folder something goes into. Never the receive folder itself: when that
/// isn't there, its drive is away or somebody has moved it, and it's waited for.
/// (One made in its place would be another one, on another drive perhaps.)
fn make_folder(dir: &Path, base: &Path) -> Result<(), Failure> {
    if dir.is_dir() {
        return Ok(());
    }
    if let Some(name) = super::away(base) {
        return Err(Failure::Away(name));
    }
    std::fs::create_dir_all(dir).map_err(|e| Failure::from_io(&e, "creating a folder"))
}

/// Blocking: writes and hashes, one file at a time, and says where it is for
/// the checkpoints.
/// Stops at once when `abort` is set.
fn writer(
    mut rx: mpsc::Receiver<WriteCmd>,
    tx: mpsc::Sender<WriteEvent>,
    (limit, mut pause): (Option<u64>, Option<(u64, std::time::Duration)>),
    journal: &Journal,
    abort: &AtomicBool,
    base: &Path,
    tid: TransferId,
) -> Option<Carried> {
    let mut written = 0u64;
    let mut open: Option<OpenFile> = None;
    // Small files closed since the last checkpoint and not yet flushed: the
    // journal flushes them before it counts them as done (a power cut could
    // otherwise leave a "done" file empty, and it's never checked again). Those
    // of the last second are flushed here, before all of it is called received.
    let mut unsynced: Vec<PathBuf> = Vec::new();
    while let Some(cmd) = rx.blocking_recv() {
        if abort.load(Ordering::SeqCst) {
            return None;
        }
        // The last thing a run that lost its connection asks for
        let (cmd, leaving) = match cmd {
            WriteCmd::Leave { state, untouched, save } => {
                (save.then_some(WriteCmd::Checkpoint(state.clone())), Some((state, untouched)))
            }
            other => (Some(other), None),
        };
        let Some(cmd) = cmd else {
            return leaving.map(|(state, untouched)| carry(state, untouched, open.take()));
        };
        let step: Result<Option<WriteEvent>, Failure> = (|| match cmd {
            WriteCmd::Dir(path) => {
                make_folder(&path, base)?;
                Ok(None)
            }
            WriteCmd::Link { path, target } => {
                make_folder(path.parent().unwrap_or(base), base)?;
                #[cfg(unix)]
                if std::fs::symlink_metadata(&path).is_err() {
                    std::os::unix::fs::symlink(&target, &path).map_err(|e| Failure::from_io(&e, "making a link"))?;
                }
                #[cfg(not(unix))]
                let _ = target;
                Ok(None)
            }
            WriteCmd::Open { path } => {
                make_folder(path.parent().unwrap_or(base), base)?;
                // Staging is this transfer's own folder: a file already there
                // is from before a crash that the saved state doesn't know of.
                let file = fs::own(std::fs::OpenOptions::new().write(true).create(true).truncate(true))
                    .open(&path)
                    .map_err(|e| Failure::from_io(&e, "creating a file"))?;
                open = Some(OpenFile::new(file, blake3::Hasher::new(), path, 0));
                Ok(None)
            }
            WriteCmd::Reopen { path, keep, hasher } => {
                // (it may be the one that's open: Windows opens it once)
                drop(open.take());
                make_folder(path.parent().unwrap_or(base), base)?;
                let open_it =
                    || fs::own(std::fs::OpenOptions::new().write(true).create(true).truncate(false)).open(&path);
                let mut file = fs::patiently(HELD, open_it).map_err(|e| Failure::from_io(&e, "opening a file"))?;
                file.set_len(keep).map_err(|e| Failure::from_io(&e, "opening a file"))?;
                file.seek(SeekFrom::Start(keep)).map_err(|e| Failure::from_io(&e, "opening a file"))?;
                open = Some(OpenFile::new(file, *hasher, path, keep));
                Ok(None)
            }
            WriteCmd::Drop { path } => {
                drop(open.take_if(|f| f.path == path));
                // (left in its folder, the part of it would be saved with the others)
                let _ = fs::patiently(HELD, || match std::fs::remove_file(&path) {
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                    done => done,
                });
                Ok(None)
            }
            WriteCmd::Data(chunk) => {
                let f = open.as_mut().ok_or_else(|| Failure::Protocol("data without a file".into()))?;
                if let Some((_, how_long)) = pause.take_if(|(after, _)| written >= *after) {
                    std::thread::sleep(how_long);
                }
                if limit.is_some_and(|l| written + chunk.len() as u64 > l) {
                    return Err(Failure::DiskFull);
                }
                f.file.write_all(&chunk).map_err(|e| Failure::from_io(&e, "writing"))?;
                f.wrote();
                f.hasher.update(&chunk);
                f.written += chunk.len() as u64;
                written += chunk.len() as u64;
                Ok(None)
            }
            WriteCmd::Close { expect, name, mtime } => {
                let OpenFile { file, hasher, path, .. } =
                    open.take().ok_or_else(|| Failure::Protocol("close without a file".into()))?;
                // Flush big files to disk before they're moved into place; for
                // thousands of small files a sync each would dominate the time.
                if file.metadata().map(|m| m.len() >= 8 * 1024 * 1024).unwrap_or(false) {
                    std::thread::sleep(std::time::Duration::from_secs(5)); // TRIAL: a slow disk
                    flushed(file.sync_data(), &path)?;
                } else {
                    unsynced.push(path.clone());
                }
                drop(file);
                if hasher.finalize().as_bytes() != &expect {
                    return Err(Failure::Corrupt(name));
                }
                if let Some(t) = mtime {
                    let date = filetime::FileTime::from_unix_time(t.s, t.ns);
                    let _ = fs::patiently(Duration::from_millis(300), || filetime::set_file_mtime(&path, date));
                }
                Ok(None)
            }
            WriteCmd::Checkpoint(mut state) => {
                if let (Some(p), Some(f)) = (state.partial.as_mut(), open.as_ref()) {
                    p.written = f.written;
                    p.hash = B32(*f.hasher.clone().finalize().as_bytes());
                }
                // Off this thread: the drive's flush mustn't hold up receiving
                // (measured in Mission 08: a third of the time)
                journal.checkpoint(state, std::mem::take(&mut unsynced));
                Ok(None)
            }
            WriteCmd::Leave { .. } => Ok(None),
            WriteCmd::Finish => {
                // (what the last checkpoint counts is flushed with it; what it
                // couldn't flush gets another try)
                journal.written(tid);
                let mut rest = journal.unflushed(tid);
                rest.append(&mut unsynced);
                flush_rest(&rest)?;
                Ok(Some(WriteEvent::Finished))
            }
        })();
        if let Some((state, untouched)) = leaving {
            return step.is_ok().then(|| carry(state, untouched, open.take()));
        }
        match step {
            Ok(Some(ev)) => {
                let finished = matches!(ev, WriteEvent::Finished);
                // Nobody listening (the transfer paused): keep going, so
                // what's queued, and the last checkpoint, still get written.
                let _ = tx.blocking_send(ev);
                if finished {
                    return None;
                }
            }
            Ok(None) => {}
            Err(f) => {
                let _ = tx.blocking_send(WriteEvent::Failed(f.unless_away(base)));
                return None;
            }
        }
    }
    None
}

/// Small files aren't flushed one by one: with thousands of them that would take
/// most of the time. Each is handed to the drive, and then the drive writes down
/// all it has, once.
fn flush_rest(files: &[PathBuf]) -> Result<(), Failure> {
    let mut last = None;
    for path in files {
        let file = std::fs::OpenOptions::new().write(true).open(path);
        let done = file.and_then(|f| fs::flush_data(&f).map(|()| f));
        #[cfg(test)]
        let done = tests::flush(path, done);
        match done {
            Ok(file) => last = Some((file, path)),
            Err(e) => flushed(Err(e), path)?,
        }
    }
    last.map_or(Ok(()), |(file, path)| flushed(file.sync_all(), path))
}

/// A drive that's full, or broken, says so here at the latest: then nothing is
/// called received. It's no failure when it can't do this at all, nor when
/// something has the file open for a moment (Windows): the system writes it down
/// in its own time. And one that's gone is missed when they're put in place.
fn flushed(done: std::io::Result<()>, path: &Path) -> Result<(), Failure> {
    use std::io::ErrorKind::{NotFound, PermissionDenied};
    let Err(e) = done else { return Ok(()) };
    tracing::warn!("couldn't flush {}: {e}", path.display());
    let harmless = fs::unsupported(&e) || fs::held(&e) || matches!(e.kind(), NotFound | PermissionDenied);
    if harmless { Ok(()) } else { Err(Failure::from_io(&e, "saving")) }
}

/// What the next run carries on from (see `WriteCmd::Leave`).
fn carry(
    mut state: Box<InState>,
    untouched: Option<Box<(Option<blake3::Hasher>, Option<Stamp>)>>,
    open: Option<OpenFile>,
) -> Carried {
    if let (Some(p), Some(f)) = (state.partial.as_mut(), open) {
        p.written = f.written;
        p.hash = B32(*f.hasher.finalize().as_bytes());
        let (hasher, stamp) = f.leave();
        return Carried { state: *state, hasher: Some(hasher), stamp };
    }
    let (hasher, stamp) = untouched.map_or((None, None), |u| *u);
    Carried { state: *state, hasher, stamp }
}

/// Paths longer than Windows' classic 260-character limit.
fn long_paths(saved: &[PathBuf]) -> Vec<PathBuf> {
    fn walk(p: &Path, n: &mut Vec<PathBuf>) {
        if p.as_os_str().to_string_lossy().encode_utf16().count() > 260 {
            n.push(p.to_path_buf());
        }
        if p.is_dir()
            && let Ok(rd) = std::fs::read_dir(p)
        {
            for e in rd.flatten() {
                walk(&e.path(), n);
            }
        }
    }
    let mut n = Vec::new();
    for p in saved {
        walk(p, &mut n);
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    thread_local! {
        static FLUSHED: std::cell::RefCell<Vec<PathBuf>> = const { std::cell::RefCell::new(Vec::new()) };
        /// What the drive says to each flush: the system's own number.
        static SAYS: std::cell::Cell<Option<i32>> = const { std::cell::Cell::new(None) };
    }

    pub fn flush(path: &Path, done: std::io::Result<std::fs::File>) -> std::io::Result<std::fs::File> {
        FLUSHED.with_borrow_mut(|all| all.push(path.to_owned()));
        SAYS.get().map_or(done, |code| Err(std::io::Error::from_raw_os_error(code)))
    }

    const TID: TransferId = TransferId::from_number(7);

    /// Something is cancelled, and the next thing is there at once: while the
    /// one still tidies up, the other makes its folder in the same place.
    #[test]
    fn a_folder_for_what_comes_is_made_while_another_is_tidied_away() {
        let dir = tempfile::tempdir().unwrap();
        let area = dir.path().join("incoming");
        let over = AtomicBool::new(false);
        let failed: Vec<String> = std::thread::scope(|s| {
            s.spawn(|| {
                while !over.load(Ordering::Relaxed) {
                    drop_area(&area);
                    // (often enough to fall in between, and the other tests have to live here, too)
                    std::thread::sleep(Duration::from_micros(100));
                }
            });
            let failed = (0..300)
                .map(|n| area.join(n.to_string()))
                .filter_map(|staging| {
                    let made = make_staging(&staging);
                    let there = staging.is_dir();
                    let _ = std::fs::remove_dir(&staging);
                    (made.is_err() || !there).then(|| format!("{}: {made:?}", staging.display()))
                })
                .collect();
            over.store(true, Ordering::Relaxed);
            failed
        });
        assert!(failed.is_empty(), "{failed:?}");
    }

    /// The end of a delivery whose files these are; what the writer said last.
    fn finishes(journal: &Journal, dir: &Path) -> Option<WriteEvent> {
        let (commands, todo) = mpsc::channel(1);
        let (events, mut said) = mpsc::channel(1);
        commands.try_send(WriteCmd::Finish).ok().unwrap();
        writer(todo, events, (None, None), journal, &AtomicBool::new(false), dir, TID);
        said.try_recv().ok()
    }

    /// A small file whose flush failed when it was last saved, and nothing was saved since.
    fn one_that_wasnt_flushed(dir: &Path) -> (Journal, PathBuf) {
        let (journal, path) = (Journal::new(dir, None), dir.join("in/a.txt"));
        journal.checkpoint(crate::transfer::journal::tests::receiving(TID, 1), vec![path.clone()]);
        assert!(journal.written(TID), "it had its try");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "small").unwrap();
        (journal, path)
    }

    #[test]
    fn a_file_whose_flush_failed_is_tried_again_at_the_end() {
        let dir = tempfile::tempdir().unwrap();
        let (journal, path) = one_that_wasnt_flushed(dir.path());
        assert!(matches!(finishes(&journal, dir.path()), Some(WriteEvent::Finished)));
        assert_eq!(FLUSHED.take(), [path]);
    }

    /// A drive that's full, or broken, says so when it has to write it down: that isn't "Received".
    #[test]
    fn a_flush_that_fails_is_no_received() {
        let (full, broken, cannot) = if cfg!(windows) { (112, 1117, 50) } else { (28, 5, libc_enotsup()) };
        for (code, want) in [(full, "full"), (broken, "broken"), (cannot, "fine")] {
            let dir = tempfile::tempdir().unwrap();
            let (journal, _) = one_that_wasnt_flushed(dir.path());
            SAYS.set(Some(code));
            let said = finishes(&journal, dir.path());
            SAYS.set(None);
            let got = match said {
                Some(WriteEvent::Failed(Failure::DiskFull)) => "full",
                Some(WriteEvent::Failed(Failure::Io(_))) => "broken",
                Some(WriteEvent::Finished) => "fine",
                _ => "something else",
            };
            assert_eq!(got, want, "{code}");
        }
    }

    /// "Not supported", as this system numbers it.
    fn libc_enotsup() -> i32 {
        if cfg!(target_vendor = "apple") { 45 } else { 95 }
    }

    /// The receive folder is moved away in the middle: it isn't made again, it's missed.
    #[test]
    fn a_receive_folder_thats_gone_is_never_made_again() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().join("Stick/Received");
        for cmd in [
            WriteCmd::Open { path: base.join(".ithmo-incoming/7/a.txt") },
            WriteCmd::Dir(base.join(".ithmo-incoming/7/Trip")),
        ] {
            let (journal, (commands, todo), (events, mut said)) =
                (Journal::new(dir.path(), None), mpsc::channel(1), mpsc::channel(1));
            commands.try_send(cmd).ok().unwrap();
            writer(todo, events, (None, None), &journal, &AtomicBool::new(false), &base, TID);
            assert!(matches!(said.try_recv(), Ok(WriteEvent::Failed(Failure::Away(name))) if name == "Stick"));
            assert!(!dir.path().join("Stick").exists());
        }
    }

    /// Three small files, and everything has arrived: they're on the drive
    /// before that's said. (Without a checkpoint in between nothing else flushes them.)
    #[test]
    fn the_last_small_files_are_flushed_before_all_of_it_is_received() {
        let dir = tempfile::tempdir().unwrap();
        let journal = Journal::new(dir.path(), None);
        let (commands, todo) = mpsc::channel(32);
        let (events, mut said) = mpsc::channel(32);
        let paths: Vec<_> = (0..3).map(|n| dir.path().join(format!("in/{n}.txt"))).collect();
        for path in &paths {
            let expect = *blake3::hash(b"small").as_bytes();
            for cmd in [
                WriteCmd::Open { path: path.clone() },
                WriteCmd::Data(b"small".to_vec()),
                WriteCmd::Close { expect, name: "small".into(), mtime: None },
            ] {
                commands.try_send(cmd).ok().unwrap();
            }
        }
        commands.try_send(WriteCmd::Finish).ok().unwrap();
        writer(todo, events, (None, None), &journal, &AtomicBool::new(false), dir.path(), TID);
        assert!(matches!(said.try_recv(), Ok(WriteEvent::Finished)));
        assert_eq!(FLUSHED.take(), paths);
    }

    /// What that costs: `cargo test -p portal-core --lib -- --ignored flushing --nocapture`.
    #[test]
    #[ignore = "a measurement"]
    fn flushing_five_thousand_small_files() {
        let dir = tempfile::tempdir().unwrap();
        for round in 0..3 {
            let folder = dir.path().join(format!("{round}"));
            std::fs::create_dir(&folder).unwrap();
            let paths: Vec<_> = (0..5000).map(|n| folder.join(format!("{n}.txt"))).collect();
            let began = Instant::now();
            paths.iter().for_each(|p| std::fs::write(p, [7u8; 2000]).unwrap());
            let written = began.elapsed();
            let began = Instant::now();
            flush_rest(&paths).unwrap();
            println!("5,000 files written in {written:?}, flushed in {:?}", began.elapsed());
        }
    }
}
