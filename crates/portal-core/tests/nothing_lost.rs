//! Nothing is lost, and nothing is called done that isn't (Mission 11 §13): the
//! receive folder's drive goes away and comes back, a file goes missing in the
//! hidden folder, a name one of the two systems can't have, a file that's still
//! being written, more things than one offer can name.

mod common;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use common::{TestNode, Transfers, pair_ours, start, start_in};
use portal_core::events::{Asks, Snapshot, TransferPhase, TransferView};
use portal_core::node::Config;
use portal_core::transfer::journal::Stopped;
use portal_core::transfer::send::InCloud;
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
    let missing = |place: &str| {
        format!("2 files went missing{place} before they could be saved: “Trip/IMG_2.jpg” and “notes.txt”.")
    };
    assert!(notes(&got).contains(&missing("")), "{:?}", notes(&got));
    assert!(notes(&sent).contains(&missing(" on Desk PC")), "{:?}", notes(&sent));
    assert_eq!(files_in(&two.pc.received()), ["Trip/IMG_1.jpg", "film.mov"]);
    // History and Details say the same
    for node in [&mut two.mac, &mut two.pc] {
        let h = &node.core.history().await[0];
        assert_eq!((h.files, h.bytes), (2, 7000), "{}", node.name);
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

// ---- a file that's only in the cloud ------------------------------------------

/// The Mac sends two pictures and a film; one of the pictures is only in the cloud.
async fn one_is_in_the_cloud(takes: Duration, comes: bool) -> Two {
    let cloud = InCloud { file: "IMG_2042.jpg".into(), takes, comes, came: AtomicBool::new(false) };
    // (nobody may wait for longer than this without hearing anything)
    let short = Duration::from_secs(4);
    let on_mac = |c: &mut Config| (c.stall, c.fault_cloud) = (short, Some(Arc::new(cloud)));
    let two = Two::with(on_mac, |c| c.stall = short).await;
    for (name, len) in [("IMG_2041.jpg", 2000), ("IMG_2042.jpg", 3000), ("film.mov", 9000)] {
        two.file(name, &noise(len, len as u32));
    }
    two.send(["IMG_2041.jpg", "IMG_2042.jpg", "film.mov"].map(|n| two.out().join(n)).to_vec()).await;
    two
}

#[tokio::test]
async fn a_file_from_the_cloud_is_named_while_it_comes_and_nothing_times_out() {
    let mut two = one_is_in_the_cloud(Duration::from_secs(9), true).await;
    let s = two.mac.wait_for("it says which one", |s| s.transfer().is_some_and(|t| t.cloud.is_some())).await;
    assert_eq!((view(&s).shown, view(&s).cloud.as_deref()), (Some(Shown::Waiting), Some("IMG_2042.jpg")));
    let there = two.pc.wait_for("the other side waits", |s| view(s).shown == Some(Shown::Waiting)).await;
    assert_eq!(view(&there).cloud, None, "it only waits for the Mac");
    let (sent, got) = two.both_done().await;
    assert_eq!((sent.cloud, got.result.unwrap().files), (None, 3));
    assert_eq!(sent.result.unwrap().kept_bytes, 0, "it went through in one go");
}

#[tokio::test]
async fn one_that_comes_soon_enough_shows_nothing() {
    let two = one_is_in_the_cloud(Duration::from_secs(3), true).await;
    loop {
        let s = two.mac.core.snapshot().await.unwrap();
        assert!(view(&s).cloud.is_none() && view(&s).shown != Some(Shown::Waiting), "{:?}", view(&s));
        if over(&s) {
            assert_eq!(view(&s).phase, TransferPhase::Done);
            return;
        }
        tokio::time::sleep(50 * MS).await;
    }
}

#[tokio::test]
async fn one_that_doesnt_come_is_left_out_by_name() {
    let mut two = one_is_in_the_cloud(Duration::from_secs(1), false).await;
    let (sent, got) = two.both_done().await;
    for t in [sent, got] {
        let r = t.result.unwrap();
        assert_eq!((r.files, r.skipped, r.skipped_items[0].path.as_str()), (2, 1, "IMG_2042.jpg"));
    }
    assert_eq!(files_in(&two.pc.received()), ["IMG_2041.jpg", "film.mov"]);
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
