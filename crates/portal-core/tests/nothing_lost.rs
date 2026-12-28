//! Nothing is lost, and nothing is called done that isn't (Mission 11 §13): the
//! receive folder's drive goes away and comes back, a file goes missing in the
//! hidden folder, a name one of the two systems can't have, a file that's still
//! being written, more things than one offer can name; and a send of which nothing
//! went, or not all of it (Mission 12 §37). Files from the cloud: `tests/cloud.rs`.

mod common;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use common::{TestNode, Transfers, pair_ours, start, start_in};
use portal_core::events::{Asks, Event, Snapshot, TransferPhase, TransferView};
use portal_core::model::Incoming;
use portal_core::node::Config;
use portal_core::transfer::cloud::InCloud;
use portal_core::transfer::journal::Stopped;
use portal_core::transfer::shown::Shown;

const MB: usize = 1024 * 1024;
const MS: Duration = Duration::from_millis(1);
const LONG: Duration = Duration::from_secs(60);

fn view(s: &Snapshot) -> TransferView {
    s.transfer().cloned().expect("a transfer")
}

fn over(s: &Snapshot) -> bool {
    s.transfer().is_some_and(|t| {
        matches!(t.phase, TransferPhase::Done | TransferPhase::Failed | TransferPhase::Cancelled) && t.shown.is_none()
    })
}

fn noise(len: usize, seed: u32) -> Vec<u8> {
    let mut x = seed | 1;
    let mut next = || {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        x as u8
    };
    (0..len).map(|_| next()).collect()
}

fn write_file(path: &Path, data: &[u8]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, data).unwrap();
}

fn slow(c: &mut Config) {
    c.fault_rate = Some(8 * MB as u64);
}

/// The PC's receive folder is on a stick.
fn on_a_stick(c: &mut Config) {
    c.receive_dir = Some(c.data_dir.join("Volumes/Stick/Received"));
}

/// Every file under it, by path, but nothing in the hidden folder.
fn files_in(root: &Path) -> Vec<String> {
    fn walk(dir: &Path, root: &Path, out: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            if e.file_name() == ".ithmo-incoming" {
                continue;
            }
            if e.path().is_dir() {
                walk(&e.path(), root, out);
            } else {
                let path = e.path().strip_prefix(root).unwrap().display().to_string();
                out.push(if cfg!(windows) { path.replace('\\', "/") } else { path });
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out.sort();
    out
}

/// The Mac sends to the PC, which takes its files without asking.
struct Two {
    mac: TestNode,
    pc: TestNode,
}

impl Two {
    async fn with(on_mac: impl FnOnce(&mut Config), on_pc: impl FnOnce(&mut Config)) -> Two {
        let mut mac = start("MacBook Pro", on_mac).await;
        let mut pc = start("Desk PC", on_pc).await;
        let addr = mac.addr().parse().unwrap();
        pair_ours(&mut mac, &mut pc, addr).await;
        Two { mac, pc }
    }

    fn out(&self) -> PathBuf {
        self.mac.dir.path().join("out")
    }

    fn file(&self, name: &str, data: &[u8]) -> PathBuf {
        let path = self.out().join(name);
        write_file(&path, data);
        path
    }

    async fn send(&self, paths: Vec<PathBuf>) {
        self.mac.core.send(&self.pc.id().await, paths).await.unwrap();
    }

    async fn arrived(&mut self, mb: usize) {
        self.pc.wait_for("bytes", |s| s.transfer().is_some_and(|t| t.bytes >= (mb * MB) as u64)).await;
    }

    /// How it ended: on the Mac, and on the PC.
    async fn ends(&mut self) -> (TransferView, TransferView) {
        let sent = self.mac.wait_for_within(LONG, "it's over", over).await;
        let got = self.pc.wait_for_within(LONG, "it's over", over).await;
        (view(&sent), view(&got))
    }

    async fn both_done(&mut self) -> (TransferView, TransferView) {
        let (sent, got) = self.ends().await;
        assert_eq!(sent.phase, TransferPhase::Done, "{:?}", sent.failure);
        assert_eq!(got.phase, TransferPhase::Done, "{:?}", got.failure);
        (sent, got)
    }

    /// The hidden folder of the one transfer that's coming in.
    fn hidden(&self) -> PathBuf {
        let area = self.pc.received().join(".ithmo-incoming");
        std::fs::read_dir(area).unwrap().next().expect("a hidden folder").unwrap().path()
    }
}

fn notes(t: &TransferView) -> Vec<String> {
    t.result.as_ref().map(|r| r.notes.clone()).unwrap_or_default()
}

// ---- the receive folder isn't there ------------------------------------------

/// A folder that a drive is mounted at.
struct Stick {
    at: PathBuf,
    apart: PathBuf,
}

impl Stick {
    fn of(node: &TestNode) -> Self {
        Self { at: node.dir.path().join("Volumes/Stick"), apart: node.dir.path().join("in a pocket") }
    }

    fn pull_out(&self) {
        std::fs::rename(&self.at, &self.apart).unwrap();
    }

    fn put_back(&self) {
        assert!(!self.at.exists(), "nobody made another one in its place");
        std::fs::rename(&self.apart, &self.at).unwrap();
    }
}

fn away(s: &Snapshot) -> bool {
    s.transfer().is_some_and(|t| t.asks == Some(Asks::Away { name: "Stick".into() }))
}

async fn reopen(node: TestNode, tweak: impl FnOnce(&mut Config)) -> TestNode {
    let TestNode { dir, name, port, .. } = node;
    start_in(&name, dir, |c| {
        c.port = port;
        tweak(c);
    })
    .await
}

/// It says which folder isn't there, the other computer waits, and nothing is given up for some seconds.
async fn waits_for_the_stick(two: &mut Two) -> u64 {
    let s = two.pc.wait_for("it says what's missing", away).await;
    assert_eq!((view(&s).phase, view(&s).shown), (TransferPhase::Paused, Some(Shown::Asks)));
    two.mac.wait_for("the Mac waits", |s| view(s).shown == Some(Shown::Waiting)).await;
    let said = two.pc.core.continue_transfer(view(&s).id).await;
    assert_eq!(said, Err("“Stick” still isn’t there.".into()));
    tokio::time::sleep(Duration::from_secs(6)).await;
    let s = two.pc.core.snapshot().await.unwrap();
    assert!(away(&s) && view(&s).phase == TransferPhase::Paused, "{:?}", view(&s));
    assert_eq!(view(&two.mac.core.snapshot().await.unwrap()).phase, TransferPhase::Paused);
    view(&s).bytes
}

/// The computer starts before the drive is there.
#[tokio::test]
async fn a_receive_folder_that_isnt_there_after_a_start_is_waited_for() {
    let mut two = Two::with(slow, on_a_stick).await;
    let film = noise(24 * MB, 7);
    let src = two.file("film.mov", &film);
    two.send(vec![src]).await;
    two.arrived(8).await;
    two.pc.core.shutdown_for(Stopped::Quit).await;
    let stick = Stick::of(&two.pc);
    stick.pull_out();
    two.pc = reopen(two.pc, on_a_stick).await;
    let had = waits_for_the_stick(&mut two).await;
    assert!(had >= 7 * MB as u64, "what had arrived still counts: {had}");
    stick.put_back();
    let (sent, _) = two.both_done().await;
    let kept = sent.result.unwrap().kept_bytes;
    assert!(kept >= 7 * MB as u64, "it wasn't sent again: only {kept} bytes were kept");
    assert!(std::fs::read(two.pc.dir.path().join("Volumes/Stick/Received/film.mov")).unwrap() == film);
}

/// The drive is pulled out in the middle.
#[cfg(unix)]
#[tokio::test]
async fn a_receive_folder_that_goes_while_files_arrive_is_waited_for() {
    let mut two = Two::with(slow, on_a_stick).await;
    let all: Vec<_> = (0..44u32).map(|n| two.file(&format!("clip {n:02}.mov"), &noise(MB, n + 1))).collect();
    two.send(all.clone()).await;
    two.arrived(14).await; // (it's saved once a second)
    let stick = Stick::of(&two.pc);
    stick.pull_out();
    waits_for_the_stick(&mut two).await;
    stick.put_back();
    let moves = |s: &Snapshot| view(s).phase == TransferPhase::Running && view(s).shown == Some(Shown::Moving);
    two.mac.wait_for("the Mac says that it moves again", moves).await;
    let (sent, got) = two.both_done().await;
    let kept = sent.result.unwrap().kept_bytes;
    assert!(kept >= 5 * MB as u64, "only {kept} bytes were kept");
    assert_eq!(got.result.unwrap().files, 44);
    let there = two.pc.dir.path().join("Volumes/Stick/Received");
    for src in all {
        assert!(std::fs::read(there.join(src.file_name().unwrap())).unwrap() == std::fs::read(&src).unwrap());
    }
}

/// Three small things and their contents.
async fn send_three(two: &Two) {
    for name in ["a.txt", "Trip/b.jpg", "c.txt"] {
        two.file(name, name.as_bytes());
    }
    two.send(["a.txt", "Trip", "c.txt"].map(|n| two.out().join(n)).to_vec()).await;
}

fn slowly_into_place(c: &mut Config) {
    on_a_stick(c);
    c.fault_move_delay = Some(1200 * MS);
}

/// Waits until the first of them is in its place.
async fn first_in_place(received: &Path) {
    for _ in 0..500 {
        if !files_in(received).is_empty() {
            return;
        }
        tokio::time::sleep(20 * MS).await;
    }
    panic!("nothing got to its place");
}

/// The drive goes while everything is put in its place. It stays where it had got to, also when Ithmo is
/// closed and opened again meanwhile, with the drive still away; and the drive comes back while the other
/// computer isn't there to hear of it. In the end everything is there once, and both sides say so.
#[tokio::test]
async fn a_drive_that_goes_while_things_move_into_place_is_waited_for() {
    let mut two = Two::with(|_| {}, slowly_into_place).await;
    let received = two.pc.dir.path().join("Volumes/Stick/Received");
    send_three(&two).await;
    first_in_place(&received).await;
    let stick = Stick::of(&two.pc);
    stick.pull_out();
    let s = two.pc.wait_for_within(LONG, "it says what's missing", away).await;
    assert_eq!(view(&s).phase, TransferPhase::Paused);
    two.mac.wait_for("the Mac waits", |s| view(s).shown == Some(Shown::Waiting)).await;
    // A start with what had been noted, and no drive
    two.pc.core.shutdown_for(Stopped::Quit).await;
    two.pc = reopen(two.pc, slowly_into_place).await;
    two.pc.wait_for("it still says so", away).await;
    two.pc.core.shutdown_for(Stopped::Quit).await;
    stick.put_back();
    two.pc = reopen(two.pc, slowly_into_place).await;
    let (sent, got) = two.both_done().await;
    assert_eq!((sent.result.unwrap().files, got.result.unwrap().files), (3, 3));
    assert_eq!(files_in(&received), ["Trip/b.jpg", "a.txt", "c.txt"]);
}

// ---- a file goes missing in the hidden folder --------------------------------

/// Sends a trip and two loose files; `meanwhile` happens to the hidden folder when all of it has arrived.
async fn with_the_hidden_folder(meanwhile: impl FnOnce(&Path)) -> Two {
    let mut two = Two::with(|_| {}, |c| c.fault_finish_delay = Some(1500 * MS)).await;
    for (name, len) in [("Trip/IMG_1.jpg", 2000), ("Trip/IMG_2.jpg", 3000), ("notes.txt", 400), ("film.mov", 5000)] {
        two.file(name, &noise(len, len as u32));
    }
    two.send(["Trip", "notes.txt", "film.mov"].map(|n| two.out().join(n)).to_vec()).await;
    two.pc.wait_for("all of it", |s| s.transfer().is_some_and(|t| t.bytes == 10_400)).await;
    tokio::time::sleep(300 * MS).await;
    meanwhile(&two.hidden());
    two
}

#[tokio::test]
async fn a_file_that_vanished_before_it_was_saved_is_counted_and_said() {
    let mut two = with_the_hidden_folder(|dir| {
        std::fs::remove_file(dir.join("notes.txt")).unwrap();
        std::fs::remove_file(dir.join("Trip/IMG_2.jpg")).unwrap();
    })
    .await;
    let (sent, got) = two.both_done().await;
    let (s, g) = (sent.result.clone().unwrap(), got.result.clone().unwrap());
    assert_eq!(((s.files, s.bytes), (g.files, g.bytes)), ((2, 7000), (2, 7000)));
    // (Mission 12 §37: with everything else that isn't there, and said once)
    let missing = |place: &str| {
        let why = format!("It went missing{place} before it could be saved.");
        (2, 4, owned(&[("Trip/IMG_2.jpg", &why), ("notes.txt", &why)]))
    };
    assert_eq!((missed(&got), missed(&sent)), (missing(""), missing(" on Desk PC")));
    assert!(notes(&got).is_empty() && notes(&sent).is_empty(), "{:?} {:?}", notes(&got), notes(&sent));
    assert_eq!(files_in(&two.pc.received()), ["Trip/IMG_1.jpg", "film.mov"]);
    // History and Details say the same
    for node in [&mut two.mac, &mut two.pc] {
        let h = &node.core.history().await[0];
        assert_eq!((h.files, h.missed, h.bytes), (2, 2, 7000), "{}", node.name);
        let said = node.drain_logs();
        assert!(!said.iter().any(|l| l.contains("Every file checked")), "{}: {said:#?}", node.name);
    }
}

#[tokio::test]
async fn when_all_of_it_vanished_nothing_is_called_received() {
    let mut two = with_the_hidden_folder(|dir| {
        for name in ["notes.txt", "film.mov", "Trip/IMG_1.jpg", "Trip/IMG_2.jpg"] {
            std::fs::remove_file(dir.join(name)).unwrap();
        }
    })
    .await;
    let (sent, got) = two.ends().await;
    assert_eq!((sent.phase, got.phase), (TransferPhase::Failed, TransferPhase::Failed));
    for t in [&sent, &got] {
        assert!(t.failure.as_ref().unwrap().contains("went missing before"), "{:?}", t.failure);
    }
    assert!(two.pc.core.history().await.is_empty() && two.mac.core.history().await.is_empty());
}

// ---- a file that something else has open (Windows) -----------------------------

/// Opens it as a virus scanner may: until it's closed, nobody can move it, write to it or remove it.
#[cfg(windows)]
fn looked_at(paths: Vec<PathBuf>, how_long: Duration) {
    use std::os::windows::fs::OpenOptionsExt;
    let open = |p: &PathBuf| std::fs::OpenOptions::new().read(true).share_mode(1).open(p).unwrap();
    let held: Vec<std::fs::File> = paths.iter().map(open).collect();
    std::thread::spawn(move || {
        std::thread::sleep(how_long);
        drop(held);
    });
}

/// While it goes into place: something in a folder, and a bundle that becomes an archive.
#[cfg(windows)]
#[tokio::test]
async fn whats_open_for_a_moment_at_the_end_is_waited_for() {
    let mut two = Two::with(|_| {}, |c| c.fault_finish_delay = Some(1500 * MS)).await;
    for name in ["Trip/IMG_1.jpg", "Plan.pages/Index.xml", "notes.txt"] {
        two.file(name, name.as_bytes());
    }
    two.send(["Trip", "Plan.pages", "notes.txt"].map(|n| two.out().join(n)).to_vec()).await;
    let all_here = |s: &Snapshot| s.transfer().is_some_and(|t| t.total_bytes > 0 && t.bytes == t.total_bytes);
    two.pc.wait_for("all of it", all_here).await;
    tokio::time::sleep(300 * MS).await;
    let hidden = two.hidden();
    looked_at(vec![hidden.join("Trip/IMG_1.jpg"), hidden.join("Plan.pages")], Duration::from_secs(5));
    two.both_done().await;
    assert_eq!(files_in(&two.pc.received()), ["Plan.pages.tar", "Trip/IMG_1.jpg", "notes.txt"]);
}

/// The file that was coming in, when it goes on after a pause.
#[cfg(windows)]
#[tokio::test]
async fn a_partial_file_thats_open_for_a_moment_goes_on() {
    let mut two = Two::with(slow, |_| {}).await;
    let film = noise(24 * MB, 7);
    let src = two.file("film.mov", &film);
    two.send(vec![src]).await;
    two.arrived(12).await;
    let tid = view(&two.mac.core.snapshot().await.unwrap()).id;
    two.mac.core.pause(tid).await;
    let paused = |s: &Snapshot| view(s).phase == TransferPhase::Paused;
    two.mac.wait_for("paused", paused).await;
    two.pc.wait_for("paused there", paused).await;
    looked_at(vec![two.hidden().join("film.mov")], Duration::from_secs(4));
    two.mac.core.resume(tid).await;
    let (sent, _) = two.both_done().await;
    assert!(sent.result.unwrap().kept_bytes >= 8 * MB as u64);
    assert!(std::fs::read(two.pc.received().join("film.mov")).unwrap() == film);
}

// ---- names ---------------------------------------------------------------------

/// "A/B test.pdf" in Finder is "A:B test.pdf" on the disk; a badly made zip leaves "\" in names.
#[cfg(unix)]
async fn odd_names(the_old_version_receives: bool) {
    let mut two = Two::with(|_| {}, |c| c.fault_cannot_move = the_old_version_receives).await;
    let names = ["A:B test.pdf", "N:A/x:y.txt", "back\\slash.txt", "Trip/..\\up.txt", "Trip/C:\\deep\\one.txt"];
    for (n, name) in names.iter().enumerate() {
        two.file(name, &noise(1000 + n, n as u32));
    }
    two.send(["A:B test.pdf", "N:A", "back\\slash.txt", "Trip"].map(|n| two.out().join(n)).to_vec()).await;
    let (_, got) = two.both_done().await;
    let mut want = names.map(str::to_owned);
    if the_old_version_receives {
        // (what it would refuse is "_"; it takes a ":" anywhere else)
        want = ["A_B test.pdf", "N_A/x:y.txt", "back_slash.txt", "Trip/.._up.txt", "Trip/C:_deep_one.txt"]
            .map(str::to_owned);
        assert!(got.items.iter().all(|i| !i.name.contains(['\\', ':'])), "{:?}", got.items);
    }
    want.sort();
    assert_eq!(files_in(&two.pc.received()), want);
    assert_eq!(files_in(two.pc.dir.path()).iter().filter(|f| f.ends_with("one.txt")).count(), 1);
}

#[cfg(unix)]
#[tokio::test]
async fn names_only_a_mac_can_have_arrive() {
    odd_names(false).await;
}

#[cfg(unix)]
#[tokio::test]
async fn an_older_version_gets_names_it_takes() {
    odd_names(true).await;
}

// ---- a file that changes while it's sent --------------------------------------

const STILL: &str = "“Screen recording.mov” was still changing while it was sent. Send it again when it’s finished.";

#[tokio::test]
async fn a_file_that_changed_on_the_way_is_sent_again() {
    let mut two = Two::with(slow, |_| {}).await;
    // (long enough that it's still being read: what's read is up to 9 MB ahead of what has arrived)
    let src = two.file("Screen recording.mov", &noise(24 * MB, 3));
    two.send(vec![src.clone()]).await;
    two.arrived(4).await;
    // (longer, and different from its first byte on; never shorter in between)
    let better = noise(25 * MB, 4);
    let mut file = std::fs::OpenOptions::new().write(true).open(&src).unwrap();
    std::io::Write::write_all(&mut file, &better).unwrap();
    drop(file);
    let (sent, got) = two.both_done().await;
    assert!(std::fs::read(two.pc.received().join("Screen recording.mov")).unwrap() == better, "it isn't the last one");
    for t in [&sent, &got] {
        assert!(!notes(t).iter().any(|n| n.contains("changing")), "{:?}", notes(t));
        assert_eq!(t.result.as_ref().unwrap().bytes, 25 * MB as u64);
    }
}

/// It grows until it's switched off.
struct Recording {
    stop: Arc<AtomicBool>,
    writer: Option<std::thread::JoinHandle<()>>,
}

impl Recording {
    fn into(path: &Path) -> Self {
        let (stop, path) = (Arc::new(AtomicBool::new(false)), path.to_owned());
        let switch = stop.clone();
        let writer = std::thread::spawn(move || {
            use std::io::Write;
            let mut n = 0;
            while !switch.load(Ordering::SeqCst) {
                n += 1;
                let mut file = std::fs::OpenOptions::new().append(true).open(&path).unwrap();
                file.write_all(&noise(50_000, n)).unwrap();
                drop(file);
                std::thread::sleep(30 * MS);
            }
        });
        Self { stop, writer: Some(writer) }
    }
}

impl Drop for Recording {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let _ = self.writer.take().map(|w| w.join());
    }
}

async fn a_recording(to_an_older_version: bool) {
    let mut two = Two::with(slow, |c| c.fault_cannot_move = to_an_older_version).await;
    let src = two.file("Screen recording.mov", &noise(20 * MB, 3));
    let after = two.file("zz last.txt", b"it goes on after it");
    let running = Recording::into(&src);
    // (smallest first, so it's the last one; and one that joins comes after it)
    two.send(vec![src.clone(), after]).await;
    let (sent, got) = two.both_done().await;
    drop(running);
    assert!(notes(&sent).iter().any(|n| n == STILL), "{:?}", notes(&sent));
    if !to_an_older_version {
        assert!(notes(&got).iter().any(|n| n == STILL), "{:?}", notes(&got));
        let said = two.pc.drain_logs();
        assert!(!said.iter().any(|l| l.contains("Every file checked")), "{said:#?}");
    }
    // What arrived stays: the beginning of it
    let there = std::fs::read(two.pc.received().join("Screen recording.mov")).unwrap();
    assert!(there.len() >= 20 * MB && std::fs::read(&src).unwrap().starts_with(&there), "{} bytes", there.len());
}

#[tokio::test]
async fn a_recording_thats_still_running_is_said_on_both_sides() {
    a_recording(false).await;
}

#[tokio::test]
async fn a_recording_sent_to_an_older_version_is_said_here() {
    a_recording(true).await;
}

/// Something in an app changes after the send was listed, before its turn.
#[tokio::test]
async fn a_bundle_goes_as_it_is_when_its_turn_comes() {
    let mut two = Two::with(slow, |_| {}).await;
    let first = two.file("first.mov", &noise(12 * MB, 3));
    let pages = two.out().join("Big.pages");
    let inside = |n: &str| pages.join(n);
    write_file(&inside("Data/picture.bin"), &noise(13 * MB, 5));
    write_file(&inside("Index.xml"), b"a short one");
    two.send(vec![first, two.out().join("Big.pages")]).await;
    two.arrived(2).await;
    write_file(&inside("Index.xml"), b"a much longer one, saved while the others were on their way");
    std::fs::remove_file(inside("Data/picture.bin")).unwrap();
    write_file(&inside("Data/another.bin"), &noise(2 * MB, 6));
    let (sent, got) = two.both_done().await;
    let there = two.pc.received();
    if cfg!(unix) {
        assert_eq!(files_in(&there), ["Big.pages/Data/another.bin", "Big.pages/Index.xml", "first.mov"]);
        assert!(std::fs::read(there.join("Big.pages/Index.xml")).unwrap().starts_with(b"a much longer one"));
    }
    for t in [&sent, &got] {
        assert!(!notes(t).iter().any(|n| n.contains("changing")), "{:?}", notes(t));
    }
}

// ---- none of it went, or not all of it (Mission 12 §37) ------------------------

/// Nobody can open these for as long as this is held: no right to (a Mac), or another program has them
/// for itself (Windows).
struct Locked {
    #[cfg(unix)]
    files: Vec<PathBuf>,
    #[cfg(windows)]
    _open: Vec<std::fs::File>,
}

impl Locked {
    fn all(files: Vec<PathBuf>) -> Self {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            files.iter().for_each(|f| std::fs::set_permissions(f, PermissionsExt::from_mode(0o000)).unwrap());
            Self { files }
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            let open = |f: &PathBuf| std::fs::OpenOptions::new().read(true).share_mode(0).open(f).unwrap();
            Self { _open: files.iter().map(open).collect() }
        }
    }
}

#[cfg(unix)]
impl Drop for Locked {
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt;
        for f in &self.files {
            let _ = std::fs::set_permissions(f, PermissionsExt::from_mode(0o644));
        }
    }
}

/// Why a locked one didn't go, where it is and on the other computer, and what to do.
const LOCKED: (&str, &str, &str) = if cfg!(windows) {
    ("Another app has it open.", "Another app has it open on MacBook Pro.", "Close it there, then try again.")
} else {
    ("Ithmo isn’t allowed to open it.", "Ithmo isn’t allowed to open it on MacBook Pro.", "Allow it, then try again.")
};

/// What was left behind, as (its path, the reason).
fn missed(t: &TransferView) -> (u64, u64, Vec<(String, String)>) {
    let m = t.missed.clone().unwrap_or_default();
    (m.files, m.of, m.items.into_iter().map(|i| (i.path, i.why)).collect())
}

/// What a computer has said since: its log, and its news as (small, open).
fn said(node: &mut TestNode) -> (Vec<String>, Vec<(String, String)>) {
    let (log, news) = node.drain_logs_keeping(|e| matches!(e, Event::News(_)));
    let news = news.into_iter().filter_map(|e| if let Event::News(n) = e { Some(n.message()) } else { None });
    (log, news.map(|m| (m.title.whole(), m.line)).collect())
}

fn owned(all: &[(&str, &str)]) -> Vec<(String, String)> {
    all.iter().map(|(a, b)| ((*a).into(), (*b).into())).collect()
}

/// Neither side calls anything sent, saved or checked, and nothing is there.
async fn nothing_went(two: &mut Two, name: &str, here: &str, there: &str, help: &str) {
    let (sent, got) = two.ends().await;
    assert_eq!((sent.phase, got.phase), (TransferPhase::Failed, TransferPhase::Failed));
    assert_eq!((sent.result.is_none(), got.result.is_none()), (true, true));
    assert_eq!(sent.failure.as_deref(), Some(&*format!("{here} {help}")));
    assert_eq!(got.failure.as_deref(), Some(there));
    assert_eq!(missed(&sent), (1, 1, owned(&[(name, here)])));
    assert_eq!(missed(&got), (1, 1, owned(&[(name, there)])));
    assert!(sent.can_send_again, "Try again");
    assert!(two.mac.core.history().await.is_empty() && two.pc.core.history().await.is_empty());
    assert_eq!(files_in(&two.pc.received()), Vec::<String>::new());
    // (there's one line for it: the first sentence)
    let line = |s: &str| s.split(". ").next().unwrap().trim_end_matches('.').to_owned();
    for (node, title, why) in [(&mut two.mac, "Nothing was sent", here), (&mut two.pc, "Nothing arrived", there)] {
        let (log, news) = said(node);
        let done = |l: &&String| ["checked", "sent Sent", "saved Saved"].iter().any(|w| l.contains(w));
        assert!(!log.iter().any(|l| done(&l)), "{}: {log:#?}", node.name);
        assert!(log.iter().any(|l| l.contains(title)), "{}: {log:#?}", node.name);
        assert_eq!(news, [(title.to_owned(), line(why))], "{}", node.name);
    }
}

#[tokio::test]
async fn one_file_nobody_can_read_is_never_called_sent() {
    let mut two = Two::with(|_| {}, |_| {}).await;
    let plan = two.file("plan.pdf", b"a plan");
    let locked = Locked::all(vec![plan.clone()]);
    said(&mut two.mac);
    said(&mut two.pc);
    two.send(vec![plan]).await;
    nothing_went(&mut two, "plan.pdf", LOCKED.0, LOCKED.1, LOCKED.2).await;
    // Try again: now it can be read
    drop(locked);
    two.mac.send_again().await.unwrap();
    two.both_done().await;
    assert_eq!(files_in(&two.pc.received()), ["plan.pdf"]);
}

/// The one of his log: the only file is in the cloud, and the cloud's program isn't running.
#[tokio::test]
async fn one_whose_cloud_is_closed_is_never_called_sent() {
    // (what the system says then: Windows 362, "the cloud file provider is not running"; a Mac only that
    // nobody answered in time)
    let (code, here, there, help) = if cfg!(windows) {
        (
            362,
            "OneDrive isn’t running on this PC.",
            "OneDrive isn’t running on MacBook Pro.",
            "Open it, then try again.",
        )
    } else {
        let here = if cfg!(target_os = "macos") {
            "OneDrive didn’t answer. Is this Mac online?"
        } else {
            "OneDrive didn’t answer. Is this computer online?"
        };
        (60, here, "OneDrive didn’t answer on MacBook Pro.", "Try again in a moment.")
    };
    let name = "Getting started.pdf";
    let cloud = InCloud::with([(name, 200 * MS, Some(code))]);
    let mut two = Two::with(|c| c.fault_cloud = Some(Arc::new(cloud)), |_| {}).await;
    let file = two.file(&format!("OneDrive/{name}"), b"welcome");
    said(&mut two.mac);
    said(&mut two.pc);
    two.send(vec![file]).await;
    nothing_went(&mut two, name, here, there, help).await;
}

/// A folder of 27, of which two can't be read: the screen, the pop-up, History and the log say the same.
#[tokio::test]
async fn twenty_five_of_twenty_seven_are_called_that_everywhere() {
    let mut two = Two::with(|_| {}, |_| {}).await;
    let all: Vec<_> = (1..=27).map(|n| two.file(&format!("Trip/IMG_{n:02}.jpg"), &noise(1000, n))).collect();
    let _locked = Locked::all(vec![all[3].clone(), all[11].clone()]);
    said(&mut two.mac);
    said(&mut two.pc);
    two.send(vec![two.out().join("Trip")]).await;
    let (sent, got) = two.both_done().await;
    let named = |why: &str| (2, 27, owned(&[("Trip/IMG_04.jpg", why), ("Trip/IMG_12.jpg", why)]));
    assert_eq!((missed(&sent), missed(&got)), (named(LOCKED.0), named(LOCKED.1)));
    for t in [&sent, &got] {
        let r = t.result.as_ref().unwrap();
        assert_eq!((r.files, r.bytes, r.skipped, r.skipped_items.len()), (25, 25_000, 0, 0));
        assert!(r.notes.is_empty(), "it's said once: {:?}", r.notes);
    }
    for node in [&two.mac, &two.pc] {
        let h = &node.core.history().await[0];
        assert_eq!((h.files, h.missed, h.bytes), (25, 2, 25_000), "{}", node.name);
    }
    let (mac, sent) = said(&mut two.mac);
    let (pc, arrived) = said(&mut two.pc);
    assert!(mac.iter().any(|l| l.starts_with("sent Sent 25 of 27 files (25.0 KB) to Desk PC")), "{mac:#?}");
    assert!(pc.iter().any(|l| l.starts_with("saved Saved 25 of 27 files in ")), "{pc:#?}");
    for log in [&mac, &pc] {
        assert!(log.iter().any(|l| l.contains("Every other file checked")), "{log:#?}");
    }
    assert_eq!(sent, owned(&[("25 of 27 sent", "2 didn’t go: IMG_04.jpg and 1 more")]));
    assert_eq!(arrived, owned(&[("25 of 27 arrived", "2 didn’t come: IMG_04.jpg and 1 more")]));
}

/// More than the receiver's report has room for (50): every one counts, on both computers and in History; and this
/// computer knows why, also when an older version hands no reasons back.
#[tokio::test]
async fn more_than_fifty_that_stay_behind_all_count() {
    for (n, older) in [(60, false), (101, false), (60, true)] {
        let mut two = Two::with(|_| {}, |c| c.fault_cannot_take_off = older).await;
        let all: Vec<_> = (0..n + 3).map(|i| two.file(&format!("{i:03}.txt"), &noise(100, i))).collect();
        let _locked = Locked::all(all[..n as usize].to_vec());
        two.send(all).await;
        let (sent, got) = two.both_done().await;
        let there = if older { "It couldn’t be read on MacBook Pro." } else { LOCKED.1 };
        for (t, why) in [(&sent, LOCKED.0), (&got, there)] {
            let (files, of, items) = missed(t);
            assert_eq!((files, of, items.len()), (n.into(), (n + 3).into(), 50), "{why}");
            assert!(items.iter().all(|(_, said)| said == why), "{n}, older: {older}: {items:?}");
            let r = t.result.as_ref().unwrap();
            assert_eq!((r.files, r.skipped, r.notes.len()), (3, 0, 0), "{:?}", r.notes);
        }
        for node in [&two.mac, &two.pc] {
            let h = &node.core.history().await[0];
            let mut names: Vec<_> = h.items.iter().map(|i| i.name.clone()).collect();
            names.sort();
            let went: Vec<_> = (n..n + 3).map(|i| format!("{i:03}.txt")).collect();
            assert_eq!((names, h.files, h.missed), (went, 3, n.into()), "{}, older: {older}", node.name);
        }
    }
}

/// A folder of so many is taken off while it goes, on either computer; and the film beside it can't be read. That's
/// still said: of a report's 50 names not one was left for it.
#[tokio::test]
async fn whats_taken_off_hides_nothing_that_stayed_behind() {
    for (n, by_the_receiver, large) in [(60, true, true), (101, false, true), (60, false, false)] {
        let mut two = Two::with(slow, |_| {}).await;
        let pc = two.pc.id().await;
        let film = two.file("film.mov", &noise(12 * MB, 3));
        (0..n).for_each(|i| drop(two.file(&format!("Trip/{i:03}.jpg"), &noise(100_000, i))));
        // (it goes after the folder, or before it)
        let other = two.file("other.mov", &noise(if large { 20 * MB } else { 1000 }, 5));
        let _locked = Locked::all(vec![other.clone()]);
        two.send(vec![film]).await;
        two.arrived(1).await;
        two.mac.core.send_many(vec![pc], vec![two.out().join("Trip"), other]).await;
        let going = |s: &Snapshot| {
            let t = s.transfer();
            t.is_some_and(|t| t.bytes > 13 * MB as u64 && t.added.as_ref().is_some_and(|a| a.joined.len() == 2))
        };
        let who = if by_the_receiver { &mut two.pc } else { &mut two.mac };
        let s = who.wait_for_within(LONG, "the folder is on its way", going).await;
        let joined = view(&s).added.unwrap().joined;
        let trip = joined.iter().find(|t| t.name == "Trip").unwrap().id;
        who.core.take_off(view(&s).id, Some(vec![trip])).await.unwrap();
        let (sent, got) = two.both_done().await;
        let named = |why: &str| (1, 2, owned(&[("other.mov", why)]));
        assert_eq!((missed(&sent), missed(&got)), (named(LOCKED.0), named(LOCKED.1)), "{n}");
        for t in [&sent, &got] {
            assert_eq!((t.result.as_ref().unwrap().files, t.result.as_ref().unwrap().skipped), (1, 0));
        }
        for node in [&two.mac, &two.pc] {
            let h = &node.core.history().await[0];
            let names: Vec<_> = h.items.iter().map(|i| &*i.name).collect();
            assert_eq!((names, h.files, h.missed), (vec!["film.mov"], 1, 1), "{}", node.name);
        }
        assert_eq!(files_in(&two.pc.received()), ["film.mov"]);
    }
}

/// Something is added to a send, and can't be sent: it's missed, as if it had been in the send from the start. Also
/// when it can't join it (an older version): then only this computer can say so.
#[tokio::test]
async fn something_added_that_cant_be_sent_is_missed() {
    for older in [false, true] {
        let mut two = Two::with(slow, |c| c.fault_cannot_move = older).await;
        let pc = two.pc.id().await;
        let film = two.file("film.mov", &noise(12 * MB, 3));
        two.send(vec![film]).await;
        two.arrived(1).await;
        two.mac.core.send_many(vec![pc], vec![two.out().join("plan.pdf")]).await;
        let why = |place: &str| (1, 2, owned(&[("plan.pdf", &format!("It was moved or deleted{place}."))]));
        let said = |s: &Snapshot| over(s) && view(s).missed.is_some();
        let s = two.mac.wait_for_within(LONG, "it's over, and says so", said).await;
        assert_eq!((view(&s).phase, missed(&view(&s))), (TransferPhase::Done, why("")), "older: {older}");
        if !older {
            let s = two.pc.wait_for_within(LONG, "it's over there, and says so", said).await;
            assert_eq!((view(&s).phase, missed(&view(&s))), (TransferPhase::Done, why(" on MacBook Pro")));
        }
        two.pc.wait_for_within(LONG, "it's over there", over).await;
        nothing_of_none(&mut two.mac).await;
        nothing_of_none(&mut two.pc).await;
        // It isn't saved as something that's still to go: after a restart it would come up again
        let next = two.mac.dir.path().join("next.json");
        let waits = || std::fs::read_to_string(&next).is_ok_and(|s| s.contains("plan.pdf"));
        for _ in 0..50 {
            if waits() {
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        }
        assert!(!waits(), "older: {older}: it's still in what goes next");
        assert_eq!(files_in(&two.pc.received()), ["film.mov"]);
    }
}

/// Of a part of which nothing went there's no "Sent 0 of 1", and no line in History with no files.
async fn nothing_of_none(node: &mut TestNode) {
    let (log, _) = said(node);
    let none: Vec<_> = log.iter().filter(|l| l.contains(" 0 of ") || l.contains("(0 bytes)")).collect();
    assert!(none.is_empty(), "{}: {none:?}", node.name);
    let files: Vec<_> = node.core.history().await.iter().map(|h| (h.files, h.items.len())).collect();
    assert_eq!(files, [(1, 1)], "{}", node.name);
}

/// Two of the same name, and one of them is gone: the other one arrives, and it's in History on both sides.
#[tokio::test]
async fn one_thats_gone_hides_no_other_by_that_name() {
    for gone_first in [true, false] {
        let mut two = Two::with(|_| {}, |_| {}).await;
        let (here, gone) = (two.file("one/a.txt", b"it's here"), two.out().join("two/a.txt"));
        two.send(if gone_first { vec![gone, here] } else { vec![here, gone] }).await;
        let (sent, got) = two.both_done().await;
        for t in [&sent, &got] {
            assert_eq!((missed(t).0, missed(t).1), (1, 2), "gone first: {gone_first}");
        }
        for node in [&two.mac, &two.pc] {
            let h = &node.core.history().await[0];
            let names: Vec<_> = h.items.iter().map(|i| &*i.name).collect();
            assert_eq!((names, h.files), (vec!["a.txt"], 1), "{}, gone first: {gone_first}", node.name);
        }
    }
}

/// One of the loose ones was gone before it was listed, and another can't be read: they aren't in History
/// as if they were there.
#[tokio::test]
async fn whats_gone_before_it_was_listed_counts_too() {
    let mut two = Two::with(|_| {}, |_| {}).await;
    let [a, b, c] = ["a.txt", "b.txt", "c.txt"].map(|n| two.file(n, n.as_bytes()));
    std::fs::rename(&a, two.out().join("elsewhere")).unwrap();
    let _locked = Locked::all(vec![b.clone()]);
    two.send(vec![a.clone(), b, c]).await;
    let (sent, got) = two.both_done().await;
    let gone = |place: &str| ("a.txt", format!("It was moved or deleted{place}."));
    let (here, there) = (gone(""), gone(" on MacBook Pro"));
    assert_eq!(missed(&sent), (2, 3, owned(&[(here.0, &here.1), ("b.txt", LOCKED.0)])));
    assert_eq!(missed(&got), (2, 3, owned(&[(there.0, &there.1), ("b.txt", LOCKED.1)])));
    for node in [&two.mac, &two.pc] {
        let h = &node.core.history().await[0];
        assert_eq!(h.items.iter().map(|i| &*i.name).collect::<Vec<_>>(), ["c.txt"], "{}", node.name);
    }
    // All that was picked is gone: said before anything is offered
    two.mac.dismiss().await;
    two.pc.dismiss().await;
    two.send(vec![a]).await;
    let s = two.mac.wait_for("it says so", over).await;
    let words = "It was moved or deleted. Put it back, or choose it again.";
    assert_eq!((view(&s).phase, view(&s).failure.as_deref()), (TransferPhase::Failed, Some(words)));
    assert_eq!(missed(&view(&s)), (1, 1, owned(&[("a.txt", "It was moved or deleted.")])));
    assert!(two.pc.core.snapshot().await.unwrap().transfers.is_empty(), "it was offered");
}

/// A send in two parts (somebody there is asked each time), and nothing of the second went: what went before
/// it is still sent.
#[tokio::test]
async fn a_second_part_that_came_to_nothing_doesnt_take_the_first_back() {
    let mut two = Two::with(slow, |_| {}).await;
    let (mac, pc) = (two.mac.id().await, two.pc.id().await);
    two.pc.core.set_incoming(&mac, Incoming::Ask).await;
    let film = two.file("film.mov", &noise(12 * MB, 3));
    let plan = two.file("plan.pdf", b"a plan");
    let _locked = Locked::all(vec![plan.clone()]);
    let offered = |s: &Snapshot| s.transfer().is_some_and(|t| t.phase == TransferPhase::Offered && !t.accepting);
    two.send(vec![film]).await;
    two.pc.wait_for("the first part", offered).await;
    two.pc.accept(false).await;
    two.arrived(2).await;
    two.mac.core.send_many(vec![pc], vec![plan]).await;
    two.pc.wait_for_within(LONG, "the second part", offered).await;
    two.pc.accept(false).await;
    for node in [&mut two.mac, &mut two.pc] {
        let s = node.wait_for_within(LONG, "it's over", |s| over(s) && view(s).earlier.is_some()).await;
        let (files, of, _) = missed(&view(&s));
        assert_eq!((view(&s).phase, files, of), (TransferPhase::Done, 1, 2), "{}", node.name);
    }
    nothing_of_none(&mut two.mac).await;
    nothing_of_none(&mut two.pc).await;
}

/// "Every file checked" only if there was one.
#[tokio::test]
async fn an_empty_folder_is_sent_and_nothing_is_called_checked() {
    let mut two = Two::with(|_| {}, |_| {}).await;
    let empty = two.out().join("New folder");
    std::fs::create_dir_all(&empty).unwrap();
    two.send(vec![empty]).await;
    let (sent, got) = two.both_done().await;
    assert!(sent.missed.is_none() && got.missed.is_none());
    assert!(two.pc.received().join("New folder").is_dir());
    for node in [&mut two.mac, &mut two.pc] {
        let (log, _) = said(node);
        assert!(!log.iter().any(|l| l.contains("checked")), "{}: {log:#?}", node.name);
    }
}

// ---- more than one offer can name ---------------------------------------------

const TOO_MANY: &str = "That’s too many separate items for one send. Put them in a folder and send that.";

/// So many loose files that their names don't fit into one message: the names
/// are as long as they may be, and each letter takes more room in the message.
fn far_too_many(dir: &Path) -> Vec<PathBuf> {
    let (letter, count) = if cfg!(windows) { ("文", 6200) } else { ("\u{1}", 3100) };
    std::fs::create_dir_all(dir).unwrap();
    let long = letter.repeat(230);
    let files: Vec<_> = (0..count).map(|n| dir.join(format!("{long}{n:05}.txt"))).collect();
    files.iter().for_each(|f| std::fs::write(f, b"x").unwrap());
    files
}

#[tokio::test]
async fn too_many_separate_things_are_said_before_anything_is_offered() {
    let mut two = Two::with(|_| {}, |_| {}).await;
    let many = far_too_many(&two.out().join("many"));
    two.send(many).await;
    let s = two.mac.wait_for_within(LONG, "it says so", over).await;
    assert_eq!((view(&s).phase, view(&s).failure.as_deref()), (TransferPhase::Failed, Some(TOO_MANY)));
    tokio::time::sleep(1500 * MS).await;
    assert!(two.pc.core.snapshot().await.unwrap().transfers.is_empty(), "it was offered");
    let outages: u64 = two.mac.core.link_stats().await.outages.values().sum();
    assert_eq!(outages, 0, "the connection closed over it");
    // In a folder they go
    two.mac.dismiss().await;
    two.send(vec![two.out().join("many")]).await;
    two.both_done().await;
}

/// The same for files that are added to a send: the send itself arrives.
#[tokio::test]
async fn too_many_added_files_dont_stop_the_send_they_would_join() {
    let mut two = Two::with(slow, |_| {}).await;
    let film = two.file("film.mov", &noise(16 * MB, 3));
    two.send(vec![film]).await;
    two.arrived(2).await;
    let many = far_too_many(&two.out().join("many"));
    let id = two.pc.id().await;
    two.mac.core.send_many(vec![id], many).await;
    two.pc
        .wait_for_within(LONG, "the film", |s| {
            s.transfers.iter().any(|t| t.phase == TransferPhase::Done && t.items.iter().any(|i| i.name == "film.mov"))
        })
        .await;
    let said = |s: &Snapshot| s.transfers.iter().any(|t| t.failure.as_deref() == Some(TOO_MANY));
    two.mac.wait_for_within(LONG, "it says so", said).await;
    assert_eq!(files_in(&two.pc.received()), ["film.mov"]);
}
