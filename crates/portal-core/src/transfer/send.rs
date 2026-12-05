//! Sender pipeline: a reader thread hashes files 1 MiB at a time; a pump
//! task streams them; the control loop watches for cancel, progress reports
//! and the receiver's final report.
//!
//! A resumed transfer starts at the folder entry, file and byte the receiver
//! asked for. The skipped part of that file is read and hashed again (never
//! sent), so the receiver still checks the whole file; if the file changed
//! since it was chosen, it's sent again from the start, with a note.

use std::io::{Read, Seek};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use tokio::sync::{mpsc, watch};

use super::plan::{Planned, PlannedFile};
use super::{CHUNK, Failure, Progress};
use crate::net::link::{Inbound, Link};
use crate::proto::{B32, CancelReason, Msg, Mtime, Summary};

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
    pub planned: Planned,
    pub start: Start,
    pub inbound: mpsc::Receiver<Inbound>,
    pub cancel: watch::Receiver<bool>,
    pub progress: Progress,
    /// "this Mac" / "this PC", for notes.
    pub here: &'static str,
    pub faults: Faults,
    /// Hearing nothing from the receiver for this long pauses the transfer.
    pub stall: Duration,
}

pub async fn run(ctx: SendCtx) -> Result<Summary, Failure> {
    let SendCtx { link, planned, start, mut inbound, mut cancel, progress, here, faults, stall } = ctx;
    let tid = planned.offer.tid;

    let (tx, rx) = mpsc::channel::<ReadItem>(8);
    let notes = progress.clone();
    let (hash_rate, keepalive) = (faults.hash_rate, stall / 4);
    std::thread::spawn(move || read_all(planned.files, start, here, keepalive, hash_rate, &notes, tx));

    let pump_link = link.clone();
    let pump_progress = progress.clone();
    let dirs: Vec<_> = planned.dirs.into_iter().skip(start.dirs as usize).collect();
    let mut pump = tokio::spawn(async move { pump(pump_link, tid, dirs, rx, pump_progress, faults).await });
    let mut pumped = false;

    loop {
        tokio::select! {
            biased;
            _ = super::cancelled(&mut cancel) => {
                // Nothing still queued may follow the cancel.
                pump.abort();
                link.discard_queued();
                let _ = link.send(Msg::Cancel { tid, reason: CancelReason::User }).await;
                return Err(Failure::CancelledHere);
            }
            r = &mut pump, if !pumped => {
                pumped = true;
                match r {
                    Ok(Ok(())) => {}
                    Ok(Err(f)) => {
                        if f != Failure::Lost {
                            link.discard_queued();
                            let reason = CancelReason::Error { code: f.code().into(), msg: f.detail() };
                            let _ = link.send(Msg::Cancel { tid, reason }).await;
                        }
                        return Err(f);
                    }
                    Err(_) => return Err(Failure::Lost),
                }
            }
            m = tokio::time::timeout(stall, inbound.recv()) => match m {
                Err(_) | Ok(None) => {
                    // Paused (the link went, or a person pressed Pause):
                    // nothing still queued may go out after it
                    pump.abort();
                    link.discard_queued();
                    return Err(Failure::Lost);
                }
                // What the receiver has: speed and time left are measured from it.
                Ok(Some(Inbound::Msg(Msg::Progress { bytes, .. }))) => progress.set_acked(bytes),
                Ok(Some(Inbound::Msg(Msg::Complete { summary, .. }))) if pumped => return Ok(summary),
                Ok(Some(Inbound::Msg(Msg::Cancel { reason, .. }))) => {
                    pump.abort();
                    link.discard_queued();
                    return Err(match reason {
                        CancelReason::User => Failure::CancelledThere { code: None, msg: String::new() },
                        CancelReason::Error { code, msg } => Failure::CancelledThere { code: Some(code), msg },
                    });
                }
                Ok(Some(other)) => {
                    pump.abort();
                    link.discard_queued();
                    return Err(Failure::Protocol(format!("unexpected while sending: {other:?}")));
                }
            },
        }
    }
}

async fn pump(
    link: Link,
    tid: u64,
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
                progress.files_done.fetch_add(1, Ordering::Relaxed);
            }
            ReadItem::Skip { idx, rel, size, reason } => {
                link.send_ordered(Msg::Skip { tid, idx, path: rel, size, reason }).await.map_err(lost)?;
                progress.add(size);
                progress.files_done.fetch_add(1, Ordering::Relaxed);
            }
            ReadItem::Checking(bytes) => {
                link.send_ordered(Msg::Progress { tid, bytes }).await.map_err(lost)?;
            }
            ReadItem::Failed(f) => return Err(f),
        }
    }
    link.send_ordered(Msg::Done { tid }).await.map_err(lost)
}

fn mtime_now(src: &std::path::Path) -> Option<(u64, Option<Mtime>)> {
    let meta = std::fs::metadata(src).ok()?;
    Some((meta.len(), super::plan::mtime_of(&meta)))
}

/// Blocking: reads and hashes each file once, in 1 MiB chunks, from `start`.
fn read_all(
    files: Vec<PlannedFile>,
    start: Start,
    here: &str,
    keepalive: Duration,
    hash_rate: Option<u64>,
    notes: &Progress,
    tx: mpsc::Sender<ReadItem>,
) {
    for (idx, f) in files.into_iter().enumerate().skip(start.file as usize) {
        let idx = idx as u64;
        let shown = f.rel.join("/");
        // A bundle: one stream, made as it goes (Mission 08 §1.5).
        if let Some(layout) = f.bundle.as_deref() {
            let from = if idx == start.file { start.offset } else { 0 };
            let item = match bundle_stream(idx, &f, layout, from, start.prefix, &tx, notes, here, keepalive) {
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
        // Gone since it was chosen: left out, and the rest go on.
        let (size, mtime) = match mtime_now(&f.src) {
            Some(now) => now,
            None if idx == start.file && start.offset > 0 => {
                let _ = tx.blocking_send(ReadItem::Failed(Failure::ReadFailed(shown)));
                return;
            }
            None => {
                let skip =
                    ReadItem::Skip { idx, rel: f.rel.clone(), size: f.size, reason: crate::proto::SkipReason::Gone };
                if tx.blocking_send(skip).is_err() {
                    return;
                }
                continue;
            }
        };
        // Can't be opened (no permission, locked): the same (not for the file
        // a resume continues: the receiver holds part of it).
        if !(idx == start.file && start.offset > 0)
            && let Err(e) = std::fs::File::open(&f.src)
        {
            tracing::debug!("{shown}: {e}");
            let skip =
                ReadItem::Skip { idx, rel: f.rel.clone(), size: f.size, reason: crate::proto::SkipReason::Unreadable };
            if tx.blocking_send(skip).is_err() {
                return;
            }
            continue;
        }
        let changed = size != f.size || mtime != f.mtime;
        let mut from = if idx == start.file { start.offset } else { 0 };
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
            let changed_while = || Failure::ReadFailed(format!("{shown} changed while sending"));
            // The part the receiver already has: hashed again, not sent. It
            // must be what the receiver has, or the file starts again.
            let mut hasher = blake3::Hasher::new();
            let mut buf = vec![0u8; CHUNK];
            let (began, mut posted) = (Instant::now(), Instant::now());
            let mut done = 0u64;
            while done < from {
                let n = (from - done).min(CHUNK as u64) as usize;
                file.read_exact(&mut buf[..n]).map_err(|_| changed_while())?;
                hasher.update(&buf[..n]);
                done += n as u64;
                if let Some(rate) = hash_rate.filter(|r| *r > 0) {
                    let due = Duration::from_secs_f64(done as f64 / rate as f64);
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

/// Streams a bundle (Mission 08 §1.5): the first `from` bytes (a resume) are
/// made and hashed again but not sent; if they don't match what the
/// receiver has, the bundle starts again from the beginning, with a note.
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
) -> Result<[u8; 32], Failure> {
    let shown = f.rel.join("/");
    loop {
        let mut sink = Sink {
            tx,
            idx,
            rel: f.rel.clone(),
            size: layout.size,
            mtime: f.mtime,
            from,
            prefix,
            hasher: blake3::Hasher::new(),
            pos: 0,
            buf: Vec::with_capacity(CHUNK),
            started: false,
            posted: Instant::now(),
            keepalive,
            restart: false,
            gone: false,
        };
        let written = super::bundle::write(layout, &mut sink, &mut |src, _| Ok(Box::new(std::fs::File::open(src)?)));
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
        if sink.pos != layout.size {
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
    hasher: blake3::Hasher,
    pos: u64,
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
            if self.pos < self.from {
                let n = ((self.from - self.pos) as usize).min(data.len());
                self.hasher.update(&data[..n]);
                self.pos += n as u64;
                data = &data[n..];
                if self.posted.elapsed() >= self.keepalive {
                    self.posted = Instant::now();
                    self.send(ReadItem::Checking(self.pos))?;
                }
                continue;
            }
            if !self.started {
                self.start()?;
            }
            let n = (CHUNK - self.buf.len()).min(data.len());
            self.hasher.update(&data[..n]);
            self.buf.extend_from_slice(&data[..n]);
            self.pos += n as u64;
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
