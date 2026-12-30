//! This version beside the ones before it, and after them (Mission 11 §13.9,
//! §13.10; Mission 12 §5). The PC runs the real core of an older version in a process of its own
//! (`fixtures/beta4/driven.rs` and `beta5/driven.rs`, built from the tags v0.6.0-beta.4 and -beta.5:
//! `check.yml`, "long outages"); the outages between the two are cases 12a to 12d of `outages.rs`.
//!
//!   ITHMO_BEFORE=beta.5 ITHMO_OLD_DRIVEN=…/driven cargo test -p portal-core --test old_version -- --ignored
mod common;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use common::{TestNode, free_tcp_port, paired_online, start, start_in};
use portal_core::clip::{Contents, MemoryClipboard, Read};
use portal_core::events::{Snapshot, TransferPhase};
use portal_core::model::Incoming;
use portal_core::node::{Config, PairAction};
use portal_core::transfer::cloud::InCloud;

const NEEDS: &str = "ITHMO_OLD_DRIVEN: fixtures/<version>/driven.rs, built among the examples of that version's tag";
const LONG: Duration = Duration::from_secs(20);

/// The older version, running on the data in `dir`.
struct Old {
    child: Child,
    log: PathBuf,
}

impl Drop for Old {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        if std::thread::panicking() {
            eprintln!("---- {}\n{}", common::before(), std::fs::read_to_string(&self.log).unwrap_or_default());
        }
    }
}

impl Old {
    async fn open(dir: &Path, port: u16) -> Old {
        let log = dir.join("driven.log");
        let program = std::env::var_os("ITHMO_OLD_DRIVEN").expect(NEEDS);
        let mut c = Command::new(program);
        c.arg("--data").arg(dir).arg("--receive").arg(dir.join("Received"));
        c.args(["--name", "Old PC", "--port", &port.to_string()]);
        c.stdin(Stdio::piped()).stdout(std::fs::File::create(&log).unwrap()).stderr(Stdio::null());
        let old = Old { child: c.spawn().expect("the older version starts"), log };
        old.says("on port ").await;
        old
    }

    fn told(&mut self, line: &str) {
        writeln!(self.child.stdin.as_mut().unwrap(), "{line}").unwrap();
    }

    fn all(&self) -> String {
        std::fs::read_to_string(&self.log).unwrap_or_default()
    }

    /// Waits for a line that has `what` in it; the rest of that line.
    async fn says(&self, what: &str) -> String {
        let began = Instant::now();
        loop {
            let all = self.all();
            if let Some((rest, _)) = all.split_once(what).and_then(|(_, rest)| rest.split_once('\n')) {
                return rest.to_owned();
            }
            assert!(began.elapsed() < LONG, "it never says {what:?}");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    async fn quits(mut self) {
        self.told("quit");
        let began = Instant::now();
        while self.child.try_wait().unwrap().is_none() {
            assert!(began.elapsed() < LONG, "it doesn't quit");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }
}

fn text(s: &str) -> Contents {
    Contents { text: Some(s.into()), ..Default::default() }
}

/// This version (the Mac) and the older one (the PC), paired, both the same person's.
async fn both() -> (TestNode, Arc<MemoryClipboard>, Old, tempfile::TempDir, u16) {
    both_with(|_| {}).await
}

async fn both_with(on_mac: impl FnOnce(&mut Config)) -> (TestNode, Arc<MemoryClipboard>, Old, tempfile::TempDir, u16) {
    let clip = Arc::new(MemoryClipboard::default());
    let mine = clip.clone();
    let tweak = |c: &mut Config| {
        c.clipboard = mine;
        on_mac(c);
    };
    let mut mac = start("New Mac", tweak).await;
    let (dir, port) = (tempfile::tempdir().unwrap(), free_tcp_port());
    let mut old = Old::open(dir.path(), port).await;
    mac.core.connect(&format!("127.0.0.1:{port}")).await.unwrap();
    let id = mac.wait_for("the PC", |s| !s.peers.is_empty()).await.peers[0].id.clone();
    mac.core.pair(&id).await.unwrap();
    let code = old.says("PAIR CODE ").await;
    mac.core.pairing(PairAction::Code(code[..6].to_owned())).await.unwrap();
    mac.wait_for("paired", paired_online).await;
    old.says("ONLINE New Mac").await;
    mac.core.set_yours(&id, true).await;
    mac.core.set_clip_sync(&id, true).await;
    mac.core.set_shelf_share(&id, true).await;
    for line in ["mine", "sync"] {
        old.told(line);
        old.says(&format!("told: {line}")).await;
    }
    (mac, clip, old, dir, port)
}

async fn until(what: &str, mut is: impl FnMut() -> bool) {
    let began = Instant::now();
    while !is() {
        assert!(began.elapsed() < LONG, "{what}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

fn on_shelf(s: &Snapshot, what: &str) -> bool {
    s.shelf.iter().any(|i| i.preview.as_deref() == Some(what))
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the core of an older version; on main CI"]
async fn the_clipboard_goes_both_ways_and_a_private_copy_neither() {
    let (mut mac, clip, mut old, _dir, _) = both().await;
    let has = |what: &str| matches!(clip.current(), Read::Contents { contents, .. } if contents == text(what));
    tokio::time::sleep(Duration::from_millis(800)).await; // (what was there before is never sent)
    clip.copy(text("from the new one"));
    old.says("CLIP from the new one").await;
    old.told("copy from the old one");
    until("the old one's copy never came", || has("from the old one")).await;

    old.told("private hunter2");
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert!(has("from the old one"), "{:?}", clip.current());
    clip.copy_private_text("hunter3");
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert!(!old.all().contains("hunter3"));
    let s = mac.core.snapshot().await.unwrap();
    assert!(s.clips.iter().all(|c| !c.preview.contains("hunter")), "{:?}", s.clips);
    mac.wait_for("still connected", paired_online).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the core of an older version; on main CI"]
async fn the_shelf_goes_both_ways_and_the_lock_with_it() {
    let (mut mac, _clip, mut old, _dir, _) = both().await;
    old.told("shelf kept on the old one");
    mac.wait_for("what the old one keeps", |s| on_shelf(s, "kept on the old one")).await;
    mac.core.shelf_add("", "kept on the new one", false).await.unwrap();
    until("the old one never got it", || old.all().contains("kept on the new one")).await;
    old.told("lock hunter2");
    let s = mac.wait_for("the locked one", |s| s.shelf.iter().any(|i| i.name == "Locked")).await;
    let locked = s.shelf.iter().find(|i| i.name == "Locked").unwrap();
    assert!(locked.private && locked.preview.is_none(), "{locked:?}");
    // Taken off on one side: gone on both, and it doesn't come back
    let id = s.shelf.iter().find(|i| i.preview.as_deref() == Some("kept on the old one")).unwrap().id.clone();
    mac.core.shelf_remove(Some(vec![id])).await;
    until("the old one still has it", || {
        old.all().lines().rfind(|l| l.starts_with("SHELF")).is_some_and(|l| !l.contains("kept on the old one"))
    })
    .await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert!(!on_shelf(&mac.core.snapshot().await.unwrap(), "kept on the old one"), "it came back");
}

/// The update itself: the older version is in the middle of a send, is closed, and this version opens its data.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the core of an older version; on main CI"]
async fn this_version_opens_what_the_older_one_left_and_goes_on() {
    let (mut mac, _clip, mut old, dir, port) = both().await;
    let id = mac.core.snapshot().await.unwrap().peers[0].id.clone();
    old.told("shelf kept on the old one");
    mac.wait_for("what the old one keeps", |s| on_shelf(s, "kept on the old one")).await;
    // A folder whose order the older version decided: the big ones in the middle
    let folder = dir.path().join("Holiday");
    std::fs::create_dir(&folder).unwrap();
    for (n, mb) in [(1u8, 3usize), (2, 90), (3, 1), (4, 120), (5, 2)] {
        std::fs::write(folder.join(format!("{n}.bin")), vec![n; mb * 1024 * 1024]).unwrap();
    }
    old.told(&format!("send {}", folder.display()));
    mac.wait_for("the offer", |s| s.transfers.iter().any(|t| t.phase == TransferPhase::Offered)).await;
    mac.accept(false).await;
    let begun =
        |s: &Snapshot| s.transfers.iter().any(|t| t.phase == TransferPhase::Running && t.bytes > 8 * 1024 * 1024);
    let there = Instant::now();
    while !begun(&mac.core.snapshot().await.unwrap()) {
        assert!(there.elapsed() < LONG, "it never moves");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    old.quits().await;

    let mut new = start_in("Old PC", dir, |c| c.port = port).await;
    let s = new.wait_for("connected again", paired_online).await;
    assert_eq!(s.me.id, id, "it's the same computer");
    assert_eq!(s.me.name, "Old PC");
    assert!(on_shelf(&s, "kept on the old one"), "{:?}", s.shelf);
    assert!(s.peers.iter().any(|p| p.name == "New Mac" && p.paired && p.yours == Some(true)), "{:?}", s.peers);
    let done = |s: &Snapshot| s.transfers.iter().any(|t| t.phase == TransferPhase::Done);
    if !done(&s) {
        // Whoever closed it is asked, or it goes on by itself: either way one key at most
        let paused = s.transfers.iter().find(|t| t.phase == TransferPhase::Paused).map(|t| t.id);
        if let Some(tid) = paused {
            new.core.continue_transfer(tid).await.unwrap();
        }
        mac.wait_for_within(LONG * 2, "the rest of it", done).await;
    }
    for (n, mb) in [(1u8, 3usize), (2, 90), (3, 1), (4, 120), (5, 2)] {
        let got = std::fs::read(mac.received().join("Holiday").join(format!("{n}.bin"))).unwrap();
        assert!(got.len() == mb * 1024 * 1024 && got.iter().all(|b| *b == n), "{n}.bin isn't right");
    }
    common::assert_tidied_up(&mac.received()).await;
}

/// beta.4 refuses a "\" in a name and a first one like "A:B.pdf", and everything with it: it gets "_" for those.
/// And it can't start a file again that changed on the way: that one stays as it was read, and it's said here.
/// (Mission 11 §13) beta.5 takes the names as they are, and such a file from its beginning.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the core of an older version; on main CI"]
async fn names_it_would_refuse_and_a_running_recording_arrive() {
    let (mut mac, _, old, dir, _) = both().await;
    let out = mac.dir.path().join("out");
    std::fs::create_dir_all(out.join("Trip")).unwrap();
    for name in ["A:B test.pdf", "back\\slash.txt", "Trip/x\\y:z.txt"] {
        std::fs::write(out.join(name), name).unwrap();
    }
    let recording = out.join("Screen recording.mov");
    std::fs::write(&recording, vec![1; 60_000_000]).unwrap();
    let (stop, growing) = (Arc::new(std::sync::atomic::AtomicBool::new(false)), recording.clone());
    let switch = stop.clone();
    let writer = std::thread::spawn(move || {
        while !switch.load(std::sync::atomic::Ordering::SeqCst) {
            let mut file = std::fs::OpenOptions::new().append(true).open(&growing).unwrap();
            file.write_all(&[2; 1000]).unwrap();
            std::thread::sleep(Duration::from_millis(2));
        }
    });
    let id = mac.core.snapshot().await.unwrap().peers[0].id.clone();
    let paths = ["A:B test.pdf", "back\\slash.txt", "Trip", "Screen recording.mov"].map(|n| out.join(n));
    mac.core.send(&id, paths.to_vec()).await.unwrap();
    let over = |s: &Snapshot| s.transfers.last().is_some_and(|t| t.shown.is_none());
    let s = mac.wait_for_within(LONG, "it's over", over).await;
    stop.store(true, std::sync::atomic::Ordering::SeqCst);
    writer.join().unwrap();
    let t = s.transfers.last().unwrap();
    assert_eq!(t.phase, TransferPhase::Done, "{:?}", t.failure);
    let received = dir.path().join("Received");
    let names = match common::before().as_str() {
        "beta.4" => ["A_B test.pdf", "back_slash.txt", "Trip/x_y:z.txt", "Screen recording.mov"],
        _ => ["A:B test.pdf", "back\\slash.txt", "Trip/x\\y:z.txt", "Screen recording.mov"],
    };
    for name in names {
        assert!(received.join(name).is_file(), "{name}: {}", old.all());
    }
    let notes = &t.result.as_ref().unwrap().notes;
    assert!(notes.iter().any(|n| n.contains("still changing while it was sent")), "{notes:?}");
}

/// Mission 12 §15 and §17. More than fifty loose things from the older version are together in one folder here, never
/// loose; it hasn't said what it does with fifty, so nothing is promised for it. What's added on either side is only
/// counted where the older one sends, and what this one adds can be taken off here.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the core of an older version; on main CI"]
async fn many_at_once_and_what_was_added_with_an_older_version() {
    let (mut mac, _, mut old, dir, _) = both().await;
    let s = mac.core.snapshot().await.unwrap();
    let id = s.peers[0].id.clone();
    assert!(!s.peers[0].one_folder, "it says nothing about it");
    mac.core.set_incoming(&id, Incoming::Always).await;
    let sparse = |path: &Path, mb: u64| std::fs::File::create(path).unwrap().set_len(mb * 1024 * 1024).unwrap();

    let film_goes = |s: &Snapshot| s.transfers.iter().any(|t| t.phase == TransferPhase::Running);
    let held = |s: &Snapshot| s.transfers.iter().any(|t| t.phase == TransferPhase::Paused);
    let film = |s: &Snapshot| s.transfers.iter().find_map(|t| t.added.clone());
    // (beta.4 adds nothing to a send that's under way: what comes later is a delivery of its own there)
    if common::before() != "beta.4" {
        let out = dir.path().join("out");
        std::fs::create_dir(&out).unwrap();
        sparse(&out.join("film.mov"), 600);
        old.told(&format!("send {}", out.join("film.mov").display()));
        // (held here while things are added: a fast computer has all of it after a second)
        let tid = mac.wait_for("it comes", film_goes).await.transfers[0].id;
        mac.core.pause(tid).await;
        mac.wait_for("it's held", held).await;
        for n in 0..60 {
            let path = out.join(format!("{n}.txt"));
            std::fs::write(&path, n.to_string()).unwrap();
            old.told(&format!("add {}", path.display()));
        }
        let added = film(&mac.wait_for("they were added", |s| film(s).is_some_and(|a| a.items == 60)).await).unwrap();
        assert!(added.things.is_empty() && added.joined.is_empty(), "nothing has a ×: {added:?}");
        mac.core.resume(tid).await;
        let there = mac.received();
        let loose = |dir: &Path| std::fs::read_dir(dir).unwrap().flatten().filter(|e| e.path().is_file()).count();
        let all = |s: &Snapshot| {
            assert_eq!(loose(&there), 0, "never loose");
            let done = s.transfers.iter().filter(|t| t.phase == TransferPhase::Done);
            done.filter_map(|t| t.result.as_ref()).any(|r| r.files == 61)
        };
        mac.wait_for_within(LONG * 2, "all of it", all).await;
        let folders: Vec<_> = std::fs::read_dir(&there).unwrap().flatten().filter(|e| e.path().is_dir()).collect();
        let folders: Vec<_> = folders.iter().filter(|e| !e.file_name().to_string_lossy().starts_with('.')).collect();
        assert_eq!((folders.len(), loose(&folders[0].path())), (1, 61), "{folders:?}");
    }

    let mine = mac.dir.path().join("mine");
    std::fs::create_dir(&mine).unwrap();
    sparse(&mine.join("second.mov"), 600);
    for name in ["a.txt", "b.txt"] {
        std::fs::write(mine.join(name), name).unwrap();
    }
    mac.core.send(&id, vec![mine.join("second.mov")]).await.unwrap();
    let tid = mac
        .wait_for("it goes", film_goes)
        .await
        .transfers
        .iter()
        .find(|t| t.phase == TransferPhase::Running)
        .unwrap()
        .id;
    mac.core.pause(tid).await;
    mac.wait_for("it's held", held).await;
    for (_, added) in mac.core.send_many(vec![id.clone()], vec![mine.join("a.txt"), mine.join("b.txt")]).await {
        added.unwrap();
    }
    let listed = |s: &Snapshot| film(s).is_some_and(|a| a.things.len() == 2);
    let s = mac.wait_for("both are listed", listed).await;
    let a = film(&s).unwrap().things[0].clone();
    assert_eq!(a.name, "a.txt");
    mac.core.take_off(tid, Some(vec![a.id])).await.unwrap();
    mac.core.resume(tid).await;
    let received = dir.path().join("Received");
    until("the other one arrives", || received.join("b.txt").is_file()).await;
    assert!(received.join("second.mov").is_file() && !received.join("a.txt").exists(), "{}", old.all());
}

/// Nobody can read this one while what comes back is there. (Windows: another program has it for itself.)
fn locked(path: &Path) -> Option<std::fs::File> {
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        Some(std::fs::OpenOptions::new().read(true).share_mode(0).open(path).unwrap())
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, PermissionsExt::from_mode(0o000)).unwrap();
        None
    }
}

/// Mission 12 §37: one of two can't be read. The older version hands the reason back to nobody; here it's known.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the core of an older version; on main CI"]
async fn why_one_stayed_is_known_here_with_an_older_version() {
    let (mut mac, _, old, dir, _) = both().await;
    let id = mac.core.snapshot().await.unwrap().peers[0].id.clone();
    let [a, b] = ["a.txt", "b.txt"].map(|n| mac.dir.path().join(n));
    [&a, &b].iter().for_each(|f| std::fs::write(f, "x").unwrap());
    let _lock = locked(&a);
    mac.core.send(&id, vec![a, b]).await.unwrap();
    let over = |s: &Snapshot| s.transfers.last().is_some_and(|t| t.phase == TransferPhase::Done);
    let s = mac.wait_for_within(LONG, "it's over", over).await;
    let m = s.transfers.last().unwrap().missed.clone().expect("it's said");
    let why = if cfg!(windows) { "Another app has it open." } else { "Ithmo isn’t allowed to open it." };
    assert_eq!((m.files, m.of, &*m.items[0].path, &*m.items[0].why), (1, 2, "a.txt", why), "{}", old.all());
    assert!(dir.path().join("Received/b.txt").is_file());
}

/// …and after a Pause in which they have come, it's an ordinary send again: nothing of the cloud's step is left.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the core of an older version; on main CI"]
async fn a_pause_until_the_cloud_is_through_with_an_older_version() {
    let cloud = Arc::new(InCloud::with([("a.heic", Duration::from_secs(4), None)]));
    let tweak = |c: &mut Config| {
        c.fault_cloud = Some(cloud);
        c.fault_rate = Some(4 * 1024 * 1024);
    };
    let (mut mac, _, old, dir, _) = both_with(tweak).await;
    let id = mac.core.snapshot().await.unwrap().peers[0].id.clone();
    let paths: Vec<PathBuf> = ["a.heic", "film.mov"].map(|n| mac.dir.path().join(n)).to_vec();
    std::fs::write(&paths[0], "a picture").unwrap();
    std::fs::write(&paths[1], vec![3; 8 * 1024 * 1024]).unwrap();
    mac.core.send(&id, paths).await.unwrap();
    let step = |s: &Snapshot| s.transfers.last().is_some_and(|t| t.from_cloud.is_some_and(|c| !c.over));
    let tid = mac.wait_for("it gets it first", step).await.transfers[0].id;
    mac.core.pause(tid).await;
    mac.wait_for("paused", |s| s.transfers[0].phase == TransferPhase::Paused).await;
    tokio::time::sleep(Duration::from_secs(5)).await;
    mac.core.resume(tid).await;
    let moves = |s: &Snapshot| s.transfers[0].phase == TransferPhase::Running && s.transfers[0].bytes > 1024 * 1024;
    let s = mac.wait_for_within(LONG, "it goes", moves).await;
    assert!(!step(&s), "{:?}", s.transfers[0].from_cloud);
    let over = |s: &Snapshot| s.transfers[0].phase == TransferPhase::Done;
    let s = mac.wait_for_within(LONG, "it's over", over).await;
    assert!(s.transfers[0].missed.is_none());
    for name in ["a.heic", "film.mov"] {
        assert!(dir.path().join("Received").join(name).is_file(), "{name}: {}", old.all());
    }
}

/// Mission 12 §36: files come from the cloud first, and the older version, which hears nothing of it, waits. One doesn't
/// come: the rest goes, and it's named here with its reason.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the core of an older version; on main CI"]
async fn from_the_cloud_first_with_an_older_version() {
    let (long, no_answer) = (Duration::from_secs(8), if cfg!(windows) { 426 } else { 60 });
    let files = [("a.heic", long, None), ("b.heic", Duration::from_millis(100), Some(no_answer))];
    let cloud = Arc::new(InCloud::with(files));
    let (mut mac, _, old, dir, _) = both_with(|c| c.fault_cloud = Some(cloud)).await;
    let id = mac.core.snapshot().await.unwrap().peers[0].id.clone();
    let paths: Vec<PathBuf> = ["a.heic", "b.heic", "c.heic"].map(|n| mac.dir.path().join(n)).to_vec();
    paths.iter().for_each(|f| std::fs::write(f, "a picture").unwrap());
    mac.core.send(&id, paths).await.unwrap();
    let asks = |s: &Snapshot| s.transfers.last().is_some_and(|t| t.asks.is_some());
    let s = mac.wait_for_within(LONG * 2, "it asks about the one", asks).await;
    let received = dir.path().join("Received");
    assert!(!received.join("c.heic").exists(), "nothing went before they were all here: {}", old.all());
    mac.core.send_the_rest(s.transfers.last().unwrap().id).await.unwrap();
    let over = |s: &Snapshot| s.transfers.last().is_some_and(|t| t.phase == TransferPhase::Done);
    let s = mac.wait_for_within(LONG, "it's over", over).await;
    let m = s.transfers.last().unwrap().missed.clone().expect("it's said");
    assert_eq!((m.files, m.of, &*m.items[0].path), (1, 3, "b.heic"));
    assert!(m.items[0].why.contains("didn’t answer"), "{:?}", m.items);
    for name in ["a.heic", "c.heic"] {
        assert!(received.join(name).is_file(), "{name}: {}", old.all());
    }
}
