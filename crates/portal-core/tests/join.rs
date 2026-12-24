//! Files added while a send is under way join it (Mission 11 §3.2): one
//! transfer, one "Sent" and "Received" that count everything, and a total that
//! both windows show at once. Where they can't join, they go as the next one.

mod common;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::{TestNode, Transfers, pair_ours, start, start_in};
use portal_core::Core;
use portal_core::events::{AddedView, Direction, EarlierView, Snapshot, TransferPhase, TransferView};
use portal_core::model::Incoming;
use portal_core::node::Config;
use portal_core::proto::TransferId;
use portal_core::transfer::journal::Stopped;

const MB: usize = 1024 * 1024;
const MS: Duration = Duration::from_millis(1);
const LONG: Duration = Duration::from_secs(60);

fn view(s: &Snapshot) -> TransferView {
    s.transfer().cloned().expect("a transfer")
}

fn done(s: &Snapshot) -> bool {
    s.transfer().is_some_and(|t| t.phase == TransferPhase::Done)
}

fn write_file(path: &Path, len: usize, seed: u8) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let data: Vec<u8> = (0..len).map(|i| (i as u8).wrapping_mul(31).wrapping_add(seed)).collect();
    std::fs::write(path, data).unwrap();
}

/// The Mac sends to the PC, which takes its files without asking.
struct Two {
    mac: TestNode,
    pc: TestNode,
}

fn slow(c: &mut Config) {
    c.fault_rate = Some(8 * MB as u64);
}

impl Two {
    async fn new() -> Two {
        Two::with(slow, |_| {}).await
    }

    async fn with(on_mac: impl FnOnce(&mut Config), on_pc: impl FnOnce(&mut Config)) -> Two {
        let mut mac = start("MacBook Pro", on_mac).await;
        let mut pc = start("Desk PC", on_pc).await;
        let addr = mac.addr().parse().unwrap();
        pair_ours(&mut mac, &mut pc, addr).await;
        Two { mac, pc }
    }

    /// A file of this size on the Mac.
    fn file(&self, name: &str, len: usize) -> PathBuf {
        let path = self.mac.dir.path().join("out").join(name);
        write_file(&path, len, name.len() as u8);
        path
    }

    /// Sends a film of 24 MB; returns once 4 MB are there.
    async fn film(&mut self) -> TransferId {
        let film = self.file("film.mov", 24 * MB);
        self.mac.core.send(&self.pc.id().await, vec![film]).await.unwrap();
        self.pc.wait_for("4 MB", |s| s.transfer().is_some_and(|t| t.bytes >= 4 * MB as u64)).await;
        view(&self.mac.core.snapshot().await.unwrap()).id
    }

    async fn add(&self, paths: Vec<PathBuf>) {
        let r = self.mac.core.send_many(vec![self.pc.id().await], paths).await;
        assert!(r.iter().all(|(_, r)| r.is_ok()), "{r:?}");
    }

    async fn both_done(&mut self) -> (TransferView, TransferView) {
        let sent = self.mac.wait_for_within(LONG, "sent", |s| done(s) && s.next.is_empty()).await;
        let got = self.pc.wait_for_within(LONG, "received", done).await;
        (view(&sent), view(&got))
    }

    /// These files are on the PC, whole, and nothing else.
    fn arrived(&self, names: &[&str]) {
        let there: BTreeSet<String> = files_in(&self.pc.received()).into_iter().collect();
        assert_eq!(there, names.iter().map(|n| n.to_string()).collect());
        for name in names.iter().filter(|n| !n.contains(" (")) {
            let (a, b) = (self.pc.received().join(name), self.mac.dir.path().join("out").join(name));
            assert!(std::fs::read(a).unwrap() == std::fs::read(b).unwrap(), "{name} isn't right");
        }
    }
}

fn files_in(root: &Path) -> Vec<String> {
    fn walk(dir: &Path, root: &Path, out: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            if e.path().is_dir() {
                walk(&e.path(), root, out);
            } else {
                out.push(e.path().strip_prefix(root).unwrap().display().to_string().replace('\\', "/"));
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out
}

/// Every transfer a window has shown, and each time one was over.
#[derive(Clone, Default)]
struct Seen(Arc<Mutex<(BTreeSet<TransferId>, Vec<TransferPhase>)>>);

fn watch(core: &Core) -> Seen {
    let (seen, core) = (Seen::default(), core.clone());
    let out = seen.clone();
    tokio::spawn(async move {
        while let Ok(s) = core.snapshot().await {
            out.note(&s);
            tokio::time::sleep(10 * MS).await;
        }
    });
    seen
}

impl Seen {
    fn note(&self, s: &Snapshot) {
        let mut seen = self.0.lock().unwrap();
        for t in &s.transfers {
            seen.0.insert(t.id);
            if seen.1.last() != Some(&t.phase) {
                seen.1.push(t.phase);
            }
        }
    }

    async fn one_transfer_over_once(&self, who: &str) {
        self.over_once(who).await;
        assert_eq!(self.0.lock().unwrap().0.len(), 1, "{who} showed one transfer");
    }

    async fn over_once(&self, who: &str) {
        for _ in 0..50 {
            if self.0.lock().unwrap().1.last() == Some(&TransferPhase::Done) {
                break;
            }
            tokio::time::sleep(20 * MS).await;
        }
        let seen = self.0.lock().unwrap();
        assert_eq!(seen.1.iter().filter(|p| **p == TransferPhase::Done).count(), 1, "{who}: {:?}", seen.1);
        assert_eq!(seen.1.last(), Some(&TransferPhase::Done));
    }
}

#[tokio::test]
async fn files_added_on_the_way_join_the_send() {
    let mut two = Two::new().await;
    let (on_mac, on_pc) = (watch(&two.mac.core), watch(&two.pc.core));
    two.film().await;
    let film = 24 * MB as u64;
    two.file("Trip/a.jpg", 3 * MB);
    two.file("Trip/deep/b.jpg", 2000);
    let paths = vec![two.mac.dir.path().join("out/Trip"), two.file("notes.txt", 500), two.file("other/film.mov", 9000)];
    two.add(paths).await;

    // Both windows count them in while the first file is still on its way
    let more = 3 * MB as u64 + 2000 + 500 + 9000;
    let counted = |s: &Snapshot| view(s).total_bytes == film + more;
    let s = two.mac.wait_for("counted in on the Mac", counted).await;
    assert_eq!(view(&s).added, Some(AddedView { items: 3, files: 4, bytes: more, asks: false }));
    assert_eq!((view(&s).items.len(), view(&s).file_count), (1, 5));
    let s = two.pc.wait_for("counted in on the PC", counted).await;
    assert_eq!(view(&s).added.map(|a| (a.items, a.files)), Some((3, 4)));
    assert!(view(&s).bytes < film, "long before their turn");

    let (sent, got) = two.both_done().await;
    for t in [&sent, &got] {
        let names: Vec<&str> = t.items.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, ["film.mov", "notes.txt", "film (2).mov", "Trip"], "what joined is sorted among itself");
        let r = t.result.as_ref().unwrap();
        assert_eq!((r.files, r.bytes, t.total_bytes, t.added), (5, film + more, film + more, None));
    }
    two.arrived(&["film.mov", "notes.txt", "film (2).mov", "Trip/a.jpg", "Trip/deep/b.jpg"]);
    on_mac.one_transfer_over_once("the Mac").await;
    on_pc.one_transfer_over_once("the PC").await;
    for node in [&two.mac, &two.pc] {
        let s = node.core.snapshot().await.unwrap();
        assert_eq!((s.history_count, s.history[0].items.len()), (1, 4), "{}: one line in History", node.name);
    }
}

#[tokio::test]
async fn added_again_and_again() {
    let mut two = Two::new().await;
    let on_pc = watch(&two.pc.core);
    two.film().await;
    let mut names = vec!["film.mov".to_owned()];
    for i in 0..12 {
        let name = format!("{i}.txt");
        two.add(vec![two.file(&name, 200 * MB / 1000)]).await;
        names.push(name);
        tokio::time::sleep(150 * MS).await;
    }
    two.both_done().await;
    two.arrived(&names.iter().map(String::as_str).collect::<Vec<_>>());
    on_pc.one_transfer_over_once("the PC").await;
}

#[tokio::test]
async fn taken_back_before_their_turn_they_are_never_sent() {
    let mut two = Two::new().await;
    two.film().await;
    two.add(vec![two.file("notes.txt", 5000)]).await;
    let counted = |s: &Snapshot| view(s).added.is_some_and(|a| a.bytes == 5000);
    let s = two.mac.wait_for("counted in", counted).await;
    two.pc.wait_for("counted in there", counted).await;
    two.mac.core.unqueue_next(s.next[0].id).await;
    let alone = |s: &Snapshot| view(s).added.is_none() && view(s).total_bytes == 24 * MB as u64;
    two.mac.wait_for("only the film again", alone).await;
    two.pc.wait_for("there too", alone).await;
    two.both_done().await;
    tokio::time::sleep(1500 * MS).await;
    two.arrived(&["film.mov"]);
}

#[tokio::test]
async fn added_while_a_person_has_it_paused() {
    let mut two = Two::new().await;
    let on_pc = watch(&two.pc.core);
    let tid = two.film().await;
    two.mac.core.pause(tid).await;
    two.pc.wait_for("paused there", |s| view(s).phase == TransferPhase::Paused).await;
    two.add(vec![two.file("notes.txt", 5000)]).await;
    let counted = |s: &Snapshot| view(s).total_bytes == 24 * MB as u64 + 5000;
    two.mac.wait_for("counted in", counted).await;
    two.pc.wait_for("counted in there", counted).await;
    two.mac.core.resume(tid).await;
    two.both_done().await;
    two.arrived(&["film.mov", "notes.txt"]);
    on_pc.one_transfer_over_once("the PC").await;
}

/// The connection goes while the files that joined are on their way.
#[tokio::test]
async fn a_drop_after_they_joined() {
    let cut = |c: &mut Config| {
        slow(c);
        c.fault_cut_at = Some(30 * MB as u64);
    };
    let mut two = Two::with(cut, |_| {}).await;
    let on_pc = watch(&two.pc.core);
    two.film().await;
    two.add(vec![two.file("a.bin", 4 * MB), two.file("b.bin", 6 * MB)]).await;
    let (sent, _) = two.both_done().await;
    assert!(sent.result.unwrap().kept_bytes >= 24 * MB as u64, "the connection went after they had joined");
    two.arrived(&["film.mov", "a.bin", "b.bin"]);
    on_pc.one_transfer_over_once("the PC").await;
}

/// Closes Ithmo there and opens it again. `next`: what goes next is as it was
/// saved a moment before (as when it goes down before it's saved again).
async fn reopened(node: TestNode, next: Option<Vec<u8>>) -> TestNode {
    node.core.shutdown_for(Stopped::Quit).await;
    let TestNode { dir, name, port, .. } = node;
    if let Some(next) = next {
        std::fs::write(dir.path().join("next.json"), next).unwrap();
    }
    start_in(&name, dir, |c| {
        c.port = port;
        slow(c);
    })
    .await
}

async fn closed_after_they_joined(sender: bool, old_queue: bool) {
    let mut two = Two::new().await;
    two.film().await;
    two.add(vec![two.file("a.bin", 6 * MB), two.file("b.bin", 6 * MB)]).await;
    two.mac.wait_for("they wait", |s| s.next.len() == 1 && view(s).added.is_some_and(|a| a.bytes > 0)).await;
    // (it's saved in its own time: on a busy Windows that takes longer)
    let mut queue = Vec::new();
    for _ in 0..200 {
        queue = std::fs::read(two.mac.dir.path().join("next.json")).unwrap_or_default();
        if String::from_utf8_lossy(&queue).contains("a.bin") {
            break;
        }
        tokio::time::sleep(20 * MS).await;
    }
    assert!(String::from_utf8_lossy(&queue).contains("a.bin"));
    two.pc.wait_for("they're on their way", |s| view(s).bytes >= 26 * MB as u64).await;
    if sender {
        two.mac = reopened(two.mac, old_queue.then_some(queue)).await;
    } else {
        two.pc = reopened(two.pc, None).await;
    }
    two.both_done().await;
    tokio::time::sleep(1200 * MS).await;
    two.arrived(&["film.mov", "a.bin", "b.bin"]);
}

#[tokio::test]
async fn closed_and_opened_again_after_they_joined() {
    tokio::join!(
        closed_after_they_joined(true, false),
        closed_after_they_joined(false, false),
        closed_after_they_joined(true, true),
    );
}

/// Added to a send that waits for its computer, and Ithmo is closed before
/// they had their turn.
#[tokio::test]
async fn closed_before_their_turn_they_still_join() {
    let mut two = Two::new().await;
    let on_pc = watch(&two.pc.core);
    two.film().await;
    two.add(vec![two.file("notes.txt", 5000)]).await;
    two.mac = reopened(two.mac, None).await;
    let (sent, _) = two.both_done().await;
    assert_eq!(sent.items.len(), 2);
    two.arrived(&["film.mov", "notes.txt"]);
    on_pc.one_transfer_over_once("the PC").await;
}

/// Someone who's asked each time is asked for these too: they can't join. It's
/// one send all the same: nothing says it's done in between, and the end counts
/// everything.
#[tokio::test]
async fn someone_who_asks_each_time_is_asked_for_them_too() {
    let mut two = Two::new().await;
    let (mac_id, pc_id) = (two.mac.id().await, two.pc.id().await);
    let (on_mac, on_pc) = (watch(&two.mac.core), watch(&two.pc.core));
    // Both names are taken there already
    for name in ["film.mov", "notes.txt"] {
        std::fs::create_dir_all(two.pc.received()).unwrap();
        std::fs::write(two.pc.received().join(name), "another one").unwrap();
    }
    two.film().await;
    two.pc.core.set_incoming(&mac_id, Incoming::Ask).await;
    two.mac.wait_for("knows", |s| s.peers.iter().any(|p| p.id == pc_id && p.accepts == Some(Incoming::Ask))).await;
    two.add(vec![two.file("notes.txt", 5000)]).await;
    let s = two.mac.wait_for("counted in", |s| view(s).added.is_some_and(|a| a.bytes == 5000)).await;
    assert!(view(&s).added.unwrap().asks);
    let asked = |s: &Snapshot| s.transfers.iter().any(|t| t.phase == TransferPhase::Offered);
    let s = two.pc.wait_for_within(LONG, "asked", asked).await;
    assert_eq!(view(&s).items[0].name, "notes.txt");
    two.pc.accept(false).await;
    let (sent, got) = two.both_done().await;
    let there: BTreeSet<_> = files_in(&two.pc.received()).into_iter().collect();
    assert_eq!(there, ["film (2).mov", "film.mov", "notes (2).txt", "notes.txt"].map(String::from).into());
    let first = Some(EarlierView { items: 1, files: 1, bytes: 24 * MB as u64 });
    assert_eq!((sent.earlier, got.earlier), (first, first));
    // …also what the first part had to say; and there's no one file to open
    let result = got.result.clone().unwrap();
    let taken: Vec<_> = result.taken_names.iter().map(|t| (&*t.name, &*t.saved_as)).collect();
    assert_eq!((result.taken, taken), (2, vec![("film.mov", "film (2).mov"), ("notes.txt", "notes (2).txt")]));
    assert_eq!((result.open, result.notes), (None, vec![]));
    on_mac.over_once("the Mac").await;
    on_pc.over_once("the PC").await;
    // Copy takes both
    two.pc.core.copy_received(got.id).await.unwrap();
}

/// …and says no to them: what had come before it is there, and says so.
#[tokio::test]
async fn a_no_to_the_added_ones_leaves_the_first_where_they_are() {
    let mut two = Two::new().await;
    let (mac_id, pc_id) = (two.mac.id().await, two.pc.id().await);
    two.film().await;
    two.pc.core.set_incoming(&mac_id, Incoming::Ask).await;
    two.mac.wait_for("knows", |s| s.peers.iter().any(|p| p.id == pc_id && p.accepts == Some(Incoming::Ask))).await;
    two.add(vec![two.file("notes.txt", 5000)]).await;
    let asked = |s: &Snapshot| s.transfers.iter().any(|t| t.phase == TransferPhase::Offered);
    two.pc.wait_for_within(LONG, "asked", asked).await;
    two.pc.decline().await;
    let s = two.pc.wait_for("Received", done).await;
    assert_eq!((view(&s).items[0].name.as_str(), s.transfers.len()), ("film.mov", 1));
    let s = two.mac.wait_for("declined", |s| view(s).phase == TransferPhase::Declined).await;
    assert_eq!(view(&s).earlier.map(|e| e.items), Some(1), "what did arrive is known here too");
    two.arrived(&["film.mov"]);
}

/// The sender says that more follows, and then it never does.
#[tokio::test]
async fn when_nothing_follows_after_all_the_first_part_is_over() {
    let mut two = Two::new().await;
    let (mac_id, pc_id) = (two.mac.id().await, two.pc.id().await);
    let film = two.film().await;
    two.pc.core.set_incoming(&mac_id, Incoming::Ask).await;
    two.mac.wait_for("knows", |s| s.peers.iter().any(|p| p.id == pc_id && p.accepts == Some(Incoming::Ask))).await;
    two.add(vec![two.file("notes.txt", 5000)]).await;
    two.pc.wait_for("counted in", |s| view(s).added.is_some_and(|a| a.bytes > 0)).await;
    let offered = |s: &Snapshot| s.transfers.iter().any(|t| t.phase == TransferPhase::Offered);
    let s = two.mac.wait_for_within(LONG, "offered", offered).await;
    two.mac.core.cancel(s.transfers.iter().find(|t| t.phase == TransferPhase::Offered).unwrap().id).await;
    for node in [&mut two.mac, &mut two.pc] {
        let s = node.wait_for("the film is there", done).await;
        assert_eq!((view(&s).id, s.transfers.len()), (film, 1), "{}", node.name);
    }
}

/// There's room for the film and not for what was added: the film arrives.
#[tokio::test]
async fn no_room_for_the_added_ones_takes_nothing_from_the_first() {
    // (64 MB are always kept free; what's free here stays the same)
    let mut two = Two::with(slow, |c| c.fault_free_space = Some(100 * MB as u64)).await;
    two.film().await;
    two.add(vec![two.file("too big.bin", 40 * MB)]).await;
    let long = |s: &Snapshot| s.transfers.iter().any(|t| t.phase == TransferPhase::Failed);
    let s = two.mac.wait_for_within(LONG, "refused", long).await;
    assert!(view(&s).failure.unwrap().contains("enough free space"), "{:?}", view(&s).failure);
    assert_eq!(view(&s).items[0].name, "too big.bin");
    two.arrived(&["film.mov"]);
}

#[tokio::test]
async fn an_older_version_gets_them_as_the_next_transfer() {
    let mut two = Two::with(slow, |c| c.fault_cannot_move = true).await;
    two.film().await;
    two.add(vec![two.file("notes.txt", 5000)]).await;
    let on_mac = watch(&two.mac.core);
    let last = |s: &Snapshot| done(s) && view(s).items[0].name == "notes.txt";
    let s = two.mac.wait_for_within(LONG, "the last one went", last).await;
    assert_eq!(view(&s).earlier.map(|e| e.bytes), Some(24 * MB as u64));
    on_mac.over_once("the Mac").await;
    two.pc.wait_for("arrived", done).await;
    two.arrived(&["film.mov", "notes.txt"]);
}

/// "Waiting for Desk PC to accept" is for a person who has to: not for the
/// moment that one takes who does so by itself, nor in the first second.
#[tokio::test]
async fn an_offer_is_unanswered_after_a_second_and_only_where_a_person_answers() {
    let mut two = Two::with(slow, |c| c.fault_setup_delay = Some(2000 * MS)).await;
    let (mac_id, pc_id) = (two.mac.id().await, two.pc.id().await);
    two.mac.core.send(&pc_id, vec![two.file("a.txt", 100)]).await.unwrap();
    let said = std::cell::Cell::new(false);
    let watched = |s: &Snapshot| {
        said.set(said.get() || s.transfer().is_some_and(|t| t.unanswered));
        done(s)
    };
    two.mac.wait_for("sent", watched).await;
    assert!(!said.get(), "it takes files by itself: nobody has to answer");

    two.pc.core.set_incoming(&mac_id, Incoming::Ask).await;
    two.mac.wait_for("knows", |s| s.peers.iter().any(|p| p.id == pc_id && p.accepts == Some(Incoming::Ask))).await;
    let asked = std::time::Instant::now();
    two.mac.core.send(&pc_id, vec![two.file("b.txt", 100)]).await.unwrap();
    two.mac.wait_for("unanswered", |s| view(s).unanswered).await;
    assert!(asked.elapsed() >= 950 * MS, "after {:?}", asked.elapsed());
    two.pc.accept(false).await;
    two.mac.wait_for("answered", |s| !view(s).unanswered).await;
}

/// Cancel is for all of it, on either side, whether they had joined or not;
/// Send again sends all of it.
async fn cancelled(by_the_receiver: bool, after_they_joined: bool) {
    let mut two = Two::new().await;
    let tid = two.film().await;
    two.add(vec![two.file("a.bin", 6 * MB), two.file("b.bin", 6 * MB)]).await;
    let at = if after_they_joined { 27 * MB } else { 8 * MB };
    two.pc.wait_for("so far", |s| view(s).bytes >= at as u64).await;
    if by_the_receiver {
        two.pc.core.cancel(tid).await
    } else {
        two.mac.core.cancel(tid).await
    }
    let over = |s: &Snapshot| view(s).phase == TransferPhase::Cancelled && s.next.is_empty();
    two.mac.wait_for("cancelled", over).await;
    two.pc.wait_for("cancelled there", over).await;
    common::assert_nothing_partial(&two.pc.received()).await;
    tokio::time::sleep(1200 * MS).await;
    let s = two.pc.core.snapshot().await.unwrap();
    assert_eq!((s.transfers.len(), s.history_count), (1, 0), "nothing followed");
    common::assert_nothing_partial(&two.pc.received()).await;

    two.mac.send_again().await.unwrap();
    let (sent, _) = two.both_done().await;
    assert_eq!((sent.items.len(), sent.direction), (3, Direction::Out));
    two.arrived(&["film.mov", "a.bin", "b.bin"]);
}

#[tokio::test]
async fn cancel_is_for_all_of_it() {
    tokio::join!(cancelled(false, false), cancelled(false, true), cancelled(true, false), cancelled(true, true));
}

/// Added in the very moments in which the send ends: some join, some come too
/// late and follow. All arrive, once.
#[tokio::test]
async fn added_at_the_very_end_all_arrive_once() {
    let round = |i: u64| async move {
        let mut two = Two::with(|_| {}, |_| {}).await;
        for n in 0..6 {
            let first = two.file(&format!("first {n}.bin"), 300_000);
            two.mac.core.send_many(vec![two.pc.id().await], vec![first]).await;
            tokio::time::sleep((i * 3 + n * 2) as u32 * MS).await;
            two.add(vec![two.file(&format!("second {n}.txt"), 1000)]).await;
        }
        let all: Vec<String> = (0..6).flat_map(|n| [format!("first {n}.bin"), format!("second {n}.txt")]).collect();
        let there = two.pc.received();
        let come = |_: &Snapshot| files_in(&there).iter().filter(|f| !f.starts_with('.')).count() >= 12;
        two.pc.wait_for_within(LONG, "all of them", come).await;
        two.both_done().await;
        two.arrived(&all.iter().map(String::as_str).collect::<Vec<_>>());
    };
    tokio::join!(round(0), round(1), round(2), round(3), round(5));
}

/// Added, and taken off again with × while they're still being listed, when everything else
/// is out already and the send only waits to hear about them (Mission 11 §13).
#[tokio::test]
async fn taken_back_while_theyre_listed_at_the_end_the_send_still_ends() {
    let on_mac = |c: &mut Config| {
        slow(c);
        c.fault_plan_delay = Some(6000 * MS);
    };
    let mut two = Two::with(on_mac, |_| {}).await;
    two.film().await;
    two.add(vec![two.file("notes.txt", 5000)]).await;
    let s = two.mac.wait_for("waiting", |s| s.next.len() == 1).await;
    let all_out = |s: &Snapshot| view(s).bytes >= 24 * MB as u64;
    two.pc.wait_for("the film is there", all_out).await;
    tokio::time::sleep(300 * MS).await;
    assert!(!done(&two.pc.core.snapshot().await.unwrap()), "it waits for the list");
    two.mac.core.unqueue_next(s.next[0].id).await;
    two.mac.wait_for_within(Duration::from_secs(3), "sent", done).await;
    two.pc.wait_for_within(Duration::from_secs(3), "received", done).await;
    two.arrived(&["film.mov"]);
}
