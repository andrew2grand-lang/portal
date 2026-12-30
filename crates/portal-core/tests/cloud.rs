//! Files that are only in the cloud (Mission 12 §36): all of them first, then they're sent. With a made-up
//! cloud (`InCloud`), one Ithmo on each side, on loopback; with the system's own placeholders on Windows.
//! Real iCloud Drive is the owner's test: here it's untested on real hardware.
//!
//! What was looked at first, before anything was changed: `docs/progress-12/lane-3.md`.

mod common;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use common::air::{Air, Front};
use common::{TestNode, Transfers, free_tcp_port, pair_ours, start, within};
use portal_core::Config;
use portal_core::events::{Asks, Event, Snapshot, TransferPhase, TransferView};
use portal_core::proto::CloudPlace;
use portal_core::transfer::cloud::{InCloud, Reading};
use portal_core::transfer::journal::Stopped;
use portal_core::transfer::shown::Shown;

const MB: usize = 1024 * 1024;
const MS: Duration = Duration::from_millis(1);
const S: Duration = Duration::from_secs(1);
const LONG: Duration = Duration::from_secs(60);
/// What the system says when a file doesn't come in time.
const NO_ANSWER: i32 = if cfg!(windows) { 426 } else { 60 };

fn view(s: &Snapshot) -> TransferView {
    s.transfer().cloned().expect("a transfer")
}

fn over(s: &Snapshot) -> bool {
    s.transfer().is_some_and(|t| {
        matches!(t.phase, TransferPhase::Done | TransferPhase::Failed | TransferPhase::Cancelled) && t.shown.is_none()
    })
}

fn from_cloud(s: &Snapshot) -> bool {
    s.transfer().is_some_and(|t| t.from_cloud.as_ref().is_some_and(|c| !c.over))
}

/// A Mac and a PC with a network between them that can go.
struct Two {
    air: Air,
    mac: TestNode,
    pc: TestNode,
    ways: [Front; 2],
    cloud: Arc<InCloud>,
}

impl Two {
    /// The Mac has these files, by name and size; those that take time are only in the cloud.
    async fn with(cloud: InCloud, tweak: impl Fn(&mut Config), on_pc: impl FnOnce(&mut Config)) -> Two {
        let (air, cloud) = (Air::new(), Arc::new(cloud));
        let ports = [free_tcp_port(), free_tcp_port()];
        let local = |port: u16| std::net::SocketAddr::from(([127, 0, 0, 1], port));
        let ways = [air.front(local(ports[0])).await, air.front(local(ports[1])).await];
        let config = |c: &mut Config, n: usize| {
            (c.port, c.fault_told_port, c.fault_no_answer) = (ports[n], Some(ways[n].port()), Some(air.no_answer()));
            tweak(c);
        };
        let up_there = cloud.clone();
        let on_mac = |c: &mut Config| {
            config(c, 0);
            c.fault_cloud = Some(up_there);
        };
        let mut mac = start("MacBook Pro", on_mac).await;
        let mut pc = start("Desk PC", |c| {
            config(c, 1);
            on_pc(c);
        })
        .await;
        pair_ours(&mut mac, &mut pc, ways[0].addr).await;
        Two { air, mac, pc, ways, cloud }
    }

    async fn new(cloud: InCloud) -> Two {
        Self::with(cloud, |_| {}, |_| {}).await
    }

    fn out(&self) -> PathBuf {
        self.mac.dir.path().join("out")
    }

    fn file(&self, name: &str, data: &[u8]) -> PathBuf {
        let path = self.out().join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, data).unwrap();
        path
    }

    async fn send(&self, paths: Vec<PathBuf>) {
        self.mac.core.send(&self.pc.id().await, paths).await.unwrap();
    }

    /// The step shows on both.
    async fn comes(&mut self) {
        self.mac.wait_for("it gets them first", from_cloud).await;
        self.pc.wait_for("the other side knows", from_cloud).await;
    }

    async fn ends(&mut self) -> (TransferView, TransferView) {
        let sent = self.mac.wait_for_within(LONG, "it's over", over).await;
        let got = self.pc.wait_for_within(LONG, "it's over", over).await;
        (view(&sent), view(&got))
    }

    async fn all_arrives(&mut self, files: u64) {
        let (sent, got) = self.ends().await;
        assert_eq!((sent.phase, got.phase), (TransferPhase::Done, TransferPhase::Done), "{:?}", sent.failure);
        assert!(sent.missed.is_none() && got.missed.is_none(), "{:?}", sent.missed);
        assert_eq!((sent.result.unwrap().files, got.result.unwrap().files), (files, files));
        self.same();
    }

    /// What's in the folder that was sent is there, whole.
    fn same(&self) {
        for e in std::fs::read_dir(self.out().join("Client photos")).into_iter().flatten().flatten() {
            let there = self.pc.received().join("Client photos").join(e.file_name());
            assert!(std::fs::read(e.path()).unwrap() == std::fs::read(&there).unwrap(), "{}", there.display());
        }
    }

    fn cut(&self) {
        self.ways.iter().for_each(Front::cut);
    }

    fn heal(&self) {
        self.ways.iter().for_each(Front::heal);
    }

    fn read(&self) -> Vec<Reading> {
        self.cloud.read.lock().unwrap().clone()
    }

    /// Nobody read one of them a second time while the system was still at it, or after it had come.
    fn each_read_once(&self) {
        let mut names: Vec<_> = self.read().into_iter().map(|r| r.name).collect();
        let all = names.len();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), all, "read twice");
    }

    async fn outages(&self) -> u64 {
        self.mac.core.link_stats().await.outages.values().sum::<u64>()
            + self.pc.core.link_stats().await.outages.values().sum::<u64>()
    }
}

/// `n` small photos in a folder, all of them only in the cloud, each here after `takes`.
fn photos(n: usize, takes: Duration) -> InCloud {
    InCloud::with((0..n).map(|i| (name(i), takes, None)))
}

fn name(i: usize) -> String {
    format!("IMG_{:04}.heic", 2000 + i)
}

fn put_photos(two: &Two, n: usize) -> PathBuf {
    for i in 0..n {
        two.file(&format!("Client photos/{}", name(i)), &vec![i as u8; 2000 + i]);
    }
    two.out().join("Client photos")
}

/// The states a computer shows from now on, while `work` runs.
async fn watched<T>(node: &TestNode, work: impl Future<Output = T>) -> (T, Vec<TransferView>) {
    let core = node.core.clone();
    let mut seen: Vec<TransferView> = Vec::new();
    tokio::pin!(work);
    loop {
        tokio::select! {
            done = &mut work => return (done, seen),
            _ = tokio::time::sleep(30 * MS) => {}
        }
        if let Some(t) = core.snapshot().await.ok().and_then(|s| s.transfers.last().cloned()) {
            seen.push(t);
        }
    }
}

// ---- first all of them, then the send ----------------------------------------

#[tokio::test]
async fn all_of_a_folder_comes_first_several_at_once_and_then_its_sent() {
    let mut two = Two::new(photos(27, 400 * MS)).await;
    let folder = put_photos(&two, 27);
    let began = Instant::now();
    two.send(vec![folder]).await;
    let core = two.pc.core.clone();
    let first = tokio::spawn(async move {
        loop {
            let s = core.snapshot().await.unwrap();
            if s.transfer().is_some_and(|t| t.bytes > 0) {
                return Instant::now();
            }
            tokio::time::sleep(10 * MS).await;
        }
    });
    two.comes().await;
    let c = view(&two.mac.core.snapshot().await.unwrap()).from_cloud.unwrap();
    let total: u64 = (0..27).map(|i| 2000 + i).sum();
    assert_eq!((c.of, c.total, c.added), (27, total, false));
    // (the folder isn't in one that says which cloud: on a Mac that's iCloud)
    let place = if cfg!(target_os = "macos") { CloudPlace::Icloud } else { CloudPlace::Other };
    assert_eq!(view(&two.pc.core.snapshot().await.unwrap()).from_cloud.unwrap().place, place);
    two.mac.wait_for("some are there", |s| view(s).from_cloud.is_some_and(|c| c.files >= 8 && c.bytes > 0)).await;
    two.all_arrives(27).await;
    let last = two.read().iter().filter_map(|r| r.until).max().unwrap();
    assert!(first.await.unwrap() >= last, "something went before all of them were here");
    let one_by_one = 27 * 400 * MS;
    assert!(last.duration_since(began) < one_by_one / 2, "one after the other");
    two.each_read_once();
}

/// One folder with both kinds: only what isn't here is fetched, and it's counted alone.
#[tokio::test]
async fn whats_here_already_isnt_fetched_and_one_large_file_is_waited_for() {
    let mut two = Two::new(InCloud::with([(name(3), 2 * S, None)])).await;
    let folder = put_photos(&two, 6);
    two.file(&format!("Client photos/{}", name(3)), &vec![7; 12 * MB]);
    two.send(vec![folder]).await;
    two.comes().await;
    let c = view(&two.mac.core.snapshot().await.unwrap()).from_cloud.unwrap();
    assert_eq!((c.files, c.of, c.total), (0, 1, 12 * MB as u64));
    two.all_arrives(6).await;
    assert_eq!(two.read().len(), 1);
}

#[tokio::test]
async fn five_hundred_of_them_come_and_go() {
    let mut two = Two::new(photos(500, 20 * MS)).await;
    let folder = put_photos(&two, 500);
    two.send(vec![folder]).await;
    two.all_arrives(500).await;
    two.each_read_once();
}

/// A send without any of them shows nothing of it, on either side.
#[tokio::test]
async fn without_cloud_files_nothing_is_said_of_a_cloud() {
    let mut two = Two::new(InCloud::default()).await;
    let folder = put_photos(&two, 5);
    two.send(vec![folder]).await;
    two.all_arrives(5).await;
    for node in [&two.mac, &two.pc] {
        assert!(view(&node.core.snapshot().await.unwrap()).from_cloud.is_none(), "{}", node.name);
    }
}

// ---- while they come no byte moves ---------------------------------------------

/// Ten times as long as either side waits for a sign of life: nobody takes it for a lost connection, and both
/// say all the time what's going on. (`older`: the other one is a version that knows nothing of this.)
async fn a_long_time(older: bool) {
    let mut two = Two::with(photos(2, 20 * S), |c| c.stall = 2 * S, |c| c.fault_cannot_move = older).await;
    let folder = put_photos(&two, 2);
    two.send(vec![folder]).await;
    two.mac.wait_for("it gets them first", from_cloud).await;
    let nap = || tokio::time::sleep(16 * S);
    let ((_, mac), (_, pc)) = tokio::join!(watched(&two.mac, nap()), watched(&two.pc, nap()));
    for t in &mac {
        assert_eq!((t.shown, t.from_cloud.is_some()), (Some(Shown::Moving), true));
    }
    let hears = pc.iter().filter(|t| t.from_cloud.is_some() && t.shown == Some(Shown::Moving)).count();
    assert!(older || hears >= pc.len() - 2, "{hears} of {}", pc.len());
    assert!(pc.iter().all(|t| matches!(t.shown, Some(Shown::Moving | Shown::Waiting))), "{:?}", pc.last());
    assert_eq!(two.outages().await, 0);
    two.all_arrives(2).await;
    assert_eq!(view(&two.mac.core.snapshot().await.unwrap()).result.unwrap().kept_bytes, 0, "in one go");
}

#[tokio::test]
async fn a_long_time_without_a_byte_is_no_outage() {
    a_long_time(false).await;
}

#[tokio::test]
async fn an_older_version_waits_as_long() {
    a_long_time(true).await;
}

/// …and a real loss is still seen in the usual time. It goes on where it was, and nothing is read twice.
#[tokio::test]
async fn a_connection_that_goes_meanwhile_is_seen_and_nothing_is_read_twice() {
    let mut two = Two::new(photos(12, 6 * S)).await;
    let folder = put_photos(&two, 12);
    two.send(vec![folder]).await;
    two.comes().await;
    two.cut();
    let began = Instant::now();
    for node in [&mut two.mac, &mut two.pc] {
        node.wait_for("it says so", |s| view(s).shown == Some(Shown::Reconnecting)).await;
    }
    assert!(began.elapsed() < within(4 * S), "{:?}", began.elapsed());
    tokio::time::sleep(2 * S).await;
    two.heal();
    two.mac.wait_for("it goes on", |s| view(s).phase == TransferPhase::Running && from_cloud(s)).await;
    two.all_arrives(12).await;
    two.each_read_once();
}

// ---- nobody waits for the system --------------------------------------------------

/// One that takes an hour: nobody can get out of reading it.
fn stuck() -> InCloud {
    InCloud::with([(name(0), 3600 * S, None), (name(1), 100 * MS, None)])
}

#[tokio::test]
async fn cancel_doesnt_wait_for_the_system() {
    for here in [true, false] {
        let mut two = Two::new(stuck()).await;
        let folder = put_photos(&two, 3);
        two.send(vec![folder]).await;
        two.comes().await;
        let began = Instant::now();
        if here {
            two.mac.cancel().await
        } else {
            two.pc.cancel().await
        }
        let cancelled = |s: &Snapshot| view(s).phase == TransferPhase::Cancelled;
        two.mac.wait_for("cancelled", cancelled).await;
        two.pc.wait_for("cancelled there", cancelled).await;
        assert!(began.elapsed() < within(S), "{:?}", began.elapsed());
        common::assert_nothing_partial(&two.pc.received()).await;
        // The next send isn't held up by the one that's stuck
        two.mac.dismiss().await;
        two.pc.dismiss().await;
        let other = two.file("notes.txt", b"nothing to do with it");
        two.send(vec![other]).await;
        let (sent, got) = two.ends().await;
        assert_eq!((sent.phase, got.phase), (TransferPhase::Done, TransferPhase::Done), "{:?}", sent.failure);
        assert_eq!(std::fs::read(two.pc.received().join("notes.txt")).unwrap(), b"nothing to do with it");
    }
}

#[tokio::test]
async fn pause_doesnt_wait_either_and_resume_reads_nothing_twice() {
    for here in [true, false] {
        let mut two = Two::new(photos(3, 5 * S)).await;
        let folder = put_photos(&two, 3);
        two.send(vec![folder]).await;
        two.comes().await;
        let tid = view(&two.mac.core.snapshot().await.unwrap()).id;
        let who = if here { two.mac.core.clone() } else { two.pc.core.clone() };
        let began = Instant::now();
        who.pause(tid).await;
        let paused = |s: &Snapshot| view(s).phase == TransferPhase::Paused && view(s).paused_by.is_some();
        two.mac.wait_for("paused", paused).await;
        two.pc.wait_for("paused there", paused).await;
        assert!(began.elapsed() < within(S), "{:?}", began.elapsed());
        who.resume(tid).await;
        two.all_arrives(3).await;
        two.each_read_once();
    }
}

/// …and when they have come during the pause, nothing is left of the step: what's on its way then is the send itself,
/// on both screens, and only that counts for how long it took.
#[tokio::test]
async fn whats_here_after_a_pause_is_sent_without_a_word_of_the_cloud() {
    for here in [true, false] {
        let slow = |c: &mut Config| c.fault_rate = Some(4 * MB as u64);
        let mut two = Two::with(photos(3, 2 * S), slow, |_| {}).await;
        let folder = put_photos(&two, 3);
        two.file("Client photos/film.mov", &vec![3; 8 * MB]);
        two.send(vec![folder]).await;
        two.comes().await;
        let tid = view(&two.mac.core.snapshot().await.unwrap()).id;
        let who = if here { two.mac.core.clone() } else { two.pc.core.clone() };
        who.pause(tid).await;
        let paused = |s: &Snapshot| view(s).phase == TransferPhase::Paused && view(s).paused_by.is_some();
        two.mac.wait_for("paused", paused).await;
        two.pc.wait_for("paused there", paused).await;
        tokio::time::sleep(4 * S).await;
        assert!(two.read().iter().all(|r| r.until.is_some()), "they've come");
        who.resume(tid).await;
        let moves = |s: &Snapshot| view(s).phase == TransferPhase::Running && view(s).bytes > MB as u64;
        for node in [&mut two.mac, &mut two.pc] {
            let s = node.wait_for("it goes", moves).await;
            assert!(!from_cloud(&s), "{}, paused here: {here}: {:?}", node.name, view(&s).from_cloud);
        }
        let (sent, got) = two.ends().await;
        assert_eq!((sent.missed.is_none(), got.missed.is_none()), (true, true));
        // (8 MB at 4 MB/s; and neither the pause nor the cloud is in it)
        let took = sent.elapsed_ms.unwrap();
        assert!((1000..within(4 * S).as_millis() as u64).contains(&took), "paused here: {here}: {took} ms");
    }
}

/// Ithmo closes at once, and the send goes on at the next start.
#[tokio::test]
async fn quit_doesnt_wait_either() {
    let mut two = Two::new(stuck()).await;
    let folder = put_photos(&two, 3);
    two.send(vec![folder]).await;
    two.comes().await;
    let began = Instant::now();
    two.mac.core.shutdown_for(Stopped::Quit).await;
    assert!(began.elapsed() < within(S), "{:?}", began.elapsed());
    let TestNode { dir, name, port, .. } = two.mac;
    let (told, silent) = (two.ways[0].port(), two.air.no_answer());
    two.mac = common::start_in(&name, dir, |c| {
        (c.port, c.fault_told_port, c.fault_no_answer) = (port, Some(told), Some(silent));
        c.fault_cloud = Some(Arc::new(photos(2, 300 * MS)));
    })
    .await;
    two.all_arrives(3).await;
}

// ---- one that doesn't come --------------------------------------------------------

/// 26 come, and one doesn't.
async fn one_of_27() -> Two {
    let cloud = photos(27, 50 * MS);
    cloud.files.lock().unwrap().insert(name(5), (300 * MS, Some(NO_ANSWER)));
    let mut two = Two::new(cloud).await;
    let folder = put_photos(&two, 27);
    two.send(vec![folder]).await;
    let s = two.mac.wait_for("it asks", |s| view(s).asks.is_some()).await;
    assert_eq!((view(&s).phase, view(&s).shown), (TransferPhase::Paused, Some(Shown::Asks)));
    let Some(Asks::Cloud { place, files, rest, items }) = view(&s).asks else { panic!("{:?}", view(&s).asks) };
    assert_eq!((files, rest, items[0].path.as_str()), (1, 26, "Client photos/IMG_2005.heic"));
    let why = if cfg!(target_os = "macos") {
        "iCloud didn’t answer. Is this Mac online?"
    } else if cfg!(windows) {
        "The cloud didn’t answer. Is this PC online?"
    } else {
        "The cloud didn’t answer. Is this computer online?"
    };
    assert_eq!(items[0].why, why, "{place:?}");
    // The other computer waits for somebody here, and nothing has gone
    let s = two.pc.wait_for("the PC waits", |s| view(s).shown == Some(Shown::Waiting)).await;
    assert_eq!((view(&s).bytes, view(&s).phase), (0, TransferPhase::Paused));
    two
}

#[tokio::test]
async fn one_that_doesnt_come_is_asked_about_and_the_rest_can_go() {
    let mut two = one_of_27().await;
    let tid = view(&two.mac.core.snapshot().await.unwrap()).id;
    two.mac.core.send_the_rest(tid).await.unwrap();
    let (sent, got) = two.ends().await;
    assert_eq!((sent.phase, got.phase), (TransferPhase::Done, TransferPhase::Done), "{:?}", sent.failure);
    for t in [&sent, &got] {
        let m = t.missed.as_ref().unwrap();
        assert_eq!((m.files, m.of, m.items[0].path.as_str()), (1, 27, "Client photos/IMG_2005.heic"));
        assert!(m.items[0].why.contains("didn’t answer"), "{:?}", m.items);
    }
    assert_eq!(two.read().iter().filter(|r| r.name == name(5)).count(), 1, "it wasn't tried again");
}

#[tokio::test]
async fn one_that_doesnt_come_is_tried_again() {
    let mut two = one_of_27().await;
    let tid = view(&two.mac.core.snapshot().await.unwrap()).id;
    // Still not: it asks again
    two.mac.core.continue_transfer(tid).await.unwrap();
    two.mac.wait_for("it tries", |s| view(s).asks.is_none()).await;
    two.mac.wait_for("it asks again", |s| view(s).asks.is_some()).await;
    // Now it's there; the others weren't fetched twice
    two.cloud.files.lock().unwrap().insert(name(5), (50 * MS, None));
    two.mac.core.continue_transfer(tid).await.unwrap();
    two.all_arrives(27).await;
    let read = two.read();
    assert_eq!((read.len(), read.iter().filter(|r| r.name == name(5)).count()), (29, 3));
}

/// Where it asks, Cancel is still there, and leaves nothing on either side.
#[tokio::test]
async fn cancel_where_it_asks() {
    let mut two = one_of_27().await;
    two.mac.cancel().await;
    for node in [&mut two.mac, &mut two.pc] {
        node.wait_for("cancelled", |s| view(s).phase == TransferPhase::Cancelled).await;
    }
    common::assert_nothing_partial(&two.pc.received()).await;
}

/// None of them comes, and there's nothing else to send: that isn't a question, it's an answer (§37).
#[tokio::test]
async fn when_none_comes_nothing_was_sent() {
    let cloud = InCloud::with((0..3).map(|i| (name(i), 100 * MS, Some(NO_ANSWER))));
    let mut two = Two::new(cloud).await;
    let folder = put_photos(&two, 3);
    two.send(vec![folder]).await;
    let (sent, got) = two.ends().await;
    assert_eq!((sent.phase, got.phase), (TransferPhase::Failed, TransferPhase::Failed));
    assert!(sent.failure.as_ref().unwrap().contains("didn’t answer"), "{:?}", sent.failure);
    assert!(sent.can_send_again);
    common::assert_nothing_partial(&two.pc.received()).await;
}

/// The connection goes when some of them are here, and meanwhile the drive fills up: only the others have no room.
#[tokio::test]
async fn whats_here_already_needs_no_room_after_a_drop() {
    let mut two =
        Two::new(InCloud::with((0..3).map(|i| (name(i), if i == 0 { 100 * MS } else { 20 * S }, None)))).await;
    let folder = put_photos(&two, 3);
    two.send(vec![folder]).await;
    two.mac.wait_for_within(LONG, "one is here", |s| view(s).from_cloud.is_some_and(|c| c.files == 1)).await;
    two.cut();
    two.mac.wait_for("it's gone", |s| view(s).shown == Some(Shown::Reconnecting)).await;
    *two.cloud.room.lock().unwrap() = Some(10);
    two.heal();
    let s = two.mac.wait_for_within(LONG, "it asks about the rest", |s| view(s).asks.is_some()).await;
    let Some(Asks::Cloud { files, rest, items, .. }) = view(&s).asks else { panic!("{:?}", view(&s).asks) };
    assert_eq!((files, rest), (2, 1), "{items:?}");
    assert!(items.iter().all(|i| i.why.starts_with("There’s no room for it on this")), "{items:?}");
}

/// Eight that never answer hold up the others only so long: then the next ones are asked for as well, and it says that
/// it's taking long. Nothing is given up by itself; the person here can send the rest.
#[tokio::test]
async fn eight_that_never_answer_dont_hold_up_the_others_for_good() {
    let cloud = InCloud::with((0..12).map(|i| (name(i), if i < 8 { 3600 * S } else { 100 * MS }, None)));
    let slow = |c: &mut Config| c.fault_cloud_slow = Some(2 * S);
    let mut two = Two::with(cloud, slow, |_| {}).await;
    let folder = put_photos(&two, 13); // (the last one isn't in the cloud)
    two.send(vec![folder]).await;
    two.comes().await;
    let tid = view(&two.mac.core.snapshot().await.unwrap()).id;
    assert!(two.mac.core.send_the_rest(tid).await.is_err(), "nobody has been asked yet");
    let four = |s: &Snapshot| view(s).from_cloud.is_some_and(|c| c.files == 4);
    let s = two.mac.wait_for("the other four have come", four).await;
    // It said that it takes long before those were asked for, and that stays: the eight still don't answer. (The key for
    // the rest goes with it, so it's there as soon as there is a rest.)
    let c = view(&s).from_cloud.unwrap();
    assert_eq!((c.slow, c.files, c.of, c.rest, view(&s).phase), (true, 4, 12, 5, TransferPhase::Running));
    // Also when the connection goes and comes back
    two.cut();
    two.mac.wait_for_within(LONG, "it's gone", |s| view(s).shown == Some(Shown::Reconnecting)).await;
    two.heal();
    two.mac.wait_for_within(LONG, "it goes on", |s| view(s).phase == TransferPhase::Running && from_cloud(s)).await;
    for _ in 0..15 {
        tokio::time::sleep(200 * MS).await;
        let s = two.mac.core.snapshot().await.unwrap();
        assert!(from_cloud(&s) && view(&s).asks.is_none(), "it still waits, and nobody has given them up");
        assert!(view(&s).from_cloud.is_some_and(|c| c.slow && c.rest == 5), "{:?}", view(&s).from_cloud);
    }
    two.mac.core.send_the_rest(tid).await.unwrap();
    let (sent, got) = two.ends().await;
    for t in [&sent, &got] {
        let m = t.missed.as_ref().unwrap();
        assert_eq!((t.phase, m.files, m.of), (TransferPhase::Done, 8, 13));
        assert!(m.items.iter().all(|i| i.why.contains("didn’t answer")), "{:?}", m.items);
    }
}

/// Send the rest, pressed in the moment in which the last one comes after all: there's nothing to say no to, and all of
/// it goes.
#[tokio::test]
async fn send_the_rest_counts_also_when_the_last_one_has_just_come() {
    let cloud = InCloud::with([(name(0), 4 * S, None), (name(1), 100 * MS, None)]);
    // (then they're on their way for two seconds: so long the window shows what the key was about)
    let slow = |c: &mut Config| (c.fault_cloud_slow, c.fault_rate) = (Some(S), Some(3 * MB as u64));
    let mut two = Two::with(cloud, slow, |_| {}).await;
    for i in 0..3 {
        two.file(&format!("Client photos/{}", name(i)), &vec![i as u8; 2 * MB]);
    }
    two.send(vec![two.out().join("Client photos")]).await;
    let slow = |s: &Snapshot| s.transfer().is_some_and(|t| t.from_cloud.is_some_and(|c| c.slow && c.rest == 2));
    let s = two.mac.wait_for("it says that it takes long", slow).await;
    let here = |s: &Snapshot| view(s).from_cloud.is_some_and(|c| c.over);
    two.mac.wait_for("the last one has come", here).await;
    two.mac.core.send_the_rest(view(&s).id).await.expect("the press counts");
    let (sent, got) = two.ends().await;
    for t in [&sent, &got] {
        assert_eq!((t.phase, t.missed.is_none(), t.result.as_ref().unwrap().files), (TransferPhase::Done, true, 3));
    }
}

/// The folder is in a cloud whose program doesn't answer, not even to say what's in it: the window goes on, and Cancel
/// is there at once.
#[tokio::test]
async fn a_listing_that_hangs_holds_up_nothing() {
    let mut two = Two::with(InCloud::default(), |c| c.fault_plan_delay = Some(6 * S), |_| {}).await;
    let folder = put_photos(&two, 3);
    two.send(vec![folder]).await;
    let s = two.mac.wait_for("it's getting them ready", |s| view(s).phase == TransferPhase::Preparing).await;
    let began = Instant::now();
    for _ in 0..20 {
        two.mac.core.snapshot().await.unwrap();
    }
    two.mac.core.cancel(view(&s).id).await;
    let gone = |s: &Snapshot| s.transfer().is_none_or(|t| t.phase == TransferPhase::Cancelled);
    two.mac.wait_for("cancelled", gone).await;
    assert!(began.elapsed() < within(S), "{:?}", began.elapsed());
    // …and the list that comes after all changes nothing
    tokio::time::sleep(6 * S).await;
    assert!(gone(&two.mac.core.snapshot().await.unwrap()));
    assert!(two.pc.core.snapshot().await.unwrap().transfers.is_empty(), "nothing was offered");
}

/// No room for them on this computer: known before the first one is fetched.
#[tokio::test]
async fn no_room_for_them_is_said_before() {
    let cloud = InCloud { room: std::sync::Mutex::new(Some(3000)), ..photos(3, 100 * MS) };
    let mut two = Two::new(cloud).await;
    let folder = put_photos(&two, 3);
    let here = two.file("Client photos/notes.txt", b"this one is here");
    assert!(here.exists());
    two.send(vec![folder]).await;
    let s = two.mac.wait_for("it asks", |s| view(s).asks.is_some()).await;
    let Some(Asks::Cloud { files, rest, items, .. }) = view(&s).asks else { panic!("{:?}", view(&s).asks) };
    assert_eq!((files, rest), (3, 1));
    assert!(items[0].why.starts_with("There’s no room for it on this"), "{:?}", items);
    assert!(two.read().is_empty(), "nothing was fetched");
}

/// The system can put a file back into the cloud before its turn: it's fetched once more, and the line says
/// which one it waits for (Mission 11 §13.7).
#[tokio::test]
async fn one_that_goes_back_to_the_cloud_is_named_while_it_comes() {
    let slow = |c: &mut Config| c.fault_rate = Some(8 * MB as u64);
    let cloud = InCloud::with([("second.mov", 100 * MS, None)]);
    let mut two = Two::with(cloud, slow, |_| {}).await;
    let films = [two.file("first.mov", &vec![1; 24 * MB]), two.file("second.mov", &vec![2; 25 * MB])];
    two.send(films.to_vec()).await;
    two.pc.wait_for("the first", |s| s.transfer().is_some_and(|t| t.bytes > MB as u64)).await;
    two.cloud.files.lock().unwrap().insert("second.mov".into(), (9 * S, None));
    let s = two.mac.wait_for_within(20 * S, "it says which one", |s| view(s).cloud.is_some()).await;
    assert_eq!((view(&s).shown, view(&s).cloud.as_deref()), (Some(Shown::Waiting), Some("second.mov")));
    let there = two.pc.wait_for("the other side waits", |s| view(s).shown == Some(Shown::Waiting)).await;
    assert_eq!(view(&there).cloud, None, "it only waits for the Mac");
    two.all_arrives(2).await;
}

// ---- added while it goes -------------------------------------------------------------

/// Files from the cloud that join a send: what's under way goes on, and they're fetched meanwhile.
#[tokio::test]
async fn added_ones_are_fetched_while_the_send_goes_on() {
    let cloud = photos(3, 1500 * MS);
    let slow = |c: &mut Config| c.fault_rate = Some(8 * MB as u64);
    let mut two = Two::with(cloud, slow, |_| {}).await;
    let film = two.file("film.mov", &vec![3; 24 * MB]);
    two.send(vec![film]).await;
    two.pc.wait_for("the film", |s| s.transfer().is_some_and(|t| t.bytes > MB as u64)).await;
    let folder = put_photos(&two, 3);
    let id = two.pc.id().await;
    two.mac.core.send_many(vec![id], vec![folder]).await;
    // (they're being fetched while the film goes)
    for _ in 0..200 {
        if two.read().len() == 3 {
            break;
        }
        tokio::time::sleep(20 * MS).await;
    }
    let s = two.pc.core.snapshot().await.unwrap();
    assert!(two.read().len() == 3 && view(&s).bytes < 24 * MB as u64, "{:?}", view(&s).bytes);
    two.all_arrives(4).await;
    two.each_read_once();
}

/// An added one that doesn't come holds nothing up: it's named at the end.
#[tokio::test]
async fn an_added_one_that_doesnt_come_is_named_at_the_end() {
    let cloud = InCloud::with([(name(1), 200 * MS, Some(NO_ANSWER))]);
    let slow = |c: &mut Config| c.fault_rate = Some(8 * MB as u64);
    let mut two = Two::with(cloud, slow, |_| {}).await;
    let film = two.file("film.mov", &vec![3; 16 * MB]);
    two.send(vec![film]).await;
    two.pc.wait_for("the film", |s| s.transfer().is_some_and(|t| t.bytes > MB as u64)).await;
    let folder = put_photos(&two, 3);
    let id = two.pc.id().await;
    two.mac.core.send_many(vec![id], vec![folder]).await;
    let (sent, got) = two.ends().await;
    for t in [sent, got] {
        let m = t.missed.unwrap();
        assert_eq!((t.phase, m.files, m.of), (TransferPhase::Done, 1, 4));
    }
}

/// The connection drops when all of the send itself is out, but not there yet, and something from the cloud has just
/// joined it: what's missing of the send goes on at once, and nobody is asked about the other one.
#[tokio::test]
async fn a_drop_as_one_from_the_cloud_joins_holds_up_nothing() {
    let cloud = InCloud::with([("late.heic", 14 * S, Some(NO_ANSWER))]);
    let mut two = Two::new(cloud).await;
    two.air.set_rate(MB as u64);
    let film = two.file("film.mov", &vec![3; 7 * MB]);
    two.send(vec![film]).await;
    two.pc.wait_for("some of it", |s| s.transfer().is_some_and(|t| t.bytes > MB as u64)).await;
    let id = two.pc.id().await;
    two.mac.core.send_many(vec![id], vec![two.file("late.heic", &[1; 3000])]).await;
    let joins = |s: &Snapshot| s.transfer().is_some_and(|t| t.added.as_ref().is_some_and(|a| a.joined.len() == 1));
    two.mac.wait_for("it has joined", joins).await;
    let s = two.pc.core.snapshot().await.unwrap();
    assert!(view(&s).bytes < 6 * MB as u64, "too late to show it: {}", view(&s).bytes);
    two.cut();
    two.mac.wait_for("it's gone", |s| view(s).shown == Some(Shown::Reconnecting)).await;
    two.air.set_rate(0);
    two.heal();
    let whole = |s: &Snapshot| view(s).bytes >= 7 * MB as u64;
    let s = two.pc.wait_for_within(LONG, "the film is there", whole).await;
    assert!(two.read().iter().all(|r| r.until.is_none()), "it has waited for the other one");
    assert!(view(&s).asks.is_none());
    let (sent, got) = two.ends().await;
    for t in [sent, got] {
        let m = t.missed.unwrap();
        assert_eq!((t.phase, m.files, m.of), (TransferPhase::Done, 1, 2));
    }
}

/// While nothing answers, more and more are asked for, but never without an end: each of them holds a thread, here and
/// in the system.
#[test]
fn never_more_than_64_are_asked_for_at_once() {
    let files = |n: usize| (0..n).map(|i| format!("{i}.heic"));
    let made_up = Arc::new(InCloud::with(files(200).map(|name| (name, 3600 * S, None))));
    let cloud = portal_core::transfer::cloud::Cloud::new(Some(made_up.clone()));
    let waits = cloud.ask(files(200).map(PathBuf::from));
    for _ in 0..12 {
        waits.more();
    }
    let began = Instant::now();
    let asked = || made_up.read.lock().unwrap().len();
    while asked() < 64 && began.elapsed() < 10 * S {
        std::thread::sleep(20 * MS);
    }
    std::thread::sleep(500 * MS);
    assert_eq!(asked(), 64);
}

/// What the log says of it: how many, from where, and that they're here.
#[tokio::test]
async fn details_tell_the_story() {
    let mut two = Two::new(photos(4, 300 * MS)).await;
    let folder = put_photos(&two, 4);
    two.send(vec![folder]).await;
    two.all_arrives(4).await;
    let (log, _) = two.mac.drain_logs_keeping(|e| matches!(e, Event::News(_)));
    let place = if cfg!(target_os = "macos") { "iCloud" } else { "the cloud" };
    let line = |words: &str| log.iter().position(|l| l.contains(words)).unwrap_or_else(|| panic!("{words}: {log:#?}"));
    assert!(line(&format!("Getting 4 files from {place} first")) < line(&format!("All 4 files are here from {place}")));
    assert!(!log.iter().any(|l| l.contains("nothing has moved")), "{log:#?}");
}
