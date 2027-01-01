//! Files added while a send is under way join it (Mission 11 §3.2): one
//! transfer, one "Sent" and "Received" that count everything, and a total that
//! both windows show at once. Where they can't join, they go as the next one.

mod common;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::air::{Air, Front};
use common::{TestNode, Transfers, free_tcp_port, pair_ours, start, start_in};
use portal_core::Core;
use portal_core::events::{AddedThingView, AddedView, Direction, EarlierView, Snapshot, TransferPhase, TransferView};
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
        self.pc.wait_for_within(LONG, "4 MB", |s| s.transfer().is_some_and(|t| t.bytes >= 4 * MB as u64)).await;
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
    let added = view(&s).added.unwrap();
    assert_eq!((added.items, added.files, added.bytes, added.asks), (3, 4, more, false));
    assert_eq!((view(&s).items.len(), view(&s).file_count), (1, 5));
    let s = two.pc.wait_for("counted in on the PC", counted).await;
    assert_eq!(view(&s).added.map(|a| (a.items, a.files)), Some((3, 4)));
    assert!(view(&s).bytes < film, "long before their turn");

    let (sent, got) = two.both_done().await;
    for t in [&sent, &got] {
        let names: Vec<&str> = t.items.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, ["film.mov", "notes.txt", "film (2).mov", "Trip"], "what joined is sorted among itself");
        let r = t.result.as_ref().unwrap();
        assert_eq!((r.files, r.bytes, t.total_bytes, t.added.is_none()), (5, film + more, film + more, true));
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

/// All of it can be out long before it's there: 8 MiB wait in the connection's own queue, and more in the systems'.
/// What's added then is still a part of the send, and Cancel is for all of it. (Seen once on GitHub's Linux: added a
/// second into a send of seven, and it went on its own.)
#[tokio::test]
async fn added_when_everything_is_out_but_not_there_they_still_join() {
    let (air, ports) = (Air::new(), [free_tcp_port(), free_tcp_port()]);
    air.set_rate(2 * MB as u64);
    let local = |port: u16| std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let ways = [air.front(local(ports[0])).await, air.front(local(ports[1])).await];
    let through = |c: &mut Config, n: usize| {
        (c.port, c.fault_told_port, c.fault_no_answer) = (ports[n], Some(ways[n].port()), Some(air.no_answer()));
    };
    let mut mac = start("MacBook Pro", |c| through(c, 0)).await;
    let mut pc = start("Desk PC", |c| through(c, 1)).await;
    pair_ours(&mut mac, &mut pc, ways[0].addr).await;
    let mut two = Two { mac, pc };
    let (on_mac, on_pc) = (watch(&two.mac.core), watch(&two.pc.core));
    let film = two.file("film.mov", 9 * MB);
    two.mac.core.send(&two.pc.id().await, vec![film]).await.unwrap();
    // Under 7 MB are left, and that's less than what waits in the queue alone
    two.pc.wait_for("2 MB", |s| s.transfer().is_some_and(|t| t.bytes >= 2 * MB as u64)).await;
    two.add(vec![two.file("second.mov", 3 * MB)]).await;
    let (sent, got) = two.both_done().await;
    assert_eq!((sent.items.len(), got.items.len()), (2, 2), "it's one send");
    assert_eq!((sent.earlier, got.earlier), (None, None), "and one transfer");
    two.arrived(&["film.mov", "second.mov"]);
    on_mac.one_transfer_over_once("the Mac").await;
    on_pc.one_transfer_over_once("the PC").await;
}

/// …also when the drive over there stands still for a few seconds just then, as one does that's busy or asleep.
#[tokio::test]
async fn a_drive_that_stands_still_at_the_end_parts_nothing() {
    let pause = Some((4 * MB as u64, Duration::from_secs(5)));
    let mut two = Two::with(|_| {}, |c| c.fault_write_pause = pause).await;
    let (on_mac, on_pc) = (watch(&two.mac.core), watch(&two.pc.core));
    let film = two.file("film.mov", 14 * MB);
    two.mac.core.send(&two.pc.id().await, vec![film]).await.unwrap();
    // (a little over 4 MB get in, and the 9 others are out: 8 fit into the sender's queue alone)
    two.pc.wait_for("4 MB", |s| s.transfer().is_some_and(|t| t.bytes >= 4 * MB as u64)).await;
    tokio::time::sleep(Duration::from_secs(3)).await;
    two.add(vec![two.file("second.mov", 3 * MB)]).await;
    let (sent, got) = two.both_done().await;
    assert_eq!((sent.items.len(), got.items.len()), (2, 2), "it's one send");
    assert_eq!((sent.earlier, got.earlier), (None, None), "and one transfer");
    two.arrived(&["film.mov", "second.mov"]);
    on_mac.one_transfer_over_once("the Mac").await;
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
    // (so much that it's surely in the middle when it's closed, also on a slow computer)
    two.add(vec![two.file("a.bin", 6 * MB), two.file("b.bin", 24 * MB)]).await;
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

/// Closed in the very moment in which all of it was there: it's in History when Ithmo opens again, and the Mac hears
/// that it arrived. (The screen is empty: nobody was there to be asked anything.)
#[tokio::test]
async fn closed_when_all_of_it_was_there_its_in_history() {
    let mut two = Two::new().await;
    two.mac.core.send(&two.pc.id().await, vec![two.file("notes.txt", 5000)]).await.unwrap();
    two.pc.wait_for("received", done).await;
    two.pc = reopened(two.pc, None).await;
    let history = two.pc.core.history().await;
    assert_eq!((history.len(), history[0].files, &*history[0].items[0].name), (1, 1, "notes.txt"));
    two.mac.wait_for_within(LONG, "sent", done).await;
    two.arrived(&["notes.txt"]);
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
    two.pc.wait_for_within(LONG, "so far", |s| view(s).bytes >= at as u64).await;
    if by_the_receiver {
        two.pc.core.cancel(tid).await
    } else {
        two.mac.core.cancel(tid).await
    }
    let over = |s: &Snapshot| view(s).phase == TransferPhase::Cancelled && s.next.is_empty();
    two.mac.wait_for_within(LONG, "cancelled", over).await;
    two.pc.wait_for_within(LONG, "cancelled there", over).await;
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
///
/// It has ended long before the list would have been there: so it's the × that ended it. How long that takes isn't
/// asked more closely. The PC puts a film on its disk for good before it says that it has it, and beside the other
/// tests here that took GitHub's Windows up to 5.5 s (3 s were allowed once: red on the commit of beta.6).
#[tokio::test]
async fn taken_back_while_theyre_listed_at_the_end_the_send_still_ends() {
    let lists_for = Duration::from_secs(20);
    let on_mac = |c: &mut Config| {
        slow(c);
        c.fault_plan_delay = Some(lists_for);
    };
    let mut two = Two::with(on_mac, |_| {}).await;
    two.film().await;
    let added = std::time::Instant::now();
    two.add(vec![two.file("notes.txt", 5000)]).await;
    let s = two.mac.wait_for("waiting", |s| s.next.len() == 1).await;
    let all_out = |s: &Snapshot| view(s).bytes >= 24 * MB as u64;
    two.pc.wait_for("the film is there", all_out).await;
    tokio::time::sleep(300 * MS).await;
    assert!(!done(&two.pc.core.snapshot().await.unwrap()), "it waits for the list");
    two.mac.core.unqueue_next(s.next[0].id).await;
    two.mac.wait_for_within(LONG, "sent", done).await;
    let ended = added.elapsed();
    assert!(ended < lists_for - Duration::from_secs(2), "it waited for the list all the same: {ended:?}");
    two.pc.wait_for_within(LONG, "received", done).await;
    two.arrived(&["film.mov"]);
}

// ---- taken off again, on either computer (Mission 12 §17) ---------------------------

/// What a window lists of what was added: what waits, and what's a part of the send by now.
fn added(s: &Snapshot) -> AddedView {
    s.transfer().and_then(|t| t.added.clone()).unwrap_or(AddedView {
        items: 0,
        files: 0,
        bytes: 0,
        asks: false,
        things: vec![],
        joined: vec![],
    })
}

fn named(things: &[AddedThingView]) -> Vec<&str> {
    things.iter().map(|t| t.name.as_str()).collect()
}

impl Two {
    /// A film is on its way, and these three were added: both know each of them.
    async fn three_added(&mut self) -> (TransferId, Vec<AddedThingView>) {
        let tid = self.film().await;
        self.file("Trip/a.jpg", 30_000);
        self.file("Trip/deep/b.jpg", 2000);
        let trip = self.mac.dir.path().join("out/Trip");
        let paths = vec![trip, self.file("notes.txt", 500), self.file("plan.pdf", 9000)];
        self.add(paths).await;
        let listed = |s: &Snapshot| added(s).things.len() == 3 && added(s).items == 3;
        let here = added(&self.mac.wait_for("listed on the Mac", listed).await);
        let there = added(&self.pc.wait_for("listed on the PC", listed).await);
        assert_eq!(here, there, "both list the same");
        assert_eq!(named(&here.things), ["notes.txt", "plan.pdf", "Trip"]);
        assert_eq!((here.things[2].folder, here.things[2].files, here.things[2].bytes), (true, 2, 32_000));
        (tid, here.things)
    }

    async fn gone_on_both(&mut self, left: &[&str]) {
        let is = |s: &Snapshot| named(&added(s).things) == left && added(s).items == left.len() as u64;
        self.pc.wait_for("off the list there", is).await;
        self.mac.wait_for("off the list here", is).await;
    }
}

/// The person at the PC takes one of three off, then the others: what's under way goes on, and the Mac reads
/// who did it, while it goes and at the end.
#[tokio::test]
async fn the_receiver_takes_off_one_and_then_all() {
    let mut two = Two::new().await;
    let (tid, things) = two.three_added().await;
    two.pc.core.take_off(tid, Some(vec![things[1].id])).await.unwrap();
    two.gone_on_both(&["notes.txt", "Trip"]).await;
    let s = two.mac.wait_for("who did it", |s| view(s).taken_off.is_some_and(|t| t.items == 1)).await;
    assert_eq!(view(&s).total_bytes, 24 * MB as u64 + 500 + 32_000);
    assert!(two.pc.core.take_off(tid, Some(vec![things[1].id])).await.is_err(), "it's off already");
    two.pc.core.take_off(tid, None).await.unwrap();
    two.gone_on_both(&[]).await;
    two.mac.wait_for("all three", |s| view(s).taken_off.is_some_and(|t| t.items == 3)).await;
    let (sent, got) = two.both_done().await;
    let (sent, got) = (sent.result.unwrap(), got.result.unwrap());
    assert_eq!((sent.files, got.files, sent.skipped, got.skipped), (1, 1, 0, 0));
    assert_eq!((&*sent.notes, &*got.notes), (&["Desk PC took 3 added items off.".to_owned()][..], &[][..]));
    two.arrived(&["film.mov"]);
}

/// The same on the computer that sends; nobody has to be told who did it.
#[tokio::test]
async fn the_sender_takes_off_one_of_three() {
    let mut two = Two::new().await;
    let (tid, things) = two.three_added().await;
    two.mac.core.take_off(tid, Some(vec![things[2].id])).await.unwrap();
    two.gone_on_both(&["notes.txt", "plan.pdf"]).await;
    let (sent, got) = two.both_done().await;
    assert_eq!((sent.taken_off, sent.missed.is_none(), got.missed.is_none()), (None, true, true));
    assert!(sent.result.unwrap().notes.is_empty());
    two.arrived(&["film.mov", "notes.txt", "plan.pdf"]);
}

/// Two films were added, and a folder of small files. They're a part of the send by now, and the first one is
/// just being sent: it can still be taken off. What has come of it is thrown away, and the rest arrives whole.
async fn while_its_sent(by_the_receiver: bool, folder: bool) {
    let mut two = Two::new().await;
    let tid = two.film().await;
    let first = if folder {
        (0..12).for_each(|n| drop(two.file(&format!("Trip/{n:02}.jpg"), MB)));
        two.mac.dir.path().join("out/Trip")
    } else {
        two.file("first.mov", 12 * MB)
    };
    two.add(vec![first, two.file("second.mov", 13 * MB)]).await;
    let films = 24 * MB as u64;
    let going = |s: &Snapshot| added(s).joined.len() == 2 && view(s).bytes > films + 3 * MB as u64;
    let s = two.pc.wait_for_within(LONG, "the first of them is on its way", going).await;
    let joined = added(&s).joined;
    assert_eq!(named(&joined), [if folder { "Trip" } else { "first.mov" }, "second.mov"]);
    assert_eq!(
        joined.iter().map(|t| t.ends).collect::<Vec<_>>(),
        [Some(films + 12 * MB as u64), Some(films + 25 * MB as u64)]
    );
    let who = if by_the_receiver { &two.pc } else { &two.mac };
    who.core.take_off(tid, Some(vec![joined[0].id])).await.unwrap();
    let off = |s: &Snapshot| named(&added(s).joined) == ["second.mov"] && view(s).items[1].off;
    two.pc.wait_for("off the list there", off).await;
    two.mac.wait_for("off the list here", off).await;
    let (sent, got) = two.both_done().await;
    for t in [&sent, &got] {
        let names: Vec<&str> = t.items.iter().map(|i| i.name.as_str()).collect();
        assert_eq!((names, t.missed.is_none()), (vec!["film.mov", "second.mov"], true));
        let r = t.result.as_ref().unwrap();
        assert_eq!((r.files, r.bytes, r.skipped), (2, films + 13 * MB as u64, 0));
    }
    let said = if by_the_receiver { vec!["Desk PC took 1 added item off.".to_owned()] } else { vec![] };
    assert_eq!(sent.result.unwrap().notes, said);
    two.arrived(&["film.mov", "second.mov"]);
    let history = two.pc.core.history().await;
    assert_eq!((history.len(), history[0].items.len(), history[0].missed), (1, 2, 0), "{history:?}");
}

/// Taken off, and then all of it is cancelled: Send again sends the rest, and not what was taken off.
#[tokio::test]
async fn what_was_taken_off_isnt_sent_again() {
    for joined in [false, true] {
        let mut two = Two::new().await;
        let tid = two.film().await;
        two.add(vec![two.file("a.mov", 30 * MB), two.file("b.mov", 31 * MB)]).await;
        let there = |s: &Snapshot| if joined { added(s).joined.len() == 2 } else { added(s).things.len() == 2 };
        let a = added(&two.mac.wait_for_within(LONG, "they're there", there).await);
        let a = if joined { &a.joined[0] } else { &a.things[0] };
        assert_eq!(a.name, "a.mov");
        two.mac.core.take_off(tid, Some(vec![a.id])).await.unwrap();
        two.mac.cancel().await;
        let cancelled = |s: &Snapshot| s.transfer().is_some_and(|t| t.phase == TransferPhase::Cancelled);
        two.mac.wait_for("cancelled", cancelled).await;
        two.pc.wait_for("cancelled there", cancelled).await;
        two.mac.send_again().await.unwrap();
        let again = |s: &Snapshot| s.transfer().is_some_and(|t| t.id != tid && !t.items.is_empty());
        let s = two.mac.wait_for_within(LONG, "once more", again).await;
        let names: Vec<_> = view(&s).items.iter().map(|i| i.name.clone()).collect();
        assert_eq!(names, ["film.mov", "b.mov"], "joined: {joined}");
        two.mac.cancel().await;
    }
}

/// The same file was chosen twice, and one of the two is taken off: Send again sends the other one.
#[tokio::test]
async fn chosen_twice_and_taken_off_once_its_still_sent_again() {
    for with_the_film in [true, false] {
        let mut two = Two::new().await;
        let (film, a) = (two.file("film.mov", 24 * MB), two.file("a.mov", 30 * MB));
        let (first, more) =
            if with_the_film { (vec![film, a.clone()], vec![a]) } else { (vec![film], vec![a.clone(), a]) };
        let n = more.len();
        two.mac.core.send(&two.pc.id().await, first).await.unwrap();
        two.pc.wait_for("4 MB", |s| s.transfer().is_some_and(|t| t.bytes >= 4 * MB as u64)).await;
        two.add(more).await;
        let joined = |s: &Snapshot| s.transfer().is_some_and(|t| t.added.as_ref().is_some_and(|a| a.joined.len() == n));
        let s = two.mac.wait_for_within(LONG, "they've joined", joined).await;
        let (tid, last) = (view(&s).id, added(&s).joined[n - 1].id);
        two.mac.core.take_off(tid, Some(vec![last])).await.unwrap();
        two.mac.cancel().await;
        let cancelled = |s: &Snapshot| s.transfer().is_some_and(|t| t.phase == TransferPhase::Cancelled);
        two.mac.wait_for("cancelled", cancelled).await;
        two.pc.wait_for("cancelled there", cancelled).await;
        two.mac.send_again().await.unwrap();
        let again = |s: &Snapshot| s.transfer().is_some_and(|t| t.id != tid && !t.items.is_empty());
        let s = two.mac.wait_for_within(LONG, "once more", again).await;
        let names: Vec<_> = view(&s).items.iter().map(|i| i.name.clone()).collect();
        assert_eq!(names, ["film.mov", "a.mov"], "with the film: {with_the_film}");
        two.mac.cancel().await;
    }
}

#[tokio::test]
async fn one_thats_just_being_sent_can_be_taken_off() {
    for by_the_receiver in [true, false] {
        for folder in [false, true] {
            while_its_sent(by_the_receiver, folder).await;
        }
    }
}

/// With the connection gone it's off the list at once, and the Mac hears it when it's back.
#[tokio::test]
async fn taken_off_while_the_connection_is_gone() {
    let (air, ports) = (Air::new(), [free_tcp_port(), free_tcp_port()]);
    let local = |port: u16| std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let ways = [air.front(local(ports[0])).await, air.front(local(ports[1])).await];
    let through = |c: &mut Config, n: usize| {
        (c.port, c.fault_told_port, c.fault_no_answer) = (ports[n], Some(ways[n].port()), Some(air.no_answer()));
    };
    let on_mac = |c: &mut Config| {
        slow(c);
        through(c, 0);
    };
    let mut mac = start("MacBook Pro", on_mac).await;
    let mut pc = start("Desk PC", |c| through(c, 1)).await;
    pair_ours(&mut mac, &mut pc, ways[0].addr).await;
    let mut two = Two { mac, pc };
    let (tid, things) = two.three_added().await;
    ways.iter().for_each(Front::cut);
    let paused = |s: &Snapshot| view(s).phase == TransferPhase::Paused;
    two.pc.wait_for_within(LONG, "paused there", paused).await;
    two.mac.wait_for_within(LONG, "paused here", paused).await;
    two.pc.core.take_off(tid, Some(vec![things[2].id])).await.unwrap();
    let less = |s: &Snapshot| named(&added(s).things) == ["notes.txt", "plan.pdf"] && added(s).items == 2;
    two.pc.wait_for("off the list at once", less).await;
    assert_eq!(added(&two.mac.core.snapshot().await.unwrap()).items, 3, "(the Mac can't know)");
    ways.iter().for_each(Front::heal);
    two.mac.wait_for_within(LONG, "off the list here", less).await;
    two.mac.wait_for("who did it", |s| view(s).taken_off.is_some_and(|t| t.items == 1)).await;
    two.both_done().await;
    two.arrived(&["film.mov", "notes.txt", "plan.pdf"]);
}

/// An older version (beta.5, say) on either side: what's added is counted there as before, and nothing can be
/// taken off by the receiver; the sender's own list has its ×.
#[tokio::test]
async fn an_older_version_hears_nothing_of_it() {
    for old_sender in [true, false] {
        let old = |c: &mut Config| c.fault_cannot_take_off = true;
        let on_mac = |c: &mut Config| {
            slow(c);
            if old_sender {
                old(c);
            }
        };
        let mut two = Two::with(on_mac, |c| {
            if !old_sender {
                old(c)
            }
        })
        .await;
        let tid = two.film().await;
        two.add(vec![two.file("notes.txt", 500), two.file("plan.pdf", 9000)]).await;
        let s = two.pc.wait_for("counted in there", |s| added(s).bytes == 9500).await;
        assert_eq!((added(&s).items, added(&s).things.len()), (2, 0));
        assert!(two.pc.core.take_off(tid, None).await.is_err(), "there's nothing it could say");
        let s = two.mac.wait_for("listed here", |s| added(s).things.len() == 2).await;
        two.mac.core.take_off(tid, Some(vec![added(&s).things[0].id])).await.unwrap();
        two.pc.wait_for("one less there", |s| added(s).items == 1).await;
        two.both_done().await;
        two.arrived(&["film.mov", "plan.pdf"]);
    }
}

/// …and × on one that has joined is no fault: an older version hands no reason back, and this one knows it.
#[tokio::test]
async fn taken_off_with_an_older_version_there_is_no_fault() {
    let mut two = Two::with(slow, |c| c.fault_cannot_take_off = true).await;
    let tid = two.film().await;
    two.add(vec![two.file("small.mov", MB), two.file("large.mov", 40 * MB)]).await;
    let s = two.mac.wait_for_within(LONG, "they've joined", |s| added(s).joined.len() == 2).await;
    let large = added(&s).joined.iter().find(|t| t.name == "large.mov").unwrap().id;
    two.mac.core.take_off(tid, Some(vec![large])).await.unwrap();
    let (sent, _) = two.both_done().await;
    let r = sent.result.unwrap();
    assert_eq!((sent.missed.is_none(), r.files, r.skipped, r.notes.len()), (true, 2, 0, 0), "{:?}", r.notes);
    two.arrived(&["film.mov", "small.mov"]);
}

/// 5,000 of them: both list them at once, and one can be taken off.
#[tokio::test]
async fn five_thousand_added_things_are_listed_on_both_sides() {
    let mut two = Two::new().await;
    let many: Vec<PathBuf> = (0..5000).map(|n| two.file(&format!("many/IMG_{n:04}.jpg"), 10)).collect();
    let tid = two.film().await;
    // (the film is held meanwhile: a slow computer takes longer to list so many than it does to send that)
    two.mac.core.pause(tid).await;
    two.pc.wait_for("it's held", |s| view(s).phase == TransferPhase::Paused).await;
    two.add(many).await;
    let all = |s: &Snapshot| added(s).things.len() == 5000;
    two.mac.wait_for_within(LONG, "listed here", all).await;
    let s = two.pc.wait_for_within(LONG, "listed there", all).await;
    let one = added(&s).things[4321].clone();
    two.pc.core.take_off(tid, Some(vec![one.id])).await.unwrap();
    let less = |s: &Snapshot| added(s).things.len() == 4999 && added(s).items == 4999;
    two.pc.wait_for("one less there", less).await;
    two.mac.wait_for_within(LONG, "one less here", less).await;
    two.pc.cancel().await;
    two.mac.wait_for("cancelled", |s| view(s).phase == TransferPhase::Cancelled).await;
}
