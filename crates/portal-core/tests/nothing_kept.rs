//! Cancelled means nothing is kept (Mission 11 §3.8), whoever cancels it and
//! whenever, until the last item is in its place. Afterwards there's nothing
//! new in the receive folder and nothing hidden, no empty folder made for the
//! delivery, nothing in History on either side, and the next send works.
//!
//! Each case is played twice at the same time: cancelled by the sender, and by
//! the receiver.

mod common;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use common::air::{Air, Front};
use common::{TestNode, Transfers, free_tcp_port, pair_ours, start, start_in};
use portal_core::events::{Snapshot, TransferPhase, TransferView};
use portal_core::node::{Config, SettingsPatch};
use portal_core::store::ReceiveMode;
use portal_core::transfer::journal::Stopped;
use portal_core::transfer::shown::Shown;

const MB: usize = 1024 * 1024;
const MS: Duration = Duration::from_millis(1);
/// What was in the receive folder before.
const BEFORE: &str = "somebody else's.txt";

#[derive(Clone, Copy, Debug, PartialEq)]
enum By {
    Sender,
    Receiver,
}

type Tweak = Arc<dyn Fn(&mut Config)>;

/// The Mac sends to the PC, which makes a folder for each delivery.
struct Two {
    by: By,
    mac: TestNode,
    pc: TestNode,
    to_mac: Front,
    to_pc: Front,
    /// How each is started, and started again.
    on_mac: Tweak,
    on_pc: Tweak,
}

fn config(port: u16, told: &Front, air: &Air, more: impl Fn(&mut Config) + 'static) -> Tweak {
    let (told, gate) = (told.port(), air.no_answer());
    Arc::new(move |c| {
        c.port = port;
        c.fault_told_port = Some(told);
        c.fault_no_answer = Some(gate.clone());
        c.fault_rate = Some(8 * MB as u64);
        more(c);
    })
}

fn phase(s: &Snapshot) -> Option<TransferPhase> {
    s.transfer().map(|t| t.phase)
}

fn view(s: &Snapshot) -> TransferView {
    s.transfer().cloned().expect("a transfer")
}

/// Every file and folder under it, by path.
fn everything(root: &Path) -> Vec<String> {
    fn walk(dir: &Path, root: &Path, out: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            out.push(e.path().strip_prefix(root).unwrap().display().to_string().replace('\\', "/"));
            if e.path().is_dir() {
                walk(&e.path(), root, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out.sort();
    out
}

impl Two {
    async fn new(by: By, on_pc: impl Fn(&mut Config) + 'static) -> Two {
        let air = Air::new();
        let (mac_port, pc_port) = (free_tcp_port(), free_tcp_port());
        let to_mac = air.front(([127, 0, 0, 1], mac_port).into()).await;
        let to_pc = air.front(([127, 0, 0, 1], pc_port).into()).await;
        let (on_mac, on_pc) = (config(mac_port, &to_mac, &air, |_| {}), config(pc_port, &to_pc, &air, on_pc));
        let mut mac = start("MacBook Pro", |c| on_mac(c)).await;
        let mut pc = start("Desk PC", |c| on_pc(c)).await;
        pair_ours(&mut mac, &mut pc, to_mac.addr).await;
        let each = SettingsPatch { receive_mode: Some(ReceiveMode::Numbered), ..Default::default() };
        pc.core.update_settings(each).await;
        std::fs::create_dir_all(pc.received()).unwrap();
        std::fs::write(pc.received().join(BEFORE), "x").unwrap();
        Two { by, mac, pc, to_mac, to_pc, on_mac, on_pc }
    }

    /// Some small things and a film of 20 MB; returns once 6 MB are there.
    async fn send(&mut self) {
        let out = self.mac.dir.path().join("out");
        std::fs::create_dir_all(out.join("Trip/deep")).unwrap();
        for (name, len) in [("notes.txt", 10), ("Trip/a.jpg", 2000), ("Trip/deep/b.jpg", 3000), ("film.mov", 20 * MB)] {
            std::fs::write(out.join(name), vec![7u8; len]).unwrap();
        }
        let paths = ["film.mov", "Trip", "notes.txt"].map(|n| out.join(n));
        self.mac.core.send(&self.pc.id().await, paths.to_vec()).await.unwrap();
        self.pc.wait_for("6 MB", |s| s.transfer().is_some_and(|t| t.bytes >= 6 * MB as u64)).await;
    }

    async fn cancel(&self) {
        let node = if self.by == By::Sender { &self.mac } else { &self.pc };
        node.cancel().await;
    }

    async fn over(&mut self, how: TransferPhase) {
        for node in [&mut self.mac, &mut self.pc] {
            let s = node.wait_for("it's over", |s| s.transfer().is_some_and(|t| t.shown.is_none())).await;
            assert_eq!(view(&s).phase, how, "{}: {:?}", node.name, view(&s).failure);
        }
    }

    /// Nothing of it is left on the PC, nor in anybody's History.
    async fn nothing_kept(&mut self) {
        let folder = self.pc.received();
        let mut left = everything(&folder);
        for _ in 0..60 {
            if left == [BEFORE] {
                break;
            }
            tokio::time::sleep(50 * MS).await;
            left = everything(&folder);
        }
        assert_eq!(left, [BEFORE], "cancelled by the {:?}", self.by);
        for node in [&self.mac, &self.pc] {
            assert_eq!(node.core.snapshot().await.unwrap().history_count, 0, "{}: in History", node.name);
        }
    }

    async fn the_next_one_works(&mut self) {
        for node in [&mut self.mac, &mut self.pc] {
            node.wait_for("it has heard", |s| s.transfers.iter().all(|t| t.shown.is_none())).await;
        }
        let next = self.mac.dir.path().join("out/next.txt");
        std::fs::write(&next, "next").unwrap();
        self.mac.core.send(&self.pc.id().await, vec![next]).await.unwrap();
        for node in [&mut self.mac, &mut self.pc] {
            node.wait_for("the next one", |s| phase(s) == Some(TransferPhase::Done)).await;
        }
        let there = everything(&self.pc.received());
        assert!(there.len() == 3 && there.iter().any(|f| f.ends_with("/next.txt")), "{there:?}");
    }

    async fn ends_cancelled_with_nothing_kept(mut self) {
        self.over(TransferPhase::Cancelled).await;
        self.nothing_kept().await;
        self.the_next_one_works().await;
    }

    /// Two of the three are in their place, the film isn't yet.
    async fn first_in_place(&self) {
        self.in_place("notes.txt").await;
    }

    async fn in_place(&self, file: &str) {
        let folder = self.pc.received();
        let placed = || everything(&folder).iter().any(|f| f.ends_with(file) && !f.starts_with('.'));
        for _ in 0..1000 {
            if placed() {
                return;
            }
            tokio::time::sleep(10 * MS).await;
        }
        panic!("{file} never got to its place: {:?}", everything(&folder));
    }

    fn cut(&self) {
        self.to_mac.cut();
        self.to_pc.cut();
    }

    fn heal(&self) {
        self.to_mac.heal();
        self.to_pc.heal();
    }
}

/// Closes Ithmo there, and opens it again after `meanwhile`.
async fn closed(node: TestNode, tweak: &Tweak, crash: bool, meanwhile: impl Future<Output = ()>) -> TestNode {
    let saved = |dir: &Path| -> Vec<(PathBuf, Vec<u8>)> {
        let files = std::fs::read_dir(dir.join("transfers")).unwrap().map(|e| e.unwrap().path());
        // (one that's being written has a name of its own until it's whole, and may be gone by now)
        files.filter_map(|p| Some((p.clone(), std::fs::read(p).ok()?))).collect()
    };
    let before = saved(node.dir.path());
    node.core.shutdown_for(Stopped::Quit).await;
    let TestNode { dir, name, .. } = node;
    if crash {
        // (what's saved stays as it was in the middle of it)
        for (path, bytes) in before {
            std::fs::write(path, bytes).unwrap();
        }
    }
    meanwhile.await;
    start_in(&name, dir, |c| tweak(c)).await
}

/// The same case, cancelled by either.
macro_rules! by_either {
    ($name:ident, $case:expr) => {
        #[tokio::test]
        async fn $name() {
            tokio::join!($case(By::Sender), $case(By::Receiver));
        }
    };
}

by_either!(while_it_moves, |by| async move {
    let mut two = Two::new(by, |_| {}).await;
    two.send().await;
    two.cancel().await;
    two.ends_cancelled_with_nothing_kept().await;
});

by_either!(while_it_reconnects, |by| async move {
    let mut two = Two::new(by, |_| {}).await;
    two.send().await;
    two.cut();
    let away = |s: &Snapshot| view(s).shown == Some(Shown::Reconnecting);
    two.mac.wait_for("the drop is seen", away).await;
    two.pc.wait_for("the drop is seen", away).await;
    two.cancel().await;
    if by == By::Receiver {
        two.nothing_kept().await; // at once, whether the other one knows or not
    }
    two.heal();
    two.ends_cancelled_with_nothing_kept().await;
});

by_either!(while_the_other_computer_is_away, |by| async move {
    let mut two = Two::new(by, |_| {}).await;
    two.send().await;
    if by == By::Sender {
        two.pc = closed(two.pc, &two.on_pc, false, two.mac.cancel()).await;
    } else {
        two.mac = closed(two.mac, &two.on_mac, false, two.pc.cancel()).await;
    }
    // (the one that was closed shows nothing any more, or that it's cancelled)
    two.nothing_kept().await;
    two.the_next_one_works().await;
});

by_either!(after_a_crash, |by| async move {
    let mut two = Two::new(by, |_| {}).await;
    two.send().await;
    two.pc = closed(two.pc, &two.on_pc, true, async {}).await;
    two.cancel().await;
    two.ends_cancelled_with_nothing_kept().await;
});

by_either!(while_it_finishes, |by| async move {
    let mut two = Two::new(by, |c| c.fault_finish_delay = Some(2000 * MS)).await;
    two.send().await;
    two.pc.wait_for("everything is there", |s| view(s).bytes == view(s).total_bytes).await;
    tokio::time::sleep(600 * MS).await; // (and the sender has said that this was all)
    two.cancel().await;
    two.over(TransferPhase::Cancelled).await;
    two.nothing_kept().await;
});

by_either!(while_it_goes_into_place, |by| async move {
    let mut two = Two::new(by, |c| c.fault_move_delay = Some(700 * MS)).await;
    two.send().await;
    two.first_in_place().await;
    two.cancel().await;
    two.ends_cancelled_with_nothing_kept().await;
});

/// In the last moment both sides still agree: either it's cancelled and gone,
/// or it was too late and it's all there.
#[tokio::test]
async fn at_the_very_end_both_sides_say_the_same() {
    let round = |by: By, wait: u64| async move {
        let mut two = Two::new(by, |c| {
            c.fault_finish_delay = Some(20 * MS);
            c.fault_move_delay = Some(15 * MS);
        })
        .await;
        two.send().await;
        let node = if by == By::Sender { &mut two.mac } else { &mut two.pc };
        // (GitHub's Windows can stand still for nine seconds: every core here "woke from sleep" at the
        // same instant. How long it takes isn't what this is about.)
        let there = |s: &Snapshot| view(s).bytes == view(s).total_bytes;
        node.wait_for_within(Duration::from_secs(40), "everything is there", there).await;
        tokio::time::sleep(wait as u32 * MS).await;
        let tid = view(&node.core.snapshot().await.unwrap()).id;
        node.core.cancel(tid).await;
        let over = |s: &Snapshot| s.transfer().is_some_and(|t| t.shown.is_none());
        let ends = [&mut two.mac, &mut two.pc].map(|n| view_after(n, over));
        let [a, b] = futures(ends).await;
        assert_eq!(a, b, "by the {by:?} after {wait} ms");
        if a == TransferPhase::Cancelled {
            two.nothing_kept().await;
        } else {
            assert_eq!(a, TransferPhase::Done);
            let there = everything(&two.pc.received());
            assert!(!there.iter().any(|f| f.starts_with(".ithmo")) && there.len() == 8, "{there:?}");
        }
        a
    };
    let mut ended = Vec::new();
    for waits in [[0, 10, 20], [30, 40, 50], [60, 70, 90]] {
        let six = waits.map(|w| async move { tokio::join!(round(By::Sender, w), round(By::Receiver, w)) });
        let [a, b, c] = six;
        let (a, b, c) = tokio::join!(a, b, c);
        ended.extend([a.0, a.1, b.0, b.1, c.0, c.1]);
    }
    eprintln!("{ended:?}");
}

async fn view_after(node: &mut TestNode, over: impl Fn(&Snapshot) -> bool) -> TransferPhase {
    view(&node.wait_for("it's over", over).await).phase
}

async fn futures<T, F: Future<Output = T>>(both: [F; 2]) -> [T; 2] {
    let [a, b] = both;
    let (a, b) = tokio::join!(a, b);
    [a, b]
}

/// A copy of a computer's folder as it is at this moment, for one that goes on
/// from there: with the paths in what's saved made to fit.
fn copy_of(node: &TestNode) -> tempfile::TempDir {
    let (from, copy) = (node.dir.path(), tempfile::tempdir().unwrap());
    let as_saved = |p: &Path| serde_json::to_string(p).unwrap().trim_matches('"').to_owned();
    for path in everything(from) {
        let (src, to) = (from.join(&path), copy.path().join(&path));
        if src.is_dir() {
            std::fs::create_dir_all(&to).unwrap();
        } else if [".json", ".finish"].iter().any(|x| path.ends_with(x)) {
            let text = std::fs::read_to_string(&src).unwrap();
            std::fs::write(&to, text.replace(&as_saved(from), &as_saved(copy.path()))).unwrap();
        } else {
            std::fs::copy(&src, &to).unwrap();
        }
    }
    copy
}

/// Ithmo goes down while it's putting everything in place. All of it had
/// arrived, so the next start does the rest, and nothing is there twice.
#[tokio::test]
async fn a_crash_while_it_goes_into_place_leaves_nothing_half_done() {
    let mut two = Two::new(By::Receiver, |c| c.fault_move_delay = Some(800 * MS)).await;
    two.send().await;
    two.first_in_place().await;
    let as_it_was = copy_of(&two.pc);
    two.pc.core.shutdown_for(Stopped::Quit).await;
    let mut pc = start_in("Desk PC", as_it_was, |c| (two.on_pc)(c)).await;
    let done = |s: &Snapshot| phase(s) == Some(TransferPhase::Done);
    let s = pc.wait_for("Received", done).await;
    assert_eq!((s.history_count, view(&s).result.unwrap().files), (1, 4));
    two.mac.wait_for("Sent", done).await;
    let there = everything(&pc.received());
    let folder = there.iter().find(|f| !f.contains('/') && *f != BEFORE).expect("the delivery's folder");
    let mut want: Vec<String> =
        ["", "/Trip", "/Trip/a.jpg", "/Trip/deep", "/Trip/deep/b.jpg", "/film.mov", "/notes.txt"]
            .map(|f| format!("{folder}{f}"))
            .to_vec();
    want.push(BEFORE.into());
    want.sort();
    assert_eq!(there, want);
}

/// Closed by a person while it's putting everything in place, and that takes
/// longer than closing waits: nobody has cancelled anything (Mission 11 §13). The
/// next start has all of it still, also when the sender isn't there any more.
#[tokio::test]
async fn a_quit_while_it_goes_into_place_is_no_cancel() {
    // (the last two of three take longer than both need to close, one after the other: 3.5 s each)
    let mut two = Two::new(By::Receiver, |c| c.fault_move_delay = Some(6000 * MS)).await;
    two.send().await;
    two.in_place("Trip/deep/b.jpg").await; // (the folder goes first)
    two.mac.core.shutdown_for(Stopped::Quit).await;
    two.pc.core.shutdown_for(Stopped::Quit).await;
    tokio::time::sleep(1500 * MS).await; // (a program takes a moment to end)
    let as_it_was = copy_of(&two.pc);
    let mut pc = start_in("Desk PC", as_it_was, |c| {
        (two.on_pc)(c);
        c.fault_move_delay = None;
    })
    .await;
    let over = |s: &Snapshot| s.transfer().is_some_and(|t| t.shown.is_none());
    let s = pc.wait_for("it's over", over).await;
    assert_eq!(phase(&s), Some(TransferPhase::Done), "{:?}", view(&s).failure);
    let there = everything(&pc.received());
    for file in ["notes.txt", "Trip/deep/b.jpg", "film.mov"] {
        assert!(there.iter().any(|f| f.ends_with(file) && !f.starts_with('.')), "{file}: {there:?}");
    }
}

#[tokio::test]
async fn when_the_disk_is_full() {
    let mut two = Two::new(By::Receiver, |c| c.fault_write_limit = Some(12 * MB as u64)).await;
    two.send().await;
    two.over(TransferPhase::Failed).await;
    two.nothing_kept().await;
}

#[tokio::test]
async fn when_it_has_waited_for_too_long() {
    let mut two = Two::new(By::Receiver, |c| c.resume_for = 2000 * MS).await;
    two.send().await;
    two.mac.core.shutdown_for(Stopped::Quit).await;
    two.pc.wait_for("given up", |s| phase(s) == Some(TransferPhase::Failed)).await;
    let folder = two.pc.received();
    for _ in 0..60 {
        if everything(&folder) == [BEFORE] {
            break;
        }
        tokio::time::sleep(50 * MS).await;
    }
    assert_eq!(everything(&folder), [BEFORE]);
    assert_eq!(two.pc.core.snapshot().await.unwrap().history_count, 0);
}
