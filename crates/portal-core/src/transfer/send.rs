//! Sender pipeline: a reader thread hashes files 1 MiB at a time; a pump
//! task streams them; the control loop watches for cancel, progress reports
//! and the receiver's final report.
//!
//! A resumed transfer starts at the folder entry, file and byte the receiver
//! asked for, and the receiver still checks the whole file. While the app is
//! open, the running check goes on from the nearest copy kept in memory
//! (`Trail`, Mission 11 §2.6). After a restart the skipped part of that file is
//! read and hashed again (never sent). If the file changed, it's sent again
//! from the start, with a note.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use portal_sys::fs::{Stamp, stamp, stamp_of};
use tokio::sync::{mpsc, oneshot, watch};

use super::plan::{Planned, PlannedFile};
use super::{CHUNK, Failure, Progress};
use crate::events::Asks;
use crate::net::link::{Inbound, Link};
use crate::proto::{B32, CancelReason, Msg, Mtime, Summary, TransferId};

enum ReadItem {
    Start {
        idx: u64,
        rel: Vec<String>,
        size: u64,
        mtime: Option<Mtime>,
        from: u64,
        bundle: bool,
    },
    Chunk(Vec<u8>),
    End {
        idx: u64,
        hash: [u8; 32],
    },
    /// Couldn't be read when its turn came: left out (Mission 08 §1.3).
    Skip {
        idx: u64,
        rel: Vec<String>,
        size: u64,
        reason: crate::proto::SkipReason,
    },
    /// Still re-reading the part the receiver has (this many bytes so far).
    Checking(u64),
    Failed(Failure),
}

/// Where a (resumed) transfer starts: folder entries, file index, byte, and
/// the receiver's hash of that file's first `offset` bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Start {
    pub dirs: u64,
    pub file: u64,
    pub offset: u64,
    pub prefix: Option<B32>,
}

/// A copy of the running check is kept every so many bytes…
const MARK_EVERY: u64 = 8 * 1024 * 1024;
/// …the last ones only: a gigabyte's worth, far more than can be under way
/// between two computers (a quarter of a megabyte of memory).
const MARKS: usize = 128;

/// The running check of what's being sent, kept while the app is open
/// (Mission 11 §2.6): a run that takes over after a drop reads at most the
/// last 8 MB again, not everything the receiver already has. Smaller files
/// leave no marks.
#[derive(Clone, Default)]
pub struct Trail(Arc<Mutex<VecDeque<Mark>>>);

#[derive(Clone)]
struct Mark {
    /// The file in the transfer, and how far into it.
    file: u64,
    pos: u64,
    hasher: blake3::Hasher,
    /// What was being read there (for a bundle: a file inside it), as it was
    /// when it was opened. Changed since: the mark is worth nothing.
    of: Option<(PathBuf, Stamp)>,
}

impl Trail {
    fn leave(&self, mark: Mark) {
        let mut marks = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if marks.len() == MARKS {
            marks.pop_front();
        }
        marks.push_back(mark);
    }

    /// The last mark at or before `offset` in `file` that still counts.
    fn nearest(&self, file: u64, offset: u64) -> Option<Mark> {
        let marks = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let mut seen: Option<(&(PathBuf, Stamp), bool)> = None;
        marks
            .iter()
            .filter(|m| m.file == file && m.pos <= offset)
            .rev()
            .find(|m| match (&m.of, seen) {
                (None, _) => true,
                (Some(of), Some((last, same))) if of == last => same,
                (Some(of), _) => {
                    let same = stamp(&of.0).is_ok_and(|now| now == of.1);
                    seen = Some((of, same));
                    same
                }
            })
            .cloned()
    }
}

/// Did the count pass a place for a mark with these last `n` bytes?
fn marks_at(pos: u64, n: u64) -> bool {
    pos / MARK_EVERY > (pos - n) / MARK_EVERY
}

/// Fault injection for tests.
#[derive(Clone, Debug, Default)]
pub struct Faults {
    /// Close the link once, after this many bytes have been sent.
    pub cut_at: Option<(u64, Arc<AtomicBool>)>,
    /// Send at most this many bytes per second.
    pub rate: Option<u64>,
    /// Re-read the part the receiver already has at most this many bytes per second.
    pub hash_rate: Option<u64>,
}

pub struct SendCtx {
    pub link: Link,
    pub planned: Arc<Planned>,
    pub start: Start,
    pub inbound: mpsc::Receiver<Inbound>,
    pub cancel: watch::Receiver<bool>,
    pub progress: Progress,
    /// "this Mac" / "this PC", for notes.
    pub here: &'static str,
    pub faults: Faults,
    /// Hearing nothing from the receiver for this long pauses the transfer.
    pub stall: Duration,
    /// The running check, from this transfer's earlier runs.
    pub trail: Trail,
    /// Files joined it on an earlier run: the receiver hears so first.
    pub grown: bool,
    pub ask: AskCore,
}

/// What a run asks the core, where everything it had is out (Mission 11 §3.2).
pub enum Ask {
    /// Have files joined meanwhile? Then the plan as it is from here on.
    More(oneshot::Sender<Option<Arc<Planned>>>),
    /// The receiver can't take the ones that joined last: the plan without them.
    NotTaken(oneshot::Sender<Arc<Planned>>),
}

pub type AskCore = Box<dyn Fn(Ask) + Send + Sync>;

/// Cancelled when everything was out already: whether that came in time only
/// the receiver knows, and it says so within this. (A version before Mission 11
/// only speaks when it was too late.)
const LAST_WORD: Duration = Duration::from_secs(2);

pub async fn run(ctx: SendCtx) -> Result<Summary, Failure> {
    let SendCtx { link, planned, start, inbound, cancel, progress, here, faults, stall, trail, grown, ask } = ctx;
    let tid = planned.offer.tid;
    let mut run = Run { link: link.clone(), tid, inbound, cancel, progress, stall, ask, all_out: false };
    let sent = run.send(planned, start, grown, |p, s| (p, s, here, faults.clone(), trail.clone())).await;
    let Err(why) = &sent else { return sent };
    // Nothing still queued may go out after it
    link.discard_queued();
    let reason = match why {
        // (paused: the link went, or a person pressed Pause)
        Failure::Lost | Failure::CancelledThere { .. } => return sent,
        Failure::CancelledHere => CancelReason::User,
        f => CancelReason::Error { code: f.code().into(), msg: f.detail() },
    };
    let _ = link.send(Msg::Cancel { tid, reason }).await;
    if run.all_out && *why == Failure::CancelledHere {
        return run.too_late().await.ok_or(Failure::CancelledHere);
    }
    sent
}

/// A send while it runs: whatever it does, it listens.
struct Run {
    link: Link,
    tid: TransferId,
    inbound: mpsc::Receiver<Inbound>,
    cancel: watch::Receiver<bool>,
    progress: Progress,
    stall: Duration,
    ask: AskCore,
    /// The receiver has heard that this is all, and saves it.
    all_out: bool,
}

type Leg = (Arc<Planned>, Start, &'static str, Faults, Trail);

impl Run {
    /// All of it; and when that's out, what has joined it meanwhile, until
    /// nothing has.
    async fn send(
        &mut self,
        mut planned: Arc<Planned>,
        mut start: Start,
        mut grown: bool,
        leg: impl Fn(Arc<Planned>, Start) -> Leg,
    ) -> Result<Summary, Failure> {
        let (tid, link) = (self.tid, self.link.clone());
        loop {
            if grown {
                self.during(link.send_ordered(Msg::Grown(planned.offer.clone()))).await?.map_err(|_| Failure::Lost)?;
                let files = match self.hear().await? {
                    Msg::Takes { files, .. } => files,
                    other => return Err(unexpected(other)),
                };
                if files < planned.offer.file_count {
                    planned = self.core(Ask::NotTaken).await?;
                }
            }
            self.leg(leg(planned.clone(), start)).await?;
            let Some(more) = self.core(Ask::More).await? else { break };
            let end = planned.size();
            start = Start { dirs: end.dirs as u64, file: end.files as u64, ..Default::default() };
            (planned, grown) = (more, true);
        }
        self.all_out = true;
        self.during(link.send_ordered(Msg::Done { tid })).await?.map_err(|_| Failure::Lost)?;
        match self.hear().await? {
            Msg::Complete { summary, .. } => Ok(summary),
            other => Err(unexpected(other)),
        }
    }

    /// Everything that's in the plan, from `start` on.
    async fn leg(&mut self, (planned, start, here, faults, trail): Leg) -> Result<(), Failure> {
        let (tid, link) = (self.tid, self.link.clone());
        let (tx, rx) = mpsc::channel::<ReadItem>(8);
        let (notes, hash_rate, keepalive) = (self.progress.clone(), faults.hash_rate, self.stall / 4);
        let (list, leaves_out) = (planned.clone(), link.info().can_move);
        std::thread::spawn(move || {
            read_all(&list.files, start, leaves_out, here, keepalive, hash_rate, &notes, &trail, tx)
        });
        let dirs: Vec<_> = planned.dirs.iter().skip(start.dirs as usize).cloned().collect();
        self.during(pump(link, tid, dirs, rx, self.progress.clone(), faults)).await?
    }

    /// Asks the core. It may have to list files first: both sides hear
    /// meanwhile that the other is still there.
    async fn core<T>(&mut self, question: impl Fn(oneshot::Sender<T>) -> Ask) -> Result<T, Failure> {
        let (tx, mut rx) = oneshot::channel();
        (self.ask)(question(tx));
        let (link, tid, progress, every) = (self.link.clone(), self.tid, self.progress.clone(), self.stall / 4);
        let answer = async move {
            loop {
                match tokio::time::timeout(every, &mut rx).await {
                    Ok(answer) => return answer.map_err(|_| Failure::Lost),
                    Err(_) => link.try_send(Msg::Progress { tid, bytes: progress.bytes() }),
                };
            }
        };
        self.during(answer).await?
    }

    /// Does this, and listens meanwhile. What ends the send ends it.
    async fn during<T>(&mut self, work: impl Future<Output = T>) -> Result<T, Failure> {
        tokio::pin!(work);
        loop {
            let m = tokio::select! {
                biased;
                _ = super::cancelled(&mut self.cancel) => return Err(Failure::CancelledHere),
                done = &mut work => return Ok(done),
                m = tokio::time::timeout(self.stall, self.inbound.recv()) => m,
            };
            if let Some(other) = self.listen(m.ok().flatten())? {
                return Err(unexpected(other));
            }
        }
    }

    /// The next thing the receiver says that isn't how far it is.
    async fn hear(&mut self) -> Result<Msg, Failure> {
        loop {
            let m = tokio::select! {
                biased;
                _ = super::cancelled(&mut self.cancel) => return Err(Failure::CancelledHere),
                m = tokio::time::timeout(self.stall, self.inbound.recv()) => m,
            };
            if let Some(msg) = self.listen(m.ok().flatten())? {
                return Ok(msg);
            }
        }
    }

    /// None: the connection went, or nothing was heard for too long.
    fn listen(&self, m: Option<Inbound>) -> Result<Option<Msg>, Failure> {
        match m {
            None => Err(Failure::Lost),
            // What the receiver has: speed and time left are measured from it.
            Some(Inbound::Msg(Msg::Progress { bytes, .. })) => {
                self.progress.set_acked(bytes);
                Ok(None)
            }
            Some(Inbound::Msg(Msg::Cancel { reason, .. })) => Err(Failure::there(reason)),
            Some(Inbound::Msg(msg)) => Ok(Some(msg)),
            Some(Inbound::Data(_)) => Err(Failure::Protocol("file data from the receiver".into())),
        }
    }

    /// Everything was in place there before the cancel came.
    async fn too_late(&mut self) -> Option<Summary> {
        let said = async {
            while let Some(m) = self.inbound.recv().await {
                match m {
                    Inbound::Msg(Msg::Complete { summary, .. }) => return Some(summary),
                    Inbound::Msg(Msg::Cancel { .. }) => return None,
                    _ => {}
                }
            }
            None
        };
        tokio::time::timeout(LAST_WORD, said).await.ok().flatten()
    }
}

fn unexpected(msg: Msg) -> Failure {
    Failure::Protocol(format!("unexpected while sending: {msg:?}"))
}

async fn pump(
    link: Link,
    tid: TransferId,
    dirs: Vec<crate::proto::DirEntry>,
    mut rx: mpsc::Receiver<ReadItem>,
    progress: Progress,
    faults: Faults,
) -> Result<(), Failure> {
    let lost = |_| Failure::Lost;
    for chunk in dirs.chunks(500) {
        link.send_ordered(Msg::Dirs { tid, entries: chunk.to_vec() }).await.map_err(lost)?;
    }
    let began = Instant::now();
    let mut sent = 0u64;
    while let Some(item) = rx.recv().await {
        match item {
            ReadItem::Start { idx, rel, size, mtime, from, bundle } => {
                progress.set_current(rel.last().map(String::as_str).unwrap_or_default());
                link.send_ordered(Msg::File { tid, idx, path: rel, size, mtime, from, bundle }).await.map_err(lost)?;
            }
            ReadItem::Chunk(bytes) => {
                let n = bytes.len() as u64;
                link.send_data(bytes).await.map_err(lost)?;
                progress.add(n);
                sent += n;
                if let Some(rate) = faults.rate.filter(|r| *r > 0) {
                    let due = Duration::from_secs_f64(sent as f64 / rate as f64);
                    if let Some(wait) = due.checked_sub(began.elapsed()) {
                        tokio::time::sleep(wait).await;
                    }
                }
                if let Some((at, fired)) = &faults.cut_at
                    && progress.bytes() >= *at
                    && !fired.swap(true, Ordering::SeqCst)
                {
                    link.close();
                }
            }
            ReadItem::End { idx, hash } => {
                link.send_ordered(Msg::FileEnd { tid, idx, blake3: B32(hash) }).await.map_err(lost)?;
            }
            ReadItem::Skip { idx, rel, size, reason } => {
                link.send_ordered(Msg::Skip { tid, idx, path: rel, size, reason }).await.map_err(lost)?;
                progress.add(size);
            }
            ReadItem::Checking(bytes) => {
                link.send_ordered(Msg::Progress { tid, bytes }).await.map_err(lost)?;
            }
            ReadItem::Failed(f) => return Err(f),
        }
    }
    Ok(())
}

fn mtime_now(src: &std::path::Path) -> Option<(u64, Option<Mtime>)> {
    let meta = std::fs::metadata(src).ok()?;
    Some((meta.len(), super::plan::mtime_of(&meta)))
}

/// Before a run: is what's left to send still there (Mission 11 §2.7)? Asks
/// the drive only until it finds something that is. One of many that's gone
/// is left out by name while the rest goes on; one of many that changed is
/// sent as it is now. When it's all there was, the person is asked.
/// (`leaves_out`: the receiver understands that the file it holds a part of
/// won't be continued; before Mission 11 it doesn't.)
pub fn look(files: &[PlannedFile], start: &Start, leaves_out: bool) -> Option<Asks> {
    let mut gone: Option<(String, u64)> = None;
    for (idx, f) in files.iter().enumerate().skip(start.file as usize) {
        let name = || f.rel.join("/");
        let half_there = idx as u64 == start.file && start.offset > 0;
        let Ok(meta) = std::fs::metadata(&f.src) else {
            if half_there && !leaves_out {
                return Some(Asks::Gone { name: name(), more: 0 });
            }
            gone = Some(gone.map_or_else(|| (name(), 0), |(first, more)| (first, more + 1)));
            continue;
        };
        let changed = f.bundle.is_none() && (meta.len(), super::plan::mtime_of(&meta)) != (f.size, f.mtime);
        let only = gone.is_none() && idx + 1 == files.len();
        return (half_there && changed && only).then(|| Asks::Changed { name: name() });
    }
    gone.map(|(name, more)| Asks::Gone { name, more })
}

/// Blocking: reads and hashes each file once, in 1 MiB chunks, from `start`.
#[allow(clippy::too_many_arguments)]
fn read_all(
    files: &[PlannedFile],
    start: Start,
    leaves_out: bool,
    here: &str,
    keepalive: Duration,
    hash_rate: Option<u64>,
    notes: &Progress,
    trail: &Trail,
    tx: mpsc::Sender<ReadItem>,
) {
    for (idx, f) in files.iter().enumerate().skip(start.file as usize) {
        let idx = idx as u64;
        let shown = f.rel.join("/");
        // The receiver holds a part of this one, and an older version can't
        // be told that the rest won't come
        let must = idx == start.file && start.offset > 0 && !leaves_out;
        let skip = |reason| ReadItem::Skip { idx, rel: f.rel.clone(), size: f.size, reason };
        // Gone since it was chosen: left out, and the rest go on.
        let Some((size, mtime)) = mtime_now(&f.src) else {
            if must {
                let _ = tx.blocking_send(ReadItem::Failed(Failure::ReadFailed(shown)));
                return;
            }
            if tx.blocking_send(skip(crate::proto::SkipReason::Gone)).is_err() {
                return;
            }
            continue;
        };
        // A bundle: one stream, made as it goes (Mission 08 §1.5).
        if let Some(layout) = f.bundle.as_deref() {
            let from = if idx == start.file { start.offset } else { 0 };
            let item = match bundle_stream(idx, f, layout, from, start.prefix, &tx, notes, here, keepalive, trail) {
                Ok(hash) => ReadItem::End { idx, hash },
                Err(Failure::CancelledHere) => return,
                Err(e) => ReadItem::Failed(e),
            };
            let failed = matches!(item, ReadItem::Failed(_));
            if tx.blocking_send(item).is_err() || failed {
                return;
            }
            continue;
        }
        // Send the file as it is now; say so if it changed since it was chosen.
        // Can't be opened (no permission, locked): the same.
        if !must && let Err(e) = std::fs::File::open(&f.src) {
            tracing::debug!("{shown}: {e}");
            if tx.blocking_send(skip(crate::proto::SkipReason::Unreadable)).is_err() {
                return;
            }
            continue;
        }
        let mut from = if idx == start.file { start.offset } else { 0 };
        // The running check from the last run, if the file is as it was then
        let mark = trail.nearest(idx, from).filter(|_| from > 0);
        let changed = mark.is_none() && (size != f.size || mtime != f.mtime);
        let again = || {
            notes.note(format!(
                "“{shown}” changed on {here} while the transfer was paused, so it was sent again from the start."
            ))
        };
        if changed && from > 0 {
            again();
            from = 0;
        } else if changed {
            tracing::info!("{shown} changed since it was chosen; sending it as it is now");
        }
        let from = from.min(size);
        let result = (|| -> Result<[u8; 32], Failure> {
            let mut file = std::fs::File::open(&f.src).map_err(|e| Failure::ReadFailed(format!("{shown}: {e}")))?;
            let of = stamp_of(&file).ok().map(|s| (f.src.clone(), s));
            let leave = |pos: u64, n: u64, hasher: &blake3::Hasher| {
                if marks_at(pos, n) && of.is_some() {
                    trail.leave(Mark { file: idx, pos, hasher: hasher.clone(), of: of.clone() });
                }
            };
            let changed_while = || Failure::ReadFailed(format!("{shown} changed while sending"));
            // The part the receiver already has: hashed again from the nearest
            // mark, not sent. It must be what the receiver has, or the file
            // starts again.
            let (kept, mut hasher) = mark.map_or_else(|| (0, blake3::Hasher::new()), |m| (m.pos, m.hasher));
            file.seek(SeekFrom::Start(kept)).map_err(|_| changed_while())?;
            let mut buf = vec![0u8; CHUNK];
            let (began, mut posted) = (Instant::now(), Instant::now());
            let mut done = kept;
            while done < from {
                let n = (from - done).min(CHUNK as u64) as usize;
                file.read_exact(&mut buf[..n]).map_err(|_| changed_while())?;
                hasher.update(&buf[..n]);
                done += n as u64;
                leave(done, n as u64, &hasher);
                if let Some(rate) = hash_rate.filter(|r| *r > 0) {
                    let due = Duration::from_secs_f64((done - kept) as f64 / rate as f64);
                    if let Some(wait) = due.checked_sub(began.elapsed()) {
                        std::thread::sleep(wait);
                    }
                }
                if posted.elapsed() >= keepalive {
                    posted = Instant::now();
                    if tx.blocking_send(ReadItem::Checking(done)).is_err() {
                        return Err(Failure::CancelledHere);
                    }
                }
            }
            let mut from = from;
            if from > 0 && start.prefix.is_some_and(|p| hasher.finalize().as_bytes() != &p.0) {
                again();
                from = 0;
                hasher = blake3::Hasher::new();
                file.rewind().map_err(|_| changed_while())?;
            }
            debug_assert_eq!(file.stream_position().ok(), Some(from));
            if tx.blocking_send(ReadItem::Start { idx, rel: f.rel.clone(), size, mtime, from, bundle: false }).is_err()
            {
                return Err(Failure::CancelledHere);
            }
            let mut left = size - from;
            while left > 0 {
                let n = left.min(CHUNK as u64) as usize;
                let mut buf = vec![0u8; n];
                file.read_exact(&mut buf).map_err(|_| changed_while())?;
                hasher.update(&buf);
                left -= n as u64;
                leave(size - left, n as u64, &hasher);
                if tx.blocking_send(ReadItem::Chunk(buf)).is_err() {
                    return Err(Failure::CancelledHere);
                }
            }
            Ok(*hasher.finalize().as_bytes())
        })();
        let item = match result {
            Ok(hash) => ReadItem::End { idx, hash },
            Err(Failure::CancelledHere) => return,
            Err(f) => ReadItem::Failed(f),
        };
        if tx.blocking_send(item).is_err() {
            return;
        }
    }
}

/// What a bundle is reading (a file inside it), as it was when it was opened.
type Reading = Rc<RefCell<Option<(PathBuf, Stamp)>>>;

/// A file inside a bundle, of which only what lands in the stream from `skip`
/// on is wanted: up to there it hands out nothing in particular, without
/// touching the file. (`pos` is where the stream is: what's read next lands there.)
struct Ahead {
    src: PathBuf,
    file: Option<std::fs::File>,
    passed: u64,
    pos: Rc<Cell<u64>>,
    skip: u64,
    reading: Reading,
}

impl Read for Ahead {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let ahead = self.skip.saturating_sub(self.pos.get());
        if ahead > 0 {
            let n = buf.len().min(usize::try_from(ahead).unwrap_or(usize::MAX));
            buf[..n].fill(0);
            self.passed += n as u64;
            return Ok(n);
        }
        if self.file.is_none() {
            let mut file = std::fs::File::open(&self.src)?;
            *self.reading.borrow_mut() = stamp_of(&file).ok().map(|s| (self.src.clone(), s));
            file.seek(SeekFrom::Start(self.passed))?;
            self.file = Some(file);
        }
        self.file.as_mut().map_or(Ok(0), |f| f.read(buf))
    }
}

/// Streams a bundle (Mission 08 §1.5): the first `from` bytes (a resume) are
/// made and hashed again from the nearest mark but not sent; if they don't
/// match what the receiver has, the bundle starts again from the beginning,
/// with a note.
#[allow(clippy::too_many_arguments)]
fn bundle_stream(
    idx: u64,
    f: &PlannedFile,
    layout: &super::bundle::Layout,
    mut from: u64,
    prefix: Option<B32>,
    tx: &mpsc::Sender<ReadItem>,
    notes: &Progress,
    here: &str,
    keepalive: Duration,
    trail: &Trail,
) -> Result<[u8; 32], Failure> {
    let shown = f.rel.join("/");
    let mut mark = trail.nearest(idx, from).filter(|_| from > 0);
    loop {
        let (skip, hasher) = mark.take().map_or_else(|| (0, blake3::Hasher::new()), |m| (m.pos, m.hasher));
        let (pos, reading) = (Rc::new(Cell::new(0)), Reading::default());
        let mut sink = Sink {
            tx,
            idx,
            rel: f.rel.clone(),
            size: layout.size,
            mtime: f.mtime,
            from,
            prefix,
            skip,
            hasher,
            pos: pos.clone(),
            trail,
            reading: reading.clone(),
            buf: Vec::with_capacity(CHUNK),
            started: false,
            posted: Instant::now(),
            keepalive,
            restart: false,
            gone: false,
        };
        let written = super::bundle::write(layout, &mut sink, &mut |src, _| {
            let (pos, reading) = (pos.clone(), reading.clone());
            Ok(Box::new(Ahead { src: src.to_path_buf(), file: None, passed: 0, pos, skip, reading }))
        });
        if sink.gone {
            return Err(Failure::CancelledHere);
        }
        if sink.restart {
            notes.note(format!(
                "“{shown}” changed on {here} while the transfer was paused, so it was sent again from the start."
            ));
            from = 0;
            continue;
        }
        written.map_err(|e| Failure::ReadFailed(format!("{shown}: {e}")))?;
        sink.finish()?;
        if sink.restart {
            from = 0;
            continue;
        }
        if pos.get() != layout.size {
            return Err(Failure::ReadFailed(format!("{shown} changed while sending")));
        }
        return Ok(*sink.hasher.finalize().as_bytes());
    }
}

/// Where a bundle's stream goes: hashed, then sent in `CHUNK`s after `from`.
struct Sink<'a> {
    tx: &'a mpsc::Sender<ReadItem>,
    idx: u64,
    rel: Vec<String>,
    size: u64,
    mtime: Option<Mtime>,
    from: u64,
    prefix: Option<B32>,
    /// `hasher` already has everything before this.
    skip: u64,
    hasher: blake3::Hasher,
    pos: Rc<Cell<u64>>,
    trail: &'a Trail,
    reading: Reading,
    buf: Vec<u8>,
    started: bool,
    posted: Instant,
    keepalive: Duration,
    /// What the receiver has isn't what's here: start again from 0.
    restart: bool,
    /// Nobody's listening any more (cancelled or paused).
    gone: bool,
}

impl Sink<'_> {
    /// `data` is the next of the stream: into the running check.
    fn check(&mut self, data: &[u8]) {
        self.hasher.update(data);
        let pos = self.pos.get() + data.len() as u64;
        self.pos.set(pos);
        if marks_at(pos, data.len() as u64) {
            let of = self.reading.borrow().clone();
            self.trail.leave(Mark { file: self.idx, pos, hasher: self.hasher.clone(), of });
        }
    }

    fn send(&mut self, item: ReadItem) -> std::io::Result<()> {
        if self.tx.blocking_send(item).is_err() {
            self.gone = true;
            return Err(std::io::Error::other("stopped"));
        }
        Ok(())
    }

    fn start(&mut self) -> std::io::Result<()> {
        if self.from > 0 && self.prefix.is_some_and(|p| self.hasher.finalize().as_bytes() != &p.0) {
            self.restart = true;
            return Err(std::io::Error::other("start again"));
        }
        self.started = true;
        let start = ReadItem::Start {
            idx: self.idx,
            rel: self.rel.clone(),
            size: self.size,
            mtime: self.mtime,
            from: self.from,
            bundle: true,
        };
        self.send(start)
    }

    /// The last part, and the start if the whole stream was already there.
    fn finish(&mut self) -> Result<(), Failure> {
        if !self.started && self.start().is_err() {
            return if self.restart { Ok(()) } else { Err(Failure::CancelledHere) };
        }
        if !self.buf.is_empty() {
            let chunk = std::mem::take(&mut self.buf);
            if self.send(ReadItem::Chunk(chunk)).is_err() {
                return Err(Failure::CancelledHere);
            }
        }
        Ok(())
    }
}

impl std::io::Write for Sink<'_> {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        let len = data.len();
        let mut data = data;
        while !data.is_empty() {
            let pos = self.pos.get();
            let upto = |end: u64| usize::try_from(end - pos).unwrap_or(usize::MAX).min(data.len());
            if pos < self.skip {
                let n = upto(self.skip);
                self.pos.set(pos + n as u64);
                data = &data[n..];
                continue;
            }
            if pos < self.from {
                let n = upto(self.from);
                self.check(&data[..n]);
                data = &data[n..];
                if self.posted.elapsed() >= self.keepalive {
                    self.posted = Instant::now();
                    self.send(ReadItem::Checking(self.pos.get()))?;
                }
                continue;
            }
            if !self.started {
                self.start()?;
            }
            let n = (CHUNK - self.buf.len()).min(data.len());
            self.check(&data[..n]);
            self.buf.extend_from_slice(&data[..n]);
            data = &data[n..];
            if self.buf.len() == CHUNK {
                let chunk = std::mem::replace(&mut self.buf, Vec::with_capacity(CHUNK));
                self.send(ReadItem::Chunk(chunk))?;
            }
        }
        Ok(len)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::transfer::bundle;

    /// Everything the reader sent, from `start`: the bytes of each file, and its hash.
    fn sent(
        files: &[PlannedFile],
        start: Start,
        trail: &Trail,
        rate: Option<u64>,
    ) -> (Vec<u8>, Vec<[u8; 32]>, Vec<String>) {
        let (tx, mut rx) = mpsc::channel(8);
        let (files, trail, notes) = (files.to_vec(), trail.clone(), Progress::default());
        let said = notes.clone();
        let reader = std::thread::spawn(move || {
            read_all(&files, start, true, "this Mac", Duration::from_secs(9), rate, &notes, &trail, tx)
        });
        let (mut bytes, mut hashes) = (Vec::new(), Vec::new());
        while let Some(item) = rx.blocking_recv() {
            match item {
                ReadItem::Chunk(b) => bytes.extend(b),
                ReadItem::End { hash, .. } => hashes.push(hash),
                ReadItem::Failed(f) => panic!("{f:?}"),
                _ => {}
            }
        }
        reader.join().unwrap();
        (bytes, hashes, said.take_notes())
    }

    fn noise(len: usize, seed: u32) -> Vec<u8> {
        let mut x = seed | 1;
        (0..len)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 17;
                x ^= x << 5;
                x as u8
            })
            .collect()
    }

    fn planned(src: &Path) -> PlannedFile {
        let meta = std::fs::metadata(src).unwrap();
        PlannedFile {
            src: src.to_path_buf(),
            rel: vec![src.file_name().unwrap().to_string_lossy().into_owned()],
            size: meta.len(),
            mtime: crate::transfer::plan::mtime_of(&meta),
            bundle: None,
        }
    }

    fn at(data: &[u8], offset: usize) -> Start {
        Start { dirs: 0, file: 0, offset: offset as u64, prefix: Some(B32(*blake3::hash(&data[..offset]).as_bytes())) }
    }

    /// So slow that reading more than the last few megabytes again would show.
    const CRAWL: Option<u64> = Some(40_000_000);

    #[test]
    fn after_a_drop_at_most_the_last_eight_megabytes_are_read_again() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("video.mov");
        let data = noise(48 << 20, 5);
        std::fs::write(&src, &data).unwrap();
        let (files, trail) = ([planned(&src)], Trail::default());
        let (all, whole, _) = sent(&files, Start::default(), &trail, None);
        assert!(all == data && whole == [*blake3::hash(&data).as_bytes()]);

        for offset in [(47 << 20) + 12_345, 40 << 20, (8 << 20) - 1, 1] {
            let began = Instant::now();
            let (rest, hash, notes) = sent(&files, at(&data, offset), &trail, CRAWL);
            assert!(rest == data[offset..] && hash == whole && notes.is_empty(), "from {offset}: {notes:?}");
            assert!(began.elapsed() < Duration::from_millis(600), "from {offset}: took {:?}", began.elapsed());
        }
        // Without them (the app restarted) it reads everything: 1.2 s here
        let began = Instant::now();
        let (rest, hash, _) = sent(&files, at(&data, 47 << 20), &Trail::default(), CRAWL);
        assert!(rest == data[47 << 20..] && hash == whole);
        assert!(began.elapsed() > Duration::from_secs(1), "{:?}", began.elapsed());
    }

    #[test]
    fn a_file_changed_since_is_sent_again_from_the_start() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("report.pdf");
        let mut data = noise(20 << 20, 6);
        std::fs::write(&src, &data).unwrap();
        let (files, trail) = ([planned(&src)], Trail::default());
        sent(&files, Start::default(), &trail, None);
        let start = at(&data, 17 << 20);
        // The same size, and the date put back: only its first bytes differ
        let date = std::fs::metadata(&src).unwrap().modified().unwrap();
        std::thread::sleep(Duration::from_millis(30));
        data[1000] ^= 0xff;
        std::fs::write(&src, &data).unwrap();
        std::fs::File::options()
            .write(true)
            .open(&src)
            .unwrap()
            .set_times(std::fs::FileTimes::new().set_modified(date))
            .unwrap();
        let (again, hash, notes) = sent(&files, start, &trail, None);
        assert!(again == data && hash == [*blake3::hash(&data).as_bytes()]);
        assert!(notes[0].contains("report.pdf") && notes[0].contains("changed"), "{notes:?}");
    }

    #[test]
    fn a_bundle_goes_on_from_anywhere_without_reading_what_was_sent() {
        let dir = tempfile::tempdir().unwrap();
        let app = dir.path().join("Tiny.app");
        std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        for (i, (name, len)) in [
            ("Contents/Info.plist", 700),
            ("Contents/MacOS/tiny", 21 << 20),
            ("Contents/a file with a name so long that it needs an entry of its own in front of it, over a hundred.txt", 90),
            ("Contents/empty", 0),
            ("Contents/z.bin", 12 << 20),
        ]
        .into_iter()
        .enumerate()
        {
            std::fs::write(app.join(name), noise(len, 40 + i as u32)).unwrap();
        }
        let (layout, _) = bundle::layout(&app, &["Tiny.app".into()]).unwrap();
        let stream = bundle::stream(&layout).unwrap();
        let file = PlannedFile { size: layout.size, bundle: Some(Box::new(layout)), ..planned(&app) };
        let (files, trail) = ([file], Trail::default());
        let (all, whole, _) = sent(&files, Start::default(), &trail, None);
        assert!(all == stream && whole == [*blake3::hash(&stream).as_bytes()]);

        // What was sent isn't read again: the first file can even be gone…
        let first = app.join("Contents/Info.plist");
        let kept = std::fs::read(&first).unwrap();
        std::fs::remove_file(&first).unwrap();
        for offset in [stream.len() - 5, 30 << 20, (22 << 20) + 77, (21 << 20) + 3000] {
            let (rest, hash, notes) = sent(&files, at(&stream, offset), &trail, None);
            assert!(rest == stream[offset..] && hash == whole && notes.is_empty(), "from {offset}: {notes:?}");
        }
        std::fs::write(&first, kept).unwrap();
        // …but one that was being sent and changed meanwhile starts it again
        let half = app.join("Contents/MacOS/tiny");
        std::fs::write(&half, noise(21 << 20, 99)).unwrap();
        let (again, hash, notes) = sent(&files, at(&stream, 19 << 20), &trail, None);
        assert!(again == bundle::stream(files[0].bundle.as_ref().unwrap()).unwrap() && hash != whole);
        assert!(notes[0].contains("changed"), "{notes:?}");
    }
}
