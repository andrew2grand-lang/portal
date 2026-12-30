//! What goes next to a busy device (Mission 05 §1.5): files sent to a device
//! that's busy wait ("Next for Desk PC"), and start by themselves when its
//! transfer ends; with both computers waiting for each other, the one
//! queued earliest goes first. (Files for a device that's being sent to
//! already join that send, if it takes them without asking: `join.rs`.)
//! Cores in one process over loopback.

mod common;

use std::path::{Path, PathBuf};
use std::time::Duration;

use common::{TestNode, pair, start, start_in};
use portal_core::events::{Direction, Snapshot, TransferPhase};
use portal_core::model::Incoming;
use portal_core::node::Config;
use portal_core::transfer::journal::Stopped;

const MB: usize = 1024 * 1024;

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
    if len >= 32 * MB {
        std::thread::sleep(Duration::from_secs(12));
    }
    std::fs::write(path, data).unwrap();
}

fn slow(c: &mut Config) {
    c.fault_rate = Some(16 * MB as u64);
}

fn file(node: &TestNode, name: &str, len: usize, seed: u8) -> PathBuf {
    let p = node.dir.path().join("out").join(name);
    write_file(&p, len, seed);
    p
}

/// Received, by name, in a receive folder.
fn got(received: &Path, name: &str) -> bool {
    received.join(name).is_file()
}

fn done_with(s: &Snapshot, name: &str) -> bool {
    s.transfers.iter().any(|t| t.phase == TransferPhase::Done && t.items.iter().any(|i| i.name == name))
}

async fn always_between(a: &TestNode, b: &TestNode) {
    a.core.set_incoming(&b.id().await, Incoming::Always).await;
    b.core.set_incoming(&a.id().await, Incoming::Always).await;
}

async fn running_to(node: &mut TestNode, peer: &portal_core::model::DeviceId) {
    node.wait_for("running", |s| {
        s.transfers.iter().any(|t| &t.peer_id == peer && t.phase == TransferPhase::Running && t.bytes > 0)
    })
    .await;
}

#[tokio::test]
async fn files_for_a_busy_device_wait_and_start_when_it_is_free() {
    let mut mac = start("MacBook Pro", slow).await;
    let mut pc = start("Desk PC", |_| {}).await;
    pair(&mut mac, &mut pc).await;
    always_between(&mac, &pc).await;
    let (_mac_r, pc_r) = (mac.received(), pc.received());
    let pc_id = pc.id().await;

    let big = file(&mac, "big10g.bin", 32 * MB, 1);
    let small = file(&mac, "notes.txt", 4096, 2);
    mac.core.send(&pc_id, vec![big]).await.unwrap();
    running_to(&mut mac, &pc_id).await;

    // Busy: not refused, but next.
    let r = mac.core.send_many(vec![pc_id.clone()], vec![small]).await;
    assert!(r.iter().all(|(_, r)| r.is_ok()), "{r:?}");
    let s = mac.wait_for("next for the PC", |s| s.next.len() == 1).await;
    assert_eq!(s.next[0].peer_name, "Desk PC");
    assert_eq!(s.next[0].names, vec!["notes.txt"]);
    assert_eq!(s.transfers.iter().filter(|t| t.direction == Direction::Out).count(), 1, "nothing else started");

    let long = Duration::from_secs(60);
    mac.wait_for_within(long, "the next one went too", |s| done_with(s, "notes.txt") && s.next.is_empty()).await;
    pc.wait_for_within(long, "both arrived", |_| got(&pc_r, "notes.txt") && got(&pc_r, "big10g.bin")).await;
}

#[tokio::test]
async fn an_item_waiting_can_be_taken_off() {
    let mut mac = start("MacBook Pro", slow).await;
    let mut pc = start("Desk PC", |_| {}).await;
    pair(&mut mac, &mut pc).await;
    always_between(&mac, &pc).await;
    let (_mac_r, pc_r) = (mac.received(), pc.received());
    let pc_id = pc.id().await;
    let big = file(&mac, "big10g.bin", 32 * MB, 1);
    mac.core.send(&pc_id, vec![big]).await.unwrap();
    running_to(&mut mac, &pc_id).await;
    mac.core.send_many(vec![pc_id.clone()], vec![file(&mac, "a.txt", 10, 3)]).await;
    let s = mac.wait_for("waiting", |s| s.next.len() == 1).await;
    mac.core.unqueue_next(s.next[0].id).await;
    mac.wait_for("gone", |s| s.next.is_empty()).await;
    mac.wait_for_within(Duration::from_secs(60), "big done", |s| done_with(s, "big10g.bin")).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert!(!got(&pc_r, "a.txt"), "taken off, so never sent");
}

/// Mission 11 §13.11: both press Send in the same moment. Each turned the other away as busy, and
/// both sends failed, with nothing under way at all. One of them waits its turn instead.
#[tokio::test]
async fn two_that_press_send_in_the_same_moment_both_get_there() {
    let mut mac = start("MacBook Pro", |_| {}).await;
    let mut pc = start("Desk PC", |_| {}).await;
    pair(&mut mac, &mut pc).await;
    always_between(&mac, &pc).await;
    let (mac_id, pc_id) = (mac.id().await, pc.id().await);
    let (mac_r, pc_r) = (mac.received(), pc.received());
    let over = |s: &Snapshot| s.next.is_empty() && s.transfers.iter().all(|t| t.phase == TransferPhase::Done);
    let long = Duration::from_secs(60);
    for round in 0..8u8 {
        let (ours, theirs) = (format!("from the Mac {round}.txt"), format!("from the PC {round}.txt"));
        let what = match round % 2 {
            0 => file(&mac, &ours, 300_000, round),
            // …or one of them has more to list, so that the other's offer comes in the middle of it
            _ => {
                let folder = mac.dir.path().join("out").join(format!("many {round}"));
                (0..1500).for_each(|i| write_file(&folder.join(format!("{i}.txt")), 40, i as u8));
                write_file(&folder.join(&ours), 300_000, round);
                folder
            }
        };
        let (a, b) = tokio::join!(
            mac.core.send(&pc_id, vec![what]),
            pc.core.send(&mac_id, vec![file(&pc, &theirs, 300_000, round)])
        );
        assert_eq!((a, b), (Ok(()), Ok(())), "round {round}");
        let there = |s: &Snapshot| {
            over(s) && (got(&pc_r, &ours) || got(&pc_r.join(format!("many {round}")), &ours)) && got(&mac_r, &theirs)
        };
        mac.wait_for_within(long, "both are there, as the Mac sees it", there).await;
        pc.wait_for_within(long, "both are there, as the PC sees it", there).await;
    }
}

/// The PC queues first, then the Mac, with their clocks this far ahead. (Each
/// asks its person first, so nothing joins the send that's under way.)
async fn earliest_goes_first(mac_ahead: Duration, pc_ahead: Duration) {
    let ahead = |by: Duration| {
        move |c: &mut Config| {
            slow(c);
            c.fault_clock_ahead = Some(by);
        }
    };
    let mut mac = start("MacBook Pro", ahead(mac_ahead)).await;
    let mut pc = start("Desk PC", ahead(pc_ahead)).await;
    pair(&mut mac, &mut pc).await;
    let (mac_r, pc_r) = (mac.received(), pc.received());
    let (mac_id, pc_id) = (mac.id().await, pc.id().await);
    let asked = |s: &Snapshot| {
        s.transfers.iter().any(|t| t.direction == Direction::In && t.phase == TransferPhase::Offered && !t.accepting)
    };

    mac.core.send(&pc_id, vec![file(&mac, "big10g.bin", 32 * MB, 1)]).await.unwrap();
    pc.wait_for("asked", asked).await;
    pc.accept(false).await;
    running_to(&mut mac, &pc_id).await;
    pc.core.send_many(vec![mac_id.clone()], vec![file(&pc, "from-pc.txt", 5000, 4)]).await;
    pc.wait_for("queued on the PC", |s| s.next.len() == 1).await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    mac.core.send_many(vec![pc_id.clone()], vec![file(&mac, "from-mac.txt", 5000, 5)]).await;
    mac.wait_for("queued on the Mac", |s| s.next.len() == 1).await;

    // When the big one ends, the PC's (queued earlier) goes first: the Mac's
    // is still waiting when the PC's arrives.
    let long = Duration::from_secs(60);
    mac.wait_for_within(long, "the PC's is offered", asked).await;
    assert!(!asked(&pc.core.snapshot().await.unwrap()), "the Mac's (queued later) went first");
    mac.accept(false).await;
    mac.wait_for_within(long, "the PC's arrived", |_| got(&mac_r, "from-pc.txt")).await;
    let order_ok = mac.core.snapshot().await.unwrap().transfers.iter().all(|t| t.phase != TransferPhase::Failed);
    assert!(order_ok, "nothing failed as busy");
    pc.wait_for_within(long, "then the Mac's", asked).await;
    pc.accept(false).await;
    pc.wait_for_within(long, "it arrived", |_| got(&pc_r, "from-mac.txt")).await;
    let logs = [mac.drain_logs(), pc.drain_logs()].concat();
    assert!(!logs.iter().any(|l| l.contains("busy")), "no refusals: {logs:#?}");
}

#[tokio::test]
async fn both_computers_waiting_for_each_other_go_earliest_first() {
    earliest_goes_first(Duration::ZERO, Duration::ZERO).await;
}

/// The two computers of the last test round had clocks 68.7 s apart. Who goes
/// first doesn't depend on that (Mission 11 §2.5), whichever of them decides
/// (the one with the smaller id: random here, so each case runs three times).
///
/// Each pair has a thread of its own: writing its large file blocks it, and on one runtime for all of them four
/// that wrote kept the other two from moving at all (red three times on GitHub's Windows, and a riddle until then).
#[test]
fn who_goes_first_doesnt_depend_on_the_clocks() {
    let apart = Duration::from_millis(68_700);
    let runs = (0..6).map(|n| {
        let (mac, pc) = if n % 2 == 0 { (apart, Duration::ZERO) } else { (Duration::ZERO, apart) };
        std::thread::spawn(move || {
            let own = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
            own.block_on(earliest_goes_first(mac, pc));
        })
    });
    for run in runs.collect::<Vec<_>>() {
        run.join().unwrap();
    }
}

#[tokio::test]
async fn three_computers_each_get_what_waits_for_them() {
    let mut mac = start("MacBook Pro", slow).await;
    let mut pc = start("Desk PC", |_| {}).await;
    let mut air = start("MacBook Air", |_| {}).await;
    pair(&mut mac, &mut pc).await;
    pair(&mut mac, &mut air).await;
    always_between(&mac, &pc).await;
    always_between(&mac, &air).await;
    let (mac_r, pc_r, air_r) = (mac.received(), pc.received(), air.received());
    let (pc_id, air_id, mac_id) = (pc.id().await, air.id().await, mac.id().await);

    // The Mac sends to both at once; both busy.
    mac.core.send_many(vec![pc_id.clone(), air_id.clone()], vec![file(&mac, "big10g.bin", 24 * MB, 1)]).await;
    running_to(&mut mac, &pc_id).await;
    running_to(&mut mac, &air_id).await;
    // More for both, and the Air has something for the Mac too.
    mac.core.send_many(vec![pc_id.clone(), air_id.clone()], vec![file(&mac, "more.txt", 3000, 6)]).await;
    air.core.send_many(vec![mac_id.clone()], vec![file(&air, "from-air.txt", 3000, 7)]).await;
    mac.wait_for("two waiting on the Mac", |s| s.next.len() == 2).await;
    air.wait_for("one waiting on the Air", |s| s.next.len() == 1).await;

    let long = Duration::from_secs(90);
    pc.wait_for_within(long, "the PC got both", |_| got(&pc_r, "big10g.bin") && got(&pc_r, "more.txt")).await;
    air.wait_for_within(long, "the Air got both", |_| got(&air_r, "big10g.bin") && got(&air_r, "more.txt")).await;
    mac.wait_for_within(long, "the Mac got the Air's", |_| got(&mac_r, "from-air.txt")).await;
    mac.wait_for("nothing left waiting", |s| s.next.is_empty()).await;
    air.wait_for("nothing left on the Air", |s| s.next.is_empty()).await;
}

/// However it was closed, what waits goes on by itself (Mission 11 §2.7; it
/// waited for Continue after a quit before that).
#[tokio::test]
async fn what_waits_survives_a_restart_and_goes_on_by_itself() {
    let mut mac = start("MacBook Pro", slow).await;
    let mut pc = start("Desk PC", |_| {}).await;
    pair(&mut mac, &mut pc).await;
    always_between(&mac, &pc).await;
    let (_mac_r, pc_r) = (mac.received(), pc.received());
    let pc_id = pc.id().await;
    mac.core.send(&pc_id, vec![file(&mac, "big10g.bin", 32 * MB, 1)]).await.unwrap();
    running_to(&mut mac, &pc_id).await;
    mac.core.send_many(vec![pc_id.clone()], vec![file(&mac, "next.txt", 2000, 8)]).await;
    mac.wait_for("waiting", |s| s.next.len() == 1).await;

    // Quit: both the transfer and what's next go on once it's open again.
    let (name, port) = (mac.name.clone(), mac.port);
    mac.core.shutdown_for(Stopped::Quit).await;
    let TestNode { dir, .. } = mac;
    let mut mac = start_in(&name, dir, |c| {
        c.port = port;
        slow(c);
    })
    .await;
    let s = mac.wait_for("kept", |s| s.next.len() == 1).await;
    assert_eq!(s.next[0].names, vec!["next.txt"]);
    let long = Duration::from_secs(60);
    pc.wait_for_within(long, "both arrived", |_| got(&pc_r, "big10g.bin") && got(&pc_r, "next.txt")).await;
    mac.wait_for("the Mac knows", |s| done_with(s, "next.txt")).await;

    // And after an update.
    let big2 = file(&mac, "big2.bin", 32 * MB, 9);
    mac.core.send(&pc_id, vec![big2]).await.unwrap();
    running_to(&mut mac, &pc_id).await;
    mac.core.send_many(vec![pc_id.clone()], vec![file(&mac, "after.txt", 2000, 10)]).await;
    mac.wait_for("waiting again", |s| s.next.len() == 1).await;
    let port = mac.port;
    mac.core.shutdown_for(Stopped::Update).await;
    let TestNode { dir, .. } = mac;
    let mac = start_in("MacBook Pro", dir, |c| {
        c.port = port;
        slow(c);
    })
    .await;
    pc.wait_for_within(long, "it went by itself", |_| got(&pc_r, "after.txt")).await;
    drop(mac);
}

/// The Mac with a slow drive: listing files takes this long.
async fn reopen_listing(mac: TestNode, takes: Duration) -> TestNode {
    let TestNode { dir, name, port, .. } = mac;
    start_in(&name, dir, |c| {
        c.port = port;
        slow(c);
        c.fault_plan_delay = Some(takes);
    })
    .await
}

fn listing(s: &Snapshot) -> bool {
    s.transfers.iter().any(|t| t.phase == TransferPhase::Preparing)
}

/// Closed while the files were still being listed: they aren't forgotten.
#[tokio::test]
async fn closed_while_listing_the_files_they_go_once_its_open_again() {
    let mut mac = start("MacBook Pro", |c| c.fault_plan_delay = Some(Duration::from_secs(20))).await;
    let mut pc = start("Desk PC", |_| {}).await;
    pair(&mut mac, &mut pc).await;
    always_between(&mac, &pc).await;
    let pc_r = pc.received();
    mac.core.send(&pc.id().await, vec![file(&mac, "hello.txt", 3000, 8)]).await.unwrap();
    mac.wait_for("listing", listing).await;
    mac.core.shutdown_for(Stopped::Quit).await;
    let mut mac = reopen_listing(mac, Duration::ZERO).await;
    pc.wait_for_within(Duration::from_secs(30), "it arrived", |_| got(&pc_r, "hello.txt")).await;
    mac.wait_for("sent once", |s| s.next.is_empty() && s.transfers.len() == 1 && done_with(s, "hello.txt")).await;
}

/// Something in there may be what brings it down: not a third time by itself.
#[tokio::test]
async fn two_crashes_in_a_row_while_listing_and_the_third_try_is_the_persons() {
    let takes = Duration::from_secs(3);
    let mut mac = start("MacBook Pro", |_| {}).await;
    let mut pc = start("Desk PC", slow).await;
    pair(&mut mac, &mut pc).await;
    always_between(&mac, &pc).await;
    let (pc_id, pc_r) = (pc.id().await, pc.received());
    let mut mac = {
        mac.core.shutdown().await;
        reopen_listing(mac, takes).await
    };
    mac.wait_for("connected", |s| s.peers.iter().any(|p| p.online)).await;
    let mac_id = mac.id().await;
    pc.core.send(&mac_id, vec![file(&pc, "big10g.bin", 32 * MB, 1)]).await.unwrap();
    running_to(&mut pc, &mac_id).await;
    mac.core.send_many(vec![pc_id.clone()], vec![file(&mac, "next.txt", 3000, 9)]).await;
    mac.wait_for("waiting", |s| s.next.len() == 1).await;
    for crashes in 0..2 {
        mac.wait_for_within(Duration::from_secs(30), "listing it", |s| s.next.is_empty() && listing(s)).await;
        // A crash: what's saved stays as it is at this moment. (That it's
        // being listed is there before the first file is looked at.)
        let saved = mac.dir.path().join("next.json");
        let count = format!("\"crashes\":{crashes}");
        let being_listed = |s: &str| s.contains("\"tid\"") && (crashes == 0 || s.contains(&count));
        let asked = std::time::Instant::now();
        let now = loop {
            let now = std::fs::read_to_string(&saved).unwrap();
            if being_listed(&now) {
                break now;
            }
            assert!(asked.elapsed() < takes, "not saved before the listing is over: {now}");
            tokio::time::sleep(Duration::from_millis(10)).await;
        };
        mac.core.shutdown().await;
        std::fs::write(&saved, now).unwrap();
        mac = reopen_listing(mac, takes).await;
    }
    let s = mac.core.snapshot().await.unwrap();
    assert!(s.next.is_empty() && s.transfers.len() == 1, "{:?}", s.transfers);
    let t = &s.transfers[0];
    assert_eq!((t.phase, t.can_send_again), (TransferPhase::Failed, true));
    assert!(t.failure.as_ref().unwrap().contains("closed unexpectedly twice"), "{:?}", t.failure);
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert!(!got(&pc_r, "next.txt"), "it waits for the person");
    // …who sends it again
    mac.core.send_again(t.id).await.unwrap();
    pc.wait_for_within(Duration::from_secs(30), "it arrived", |_| got(&pc_r, "next.txt")).await;
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Ends {
    Cancel,
    Disconnect,
    Remove,
}

/// Cancelled while the files are still being listed: it goes at once, with what waited to go along, and
/// nothing of it is offered later (Mission 11 §13). Disconnect and Remove are the same.
async fn ended_while_listing(how: Ends) {
    let takes = Duration::from_millis(1500);
    let mut mac = start("MacBook Pro", |c| c.fault_plan_delay = Some(takes)).await;
    let mut pc = start("Desk PC", |_| {}).await;
    pair(&mut mac, &mut pc).await;
    always_between(&mac, &pc).await;
    let (pc_id, pc_r) = (pc.id().await, pc.received());
    pc.wait_for("it takes files", |s| s.peers.iter().any(|p| p.incoming == Incoming::Always)).await;
    mac.core.send(&pc_id, vec![file(&mac, "first.txt", 3000, 8)]).await.unwrap();
    mac.wait_for("listing", listing).await;
    mac.core.send_many(vec![pc_id.clone()], vec![file(&mac, "second.txt", 3000, 9)]).await;
    mac.wait_for("waiting", |s| s.next.len() == 1).await;
    match how {
        Ends::Cancel => mac.cancel().await,
        Ends::Disconnect => mac.core.set_connected(&pc_id, false).await,
        Ends::Remove => mac.core.remove_peer(&pc_id).await,
    }
    let s = mac.core.snapshot().await.unwrap();
    assert!(s.transfers.is_empty() && s.next.is_empty(), "{how:?}: it goes at once: {:?} {:?}", s.transfers, s.next);
    if how == Ends::Disconnect {
        mac.core.set_connected(&pc_id, true).await;
    }
    // Long after the listing, and once more after a start
    tokio::time::sleep(takes * 2).await;
    for again in [true, false] {
        let s = mac.core.snapshot().await.unwrap();
        assert!(s.transfers.is_empty() && s.next.is_empty(), "{how:?}: {:?} {:?}", s.transfers, s.next);
        assert!(pc.core.snapshot().await.unwrap().transfers.is_empty(), "{how:?}: it was offered");
        assert!(!got(&pc_r, "first.txt") && !got(&pc_r, "second.txt"), "{how:?}: it was sent");
        if again {
            mac.core.shutdown_for(Stopped::Quit).await;
            mac = reopen_listing(mac, Duration::ZERO).await;
            tokio::time::sleep(takes).await;
        }
    }
}

#[tokio::test]
async fn cancelled_while_its_being_listed_nothing_is_offered_later() {
    tokio::join!(
        ended_while_listing(Ends::Cancel),
        ended_while_listing(Ends::Disconnect),
        ended_while_listing(Ends::Remove)
    );
}
