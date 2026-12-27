//! What the core saves is written by a thread of its own (Mission 11 §2.6).
//!
//! Every save ends in a full flush, which waits for everything the drive was
//! given before it: a second or two while a big file comes in. On the core's
//! own task nothing else happened in that time, at the moments that matter
//! most: a transfer pausing, a connection coming back (the addresses that
//! worked), a delivery finishing (History). Now nothing waits for the drive.
//!
//! A [`Desk`] does jobs one after another, each under a key. A job for a key
//! that already waits is added to the one that's there, so a slow drive never
//! builds up a queue of old states. The thread is there only while there's
//! something to do.

use std::collections::{HashMap, VecDeque};
use std::hash::Hash;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, mpsc};
use std::time::{Duration, Instant};

/// A job, and how a newer one for the same key joins it before it's begun.
pub trait Job: Send + Sync + 'static {
    fn join(&mut self, newer: Self);
}

type Run<K, J> = Box<dyn Fn(&K, &J, &Unwanted) + Send + Sync>;

/// Set once the job being done has been taken back: a long one may stop.
pub type Unwanted = AtomicBool;

pub struct Desk<K, J> {
    shared: Arc<Shared<K, J>>,
}

impl<K, J> Clone for Desk<K, J> {
    fn clone(&self) -> Self {
        Self { shared: self.shared.clone() }
    }
}

struct Shared<K, J> {
    state: Mutex<State<K, J>>,
    /// A job is done, or the last one is.
    done: Condvar,
    unwanted: Unwanted,
    run: Run<K, J>,
}

struct State<K, J> {
    order: VecDeque<K>,
    waiting: HashMap<K, J>,
    /// Being done right now.
    current: Option<(K, Arc<J>)>,
    thread: bool,
    closed: bool,
}

impl<K: Clone + Eq + Hash + Send + Sync + 'static, J: Job> Desk<K, J> {
    pub fn new(run: impl Fn(&K, &J, &Unwanted) + Send + Sync + 'static) -> Self {
        let state =
            State { order: VecDeque::new(), waiting: HashMap::new(), current: None, thread: false, closed: false };
        Self {
            shared: Arc::new(Shared {
                state: Mutex::new(state),
                done: Condvar::new(),
                unwanted: Unwanted::new(false),
                run: Box::new(run),
            }),
        }
    }

    /// Does it as soon as it can be done; never waits.
    pub fn put(&self, key: K, job: J) {
        self.add(key, job, false);
    }

    /// The same, before everything else that waits: somebody waits for it.
    pub fn put_first(&self, key: K, job: J) {
        self.add(key, job, true);
    }

    fn add(&self, key: K, job: J, first: bool) {
        let mut s = self.shared.lock();
        if s.closed {
            return;
        }
        let queued = match s.waiting.get_mut(&key) {
            Some(there) => {
                there.join(job);
                true
            }
            None => {
                s.waiting.insert(key.clone(), job);
                false
            }
        };
        if first {
            s.order.retain(|k| *k != key);
            s.order.push_front(key);
        } else if !queued {
            s.order.push_back(key);
        }
        if s.thread {
            return;
        }
        s.thread = true;
        drop(s);
        let shared = self.shared.clone();
        if std::thread::Builder::new().name("saves".into()).spawn(move || shared.work()).is_err() {
            // No thread to spare: done here
            self.shared.work();
        }
    }

    /// What's being done and what waits for this key.
    pub fn look<R>(&self, key: &K, f: impl FnOnce(Option<&J>, Option<&J>) -> R) -> R {
        let s = self.shared.lock();
        let current = s.current.as_ref().filter(|(k, _)| k == key).map(|(_, j)| &**j);
        f(current, s.waiting.get(key))
    }

    /// Takes back what hasn't been begun for this key, and tells what has
    /// been that nobody wants it any more. Never waits: that's [`Desk::idle`].
    pub fn take_back(&self, key: &K) {
        let mut s = self.shared.lock();
        if s.waiting.remove(key).is_some() {
            s.order.retain(|k| k != key);
        }
        if s.current.as_ref().is_some_and(|(k, _)| k == key) {
            self.shared.unwanted.store(true, Ordering::SeqCst);
        }
    }

    /// Waits until nothing is being done for this key (something may wait).
    pub fn idle(&self, key: &K) {
        let mut s = self.shared.lock();
        while s.current.as_ref().is_some_and(|(k, _)| k == key) {
            s = self.shared.wait(s, None);
        }
    }

    /// Waits until everything is done (true), or this long.
    pub fn settle(&self, within: Duration) -> bool {
        self.wait_until(within, |s| s.order.is_empty() && s.current.is_none())
    }

    /// The same for one key.
    pub fn settle_one(&self, key: &K, within: Duration) -> bool {
        self.wait_until(within, |s| !s.waiting.contains_key(key) && s.current.as_ref().is_none_or(|(k, _)| k != key))
    }

    /// Nothing is begun any more from here on, not even what waits: a core
    /// that's gone mustn't write over what the next one saves. Waits at most
    /// this long for what's being done.
    pub fn close(&self, within: Duration) {
        let mut s = self.shared.lock();
        s.closed = true;
        s.order.clear();
        s.waiting.clear();
        drop(s);
        self.wait_until(within, |s| s.current.is_none());
    }

    fn wait_until(&self, within: Duration, over: impl Fn(&State<K, J>) -> bool) -> bool {
        let until = Instant::now() + within;
        let mut s = self.shared.lock();
        while !over(&s) {
            if Instant::now() >= until {
                return false;
            }
            s = self.shared.wait(s, Some(until));
        }
        true
    }
}

impl<K: Clone + Eq + Hash, J> Shared<K, J> {
    fn lock(&self) -> MutexGuard<'_, State<K, J>> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn wait<'a>(&self, s: MutexGuard<'a, State<K, J>>, until: Option<Instant>) -> MutexGuard<'a, State<K, J>> {
        match until {
            None => self.done.wait(s).unwrap_or_else(|e| e.into_inner()),
            Some(at) => {
                let left = at.saturating_duration_since(Instant::now());
                self.done.wait_timeout(s, left).unwrap_or_else(|e| e.into_inner()).0
            }
        }
    }

    fn work(&self) {
        loop {
            let (key, job) = {
                let mut s = self.lock();
                let Some(key) = s.order.pop_front() else {
                    s.thread = false;
                    self.done.notify_all();
                    return;
                };
                let Some(job) = s.waiting.remove(&key) else { continue };
                let job = Arc::new(job);
                s.current = Some((key.clone(), job.clone()));
                self.unwanted.store(false, Ordering::SeqCst);
                (key, job)
            };
            // (one that panics mustn't leave the others waiting for good)
            if catch_unwind(AssertUnwindSafe(|| (self.run)(&key, &job, &self.unwanted))).is_err() {
                tracing::error!("saving something panicked; going on with the next");
            }
            self.lock().current = None;
            self.done.notify_all();
        }
    }
}

/// How long something waits for the drive that must.
pub const PATIENCE: Duration = Duration::from_secs(30);

/// A whole small file: a newer one takes the older one's place.
pub struct File {
    /// What it is, for a person: "the Shelf".
    what: &'static str,
    bytes: Vec<u8>,
    /// Who waits for it to be there (nobody: `failed` hears it).
    tell: Vec<mpsc::Sender<std::io::Result<()>>>,
    /// What's done as soon as it's there.
    then: Vec<Then>,
}

type Then = Box<dyn Fn() + Send + Sync>;

impl Job for File {
    fn join(&mut self, newer: Self) {
        (self.what, self.bytes) = (newer.what, newer.bytes);
        self.tell.extend(newer.tell);
        self.then.extend(newer.then);
    }
}

/// The same error once more, for everyone who waits for it.
pub fn same(e: &std::io::Error) -> std::io::Error {
    std::io::Error::new(e.kind(), e.to_string())
}

/// The core's own files (settings, computers, History, the Shelf, what goes
/// next). By itself (`Saves::default()`) each is written where it's asked for,
/// before that returns; the running core uses [`Saves::later`].
#[derive(Clone, Default)]
pub struct Saves(Option<Desk<PathBuf, File>>);

impl std::fmt::Debug for Saves {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.0.is_some() { "Saves(later)" } else { "Saves(now)" })
    }
}

impl Saves {
    /// `failed` hears what couldn't be written, and why. `slow`: fault
    /// injection for tests, a drive that's busy with something big.
    pub fn later(failed: impl Fn(&'static str, String) + Send + Sync + 'static, slow: Option<Duration>) -> Self {
        Self(Some(Desk::new(move |path: &PathBuf, file: &File, _: &Unwanted| {
            if let Some(d) = slow {
                std::thread::sleep(d);
            }
            let wrote = portal_sys::fs::write_private_file(path, &file.bytes);
            if let Err(e) = &wrote
                && file.tell.is_empty()
            {
                failed(file.what, e.to_string());
            }
            for t in &file.tell {
                let _ = t.send(wrote.as_ref().copied().map_err(same));
            }
            if wrote.is_ok() {
                file.then.iter().for_each(|then| then());
            }
        })))
    }

    pub fn write(&self, what: &'static str, path: &Path, bytes: Vec<u8>) -> std::io::Result<()> {
        self.write_then(what, path, bytes, || {})
    }

    /// The same, and `then` as soon as it's on the drive (or a newer one of it
    /// is); never, if it couldn't be written.
    pub fn write_then(
        &self,
        what: &'static str,
        path: &Path,
        bytes: Vec<u8>,
        then: impl Fn() + Send + Sync + 'static,
    ) -> std::io::Result<()> {
        match &self.0 {
            Some(desk) => desk.put(path.to_owned(), File { what, bytes, tell: Vec::new(), then: vec![Box::new(then)] }),
            None => {
                portal_sys::fs::write_private_file(path, &bytes)?;
                then();
            }
        }
        Ok(())
    }

    /// Returns once it's on the drive, or couldn't be written: who this
    /// computer trusts isn't taken as saved before it is.
    pub fn write_now(&self, what: &'static str, path: &Path, bytes: Vec<u8>) -> std::io::Result<()> {
        let Some(desk) = &self.0 else { return portal_sys::fs::write_private_file(path, &bytes) };
        let (tell, told) = mpsc::channel();
        desk.put_first(path.to_owned(), File { what, bytes, tell: vec![tell], then: Vec::new() });
        told.recv_timeout(PATIENCE).unwrap_or_else(|_| Err(std::io::Error::other("it wasn't written")))
    }

    pub fn settle(&self, within: Duration) -> bool {
        self.0.as_ref().is_none_or(|d| d.settle(within))
    }

    /// Waits until this one is on the drive. Never on the core's task.
    pub fn written(&self, path: &Path) {
        if let Some(d) = &self.0 {
            d.settle_one(&path.to_owned(), PATIENCE);
        }
    }

    pub fn close(&self, within: Duration) {
        if let Some(d) = &self.0 {
            d.close(within);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicUsize;

    use super::*;

    struct Words(Vec<&'static str>);

    impl Job for Words {
        fn join(&mut self, newer: Self) {
            self.0.extend(newer.0);
        }
    }

    /// What was done, in order: for which key, with which words.
    type Did = Vec<(u8, Vec<&'static str>)>;

    /// A desk whose jobs wait for a word (`go`) and are written down.
    struct Slow {
        desk: Desk<u8, Words>,
        go: mpsc::Sender<()>,
        did: Arc<Mutex<Did>>,
    }

    fn slow() -> Slow {
        let (go, wait) = mpsc::channel::<()>();
        let (wait, did) = (Mutex::new(wait), Arc::<Mutex<Did>>::default());
        let list = did.clone();
        let desk = Desk::new(move |k: &u8, j: &Words, _: &Unwanted| {
            wait.lock().unwrap().recv().unwrap();
            list.lock().unwrap().push((*k, j.0.clone()));
        });
        Slow { desk, go, did }
    }

    const LONG: Duration = Duration::from_secs(10);
    const SHORT: Duration = Duration::from_millis(30);

    #[test]
    fn nobody_waits_and_what_is_newer_joins_what_waits() {
        let s = slow();
        s.desk.put(1, Words(vec!["a"]));
        while s.desk.look(&1, |now, _| now.is_none()) {
            std::thread::yield_now();
        }
        // The first is being done: from here on they gather
        for w in ["b", "c"] {
            s.desk.put(1, Words(vec![w]));
        }
        s.desk.put(2, Words(vec!["d"]));
        let (now, waits) = s.desk.look(&1, |now, waits| (now.unwrap().0.clone(), waits.unwrap().0.clone()));
        assert_eq!((now, waits), (vec!["a"], vec!["b", "c"]));
        assert!(!s.desk.settle(SHORT), "it isn't done yet");
        for _ in 0..3 {
            s.go.send(()).unwrap();
        }
        assert!(s.desk.settle(LONG));
        assert_eq!(*s.did.lock().unwrap(), [(1, vec!["a"]), (1, vec!["b", "c"]), (2, vec!["d"])]);
    }

    #[test]
    fn what_is_taken_back_is_never_done_and_what_was_begun_is_over() {
        let s = slow();
        s.desk.put(1, Words(vec!["begun"]));
        while s.desk.look(&1, |now, _| now.is_none()) {
            std::thread::yield_now();
        }
        s.desk.put(1, Words(vec!["never"]));
        s.desk.take_back(&1);
        let (desk, over) = (s.desk.clone(), Arc::new(AtomicBool::new(false)));
        let flag = over.clone();
        let t = std::thread::spawn(move || {
            desk.idle(&1);
            flag.store(true, Ordering::SeqCst);
        });
        std::thread::sleep(SHORT);
        assert!(!over.load(Ordering::SeqCst), "it's still being done");
        s.go.send(()).unwrap();
        t.join().unwrap();
        assert!(s.desk.settle(LONG));
        assert_eq!(*s.did.lock().unwrap(), [(1, vec!["begun"])]);
    }

    #[test]
    fn what_somebody_waits_for_goes_first_and_a_long_one_hears_it_is_not_wanted() {
        let s = slow();
        s.desk.put(1, Words(vec!["begun"]));
        while s.desk.look(&1, |now, _| now.is_none()) {
            std::thread::yield_now();
        }
        s.desk.put(2, Words(vec!["later"]));
        s.desk.put(3, Words(vec!["then"]));
        s.desk.put_first(3, Words(vec!["now"]));
        for _ in 0..3 {
            s.go.send(()).unwrap();
        }
        assert!(s.desk.settle(LONG));
        let did: Vec<_> = s.did.lock().unwrap().iter().map(|(k, w)| (*k, w.join(" "))).collect();
        assert_eq!(did, [(1, "begun".into()), (3, "then now".into()), (2, "later".into())]);

        let long = Desk::new(|_: &u8, _: &Words, unwanted: &Unwanted| {
            while !unwanted.load(Ordering::SeqCst) {
                std::thread::yield_now();
            }
        });
        long.put(1, Words(vec![]));
        while long.look(&1, |now, _| now.is_none()) {
            std::thread::yield_now();
        }
        long.take_back(&1);
        assert!(long.settle(LONG));
    }

    #[test]
    fn one_can_be_waited_for_by_itself() {
        let s = slow();
        s.desk.put(1, Words(vec!["a"]));
        s.desk.put(2, Words(vec!["b"]));
        s.go.send(()).unwrap();
        assert!(s.desk.settle_one(&1, LONG));
        assert!(!s.desk.settle_one(&2, SHORT));
        assert!(s.desk.settle_one(&3, SHORT), "nothing waits for that one");
        s.go.send(()).unwrap();
        assert!(s.desk.settle(LONG));
    }

    #[test]
    fn a_closed_desk_does_nothing_more() {
        let s = slow();
        s.desk.put(1, Words(vec!["begun"]));
        while s.desk.look(&1, |now, _| now.is_none()) {
            std::thread::yield_now();
        }
        s.desk.put(2, Words(vec!["never"]));
        // (closed first, and only then may the one that's begun end: else the next one could begin in between)
        let closing = std::thread::spawn({
            let desk = s.desk.clone();
            move || desk.close(LONG)
        });
        while !s.desk.shared.lock().closed {
            std::thread::yield_now();
        }
        s.go.send(()).unwrap();
        closing.join().unwrap();
        s.desk.put(3, Words(vec!["nor this"]));
        assert!(s.desk.settle(SHORT));
        assert_eq!(*s.did.lock().unwrap(), [(1, vec!["begun"])]);
    }

    #[test]
    fn the_thread_ends_when_there_is_nothing_left_and_one_that_panics_stops_nobody() {
        let did = Arc::new(AtomicUsize::new(0));
        let count = did.clone();
        let desk = Desk::new(move |k: &u8, _: &Words, _: &Unwanted| {
            assert_ne!(*k, 0, "the bad one");
            count.fetch_add(1, Ordering::SeqCst);
        });
        for round in 1..=3 {
            desk.put(0, Words(vec![]));
            desk.put(round, Words(vec![]));
            assert!(desk.settle(LONG));
            let until = Instant::now() + LONG;
            while desk.shared.lock().thread {
                assert!(Instant::now() < until, "the thread stays though there's nothing to do");
                std::thread::yield_now();
            }
            assert_eq!(did.load(Ordering::SeqCst), round as usize);
        }
    }

    #[test]
    fn a_file_is_there_once_settled_and_a_failure_is_told_with_its_name() {
        let dir = tempfile::tempdir().unwrap();
        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        let saves = Saves::later(move |what, why| tx.lock().unwrap().send((what, why)).unwrap(), None);
        let path = dir.path().join("a.json");
        for n in 0..20 {
            saves.write("a list", &path, format!("{n}").into_bytes()).unwrap();
        }
        assert!(saves.settle(LONG));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "19", "the newest is what stays");
        saves.write("the Shelf", &dir.path().join("gone/b.json"), vec![1]).unwrap();
        let (what, why) = rx.recv_timeout(LONG).unwrap();
        assert_eq!(what, "the Shelf");
        assert!(!why.is_empty());
        // Whoever waits for it hears it instead
        saves.write_now("your computers", &path, b"20".to_vec()).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "20");
        assert!(saves.write_now("your computers", &dir.path().join("gone/b.json"), vec![1]).is_err());
        assert!(rx.try_recv().is_err());
        // By itself it writes at once, and says so itself
        let now = Saves::default();
        now.write("a list", &path, b"now".to_vec()).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "now");
        assert!(now.write("a list", &dir.path().join("gone/b.json"), vec![1]).is_err());
    }
}
