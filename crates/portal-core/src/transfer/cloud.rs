//! Files that are only in the cloud (Mission 12 §36): all of them are fetched first, several at a time, and
//! then they're sent like any others.
//!
//! Whoever reads such a file waits until the system has fetched it, however long that takes, and nobody can
//! take that back: not by closing the file, not by ending the thread. So no send reads one itself. It asks
//! for them here and looks now and then how far they are; Cancel, Pause, Quit or a lost connection never wait
//! for the system. One that's being fetched already is never read a second time: a send that goes on after a
//! drop finds it where it was.
//!
//! What's fetched is counted in whole files, and in bytes as far as they can be read. (A Mac hands out the
//! first byte only when all of the file is there.)

use std::collections::{HashMap, VecDeque};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use super::{CHUNK, left_out};
use crate::proto::{CloudPlace, NotSent};

/// The system is asked for so many at once. It fetches several together; asked for thousands it would do
/// nothing else, and neither would the network.
const AT_ONCE: usize = 8;

/// …and at most for so many, however long nothing answers: each one holds a thread, here and in the system.
const AT_MOST: usize = 64;

/// When not one more has come for so long, the next ones are asked for as well: those that are being read may never
/// answer, and hold up the others. They're still waited for: a Mac can't tell how far a large film is.
pub const PATIENCE: Duration = Duration::from_secs(600);

/// How far what a send needs has come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Coming {
    pub place: CloudPlace,
    pub files: u64,
    pub of: u64,
    pub bytes: u64,
    pub total: u64,
    /// Files that were added to a send: what it had is out already.
    pub added: bool,
    /// Nothing has come for a long time (`PATIENCE`). It's still waited for.
    pub slow: bool,
    /// So many files of the send are here, or never were up there: they could go without the others.
    pub rest: u64,
}

/// Fault injection for tests: a made-up cloud. These files are only in there, by name, until somebody has
/// fetched them.
#[derive(Debug, Default)]
pub struct InCloud {
    /// How long each takes, and what the system says (its number for it) if it doesn't come.
    pub files: Mutex<HashMap<String, (Duration, Option<i32>)>>,
    /// Every time one of them was read, from when until when.
    pub read: Mutex<Vec<Reading>>,
    /// So much room is left on this computer.
    pub room: Mutex<Option<u64>>,
}

#[derive(Clone, Debug)]
pub struct Reading {
    pub name: String,
    pub from: Instant,
    pub until: Option<Instant>,
}

impl InCloud {
    pub fn with<S: Into<String>>(files: impl IntoIterator<Item = (S, Duration, Option<i32>)>) -> Self {
        let files = files.into_iter().map(|(name, takes, fails)| (name.into(), (takes, fails))).collect();
        Self { files: Mutex::new(files), ..Self::default() }
    }

    fn of(&self, src: &Path) -> Option<(String, Duration, Option<i32>)> {
        let name = src.file_name()?.to_string_lossy().into_owned();
        let (takes, fails) = *held(&self.files).get(&name)?;
        Some((name, takes, fails))
    }

    /// As the system does it: nobody gets out of this before it's done.
    fn fetch(&self, name: String, takes: Duration, fails: Option<i32>) -> std::io::Result<()> {
        let at = {
            let mut read = held(&self.read);
            read.push(Reading { name: name.clone(), from: Instant::now(), until: None });
            read.len() - 1
        };
        std::thread::sleep(takes);
        held(&self.read)[at].until = Some(Instant::now());
        match fails {
            Some(code) => Err(std::io::Error::from_raw_os_error(code)),
            None => {
                held(&self.files).remove(&name);
                Ok(())
            }
        }
    }
}

fn held<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// One file, for everybody who waits for it.
#[derive(Debug)]
struct One {
    src: PathBuf,
    /// So many wait for it: nobody any more, and it isn't begun.
    wanted: AtomicUsize,
    got: AtomicU64,
    now: Mutex<Now>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Now {
    Waits,
    Comes,
    Here,
    Not(Option<NotSent>),
}

/// The core's: every file that's being fetched, once.
#[derive(Clone, Default)]
pub struct Cloud(Arc<Shared>);

#[derive(Default)]
struct Shared {
    made_up: Option<Arc<InCloud>>,
    all: Mutex<All>,
}

#[derive(Default)]
struct All {
    /// Waiting for their turn, or being fetched.
    ones: HashMap<PathBuf, Arc<One>>,
    turn: VecDeque<Arc<One>>,
    /// So many more at once than usual: the first ones don't answer.
    more: usize,
}

impl Cloud {
    pub fn new(made_up: Option<Arc<InCloud>>) -> Self {
        Self(Arc::new(Shared { made_up, ..Shared::default() }))
    }

    /// Is this file only in the cloud? (Asking doesn't fetch it.)
    pub fn has(&self, src: &Path) -> bool {
        self.0.made_up.as_ref().is_some_and(|c| c.of(src).is_some()) || portal_sys::fs::only_in_cloud(src)
    }

    /// Is there room for so many bytes beside this file? (None: nobody knows.)
    pub fn room(&self, src: &Path) -> Option<u64> {
        let made_up = self.0.made_up.as_ref().and_then(|c| *held(&c.room));
        made_up.or_else(|| room_beside(src))
    }

    /// These are wanted now. One that isn't in the cloud (any more) is here. Asks the drive.
    pub fn ask(&self, files: impl IntoIterator<Item = PathBuf>) -> Fetching {
        let files: Vec<(PathBuf, bool)> = files.into_iter().map(|src| (src.clone(), self.has(&src))).collect();
        let mut all = held(&self.0.all);
        let one = |(src, in_cloud): (PathBuf, bool)| {
            if let Some(one) = all.ones.get(&src) {
                one.wanted.fetch_add(1, Ordering::SeqCst);
                return one.clone();
            }
            let now = Mutex::new(if in_cloud { Now::Waits } else { Now::Here });
            let one = Arc::new(One { src: src.clone(), wanted: AtomicUsize::new(1), got: AtomicU64::new(0), now });
            if in_cloud {
                all.ones.insert(src, one.clone());
                all.turn.push_back(one.clone());
            }
            one
        };
        let ones = files.into_iter().map(one).collect();
        self.go_on(&mut all);
        drop(all);
        Fetching { ones, cloud: self.clone() }
    }

    /// What of this plan is only in the cloud (none: nothing is). Asks the drive.
    pub fn ask_for(&self, plan: &super::plan::Planned) -> Option<Fetching> {
        let all = plan.files.iter().flat_map(|f| f.sources()).map(|(src, _)| src);
        let there: Vec<PathBuf> = all.filter(|src| self.has(src)).map(Path::to_owned).collect();
        (!there.is_empty()).then(|| self.ask(there))
    }

    /// Begins as many as may be fetched at once. (Those that nobody waits for any more don't count: the
    /// system can sit on them for minutes.)
    fn go_on(&self, all: &mut All) {
        let comes = |o: &&Arc<One>| *held(&o.now) == Now::Comes && o.wanted.load(Ordering::SeqCst) > 0;
        let mut busy = all.ones.values().filter(comes).count();
        if all.ones.is_empty() {
            all.more = 0;
        }
        while busy < AT_ONCE + all.more {
            let Some(one) = all.turn.pop_front() else { return };
            if one.wanted.load(Ordering::SeqCst) == 0 {
                all.ones.remove(&one.src);
                continue;
            }
            *held(&one.now) = Now::Comes;
            busy += 1;
            let cloud = self.clone();
            // (a thread of its own, which nothing waits for: Ithmo can close meanwhile)
            std::thread::spawn(move || cloud.fetch(&one));
        }
    }

    fn fetch(&self, one: &Arc<One>) {
        let made_up = self.0.made_up.as_ref().and_then(|c| Some((c, c.of(&one.src)?)));
        let came = match made_up {
            Some((cloud, (name, takes, fails))) => cloud.fetch(name, takes, fails).map(|()| true),
            None => read_through(one),
        };
        let mut all = held(&self.0.all);
        // It stopped because nobody waited for it, and by now somebody does
        if matches!(came, Ok(false)) && one.wanted.load(Ordering::SeqCst) > 0 {
            *held(&one.now) = Now::Waits;
            all.turn.push_front(one.clone());
            return self.go_on(&mut all);
        }
        *held(&one.now) = match came {
            Ok(whole) => {
                if whole {
                    Now::Here
                } else {
                    Now::Not(None)
                }
            }
            Err(e) => {
                tracing::info!("{} didn't come from the cloud: {e}", one.src.display());
                Now::Not(left_out::why(&e, true))
            }
        };
        all.ones.remove(&one.src);
        self.go_on(&mut all);
    }
}

fn room_beside(src: &Path) -> Option<u64> {
    let dir = src.parent()?;
    portal_sys::fs::room_for_more(dir).or_else(|| fs4::available_space(dir).ok())
}

/// What of these files is only in the cloud, for the list before sending: so many, so many bytes, whose cloud,
/// and whether there's room for them here. Nothing is opened, and nothing is fetched for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UpThere {
    pub place: CloudPlace,
    pub files: u64,
    pub bytes: u64,
    /// So much can still be put here (none: the system doesn't say).
    pub room: Option<u64>,
}

pub fn up_there<'a>(files: impl IntoIterator<Item = (&'a Path, u64)>) -> Option<UpThere> {
    let mut all = files.into_iter().filter(|(src, _)| portal_sys::fs::only_in_cloud(src));
    let (first, bytes) = all.next()?;
    let up = UpThere { place: left_out::cloud_of(first), files: 1, bytes, room: room_beside(first) };
    Some(all.fold(up, |up, (_, bytes)| UpThere { files: up.files + 1, bytes: up.bytes + bytes, ..up }))
}

/// Reads until all of it is here, or nobody waits for it any more (false). (Some systems fetch the whole file
/// for its first byte, others only what's read.)
fn read_through(one: &One) -> std::io::Result<bool> {
    let (mut file, mut buf) = (std::fs::File::open(&one.src)?, vec![0u8; CHUNK]);
    one.got.store(0, Ordering::Relaxed);
    loop {
        let n = file.read(&mut buf)?;
        one.got.fetch_add(n as u64, Ordering::Relaxed);
        if n == 0 || !portal_sys::fs::only_in_cloud(&one.src) {
            return Ok(true);
        }
        if one.wanted.load(Ordering::SeqCst) == 0 {
            return Ok(false);
        }
    }
}

/// Somebody waits for these. Dropped: not any more.
pub struct Fetching {
    ones: Vec<Arc<One>>,
    cloud: Cloud,
}

impl Fetching {
    /// None has come for a long time: the next ones are asked for beside those. Which hold it up, by their place in the
    /// list: those that were asked for. (None was, with others' in the way: all that wait.)
    pub fn more(&self) -> Vec<usize> {
        let mut all = held(&self.cloud.0.all);
        let which = |is: Now| -> Vec<usize> {
            self.ones.iter().enumerate().filter(|(_, o)| *held(&o.now) == is).map(|(i, _)| i).collect()
        };
        let asked = which(Now::Comes);
        let silent = if asked.is_empty() { which(Now::Waits) } else { asked };
        all.more = (all.more + AT_ONCE).min(AT_MOST - AT_ONCE);
        self.cloud.go_on(&mut all);
        silent
    }

    /// Which are here, by their place in the list; how many bytes of each; and which didn't come, and why.
    pub fn look(&self) -> impl Iterator<Item = Fetched> + '_ {
        self.ones.iter().map(|one| {
            let got = one.got.load(Ordering::Relaxed);
            match *held(&one.now) {
                Now::Here => Fetched::Here,
                Now::Not(why) => Fetched::Not(why),
                Now::Waits | Now::Comes => Fetched::Comes(got),
            }
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fetched {
    Here,
    Comes(u64),
    Not(Option<NotSent>),
}

impl Drop for Fetching {
    fn drop(&mut self) {
        let mut all = held(&self.cloud.0.all);
        self.ones.iter().for_each(|o| {
            o.wanted.fetch_sub(1, Ordering::SeqCst);
        });
        self.cloud.go_on(&mut all);
    }
}
