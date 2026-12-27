//! Ithmo closing in the middle of a transfer (Mission 11 §2.7, which replaces
//! Mission 05 §1.4's "stopped partway: Continue or Cancel"): quit, crashed,
//! "End task" or a restart of the computer, on either side. It goes on by
//! itself once Ithmo is open again; only a person's pause waits for a person.
//!
//! It asks in two cases: what's left to send is gone (or changed), and Ithmo
//! closed unexpectedly twice in a row at the same place.

mod common;

use common::Transfers;

use std::path::{Path, PathBuf};
use std::time::Duration;

use common::{TestNode, pair, start, start_in};
use portal_core::events::{Asks, Snapshot, TransferPhase, TransferView};
use portal_core::node::Config;
use portal_core::transfer::journal::Stopped;
use portal_core::transfer::shown::Shown;

const MB: usize = 1024 * 1024;

fn phase(s: &Snapshot) -> Option<TransferPhase> {
    s.transfer().map(|t| t.phase)
}

fn view(s: &Snapshot) -> TransferView {
    s.transfer().cloned().expect("a transfer")
}

fn asks(s: &Snapshot) -> Option<Asks> {
    s.transfer().and_then(|t| t.asks.clone())
}

fn write_file(path: &Path, len: usize, seed: u8) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut data = vec![0u8; len];
    let mut x = seed as u32 | 1;
    for b in data.iter_mut() {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        *b = x as u8;
    }
    std::fs::write(path, data).unwrap();
}

fn slow(c: &mut Config) {
    c.fault_rate = Some(8 * MB as u64);
}

async fn pair_up() -> (TestNode, TestNode) {
    pair_with(slow, |_| {}).await
}

/// A pair where neither says goodbye when it stops, as in a crash.
async fn pair_that_crashes() -> (TestNode, TestNode) {
    pair_with(slow_and_gone, gone).await
}

fn gone(c: &mut Config) {
    c.fault_no_goodbye = true;
}

fn slow_and_gone(c: &mut Config) {
    slow(c);
    gone(c);
}

async fn pair_with(on_mac: impl FnOnce(&mut Config), on_pc: impl FnOnce(&mut Config)) -> (TestNode, TestNode) {
    let mut mac = start("MacBook Pro", on_mac).await;
    let mut pc = start("Desk PC", on_pc).await;
    pair(&mut mac, &mut pc).await;
    (mac, pc)
}

/// The Mac sends these to the PC; returns once 6 MB are there.
async fn start_sending_all(mac: &mut TestNode, pc: &mut TestNode, files: Vec<PathBuf>) {
    mac.core.send(&pc.id().await, files).await.unwrap();
    pc.wait_for("offer", |s| phase(s) == Some(TransferPhase::Offered)).await;
    pc.accept(false).await;
    arrived(pc, 6).await;
}

/// The Mac sends 24 MB to the PC; returns once 6 MB are there.
async fn start_sending(mac: &mut TestNode, pc: &mut TestNode) -> PathBuf {
    start_sending_of(mac, pc, 24).await
}

async fn start_sending_of(mac: &mut TestNode, pc: &mut TestNode, mb: usize) -> PathBuf {
    let src = mac.dir.path().join("out/big10g.bin");
    write_file(&src, mb * MB, 7);
    start_sending_all(mac, pc, vec![src.clone()]).await;
    src
}

async fn arrived(pc: &mut TestNode, mb: usize) {
    pc.wait_for("bytes moving", |s| s.transfer().is_some_and(|t| t.bytes >= (mb * MB) as u64)).await;
}

/// This one, open again, goes on: a run of its own has moved something. (Not
/// so many MB in all, nor more than before on the other side: on a busy
/// computer those may still be from the last run, and this one hasn't begun.)
async fn goes_on(node: &mut TestNode) {
    let runs = |s: &Snapshot| phase(s) == Some(TransferPhase::Running);
    let had = view(&node.wait_for("it runs", runs).await).bytes;
    node.wait_for("it goes on", |s| runs(s) && view(s).bytes >= had + MB as u64).await;
}

async fn reopen(node: TestNode, tweak: impl FnOnce(&mut Config)) -> TestNode {
    let TestNode { dir, name, port, .. } = node;
    start_in(&name, dir, |c| {
        c.port = port;
        tweak(c);
    })
    .await
}

async fn stop(node: TestNode, why: Stopped, tweak: impl FnOnce(&mut Config)) -> TestNode {
    node.core.shutdown_for(why).await;
    reopen(node, tweak).await
}

/// A crash: what's saved stays as it was mid-run, and it says no goodbye.
async fn crash(node: TestNode, tweak: impl FnOnce(&mut Config)) -> TestNode {
    let node = crashed(node).await;
    reopen(node, tweak).await
}

/// The first half of it: Ithmo isn't open.
async fn crashed(node: TestNode) -> TestNode {
    let dir = node.dir.path().join("transfers");
    let saved: Vec<(PathBuf, Vec<u8>)> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        // (one that's being written has a name of its own until it's whole, and may be gone by now)
        .filter_map(|p| Some((p.clone(), std::fs::read(p).ok()?)))
        .collect();
    assert!(!saved.is_empty(), "a saved state");
    node.core.shutdown().await;
    for (path, bytes) in saved {
        std::fs::write(path, bytes).unwrap();
    }
    node
}

async fn both_done(a: &mut TestNode, b: &mut TestNode) {
    let long = Duration::from_secs(60);
    let finished = |s: &Snapshot| matches!(phase(s), Some(TransferPhase::Done | TransferPhase::Failed));
    let sa = a.wait_for_within(long, "done", finished).await;
    let sb = b.wait_for_within(long, "done", finished).await;
    assert_eq!(phase(&sa), Some(TransferPhase::Done), "{:?}", view(&sa).failure);
    assert_eq!(phase(&sb), Some(TransferPhase::Done), "{:?}", view(&sb).failure);
}

/// Both finish without anybody pressing anything, nothing is asked meanwhile,
/// what was there isn't sent again, and the file is right.
async fn finishes_by_itself(mac: &mut TestNode, pc: &mut TestNode, src: &Path) {
    let quiet = std::cell::Cell::new(true);
    let finished = |s: &Snapshot| {
        quiet.set(quiet.get() && asks(s).is_none());
        matches!(phase(s), Some(TransferPhase::Done | TransferPhase::Failed))
    };
    let got = pc.wait_for_within(Duration::from_secs(25), "done", finished).await;
    assert_eq!(phase(&got), Some(TransferPhase::Done), "{:?}", view(&got).failure);
    let sent = mac.wait_for_within(Duration::from_secs(10), "sent", finished).await;
    assert_eq!(phase(&sent), Some(TransferPhase::Done), "{:?}", view(&sent).failure);
    assert!(quiet.get(), "nobody was asked anything");
    let kept = view(&sent).result.expect("a result").kept_bytes;
    assert!(kept >= 5 * MB as u64, "what was there stayed: only {kept} bytes did");
    let name = src.file_name().unwrap();
    assert!(std::fs::read(pc.received().join(name)).unwrap() == std::fs::read(src).unwrap(), "the file isn't right");
}

/// Nothing moves for 3 s: it waits for the person at `asking`, and the other
/// computer says that it waits for that one.
async fn asks_and_waits(asking: &mut TestNode, waiting: &mut TestNode, why: &Asks) {
    let a = asking.wait_for("asks", |s| asks(s).is_some()).await;
    assert_eq!(asks(&a).as_ref(), Some(why));
    assert_eq!(view(&a).shown, Some(Shown::Asks));
    let w = waiting.wait_for("waits for that computer", |s| view(s).shown == Some(Shown::Waiting)).await;
    let before = view(&w).bytes;
    tokio::time::sleep(Duration::from_secs(3)).await;
    let w = waiting.core.snapshot().await.unwrap();
    assert_eq!(view(&w).bytes, before, "nothing goes on by itself");
    assert_eq!(asks(&asking.core.snapshot().await.unwrap()).as_ref(), Some(why));
}

#[tokio::test]
async fn quitting_the_sender_carries_on_by_itself() {
    let (mut mac, mut pc) = pair_up().await;
    let src = start_sending(&mut mac, &mut pc).await;
    let s = mac.wait_for("5 MB confirmed", |s| view(s).bytes >= 5 * MB as u64).await;
    let before = view(&s).bytes;
    mac.core.shutdown_for(Stopped::Quit).await;
    pc.wait_for("knows Ithmo was closed there", |s| view(s).shown == Some(Shown::Closed)).await;
    let mut mac = reopen(mac, slow).await;
    let s = mac.core.snapshot().await.unwrap();
    assert!(view(&s).bytes >= before, "it knows how far it got: {} of {before}", view(&s).bytes);
    finishes_by_itself(&mut mac, &mut pc, &src).await;
}

#[tokio::test]
async fn quitting_the_receiver_carries_on_by_itself() {
    let (mut mac, mut pc) = pair_up().await;
    let src = start_sending(&mut mac, &mut pc).await;
    let mut pc = stop(pc, Stopped::Quit, |_| {}).await;
    finishes_by_itself(&mut mac, &mut pc, &src).await;
}

/// Everything the core saves takes this long, as while a big file comes in.
fn busy_drive(c: &mut Config) {
    c.fault_slow_saves = Some(Duration::from_millis(700));
}

/// On the drive, of its only transfer: when it last began to run, and since
/// when it's paused.
fn saved_run(node: &TestNode) -> (serde_json::Value, serde_json::Value) {
    let dir = node.dir.path().join("transfers");
    let file =
        std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).find(|p| p.extension().is_some_and(|x| x == "json"));
    let saved: serde_json::Value = serde_json::from_slice(&std::fs::read(file.unwrap()).unwrap()).unwrap();
    (saved["began"].clone(), saved["paused_at"].clone())
}

/// Until the sender's note of how far it got (`Journal::note_place`) says so many MB.
async fn noted(node: &TestNode, mb: usize) {
    let dir = node.dir.path().join("transfers");
    let place = || {
        let mut files = std::fs::read_dir(&dir).unwrap().filter_map(|e| Some(e.ok()?.path()));
        let file = files.find(|p| p.extension().is_some_and(|x| x == "place"))?;
        std::fs::read_to_string(file).ok()?.trim().parse::<usize>().ok()
    };
    let began = std::time::Instant::now();
    while place().is_none_or(|bytes| bytes < mb * MB) {
        assert!(began.elapsed() < Duration::from_secs(5), "{}: no place noted: {:?}", node.name, place());
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// Nothing waits for the drive while it runs, but a quit does: what had
/// arrived stays arrived, and that it was a quit is known too.
#[tokio::test]
async fn quitting_while_the_drive_is_busy_keeps_the_place() {
    let (mut mac, mut pc) = pair_with(slow, busy_drive).await;
    let src = start_sending(&mut mac, &mut pc).await;
    let before = view(&pc.core.snapshot().await.unwrap()).bytes;
    pc.core.shutdown_for(Stopped::Quit).await;
    assert!(!saved_run(&pc).1.is_null(), "saved as paused, not as something that broke off");
    let mut pc = reopen(pc, |_| {}).await;
    let s = pc.core.snapshot().await.unwrap();
    assert!(view(&s).bytes >= before, "it knows how far it got: {} of {before}", view(&s).bytes);
    finishes_by_itself(&mut mac, &mut pc, &src).await;
}

/// That it runs again after a launch, and from where, is on the drive before
/// it does anything: what brings Ithmo down in its first moment would
/// otherwise do so at every launch, unnoticed.
#[tokio::test]
async fn a_run_after_a_launch_is_written_down_before_it_begins() {
    let (mut mac, mut pc) = pair_up().await;
    let src = start_sending(&mut mac, &mut pc).await;
    let slow_and_busy = |c: &mut Config| {
        slow(c);
        busy_drive(c);
    };
    let mut mac = stop(mac, Stopped::Quit, slow_and_busy).await;
    let mut pc = stop(pc, Stopped::Quit, slow_and_busy).await;
    assert!(saved_run(&mac).0.is_null() || !saved_run(&mac).1.is_null(), "it's saved as paused");
    let had = view(&pc.core.snapshot().await.unwrap()).bytes;
    pc.wait_for("the first new byte", |s| s.transfer().is_some_and(|t| t.bytes > had)).await;
    for node in [&mac, &pc] {
        let (began, paused) = saved_run(node);
        assert!(!began.is_null() && paused.is_null(), "{}: it runs and nothing says so: {began} {paused}", node.name);
    }
    finishes_by_itself(&mut mac, &mut pc, &src).await;
}

#[tokio::test]
async fn cancelling_right_after_a_drop_on_a_busy_drive_leaves_nothing() {
    let (mut mac, mut pc) = pair_with(slow_and_gone, |c| {
        gone(c);
        busy_drive(c);
    })
    .await;
    start_sending(&mut mac, &mut pc).await;
    let id = view(&pc.core.snapshot().await.unwrap()).id;
    mac.core.shutdown().await;
    pc.wait_for("paused", |s| phase(s) == Some(TransferPhase::Paused)).await;
    let asked = std::time::Instant::now();
    pc.core.cancel(id).await;
    pc.core.snapshot().await.unwrap();
    assert!(asked.elapsed() < Duration::from_millis(200), "the core stood still for {:?}", asked.elapsed());
    // (what's being saved is waited for first, and the note that it's cancelled: 1.4 s of this drive's own)
    common::assert_nothing_partial_within(&pc.received(), Duration::from_secs(10)).await;
    println!("nothing left after {:?}", asked.elapsed());
}

#[tokio::test]
async fn a_crash_of_the_sender_carries_on_too_and_it_knows_how_far_it_got() {
    let (mut mac, mut pc) = pair_that_crashes().await;
    // (six seconds of it: its place is noted every two, on the core's own beat)
    let src = start_sending_of(&mut mac, &mut pc, 48).await;
    noted(&mac, 2).await;
    pc.core.shutdown().await;
    let mut mac = crash(mac, slow).await;
    // The other computer isn't even there yet
    let s = mac.core.snapshot().await.unwrap();
    let (bytes, known) = (view(&s).bytes, view(&s).percent_known);
    assert!(bytes >= 2 * MB as u64 && known, "it knows how far it got: {bytes}");
    assert_eq!(view(&s).shown, Some(Shown::Reconnecting), "from the first moment");
    let mut pc = reopen(pc, |_| {}).await;
    finishes_by_itself(&mut mac, &mut pc, &src).await;
}

#[tokio::test]
async fn a_crash_of_the_receiver_carries_on_too() {
    let (mut mac, mut pc) = pair_that_crashes().await;
    let src = start_sending(&mut mac, &mut pc).await;
    arrived(&mut pc, 16).await; // (its place is saved every second)
    let mut pc = crash(pc, |_| {}).await;
    finishes_by_itself(&mut mac, &mut pc, &src).await;
}

#[tokio::test]
async fn both_closed_as_in_a_power_cut() {
    let (mut mac, mut pc) = pair_that_crashes().await;
    let src = start_sending(&mut mac, &mut pc).await;
    arrived(&mut pc, 16).await;
    let (mac, pc) = (crashed(mac).await, crashed(pc).await);
    let mut pc = reopen(pc, |_| {}).await;
    let mut mac = reopen(mac, slow).await;
    finishes_by_itself(&mut mac, &mut pc, &src).await;
}

#[tokio::test]
async fn restarting_to_update_carries_on_by_itself() {
    let (mut mac, mut pc) = pair_up().await;
    let src = start_sending(&mut mac, &mut pc).await;
    let mut mac = stop(mac, Stopped::Update, slow).await;
    let mut pc = stop(pc, Stopped::Update, |_| {}).await;
    finishes_by_itself(&mut mac, &mut pc, &src).await;
}

#[tokio::test]
async fn the_sender_closed_unexpectedly_twice_at_the_same_place_asks_before_a_third_try() {
    let (mut mac, mut pc) = pair_that_crashes().await;
    // (all of it is less than what counts as the same place)
    let src = start_sending_of(&mut mac, &mut pc, 48).await;
    let mut mac = crash(mac, slow_and_gone).await;
    goes_on(&mut mac).await;
    mac = crash(mac, slow_and_gone).await;
    asks_and_waits(&mut mac, &mut pc, &Asks::Twice).await;
    // It stays that way through a quit
    mac = stop(mac, Stopped::Quit, slow_and_gone).await;
    asks_and_waits(&mut mac, &mut pc, &Asks::Twice).await;
    let tid = mac.tid_where("asks", |t| t.asks.is_some()).await;
    mac.core.continue_transfer(tid).await.unwrap();
    // The person's Resume counts as a new start: the next crash is the first
    goes_on(&mut mac).await;
    mac = crash(mac, slow_and_gone).await;
    finishes_by_itself(&mut mac, &mut pc, &src).await;
}

#[tokio::test]
async fn the_receiver_closed_unexpectedly_twice_at_the_same_place_asks_before_a_third_try() {
    let (mut mac, mut pc) = pair_that_crashes().await;
    let src = start_sending_of(&mut mac, &mut pc, 48).await;
    arrived(&mut pc, 16).await; // (its place is saved every second)
    let mut pc = crash(pc, gone).await;
    goes_on(&mut pc).await;
    pc = crash(pc, gone).await;
    asks_and_waits(&mut pc, &mut mac, &Asks::Twice).await;
    let tid = pc.tid_where("asks", |t| t.asks.is_some()).await;
    pc.core.continue_transfer(tid).await.unwrap();
    goes_on(&mut pc).await;
    pc = crash(pc, gone).await;
    finishes_by_itself(&mut mac, &mut pc, &src).await;
}

#[tokio::test]
async fn a_clean_stop_in_between_is_no_second_crash() {
    let (mut mac, mut pc) = pair_that_crashes().await;
    let src = start_sending_of(&mut mac, &mut pc, 48).await;
    let mut mac = crash(mac, slow_and_gone).await;
    goes_on(&mut mac).await;
    mac = stop(mac, Stopped::Quit, slow_and_gone).await;
    goes_on(&mut mac).await;
    mac = crash(mac, slow_and_gone).await;
    finishes_by_itself(&mut mac, &mut pc, &src).await;
}

#[tokio::test]
async fn a_source_that_is_gone_asks_by_name_and_goes_on_by_itself_once_its_back() {
    let (mut mac, mut pc) = pair_up().await;
    let src = start_sending(&mut mac, &mut pc).await;
    let away = src.with_extension("elsewhere");
    mac.core.shutdown().await;
    std::fs::rename(&src, &away).unwrap();
    let mut mac = reopen(mac, slow).await;
    let gone = Asks::Gone { name: "big10g.bin".into(), more: 0 };
    asks_and_waits(&mut mac, &mut pc, &gone).await;
    // "Send again" while it still isn't there: it says so, and nothing is lost
    let tid = mac.tid_where("asks", |t| t.asks.is_some()).await;
    let said = mac.core.continue_transfer(tid).await.unwrap_err();
    assert!(said.contains("big10g.bin"), "{said}");
    asks_and_waits(&mut mac, &mut pc, &gone).await;
    // The drive is plugged in again, say
    std::fs::rename(&away, &src).unwrap();
    let finished = |s: &Snapshot| phase(s) == Some(TransferPhase::Done);
    pc.wait_for_within(Duration::from_secs(25), "done", finished).await;
    assert!(std::fs::read(pc.received().join("big10g.bin")).unwrap() == std::fs::read(&src).unwrap());
}

#[tokio::test]
async fn a_source_that_changed_asks_by_name_and_send_again_sends_it_as_it_is_now() {
    let (mut mac, mut pc) = pair_up().await;
    let src = start_sending(&mut mac, &mut pc).await;
    mac.core.shutdown().await;
    write_file(&src, 20 * MB, 99);
    let mut mac = reopen(mac, slow).await;
    asks_and_waits(&mut mac, &mut pc, &Asks::Changed { name: "big10g.bin".into() }).await;
    let tid = mac.tid_where("asks", |t| t.asks.is_some()).await;
    mac.core.continue_transfer(tid).await.unwrap();
    both_done(&mut mac, &mut pc).await;
    assert!(std::fs::read(pc.received().join("big10g.bin")).unwrap() == std::fs::read(&src).unwrap());
}

#[tokio::test]
async fn one_of_several_that_is_gone_is_left_out_by_name_and_the_rest_goes_on() {
    let (mut mac, mut pc) = pair_up().await;
    let out = mac.dir.path().join("out");
    let files: Vec<PathBuf> = ["one.bin", "two.bin", "three.bin"].iter().map(|n| out.join(n)).collect();
    for (i, f) in files.iter().enumerate() {
        write_file(f, 12 * MB, i as u8 + 1);
    }
    start_sending_all(&mut mac, &mut pc, files.clone()).await;
    mac.core.shutdown().await;
    std::fs::rename(&files[0], out.join("elsewhere")).unwrap(); // the one it was in the middle of
    let mut mac = reopen(mac, slow).await;
    both_done(&mut mac, &mut pc).await;
    // (Mission 12 §37: "Sent 2 of 3", with the one that's missing named)
    let missed = view(&mac.core.snapshot().await.unwrap()).missed.unwrap();
    assert_eq!((missed.files, missed.of, &*missed.items[0].path), (1, 3, "one.bin"));
    assert!(!pc.received().join("one.bin").exists(), "no half a file");
    for (n, f) in [("two.bin", &files[1]), ("three.bin", &files[2])] {
        assert!(std::fs::read(pc.received().join(n)).unwrap() == std::fs::read(f).unwrap(), "{n}");
    }
    common::assert_tidied_up(&pc.received()).await;
}

#[tokio::test]
async fn a_network_drop_never_asks() {
    let mut mac = start("MacBook Pro", |c| {
        slow(c);
        c.fault_cut_at = Some(8 * MB as u64);
    })
    .await;
    let mut pc = start("Desk PC", |_| {}).await;
    pair(&mut mac, &mut pc).await;
    let src = start_sending(&mut mac, &mut pc).await;
    finishes_by_itself(&mut mac, &mut pc, &src).await;
    assert!(pc.core.link_stats().await.outages.values().sum::<u64>() > 0, "it did drop");
}

/// Cancel where it asks, and where it waits: nothing is left on either.
#[tokio::test]
async fn cancel_while_it_asks_cleans_up_both() {
    for on_the_asking_side in [true, false] {
        let (mut mac, mut pc) = pair_up().await;
        let src = start_sending(&mut mac, &mut pc).await;
        mac.core.shutdown().await;
        std::fs::remove_file(&src).unwrap();
        let mut mac = reopen(mac, slow).await;
        asks_and_waits(&mut mac, &mut pc, &Asks::Gone { name: "big10g.bin".into(), more: 0 }).await;
        if on_the_asking_side {
            mac.cancel().await
        } else {
            pc.cancel().await
        };
        let ended = |s: &Snapshot| matches!(phase(s), Some(TransferPhase::Cancelled | TransferPhase::Failed));
        mac.wait_for("ended on the sender", ended).await;
        pc.wait_for("ended on the receiver", ended).await;
        common::assert_nothing_partial(&pc.received()).await;
        assert!(asks(&mac.core.snapshot().await.unwrap()).is_none());
    }
}

/// Files nobody has said yes to yet are offered again once Ithmo is open. The
/// other side may have said yes meanwhile, or says it then; it's one question.
#[tokio::test]
async fn an_offer_nobody_has_answered_is_made_again() {
    for while_closed in [true, false] {
        let (mac, mut pc) = pair_up().await;
        let src = mac.dir.path().join("out/hello.bin");
        write_file(&src, 3 * MB, 5);
        mac.core.send(&pc.id().await, vec![src.clone()]).await.unwrap();
        pc.wait_for("offer", |s| phase(s) == Some(TransferPhase::Offered)).await;
        let asked = view(&pc.core.snapshot().await.unwrap()).id;
        mac.core.shutdown_for(Stopped::Quit).await;
        pc.wait_for("closed there", |s| s.peers.iter().all(|p| !p.online)).await;
        if while_closed {
            pc.accept(false).await;
            pc.wait_for("waits for it", |s| view(s).shown == Some(Shown::Closed)).await;
        }
        let mut mac = reopen(mac, slow).await;
        if !while_closed {
            pc.wait_for("back", |s| s.peers.iter().any(|p| p.online)).await;
            tokio::time::sleep(Duration::from_secs(4)).await; // (withdrawn ones are gone by then)
            let s = pc.core.snapshot().await.unwrap();
            assert_eq!((phase(&s), view(&s).id), (Some(TransferPhase::Offered), asked), "the same question");
            pc.accept(false).await;
        }
        both_done(&mut mac, &mut pc).await;
        assert!(std::fs::read(pc.received().join("hello.bin")).unwrap() == std::fs::read(&src).unwrap());
        assert_eq!(mac.core.snapshot().await.unwrap().transfers.len(), 1, "once");
        common::assert_tidied_up(&pc.received()).await;
    }
}

/// An offer whose files are gone when it's answered doesn't end as "Done"
/// with nothing in it: it asks, by name, like one that was under way.
#[tokio::test]
async fn an_offer_whose_file_is_gone_by_the_time_its_accepted_asks() {
    let (mut mac, mut pc) = pair_up().await;
    let src = mac.dir.path().join("out/hello.bin");
    write_file(&src, 3 * MB, 5);
    mac.core.send(&pc.id().await, vec![src.clone()]).await.unwrap();
    pc.wait_for("offer", |s| phase(s) == Some(TransferPhase::Offered)).await;
    let away = src.with_extension("elsewhere");
    std::fs::rename(&src, &away).unwrap();
    pc.accept(false).await;
    asks_and_waits(&mut mac, &mut pc, &Asks::Gone { name: "hello.bin".into(), more: 0 }).await;
    std::fs::rename(&away, &src).unwrap();
    both_done(&mut mac, &mut pc).await;
    assert!(std::fs::read(pc.received().join("hello.bin")).unwrap() == std::fs::read(&src).unwrap());
}

/// Nothing stays open with a computer that isn't paired any more, on either
/// side: not a question, not an offer.
#[tokio::test]
async fn removing_a_computer_ends_what_was_offered() {
    for by_the_sender in [true, false] {
        let (mut mac, mut pc) = pair_up().await;
        let src = mac.dir.path().join("out/hello.bin");
        write_file(&src, 3 * MB, 5);
        let (mac_id, pc_id) = (mac.id().await, pc.id().await);
        mac.core.send(&pc_id, vec![src]).await.unwrap();
        pc.wait_for("offer", |s| phase(s) == Some(TransferPhase::Offered)).await;
        if by_the_sender {
            mac.core.remove_peer(&pc_id).await
        } else {
            pc.core.remove_peer(&mac_id).await
        };
        let over =
            |s: &Snapshot| phase(s).is_none_or(|p| !matches!(p, TransferPhase::Offered | TransferPhase::Preparing));
        mac.wait_for("no offer", over).await;
        pc.wait_for("no question", over).await;
        let saved = std::fs::read_dir(mac.dir.path().join("transfers")).unwrap().count();
        let mac = stop(mac, Stopped::Quit, slow).await;
        assert!(phase(&mac.core.snapshot().await.unwrap()).is_none(), "{saved} saved");
    }
}
