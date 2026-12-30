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
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use portal_sys::fs::{Stamp, stamp, stamp_of};
use tokio::sync::{mpsc, oneshot, watch};

use super::cloud::{Cloud, Coming, Fetched, Fetching};
use super::plan::{Before, Behind, Planned, PlannedFile};
use super::{CHUNK, Failure, Progress, left_out};
use crate::events::Asks;
use crate::net::link::{Inbound, Link};
use crate::proto::{B32, CancelReason, CloudPlace, Msg, Mtime, NotSent, SkipNote, SkipReason, Summary, TransferId};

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
        changing: bool,
    },
    /// Couldn't be read when its turn came: left out (Mission 08 §1.3).
    Skip {
        idx: u64,
        rel: Vec<String>,
        size: u64,
        reason: SkipReason,
        why: Behind,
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
pub struct Trail(Arc<Mutex<Kept>>);

#[derive(Default)]
struct Kept {
    marks: VecDeque<Mark>,
    /// The bundle that's going, as it was listed when it began: only with that
    /// list is what follows the rest of what went before.
    bundle: Option<(u64, Arc<super::bundle::Layout>)>,
}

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
    fn kept(&self) -> std::sync::MutexGuard<'_, Kept> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn leave(&self, mark: Mark) {
        let marks = &mut self.kept().marks;
        if marks.len() == MARKS {
            marks.pop_front();
        }
        marks.push_back(mark);
    }

    /// This bundle goes from its start, listed like this.
    fn begins(&self, file: u64, layout: Arc<super::bundle::Layout>) {
        let mut kept = self.kept();
        kept.marks.retain(|m| m.file != file);
        kept.bundle = Some((file, layout));
    }

    fn layout(&self, file: u64) -> Option<Arc<super::bundle::Layout>> {
        self.kept().bundle.as_ref().filter(|(of, _)| *of == file).map(|(_, layout)| layout.clone())
    }

    /// The last mark at or before `offset` in `file` that still counts.
    fn nearest(&self, file: u64, offset: u64) -> Option<Mark> {
        let kept = self.kept();
        let mut seen: Option<(&(PathBuf, Stamp), bool)> = None;
        kept.marks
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
    /// So many bytes the receiver had when this run began.
    pub had: u64,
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
    /// Files joined it on an earlier run: the receiver hears so first. (What there was before the last of them.)
    pub joined: Option<Before>,
    pub ask: AskCore,
    /// Files that are only in the cloud are asked for here, and what this transfer waits for of them: a run
    /// that goes on after a drop finds it as it was (Mission 12 §36).
    pub cloud: Cloud,
    pub coming: Waiting,
    /// (`cloud::PATIENCE`)
    pub patience: Duration,
    pub off: Off,
}

/// Of one transfer, for all its runs.
pub type Waiting = Arc<Mutex<Option<Waits>>>;

/// What somebody took off a send again when it had joined it already (Mission 12 §17). Asked where a file begins,
/// while it's read and where it ends, so that whoever takes one off knows whether it still counted. What's out
/// already, but isn't there yet or isn't in place, is left out by the receiver, thing by thing.
#[derive(Clone, Default)]
pub struct Off(Arc<Mutex<OffNow>>);

#[derive(Default)]
struct OffNow {
    files: std::collections::HashSet<u64>,
    /// So many files, from the first, are out to their end.
    out: u64,
    /// The things that the receiver leaves out, by name…
    things: std::collections::BTreeSet<String>,
    /// …which it can't any more: the sender has said that this is all, or it's being put in place.
    over: bool,
}

impl Off {
    fn now(&self) -> std::sync::MutexGuard<'_, OffNow> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// False: too late, it's out.
    pub fn add(&self, idx: u64) -> bool {
        let mut now = self.now();
        let in_time = idx >= now.out;
        if in_time {
            now.files.insert(idx);
        }
        in_time
    }

    /// The same for a thing that's out: the receiver leaves it out. False: too late for that, too.
    pub fn thing(&self, name: &str) -> bool {
        let mut now = self.now();
        if !now.over {
            now.things.insert(name.to_owned());
        }
        !now.over
    }

    pub fn things(&self) -> Vec<String> {
        self.now().things.iter().cloned().collect()
    }

    /// These are all.
    pub fn over(&self) -> Vec<String> {
        self.now().over = true;
        self.things()
    }

    /// A run begins here, or could.
    pub fn begins(&self, from: u64) {
        let mut now = self.now();
        (now.out, now.over) = (from, false);
    }

    /// The files from there on are others now.
    pub fn keep_below(&self, idx: u64) {
        self.now().files.retain(|i| *i < idx);
    }

    fn has(&self, idx: u64) -> bool {
        self.now().files.contains(&idx)
    }

    /// It has been read to its end. False: it was taken off meanwhile.
    fn ends(&self, idx: u64) -> bool {
        let mut now = self.now();
        let goes = !now.files.contains(&idx);
        now.out = idx + 1;
        goes
    }
}

/// What a run asks the core, where everything it had is out (Mission 11 §3.2).
pub enum Ask {
    /// Have files joined meanwhile?
    More(oneshot::Sender<More>),
    /// The receiver can't take the ones that joined last: the plan without them.
    NotTaken(oneshot::Sender<Arc<Planned>>),
    /// These came from the cloud, and have this date now; these didn't, and stay behind: the plan with that.
    Fetched(Arrivals, oneshot::Sender<Arc<Planned>>),
}

pub enum More {
    /// Yes: the plan as it is from here on.
    These(Arc<Planned>),
    /// Nothing was added so far.
    None,
    /// Nothing can be: what was goes on its own after this.
    Never,
}

/// By their place in the plan.
#[derive(Clone, Debug, Default)]
pub struct Arrivals {
    pub here: Vec<(usize, Option<Mtime>)>,
    pub behind: Vec<(usize, Behind)>,
}

/// While files come from the cloud no byte moves: the other side hears this often that this one is still
/// there, and how far it is…
const SAYS_SO: Duration = Duration::from_secs(2);
/// …and this side looks this often.
const LOOKS: Duration = Duration::from_millis(100);

/// Everything is out: the other side is asked this often how much of it is there.
const AT_THE_END: Duration = Duration::from_millis(25);
/// …and when no more of it has come there for so long, it hears that this was all. (A drive that's busy, or was
/// asleep, stands still for some seconds: what's added then still belongs to it.)
const STANDS_STILL: Duration = Duration::from_secs(10);

pub type AskCore = Box<dyn Fn(Ask) + Send + Sync>;

/// Cancelled when everything was out already: whether that came in time only
/// the receiver knows, and it says so within this. (A version before Mission 11
/// only speaks when it was too late.)
const LAST_WORD: Duration = Duration::from_secs(2);

pub async fn run(ctx: SendCtx) -> Result<Summary, Failure> {
    let SendCtx { link, planned, start, inbound, cancel, progress, here, faults, stall, trail, joined, ask, .. } = ctx;
    let (cloud, coming, off, patience) = (ctx.cloud, ctx.coming, ctx.off, ctx.patience);
    off.begins(start.file);
    if link.info().can_take_off {
        // (also after a restart: what was out by then)
        let out = planned.files.iter().take(start.file as usize);
        let taken = out.filter(|f| f.behind.is_some_and(|b| b.why == Some(NotSent::TakenOff)));
        taken.filter_map(|f| f.rel.first()).for_each(|thing| _ = off.thing(thing));
    }
    let tid = planned.offer.tid;
    let out = Out { progress: progress.clone(), bytes: Arc::new(AtomicU64::new(ctx.had)) };
    let mut run = Run {
        link: link.clone(),
        tid,
        inbound,
        cancel,
        progress,
        out,
        stall,
        ask,
        cloud,
        coming,
        patience,
        off,
        all_out: false,
    };
    let sent = run.send(planned, start, joined, |p, s| (p, s, here, faults.clone(), trail.clone())).await;
    // (after a drop it goes on, and finds what it waits for where it was)
    if !matches!(sent, Err(Failure::Lost | Failure::Unknown)) {
        run.waits_for(None);
    }
    let Err(why) = &sent else { return sent };
    // Nothing still queued may go out after it
    link.discard_queued();
    let reason = match why {
        // (paused: the link went, or a person pressed Pause; or this side asks its person)
        Failure::Lost | Failure::Unknown | Failure::CancelledThere { .. } | Failure::NotHere(_) => return sent,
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
    out: Out,
    stall: Duration,
    ask: AskCore,
    cloud: Cloud,
    coming: Waiting,
    patience: Duration,
    off: Off,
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
        mut joined: Option<Before>,
        leg: impl Fn(Arc<Planned>, Start) -> Leg,
    ) -> Result<Summary, Failure> {
        let (tid, link) = (self.tid, self.link.clone());
        let mut grown = joined.is_some();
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
            // After a drop some of what was there before those joined can still be missing: that goes first, and waits
            // for nothing that has joined it
            if let Some(at) = joined.take().filter(|at| start.file < at.files as u64) {
                let (own, dirs) = (Arc::new(planned.without_the_last(at)), start.dirs.max(at.dirs as u64));
                self.leg(leg(own, start)).await?;
                start = Start { dirs, file: at.files as u64, ..Default::default() };
            }
            planned = self.fetch_first(planned, &start, grown).await?;
            self.leg(leg(planned.clone(), start)).await?;
            let Some(more) = self.more().await? else { break };
            let end = planned.size();
            start = Start { dirs: end.dirs as u64, file: end.files as u64, ..Default::default() };
            (planned, grown) = (more, true);
        }
        self.all_out = true;
        for thing in self.off.over() {
            let (path, reason, why) = (vec![thing], SkipReason::Unreadable, Some(NotSent::TakenOff));
            let skip = Msg::Skip { tid, idx: 0, path, size: 0, reason, why, cloud: None };
            self.during(link.send_ordered(skip)).await?.map_err(|_| Failure::Lost)?;
        }
        self.during(link.send_ordered(Msg::Done { tid })).await?.map_err(|_| Failure::Lost)?;
        match self.hear().await? {
            Msg::Complete { summary, .. } => Ok(summary),
            other => Err(unexpected(other)),
        }
    }

    /// What joined it. Everything it had is out, but that doesn't mean that it's there: up to 20 MB can still lie in
    /// this connection's own queue and in both systems' (Mission 12: a file that was added a second into a send of
    /// seven went on its own, and Cancel no longer covered it). So as long as much of it is on its way, something
    /// can still be added.
    async fn more(&mut self) -> Result<Option<Arc<Planned>>, Failure> {
        let (mut there, mut since) = (self.progress.acked(), Instant::now());
        loop {
            match self.core(Ask::More).await? {
                More::These(planned) => return Ok(Some(planned)),
                More::Never => return Ok(None),
                More::None if self.out.bytes().saturating_sub(self.progress.acked()) <= CHUNK as u64 => {
                    return Ok(None);
                }
                More::None => {}
            }
            // (asked for, the other side says how far it is; otherwise it would only when there's more)
            self.link.try_send(Msg::Progress { tid: self.tid, bytes: self.progress.bytes() });
            self.during(tokio::time::sleep(AT_THE_END)).await?;
            if self.progress.acked() != there {
                (there, since) = (self.progress.acked(), Instant::now());
            } else if since.elapsed() >= STANDS_STILL.min(self.stall) {
                return Ok(None); // (nothing more comes there: it hears that this was all)
            }
        }
    }

    /// (What's new is there before what was goes: a file that both wait for is never let go of.)
    fn waits_for(&self, waits: Option<Waits>) {
        *self.coming.lock().unwrap_or_else(|e| e.into_inner()) = waits;
    }

    /// What's only in the cloud is fetched first, all of it (Mission 12 §36), and here's the plan with that. No
    /// byte moves meanwhile, and both sides know why. Cancel, Pause and a lost connection are heard at once.
    async fn fetch_first(
        &mut self,
        planned: Arc<Planned>,
        start: &Start,
        grown: bool,
    ) -> Result<Arc<Planned>, Failure> {
        let from = start.file as usize;
        // Files that joined a send whose own are out already
        let added = grown || from > 0;
        // (after a drop: the same list, so that it goes on counting where it was, and what it has said still holds)
        let of = |w: &Waits| (w.needs.clone(), (w.silent.clone(), w.enough));
        let (before, said) = self.coming.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(of).unzip();
        let (silent, enough) = said.unwrap_or_default();
        let (cloud, list) = (self.cloud.clone(), planned.clone());
        let look = move || {
            let needs = before.unwrap_or_else(|| Arc::new(needs(&cloud, &list, from)));
            let left = || needs.iter().filter(|n| cloud.has(&n.src));
            let bytes: u64 = left().map(|n| n.size).sum();
            let room = left().next().and_then(|n| cloud.room(&n.src)).is_none_or(|room| room >= bytes);
            // (without room for the rest: what has come by now is here all the same)
            let fetching = if room {
                Ok(cloud.ask(needs.iter().map(|n| n.src.clone())))
            } else {
                let no_room = Fetched::Not(Some(NotSent::CloudNoRoom));
                Err(needs.iter().map(|n| if cloud.has(&n.src) { no_room } else { Fetched::Here }).collect())
            };
            (needs, fetching)
        };
        let work = tokio::task::spawn_blocking(look);
        let (needs, fetching) = self.during(work).await?.map_err(|_| Failure::Lost)?;
        let Some(first) = needs.first() else {
            self.progress.set_coming(None);
            return Ok(planned);
        };
        let place = left_out::cloud_of(&first.src);
        let goes = planned.files.iter().skip(from).filter(|f| f.behind.is_none()).count();
        let (came, enough) = match fetching {
            Ok(fetching) => {
                self.waits_for(Some(Waits { needs: needs.clone(), fetching, silent, enough }));
                let (link, tid, progress) = (self.link.clone(), self.tid, self.progress.clone());
                let every = SAYS_SO.min(self.stall / 4);
                let what = Wanted { place, added, goes, patience: self.patience };
                let all = wait(link, tid, progress, self.coming.clone(), self.off.clone(), what, every);
                self.during(all).await?
            }
            Err(as_it_is) => (as_it_is, false),
        };
        let mut arrivals = Arrivals::default();
        for (n, f) in needs.iter().zip(came) {
            match f {
                Fetched::Not(why) => {
                    let cloud = Some(left_out::cloud_of(&n.src));
                    arrivals.behind.push((n.at, Behind { why, cloud }));
                }
                _ => arrivals.here.push((n.at, None)),
            }
        }
        // (of a bundle one is enough)
        arrivals.behind.dedup_by_key(|(at, _)| *at);
        // Their dates as they are now: that they came from the cloud is no change
        let list = planned.clone();
        let work = tokio::task::spawn_blocking(move || {
            for (at, date) in &mut arrivals.here {
                let meta = list.files.get(*at).and_then(|f| std::fs::metadata(&f.src).ok());
                *date = meta.and_then(|m| super::plan::mtime_of(&m));
            }
            arrivals
        });
        let mut arrivals = self.during(work).await?.map_err(|_| Failure::Lost)?;
        // The person here decides about what didn't come, unless there's nothing to decide: none of it can go, or they
        // have (Send the rest, while it was waited for). And
        // what was added holds up nothing that has gone already: it's named at the end.
        let asks = !added && !enough && !arrivals.behind.is_empty() && goes > arrivals.behind.len();
        let not_here = if asks { std::mem::take(&mut arrivals.behind) } else { Vec::new() };
        let planned = self.core(|reply| Ask::Fetched(arrivals.clone(), reply)).await?;
        self.progress.set_coming(None);
        self.waits_for(None);
        if asks { Err(Failure::NotHere(not_here)) } else { Ok(planned) }
    }

    /// Everything that's in the plan, from `start` on.
    async fn leg(&mut self, (planned, start, here, faults, trail): Leg) -> Result<(), Failure> {
        let (tid, link) = (self.tid, self.link.clone());
        let (tx, rx) = mpsc::channel::<ReadItem>(8);
        let (notes, hash_rate, keepalive) = (self.progress.clone(), faults.hash_rate, self.stall / 4);
        let (cloud, off) = (self.cloud.clone(), self.off.clone());
        let (list, info) = (planned.clone(), link.info());
        let knows = Knows { left_out: info.can_move, again: info.can_grow };
        std::thread::spawn(move || {
            let reader = Reader {
                knows,
                here,
                keepalive,
                hash_rate,
                cloud: &cloud,
                off: &off,
                notes: &notes,
                trail: &trail,
                tx,
            };
            reader.all(&list.files, start)
        });
        let dirs: Vec<_> = planned.dirs.iter().skip(start.dirs as usize).cloned().collect();
        let had = Some((start.file, start.offset)).filter(|(_, bytes)| *bytes > 0);
        self.during(pump(link, tid, dirs, rx, self.out.clone(), faults, had)).await?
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

/// A file that has to be read for one in the plan, and is only in the cloud.
struct Need {
    at: usize,
    src: PathBuf,
    size: u64,
}

/// What a transfer has asked the cloud for: it's still there when a run goes on after a drop.
pub struct Waits {
    needs: Arc<Vec<Need>>,
    fetching: Fetching,
    /// These didn't answer for a long time (by their place in the list), and still don't.
    silent: Vec<usize>,
    /// The person here has pressed Send the rest: what isn't here by now stays behind.
    enough: bool,
}

/// Send the rest, while the others are still waited for.
pub fn enough(waiting: &Waiting) {
    if let Some(w) = waiting.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        w.enough = true;
    }
}

fn needs(cloud: &Cloud, planned: &Planned, from: usize) -> Vec<Need> {
    let files = planned.files.iter().enumerate().skip(from).filter(|(_, f)| f.behind.is_none());
    let all = files.flat_map(|(at, f)| f.sources().map(move |(src, size)| (at, src, size)));
    all.filter(|(_, src, _)| cloud.has(src)).map(|(at, src, size)| Need { at, src: src.to_owned(), size }).collect()
}

/// What a send waits for, as both sides are told.
#[derive(Clone, Copy)]
struct Wanted {
    place: CloudPlace,
    added: bool,
    /// So many files are to go, with those that are here.
    goes: usize,
    patience: Duration,
}

/// Waits until each of them is here or won't come, and tells both sides how far they are, `every` so often. Or until
/// somebody has had enough (true): what still comes stays behind. Nothing is given up by itself.
async fn wait(
    link: Link,
    tid: TransferId,
    progress: Progress,
    waiting: Waiting,
    off: Off,
    what: Wanted,
    every: Duration,
) -> (Vec<Fetched>, bool) {
    let mut said: Option<Instant> = None;
    // How far they were when one more came, or more of one
    let (mut far, mut since) = ((0, 0), Instant::now());
    loop {
        let (now, all, over, enough) = {
            let mut waiting = waiting.lock().unwrap_or_else(|e| e.into_inner());
            let Some(Waits { needs, fetching, silent, enough }) = waiting.as_mut() else { return (Vec::new(), false) };
            let mut all: Vec<Fetched> = fetching.look().collect();
            let mut now = so_far(needs, &all, what);
            let settled = all.iter().filter(|f| !matches!(f, Fetched::Comes(_))).count();
            if (settled, now.bytes) != far {
                (far, since) = ((settled, now.bytes), Instant::now());
            } else if since.elapsed() >= what.patience {
                since = Instant::now();
                *silent = fetching.more();
            }
            // (nobody waits for one that was taken off meanwhile)
            let comes = |f: &Fetched, n: &Need| matches!(f, Fetched::Comes(_)) && !off.has(n.at as u64);
            // It takes long until these have come or been left, however many others come meanwhile
            silent.retain(|i| comes(&all[*i], &needs[*i]));
            now.slow = !silent.is_empty();
            if *enough {
                let silent = Fetched::Not(Some(NotSent::CloudSilent));
                all.iter_mut().filter(|f| matches!(f, Fetched::Comes(_))).for_each(|f| *f = silent);
            }
            let over = !all.iter().zip(&**needs).any(|(f, n)| comes(f, n));
            (now, all, over, *enough)
        };
        progress.set_coming(Some(now));
        if over || said.is_none_or(|at| at.elapsed() >= every) {
            said = Some(Instant::now());
            if link.info().can_cloud {
                let Coming { place, added, files, of, bytes, total, .. } = now;
                link.try_send(Msg::FromCloud { tid, on: !over, place, files, of, bytes, total, asks: false, added });
            }
            // (a sign of life for the run over there, which answers it; an older version hears nothing else)
            link.try_send(Msg::Progress { tid, bytes: progress.bytes() });
        }
        if over {
            return (all, enough);
        }
        tokio::time::sleep(LOOKS).await;
    }
}

fn so_far(needs: &[Need], all: &[Fetched], what: Wanted) -> Coming {
    let (of, total) = (needs.len() as u64, needs.iter().map(|n| n.size).sum());
    let Wanted { place, added, goes, .. } = what;
    let mut now = Coming { place, files: 0, of, bytes: 0, total, added, slow: false, rest: 0 };
    // (of a bundle several files can be needed)
    let mut not_yet: Vec<usize> = Vec::new();
    for (n, f) in needs.iter().zip(all) {
        now.bytes += match f {
            Fetched::Here => n.size,
            Fetched::Comes(got) => (*got).min(n.size),
            Fetched::Not(_) => 0,
        };
        now.files += u64::from(*f == Fetched::Here);
        if *f != Fetched::Here && not_yet.last() != Some(&n.at) {
            not_yet.push(n.at);
        }
    }
    now.rest = goes.saturating_sub(not_yet.len()) as u64;
    now
}

fn unexpected(msg: Msg) -> Failure {
    Failure::Protocol(format!("unexpected while sending: {msg:?}"))
}

/// How much is out: for whoever watches, and for this run alone. (One on a connection that's just going may still count
/// into the first for a moment, and the end of a send has to know.)
#[derive(Clone)]
struct Out {
    progress: Progress,
    bytes: Arc<AtomicU64>,
}

impl Out {
    fn bytes(&self) -> u64 {
        self.bytes.load(Ordering::SeqCst)
    }

    fn add(&self, n: u64) {
        self.bytes.fetch_add(n, Ordering::SeqCst);
        self.progress.add(n);
    }

    /// So much that was counted doesn't count after all, and this does.
    fn instead(&self, went: u64, now: u64) {
        self.bytes.store(self.bytes().saturating_sub(went) + now, Ordering::SeqCst);
        self.progress.set(self.progress.bytes().saturating_sub(went) + now);
    }
}

async fn pump(
    link: Link,
    tid: TransferId,
    dirs: Vec<crate::proto::DirEntry>,
    mut rx: mpsc::Receiver<ReadItem>,
    out: Out,
    faults: Faults,
    had: Option<(u64, u64)>,
) -> Result<(), Failure> {
    let lost = |_| Failure::Lost;
    let progress = out.progress.clone();
    for chunk in dirs.chunks(500) {
        link.send_ordered(Msg::Dirs { tid, entries: chunk.to_vec() }).await.map_err(lost)?;
    }
    let began = Instant::now();
    let mut sent = 0u64;
    // The file that's going, and how much of it is out. (`had`: so much of the first one was there before this run, and
    // is counted: when it's sent from its start after all, or stays here, that's not to be counted twice)
    let mut of = had;
    while let Some(item) = rx.recv().await {
        match item {
            ReadItem::Start { idx, rel, size, mtime, from, bundle } => {
                // (the same one once more: what went of it doesn't count)
                if let Some((_, went)) = of.filter(|(last, _)| *last == idx) {
                    out.instead(went, from);
                }
                of = Some((idx, from));
                progress.set_current(rel.last().map(String::as_str).unwrap_or_default());
                progress.note_stayed(idx, None);
                link.send_ordered(Msg::File { tid, idx, path: rel, size, mtime, from, bundle }).await.map_err(lost)?;
            }
            ReadItem::Chunk(bytes) => {
                let n = bytes.len() as u64;
                link.send_data(bytes).await.map_err(lost)?;
                out.add(n);
                sent += n;
                of = of.map(|(idx, went)| (idx, went + n));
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
            ReadItem::End { idx, hash, changing } => {
                link.send_ordered(Msg::FileEnd { tid, idx, blake3: B32(hash), changing }).await.map_err(lost)?;
            }
            ReadItem::Skip { idx, rel, size, reason, why: Behind { why, cloud } } => {
                if let Some((_, went)) = of.filter(|(last, _)| *last == idx) {
                    out.instead(went, 0);
                }
                progress.note_stayed(idx, Some(SkipNote { path: rel.clone(), reason, why, cloud }));
                link.send_ordered(Msg::Skip { tid, idx, path: rel, size, reason, why, cloud }).await.map_err(lost)?;
                out.add(size);
            }
            ReadItem::Checking(bytes) => {
                link.send_ordered(Msg::Progress { tid, bytes }).await.map_err(lost)?;
            }
            ReadItem::Failed(f) => return Err(f),
        }
    }
    Ok(())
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

/// What the receiver understands that a version before Mission 11 doesn't.
#[derive(Clone, Copy)]
struct Knows {
    /// That the file it holds a part of won't be continued.
    left_out: bool,
    /// That the file it's getting comes once more from its start, or won't come
    /// to its end (`Msg::FileEnd`).
    again: bool,
}

/// Why a file wasn't read to its end.
enum Stop {
    /// Nobody listens any more (cancelled or paused).
    Over,
    /// What the receiver has of it isn't what's here: from the start.
    FromTheStart,
    /// It got shorter while it was read, or something in it has gone.
    Cut,
    Unreadable(Behind),
    Failed(Failure),
}

/// It can't be read, and nobody says more about it.
const UNREADABLE: Stop = Stop::Unreadable(NO_REASON);
const NO_REASON: Behind = Behind { why: None, cloud: None };
const TAKEN_OFF: Behind = Behind { why: Some(NotSent::TakenOff), cloud: None };

/// Reads and hashes what's sent, in 1 MiB chunks. Blocking.
struct Reader<'a> {
    knows: Knows,
    here: &'a str,
    /// The receiver hears at least this often that this side is still there.
    keepalive: Duration,
    hash_rate: Option<u64>,
    cloud: &'a Cloud,
    off: &'a Off,
    notes: &'a Progress,
    trail: &'a Trail,
    tx: mpsc::Sender<ReadItem>,
}

/// So long since something was said.
struct Quiet(Instant);

fn skipped(idx: u64, f: &PlannedFile, reason: SkipReason, why: Behind) -> ReadItem {
    ReadItem::Skip { idx, rel: f.rel.clone(), size: f.size, reason, why }
}

impl Reader<'_> {
    /// Each of the files, from `start`.
    fn all(&self, files: &[PlannedFile], start: Start) {
        for (idx, f) in files.iter().enumerate().skip(start.file as usize) {
            let idx = idx as u64;
            let from = if idx == start.file { start.offset } else { 0 };
            let Some(mut item) = self.one(idx, f, from, start.prefix) else { return };
            // (it was read to its end, and somebody took it off meanwhile)
            if !self.off.ends(idx) && matches!(item, ReadItem::End { .. }) {
                item = skipped(idx, f, SkipReason::Unreadable, TAKEN_OFF);
            }
            let failed = matches!(item, ReadItem::Failed(_));
            if self.tx.blocking_send(item).is_err() || failed {
                return;
            }
        }
    }

    /// A file, or a bundle, as it is when its turn comes, and how that ended
    /// (None: nobody listens any more). If it isn't that any more once it has
    /// been read to its end, the receiver has a bit of the old and a bit of the
    /// new one. So it's read once more; and if it has changed again, a recording
    /// say that's still running, it stays as it is and both sides say so
    /// (Mission 11 §13).
    fn one(&self, idx: u64, f: &PlannedFile, mut from: u64, prefix: Option<B32>) -> Option<ReadItem> {
        let shown = f.rel.join("/");
        // The receiver holds a part of this one, and an older version can't
        // be told that the rest won't come
        let must = from > 0 && !self.knows.left_out;
        let skip = |reason, why| Some(skipped(idx, f, reason, why));
        // It didn't come from the cloud, or somebody took it off: the rest goes without it
        let taken = self.off.has(idx).then_some(TAKEN_OFF);
        if let Some(behind) = f.behind.or(taken) {
            return skip(SkipReason::Unreadable, behind);
        }
        let failed = |what: String| Some(ReadItem::Failed(Failure::ReadFailed(what)));
        // Gone since it was chosen: left out, and the rest go on.
        if std::fs::metadata(&f.src).is_err() {
            return if must { failed(shown) } else { skip(SkipReason::Gone, NO_REASON) };
        }
        let mut twice = false;
        loop {
            let read = match &f.bundle {
                Some(_) => self.bundle(idx, f, from, prefix),
                None => self.file(idx, f, from, prefix),
            };
            let same = match &read {
                Ok((_, same)) => *same,
                Err(Stop::Cut) => false,
                Err(_) => true,
            };
            if !same && !twice && self.knows.again {
                tracing::info!("{shown} changed while it was sent; it's sent once more");
                (twice, from) = (true, 0);
                continue;
            }
            return match read {
                Ok((hash, true)) => Some(ReadItem::End { idx, hash, changing: false }),
                Ok((hash, false)) => {
                    self.notes.note_changing(&f.rel);
                    Some(ReadItem::End { idx, hash, changing: true })
                }
                Err(Stop::Over) => None,
                Err(Stop::FromTheStart) => {
                    self.notes.note(format!(
                        "“{shown}” changed on {} while the transfer was paused, so it was sent again from the start.",
                        self.here
                    ));
                    from = 0;
                    continue;
                }
                Err(Stop::Unreadable(why)) if !must => skip(SkipReason::Unreadable, why),
                Err(Stop::Unreadable(_)) => failed(shown),
                Err(Stop::Cut) if self.knows.again => skip(SkipReason::Unreadable, NO_REASON),
                Err(Stop::Cut) => failed(format!("{shown} changed while sending")),
                Err(Stop::Failed(f)) => Some(ReadItem::Failed(f)),
            };
        }
    }

    fn say(&self, item: ReadItem) -> Result<(), Stop> {
        self.tx.blocking_send(item).map_err(|_| Stop::Over)
    }

    /// Somebody took it off just now.
    fn still_wanted(&self, idx: u64) -> Result<(), Stop> {
        if self.off.has(idx) { Err(Stop::Unreadable(TAKEN_OFF)) } else { Ok(()) }
    }

    /// Now and then, while nothing is sent.
    fn still_here(&self, quiet: &mut Quiet, done: u64) -> Result<(), Stop> {
        if quiet.0.elapsed() < self.keepalive {
            return Ok(());
        }
        quiet.0 = Instant::now();
        self.say(ReadItem::Checking(done))
    }

    /// Does this, which can take long on a slow drive, and the receiver hears
    /// meanwhile that this side is still there.
    fn meanwhile<T: Send>(&self, work: impl FnOnce() -> T + Send) -> Result<T, Stop> {
        std::thread::scope(|s| {
            let (done, heard) = std::sync::mpsc::channel();
            s.spawn(move || done.send(work()));
            loop {
                match heard.recv_timeout(self.keepalive) {
                    Ok(done) => return Ok(done),
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => self.say(ReadItem::Checking(0))?,
                    Err(_) => return Err(UNREADABLE),
                }
            }
        })
    }

    /// All that's only in the cloud was fetched before the first of them went (`Run::fetch_first`). The system
    /// can have put one back there since: it's fetched again, and the person here reads which one it is
    /// (Mission 11 §13.7). If it doesn't come it's left out like one that can't be read. True: it was fetched.
    /// (`name`: what goes; for something in a bundle, the bundle.)
    fn fetch(&self, src: &Path, name: &str) -> Result<bool, Stop> {
        if !self.cloud.has(src) {
            return Ok(false);
        }
        self.notes.set_fetching(Some(name));
        let (one, mut quiet) = (self.cloud.ask(vec![src.to_owned()]), Quiet(Instant::now()));
        let came = loop {
            match one.look().next() {
                Some(Fetched::Here) | None => break Ok(true),
                Some(Fetched::Not(why)) => {
                    break Err(Stop::Unreadable(Behind { why, cloud: Some(left_out::cloud_of(src)) }));
                }
                // (nobody listens any more: it isn't waited for)
                Some(Fetched::Comes(_)) if self.tx.is_closed() => break Err(Stop::Over),
                Some(Fetched::Comes(_)) => {}
            }
            if let Err(over) = self.still_here(&mut quiet, 0) {
                break Err(over);
            }
            std::thread::sleep(LOOKS);
        };
        self.notes.set_fetching(None);
        came
    }

    /// Its hash, and whether it's still what was read.
    fn file(&self, idx: u64, f: &PlannedFile, mut from: u64, prefix: Option<B32>) -> Result<([u8; 32], bool), Stop> {
        let shown = f.rel.join("/");
        let fetched = self.fetch(&f.src, f.name())?;
        let trouble = |e: std::io::Error| match e.kind() {
            std::io::ErrorKind::UnexpectedEof => Stop::Cut,
            _ => Stop::Failed(Failure::ReadFailed(format!("{shown}: {e}"))),
        };
        // The running check from the last run, if the file is as it was then
        let mark = self.trail.nearest(idx, from).filter(|_| from > 0);
        // Can't be opened (no permission, locked): left out
        let mut file = std::fs::File::open(&f.src).map_err(|e| {
            tracing::debug!("{shown}: {e}");
            Stop::Unreadable(Behind { why: left_out::why(&e, false), cloud: None })
        })?;
        let was = stamp_of(&file).ok();
        let meta = file.metadata().map_err(trouble)?;
        let (size, mtime) = (meta.len(), super::plan::mtime_of(&meta));
        // Send the file as it is now; say so if it changed since it was chosen.
        // (one that has just come from the cloud has another date for it: that's no change)
        if mark.is_none() && (size, mtime) != (f.size, f.mtime) && !(fetched && size == f.size) {
            if from > 0 {
                return Err(Stop::FromTheStart);
            }
            tracing::info!("{shown} changed since it was chosen; sending it as it is now");
        }
        from = from.min(size);
        let leave = |pos: u64, n: u64, hasher: &blake3::Hasher| {
            if marks_at(pos, n)
                && let Some(was) = was
            {
                self.trail.leave(Mark { file: idx, pos, hasher: hasher.clone(), of: Some((f.src.clone(), was)) });
            }
        };
        // The part the receiver already has: hashed again from the nearest
        // mark, not sent. It must be what the receiver has, or the file
        // starts again.
        let (kept, mut hasher) = mark.map_or_else(|| (0, blake3::Hasher::new()), |m| (m.pos, m.hasher));
        file.seek(SeekFrom::Start(kept)).map_err(trouble)?;
        let mut buf = vec![0u8; CHUNK];
        let (began, mut quiet) = (Instant::now(), Quiet(Instant::now()));
        let mut done = kept;
        while done < from {
            let n = (from - done).min(CHUNK as u64) as usize;
            file.read_exact(&mut buf[..n]).map_err(trouble)?;
            hasher.update(&buf[..n]);
            done += n as u64;
            leave(done, n as u64, &hasher);
            if let Some(rate) = self.hash_rate.filter(|r| *r > 0) {
                let due = Duration::from_secs_f64((done - kept) as f64 / rate as f64);
                if let Some(wait) = due.checked_sub(began.elapsed()) {
                    std::thread::sleep(wait);
                }
            }
            self.still_here(&mut quiet, done)?;
        }
        if from > 0 && prefix.is_some_and(|p| hasher.finalize().as_bytes() != &p.0) {
            return Err(Stop::FromTheStart);
        }
        debug_assert_eq!(file.stream_position().ok(), Some(from));
        self.say(ReadItem::Start { idx, rel: f.rel.clone(), size, mtime, from, bundle: false })?;
        let mut left = size - from;
        while left > 0 {
            let n = left.min(CHUNK as u64) as usize;
            let mut buf = vec![0u8; n];
            file.read_exact(&mut buf).map_err(trouble)?;
            hasher.update(&buf);
            left -= n as u64;
            leave(size - left, n as u64, &hasher);
            self.still_wanted(idx)?;
            self.say(ReadItem::Chunk(buf))?;
        }
        let hash = *hasher.finalize().as_bytes();
        let same = self.is_still(&f.src, was, &hash)?;
        Ok((hash, same))
    }

    /// Is the file still what was read of it? A tag, or other rights, give it
    /// another stamp, too: then it's read once more here, and nothing is sent.
    fn is_still(&self, src: &Path, was: Option<Stamp>, hash: &[u8; 32]) -> Result<bool, Stop> {
        // (moved or deleted since: it was read to its end, as it was)
        let (Some(was), Ok(now)) = (was, stamp(src)) else { return Ok(true) };
        if now == was || !now.reads_the_same(&was) {
            return Ok(now == was);
        }
        let Ok(mut file) = std::fs::File::open(src) else { return Ok(true) };
        let (mut hasher, mut quiet) = (blake3::Hasher::new(), Quiet(Instant::now()));
        let mut buf = vec![0u8; CHUNK];
        loop {
            match file.read(&mut buf) {
                Ok(0) => return Ok(hasher.finalize().as_bytes() == hash),
                Ok(n) => hasher.update(&buf[..n]),
                Err(_) => return Ok(false),
            };
            self.still_here(&mut quiet, now.len)?;
        }
    }

    /// The same for a bundle: one stream, made as it goes (Mission 08 §1.5).
    /// What's in it was listed when the send began, and that can be an hour ago:
    /// from its start it goes as it is now.
    fn bundle(&self, idx: u64, f: &PlannedFile, from: u64, prefix: Option<B32>) -> Result<([u8; 32], bool), Stop> {
        let list = || self.meanwhile(|| super::bundle::layout(&f.src, &f.rel).map(|(layout, _)| Arc::new(layout)));
        let layout = match self.trail.layout(idx).filter(|_| from > 0) {
            Some(layout) => layout,
            None => {
                let mut layout = list()?.map_err(|_| UNREADABLE)?;
                let mut fetched = false;
                for e in &layout.entries {
                    if let super::bundle::Kind::File { src, .. } = &e.kind {
                        fetched |= self.fetch(src, f.name())?;
                    }
                }
                if fetched {
                    layout = list()?.map_err(|_| UNREADABLE)?;
                }
                self.trail.begins(idx, layout.clone());
                layout
            }
        };
        let hash = self.bundle_stream(idx, f, &layout, from, prefix)?;
        // (gone since: it was read to its end, as it was)
        let same = list()?.map_or(true, |now| *now == *layout);
        Ok((hash, same))
    }

    /// Streams a bundle (Mission 08 §1.5): the first `from` bytes (a resume) are
    /// made and hashed again from the nearest mark but not sent. They must be
    /// what the receiver has, or the bundle starts again.
    fn bundle_stream(
        &self,
        idx: u64,
        f: &PlannedFile,
        layout: &super::bundle::Layout,
        from: u64,
        prefix: Option<B32>,
    ) -> Result<[u8; 32], Stop> {
        let mark = self.trail.nearest(idx, from).filter(|_| from > 0);
        let (skip, hasher) = mark.map_or_else(|| (0, blake3::Hasher::new()), |m| (m.pos, m.hasher));
        let (pos, reading) = (Rc::new(Cell::new(0)), Reading::default());
        let mut sink = Sink {
            tx: &self.tx,
            idx,
            rel: f.rel.clone(),
            size: layout.size,
            mtime: f.mtime,
            from,
            prefix,
            skip,
            hasher,
            pos: pos.clone(),
            trail: self.trail,
            reading: reading.clone(),
            buf: Vec::with_capacity(CHUNK),
            started: false,
            posted: Instant::now(),
            keepalive: self.keepalive,
            restart: false,
            gone: false,
            off: self.off,
            taken: false,
        };
        let written = super::bundle::write(layout, &mut sink, &mut |src, _| {
            let (pos, reading) = (pos.clone(), reading.clone());
            Ok(Box::new(Ahead { src: src.to_path_buf(), file: None, passed: 0, pos, skip, reading }))
        });
        let written = written.and_then(|()| if sink.finish() { Ok(()) } else { Err(std::io::Error::other("stopped")) });
        match written {
            _ if sink.gone => Err(Stop::Over),
            _ if sink.taken => Err(Stop::Unreadable(TAKEN_OFF)),
            _ if sink.restart => Err(Stop::FromTheStart),
            // Something in it is shorter than it was, or gone
            Err(e) if matches!(e.kind(), std::io::ErrorKind::UnexpectedEof | std::io::ErrorKind::NotFound) => {
                Err(Stop::Cut)
            }
            Err(e) => Err(Stop::Failed(Failure::ReadFailed(format!("{}: {e}", f.rel.join("/"))))),
            Ok(()) if pos.get() != layout.size => Err(Stop::Cut),
            Ok(()) => Ok(*sink.hasher.finalize().as_bytes()),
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
    off: &'a Off,
    /// Somebody took it off just now.
    taken: bool,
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
        if self.off.has(self.idx) {
            self.taken = true;
            return Err(std::io::Error::other("taken off"));
        }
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
    /// False: it stopped (`restart` or `gone`).
    fn finish(&mut self) -> bool {
        if !self.started && self.start().is_err() {
            return false;
        }
        let chunk = std::mem::take(&mut self.buf);
        chunk.is_empty() || self.send(ReadItem::Chunk(chunk)).is_ok()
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

    /// Everything the reader sent, from `start`: the bytes of each file, and its hash. (To a receiver
    /// that takes no file twice: here it's about what's read.)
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
            let (here, keepalive, knows) = ("this Mac", Duration::from_secs(9), Knows { left_out: true, again: false });
            let reader = Reader {
                knows,
                here,
                keepalive,
                hash_rate: rate,
                cloud: &Cloud::default(),
                off: &Off::default(),
                notes: &notes,
                trail: &trail,
                tx,
            };
            reader.all(&files, start)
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

    /// What the receiver has at the end of one file, as it hears it: the bytes (None: left out), how often
    /// it began, and whether it was still changing. After the second piece of the first and of the second
    /// time, something happens to the file.
    fn while_its_read(file: &PlannedFile, again: bool, happens: [&dyn Fn(); 2]) -> (Option<Vec<u8>>, usize, bool) {
        let (tx, mut rx) = mpsc::channel(1);
        let file = file.clone();
        let reader = std::thread::spawn(move || {
            let (knows, keepalive) = (Knows { left_out: true, again }, Duration::from_secs(9));
            let (notes, trail) = (Progress::default(), Trail::default());
            Reader {
                knows,
                here: "this Mac",
                keepalive,
                hash_rate: None,
                cloud: &Cloud::default(),
                off: &Off::default(),
                notes: &notes,
                trail: &trail,
                tx,
            }
            .all(&[file], Start::default());
        });
        let (mut got, mut began, mut pieces) = (Vec::new(), 0, 0);
        let mut size = 0;
        let end = loop {
            match rx.blocking_recv().expect("an end") {
                ReadItem::Start { size: s, from, .. } => {
                    (size, pieces, began) = (s, 0, began + 1);
                    assert_eq!(from, 0);
                    got.clear();
                }
                ReadItem::Chunk(b) => {
                    got.extend(b);
                    pieces += 1;
                    if pieces == 2 && began <= 2 {
                        happens[began - 1]();
                    }
                }
                ReadItem::End { hash, changing, .. } => {
                    assert!(got.len() as u64 == size && hash == *blake3::hash(&got).as_bytes());
                    break (Some(got), began, changing);
                }
                ReadItem::Skip { .. } => break (None, began, false),
                ReadItem::Checking(_) => {}
                ReadItem::Failed(f) => panic!("{f:?}"),
            }
        };
        reader.join().unwrap();
        end
    }

    #[test]
    fn a_file_that_changes_while_its_read_is_read_once_more() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("film.mov");
        let (old, new, newer) = (noise(12 << 20, 5), noise(13 << 20, 6), noise(14 << 20, 7));
        let write = |data: &[u8]| {
            std::thread::sleep(Duration::from_millis(20));
            std::fs::write(&src, data).unwrap();
        };
        let nothing: &dyn Fn() = &|| {};
        let to_new: &dyn Fn() = &|| write(&new);
        let to_newer: &dyn Fn() = &|| write(&newer);
        write(&old);
        let file = planned(&src);
        assert_eq!(while_its_read(&file, true, [nothing, nothing]), (Some(old.clone()), 1, false));
        // Once: the receiver has the new one, whole
        assert_eq!(while_its_read(&file, true, [to_new, nothing]), (Some(new.clone()), 2, false));
        // Again: it's said. (What's there isn't one or the other.)
        write(&old);
        let (got, began, changing) = while_its_read(&file, true, [to_new, to_newer]);
        assert!(got.is_some_and(|g| g.len() == new.len()) && (began, changing) == (2, true));
        // An older version can't start it again: said at once
        write(&old);
        let (got, began, changing) = while_its_read(&file, false, [to_new, nothing]);
        assert!(got.is_some_and(|g| g.len() == old.len()) && (began, changing) == (1, true));
        // Cut short, twice: it can't be finished, and it's left out
        write(&newer);
        let cut = |mb: u64| std::fs::File::options().write(true).open(&src).unwrap().set_len(mb << 20).unwrap();
        assert_eq!(while_its_read(&planned(&src), true, [&|| cut(9), &|| cut(1)]), (None, 2, false));
        // Moved away once it's open: it was read to its end, as it was
        #[cfg(unix)]
        {
            write(&old);
            let away: &dyn Fn() = &|| std::fs::rename(&src, dir.path().join("away.mov")).unwrap();
            assert_eq!(while_its_read(&file, true, [away, nothing]), (Some(old.clone()), 1, false));
        }
    }

    /// Other rights, or a tag, are no change: nothing is sent twice for that.
    #[cfg(unix)]
    #[test]
    fn a_tag_doesnt_send_it_again() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("film.mov");
        let data = noise(12 << 20, 5);
        std::fs::write(&src, &data).unwrap();
        let file = planned(&src);
        let was = stamp(&src).unwrap();
        std::thread::sleep(Duration::from_millis(20));
        let tag: &dyn Fn() = &|| std::fs::set_permissions(&src, PermissionsExt::from_mode(0o600)).unwrap();
        assert_eq!(while_its_read(&file, true, [tag, &|| {}]), (Some(data), 1, false));
        assert!(stamp(&src).unwrap() != was, "it did get another stamp");
    }

    #[test]
    fn a_bundle_is_listed_again_when_its_turn_comes_and_at_its_end() {
        let dir = tempfile::tempdir().unwrap();
        let app = dir.path().join("Plan.key");
        let put = |name: &str, len: usize, seed: u32| {
            std::fs::create_dir_all(app.join("Data")).unwrap();
            std::fs::write(app.join(name), noise(len, seed)).unwrap();
        };
        let now = || bundle::stream(&bundle::layout(&app, &["Plan.key".into()]).unwrap().0).unwrap();
        put("Data/a.bin", 9 << 20, 1);
        put("Index.xml", 700, 2);
        let (layout, _) = bundle::layout(&app, &["Plan.key".into()]).unwrap();
        let file = PlannedFile { size: layout.size, bundle: Some(Box::new(layout)), ..planned(&app) };
        // Saved in its app since the send began
        put("Index.xml", 70_000, 3);
        put("Data/b.bin", 3 << 20, 4);
        assert_eq!(while_its_read(&file, true, [&|| {}, &|| {}]), (Some(now()), 1, false));
        // …and while it goes: something longer, or something gone
        let longer: &dyn Fn() = &|| put("Index.xml", 90_000, 5);
        let (got, began, changing) = while_its_read(&file, true, [longer, &|| {}]);
        assert!(got == Some(now()) && (began, changing) == (2, false));
        let gone: &dyn Fn() = &|| std::fs::remove_file(app.join("Data/b.bin")).unwrap();
        let (got, began, changing) = while_its_read(&file, true, [gone, &|| {}]);
        assert!(got == Some(now()) && (began, changing) == (2, false));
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
            behind: None,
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
        let (now, _) = bundle::layout(&app, &["Tiny.app".into()]).unwrap();
        assert!(again == bundle::stream(&now).unwrap() && hash != whole);
        assert!(notes[0].contains("changed"), "{notes:?}");
    }
}
