//! Liveness (Mission 05 §1.2, Mission 11 §2.8): a computer that really
//! disappears is shown as Reconnecting on the other within about 3 s, and a
//! slow link or a long re-check after a restart never is. Two cores on one
//! machine with a relay between
//! them that can freeze traffic without closing anything (a dead Wi-Fi link,
//! as TCP sees it), or hold it to a slow rate.
//!
//! The spec asks for 20 out of 20 of each. CI runs each once per OS (the
//! cut test does `ROUNDS` drops in one run); `LIVENESS_ROUNDS=20` and a
//! shell loop do the 20 here (PROGRESS has the counts).
mod common;

use std::cell::Cell;
use std::path::Path;
use std::time::{Duration, Instant};

use common::relay::{Relay, Shape};
use common::{TestNode, Transfers, free_tcp_port, pair_via, set_known_addrs, start, start_in};
use portal_core::Config;
use portal_core::events::{Snapshot, TransferPhase};
use portal_core::transfer::shown::Shown;

fn phase(s: &Snapshot) -> Option<TransferPhase> {
    s.transfer().map(|t| t.phase)
}

/// The window says it isn't connected.
fn away(s: &Snapshot) -> bool {
    s.transfer().and_then(|t| t.shown).is_some_and(|s| s.away())
}

fn running(s: &Snapshot) -> bool {
    phase(s) == Some(TransferPhase::Running) && s.transfer().and_then(|t| t.shown) == Some(Shown::Moving)
}

fn finished(s: &Snapshot) -> bool {
    matches!(phase(s), Some(TransferPhase::Done | TransferPhase::Failed))
}

fn write_file(path: &Path, len: usize, seed: u8) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut x = seed as u32 | 1;
    let data: Vec<u8> = (0..len)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x as u8
        })
        .collect();
    std::fs::write(path, data).unwrap();
}

/// The PC never listens, so every link is the PC dialing the Mac through
/// the relay (the Mac knows the PC's own address from pairing and would
/// otherwise reconnect around the relay).
fn pc_only_dials(c: &mut Config) {
    c.port = free_tcp_port();
    c.fault_listen_after = Some(Duration::from_secs(3600));
}

/// Starts the PC, pairs it with the Mac through the relay, then leaves it
/// knowing only the relay's address for the Mac (pairing also stores the
/// Mac's own address, which on one machine is reachable around the relay).
async fn pc_through(mac: &mut TestNode, relay: &Relay, tweak: impl Fn(&mut Config)) -> TestNode {
    let mut pc = start("Desk PC", &tweak).await;
    pair_via(mac, &mut pc, &relay.addr.to_string()).await;
    pc.core.shutdown().await;
    set_known_addrs(pc.dir.path(), &[relay.addr.to_string()]);
    let mut pc = start_in("Desk PC", pc.dir, &tweak).await;
    pc.wait_for("back through the relay", common::paired_online).await;
    pc
}

fn rounds() -> usize {
    std::env::var("LIVENESS_ROUNDS").ok().and_then(|v| v.parse().ok()).unwrap_or(5)
}

/// The most either side may take to say so after the other vanished.
fn said_within() -> Duration {
    common::within(Duration::from_secs(3))
}

#[tokio::test]
async fn a_computer_that_vanishes_shows_reconnecting_on_the_other_within_3_seconds() {
    let mut mac = start("MacBook Pro", |_| {}).await;
    // 2 MB/s: slow enough that the transfer outlasts every round.
    let relay = Relay::start(mac.addr().parse().unwrap(), Shape { delay: Duration::ZERO, rate: 2_000_000 }).await;
    let pc = pc_through(&mut mac, &relay, pc_only_dials).await;

    let file = pc.dir.path().join("src/big10g.bin");
    // Each round moves about 10 MB at 2 MB/s before the cut (see the wait below).
    let len = (rounds() + 8) * 12 * 1024 * 1024;
    write_file(&file, len, 5);
    pc.core.send(&mac.id().await, vec![file.clone()]).await.unwrap();
    mac.wait_for("offer", |s| phase(s) == Some(TransferPhase::Offered)).await;
    mac.accept(false).await;

    let mut worst = (Duration::ZERO, Duration::ZERO);
    for round in 1..=rounds() {
        // Moving, and a little further than last time.
        let before = mac.wait_for_within(Duration::from_secs(20), "running", running).await.transfer().unwrap().bytes;
        mac.wait_for_within(Duration::from_secs(20), "moving", |s| {
            running(s) && s.transfer().is_some_and(|t| t.bytes > before + 256 * 1024)
        })
        .await;

        // (a state stays on screen for a second and a half at least)
        tokio::time::sleep(Duration::from_secs(2)).await;
        relay.drop_out();
        let cut = Instant::now();
        // Neither process closed anything: each must notice the silence.
        let (mut r, mut s) = (None, None);
        while r.is_none() || s.is_none() {
            if r.is_none() && away(&mac.core.snapshot().await.unwrap()) {
                r = Some(cut.elapsed());
            }
            if s.is_none() && away(&pc.core.snapshot().await.unwrap()) {
                s = Some(cut.elapsed());
            }
            assert!(cut.elapsed() < Duration::from_secs(20), "round {round}: nothing said after 20 s");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        let (r, s) = (r.unwrap(), s.unwrap());
        eprintln!("round {round}: the receiver said so after {r:?}, the sender after {s:?}");
        worst = (worst.0.max(r), worst.1.max(s));
        assert!(r <= said_within(), "round {round}: the receiver took {r:?} to say so");
        assert!(s <= said_within(), "round {round}: the sender took {s:?} to say so");

        relay.come_back();
    }
    eprintln!("worst of {} rounds: receiver {:?}, sender {:?}", rounds(), worst.0, worst.1);
}

#[tokio::test]
async fn a_link_held_to_300_kb_per_s_never_pauses() {
    // A 1 MiB frame takes about 3.5 s to cross at this rate: longer than the
    // silence that counts as gone, so only "any bytes count" keeps it alive.
    let mut mac = start("MacBook Pro", |_| {}).await;
    let relay =
        Relay::start(mac.addr().parse().unwrap(), Shape { delay: Duration::from_millis(15), rate: 300_000 }).await;
    let mut pc = pc_through(&mut mac, &relay, pc_only_dials).await;

    let file = pc.dir.path().join("src/slow.bin");
    let len = 6 * 1024 * 1024;
    write_file(&file, len, 11);
    pc.core.send(&mac.id().await, vec![file.clone()]).await.unwrap();
    mac.wait_for("offer", |s| phase(s) == Some(TransferPhase::Offered)).await;
    mac.accept(false).await;

    let (mac_away, pc_away) = (Cell::new(false), Cell::new(false));
    let m = mac
        .wait_for_within(Duration::from_secs(60), "receiver done", |s| {
            mac_away.set(mac_away.get() || away(s));
            finished(s)
        })
        .await;
    let p = pc
        .wait_for_within(Duration::from_secs(10), "sender done", |s| {
            pc_away.set(pc_away.get() || away(s));
            finished(s)
        })
        .await;
    assert_eq!(phase(&m), Some(TransferPhase::Done), "{:?}", m.transfer().and_then(|t| t.failure.clone()));
    assert_eq!(phase(&p), Some(TransferPhase::Done));
    let logs = [mac.drain_logs(), pc.drain_logs()].concat();
    let pauses: Vec<_> = logs.iter().filter(|l| l.contains("Lost the connection")).collect();
    assert!(!mac_away.get() && !pc_away.get() && pauses.is_empty(), "paused on a slow link: {pauses:?}");
    assert_eq!(std::fs::read(mac.received().join("slow.bin")).unwrap(), std::fs::read(&file).unwrap());
}

/// How often a link broke or went quiet, on both sides.
async fn outages(a: &TestNode, b: &TestNode) -> u64 {
    let (a, b) = (a.core.link_stats().await, b.core.link_stats().await);
    a.outages.values().chain(b.outages.values()).sum()
}

#[tokio::test]
async fn a_long_re_check_after_a_resume_never_drops_the_link() {
    // The sender re-reads what already arrived before it continues: held
    // to 16 MB/s, 160 MB of it takes about 10 s with nothing on the wire
    // but liveness. (Same quiet as a multi-GB file at disk speed.)
    let mut mac = start("MacBook Pro", |_| {}).await;
    // 40 MB/s: the cut lands mid-transfer (unthrottled loopback finished the
    // whole file before the test could cut it, and there was nothing to pause).
    let relay = Relay::start(mac.addr().parse().unwrap(), Shape { delay: Duration::ZERO, rate: 40_000_000 }).await;
    let mut pc = pc_through(&mut mac, &relay, |c| {
        pc_only_dials(c);
        c.fault_hash_rate = Some(16_000_000);
    })
    .await;

    let file = pc.dir.path().join("src/long.bin");
    let len = 200 * 1024 * 1024;
    write_file(&file, len, 13);
    pc.core.send(&mac.id().await, vec![file.clone()]).await.unwrap();
    mac.wait_for("offer", |s| phase(s) == Some(TransferPhase::Offered)).await;
    mac.accept(false).await;
    mac.wait_for_within(Duration::from_secs(30), "most of it here", |s| {
        s.transfer().is_some_and(|t| t.bytes >= 160 * 1024 * 1024)
    })
    .await;

    relay.drop_out();
    mac.wait_for_within(Duration::from_secs(5), "said here", away).await;
    pc.wait_for_within(Duration::from_secs(5), "said there", away).await;
    relay.come_back();
    // Both have moved to a link that works, and the re-check has begun
    pc.wait_for_within(Duration::from_secs(20), "continuing", |s| {
        s.peers.iter().any(|p| p.online) && phase(s) == Some(TransferPhase::Running)
    })
    .await;
    tokio::time::sleep(Duration::from_secs(1)).await;
    let before = outages(&mac, &pc).await;

    let m = mac.wait_for_within(Duration::from_secs(90), "receiver done", finished).await;
    let p = pc.wait_for_within(Duration::from_secs(10), "sender done", finished).await;
    assert_eq!(phase(&m), Some(TransferPhase::Done), "{:?}", m.transfer().and_then(|t| t.failure.clone()));
    assert_eq!(phase(&p), Some(TransferPhase::Done));
    assert_eq!(outages(&mac, &pc).await, before, "a link was given up during the re-check");
}

/// This computer stalls (its runtime blocked for 4 s, as a test writing a big
/// file does, or a machine under heavy load): when it wakes, the bytes the
/// other side sent meanwhile are waiting, and the link must not be taken
/// for dead before the reader has had its turn.
#[tokio::test]
async fn a_computer_that_stalls_for_a_moment_does_not_drop_a_healthy_link() {
    let mut mac = start("MacBook Pro", |_| {}).await;
    let mut pc = start("Desk PC", |_| {}).await;
    common::pair(&mut mac, &mut pc).await;
    let s = mac.core.snapshot().await.unwrap();
    let link_before = s.peers.iter().find(|p| p.paired).and_then(|p| p.addr.clone());
    for _ in 0..3 {
        // Both cores run on this test's one thread: block it.
        std::thread::sleep(Duration::from_secs(4));
        tokio::time::sleep(Duration::from_millis(600)).await;
    }
    let logs = [mac.drain_logs(), pc.drain_logs()].concat();
    let dropped: Vec<_> = logs.iter().filter(|l| l.contains("nothing heard for")).collect();
    assert!(dropped.is_empty(), "a stall here was taken for the other side vanishing: {dropped:?}");
    let s = mac.core.snapshot().await.unwrap();
    assert_eq!(s.peers.iter().find(|p| p.paired).and_then(|p| p.addr.clone()), link_before);
}

/// Mission 08 §1.8: the PC's drops every 3–4 minutes on 1 Dec were the Macs
/// dozing. An idle link allows a longer silence than a busy one, so a short
/// doze or a busy Wi-Fi doesn't flap the status.
#[tokio::test]
async fn an_idle_link_survives_a_6s_doze() {
    let mut mac = start("MacBook Pro", |_| {}).await;
    let relay = Relay::start(mac.addr().parse().unwrap(), Shape::default()).await;
    let mut pc = pc_through(&mut mac, &relay, pc_only_dials).await;
    mac.drain_logs();
    pc.drain_logs();
    relay.drop_out();
    tokio::time::sleep(Duration::from_secs(6)).await;
    relay.come_back();
    tokio::time::sleep(Duration::from_millis(1500)).await;
    let logs = [mac.drain_logs(), pc.drain_logs()].concat();
    let dropped: Vec<_> = logs.iter().filter(|l| l.contains("nothing heard for")).collect();
    assert!(dropped.is_empty(), "an idle link was dropped by a 6 s doze: {dropped:?}");
    assert!(common::paired_online(&pc.core.snapshot().await.unwrap()));
}

/// Review of Mission 11 §12.5: the PC lost its power in the middle of a transfer and was shown as
/// away; Cancel then made it "connected" again for eight seconds.
#[tokio::test]
async fn cancelling_what_went_to_a_dead_computer_doesnt_bring_it_back() {
    let mut mac = start("MacBook Pro", |_| {}).await;
    let relay = Relay::start(mac.addr().parse().unwrap(), Shape { delay: Duration::ZERO, rate: 2_000_000 }).await;
    let pc = pc_through(&mut mac, &relay, pc_only_dials).await;
    let file = pc.dir.path().join("src/film.mov");
    write_file(&file, 60 * 1024 * 1024, 5);
    pc.core.send(&mac.id().await, vec![file.clone()]).await.unwrap();
    mac.wait_for("offer", |s| phase(s) == Some(TransferPhase::Offered)).await;
    mac.accept(false).await;
    mac.wait_for_within(Duration::from_secs(20), "running", running).await;
    relay.drop_out();
    let gone = |s: &Snapshot| !s.peers.iter().any(|p| p.paired && p.online);
    mac.wait_for_within(Duration::from_secs(12), "it to be shown as away", gone).await;
    mac.cancel().await;
    let until = Instant::now() + Duration::from_secs(6);
    while Instant::now() < until {
        assert!(gone(&mac.core.snapshot().await.unwrap()), "it's there again, says the window");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}
