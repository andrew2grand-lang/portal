//! Pause and Resume (Mission 07 §4.4.1): either side pauses a transfer and
//! either side resumes it. A paused transfer keeps everything already
//! checked and resumes exactly like after a network drop (the receiver
//! re-checks what it has; nothing is sent twice). A manual pause is not a
//! stall: it never resumes by itself (not after a drop, not after a quit),
//! and liveness keeps the link up underneath it. Loopback between two cores
//! in one process; the drop goes through a relay that freezes traffic.

mod common;

use std::path::{Path, PathBuf};
use std::time::Duration;

use common::relay::{Relay, Shape};
use common::{TestNode, Transfers, free_tcp_port, pair, pair_via, set_known_addrs, start, start_in};
use portal_core::Config;
use portal_core::events::{PausedBy, Snapshot, TransferPhase, TransferView};
use portal_core::transfer::journal::Stopped;

const MB: usize = 1024 * 1024;

fn phase(s: &Snapshot) -> Option<TransferPhase> {
    s.transfer().map(|t| t.phase)
}

fn view(s: &Snapshot) -> TransferView {
    s.transfer().cloned().expect("a transfer")
}

fn paused_by(s: &Snapshot, who: PausedBy) -> bool {
    s.transfer().is_some_and(|t| t.phase == TransferPhase::Paused && t.paused_by == Some(who))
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

async fn pair_up(mac: impl FnOnce(&mut Config), pc: impl FnOnce(&mut Config)) -> (TestNode, TestNode) {
    let mut mac = start("MacBook Pro", mac).await;
    let mut pc = start("Desk PC", pc).await;
    pair(&mut mac, &mut pc).await;
    (mac, pc)
}

/// The Mac sends 24 MB to the PC; returns once 6 MB are there.
async fn start_sending(mac: &mut TestNode, pc: &mut TestNode) -> PathBuf {
    let src = mac.dir.path().join("out/big.bin");
    write_file(&src, 24 * MB, 9);
    mac.core.send(&pc.id().await, vec![src.clone()]).await.unwrap();
    pc.wait_for("offer", |s| phase(s) == Some(TransferPhase::Offered)).await;
    pc.accept(false).await;
    pc.wait_for("bytes moving", |s| s.transfer().is_some_and(|t| t.bytes >= 6 * MB as u64)).await;
    src
}

/// The side that paused says so, the other says who did, and nothing
/// moves for `quiet`. Returns the bytes each side has.
async fn both_paused(pauser: &mut TestNode, other: &mut TestNode, quiet: Duration) -> (u64, u64) {
    pauser.wait_for("paused here", |s| paused_by(s, PausedBy::Here)).await;
    other.wait_for("paused there", |s| paused_by(s, PausedBy::There)).await;
    let a = view(&pauser.core.snapshot().await.unwrap());
    let b = view(&other.core.snapshot().await.unwrap());
    tokio::time::sleep(quiet).await;
    let a2 = view(&pauser.core.snapshot().await.unwrap());
    let b2 = view(&other.core.snapshot().await.unwrap());
    assert_eq!((a2.phase, a2.paused_by), (TransferPhase::Paused, Some(PausedBy::Here)), "still paused here");
    assert_eq!((b2.phase, b2.paused_by), (TransferPhase::Paused, Some(PausedBy::There)), "still paused there");
    assert_eq!((a2.bytes, b2.bytes), (a.bytes, b.bytes), "nothing moves while paused");
    assert!(!a2.stalled && !b2.stalled, "a pause is not a stall");
    (a2.bytes, b2.bytes)
}

async fn both_done(a: &mut TestNode, b: &mut TestNode) {
    let long = Duration::from_secs(60);
    let finished = |s: &Snapshot| matches!(phase(s), Some(TransferPhase::Done | TransferPhase::Failed));
    let sa = a.wait_for_within(long, "done", finished).await;
    let sb = b.wait_for_within(long, "done", finished).await;
    assert_eq!(phase(&sa), Some(TransferPhase::Done), "{:?}", view(&sa).failure);
    assert_eq!(phase(&sb), Some(TransferPhase::Done), "{:?}", view(&sb).failure);
}

fn same(pc: &TestNode, src: &Path) {
    let name = src.file_name().unwrap();
    assert_eq!(std::fs::read(pc.received().join(name)).unwrap(), std::fs::read(src).unwrap(), "the file arrived whole");
}

async fn tid(node: &TestNode) -> portal_core::proto::TransferId {
    node.tid_where("the transfer", |t| t.phase == TransferPhase::Running || t.phase == TransferPhase::Paused).await
}

#[tokio::test]
async fn the_sender_pauses_and_resumes() {
    let (mut mac, mut pc) = pair_up(slow, |_| {}).await;
    let src = start_sending(&mut mac, &mut pc).await;
    let t = tid(&mac).await;
    mac.core.pause(t).await;
    both_paused(&mut mac, &mut pc, Duration::from_secs(2)).await;
    mac.core.resume(t).await;
    both_done(&mut mac, &mut pc).await;
    same(&pc, &src);
}

#[tokio::test]
async fn the_receiver_pauses_and_resumes() {
    let (mut mac, mut pc) = pair_up(slow, |_| {}).await;
    let src = start_sending(&mut mac, &mut pc).await;
    let t = tid(&pc).await;
    pc.core.pause(t).await;
    both_paused(&mut pc, &mut mac, Duration::from_secs(2)).await;
    pc.core.resume(t).await;
    both_done(&mut mac, &mut pc).await;
    same(&pc, &src);
}

#[tokio::test]
async fn either_side_resumes_a_pause_made_on_the_other() {
    let (mut mac, mut pc) = pair_up(slow, |_| {}).await;
    let src = start_sending(&mut mac, &mut pc).await;
    let t = tid(&mac).await;
    mac.core.pause(t).await;
    both_paused(&mut mac, &mut pc, Duration::from_secs(1)).await;
    // "Paused by MacBook Pro" on the PC, with its own Resume
    pc.core.resume(t).await;
    both_done(&mut mac, &mut pc).await;
    same(&pc, &src);

    // And the other way round
    let (mut mac, mut pc) = pair_up(slow, |_| {}).await;
    let src = start_sending(&mut mac, &mut pc).await;
    let t = tid(&pc).await;
    pc.core.pause(t).await;
    both_paused(&mut pc, &mut mac, Duration::from_secs(1)).await;
    mac.core.resume(t).await;
    both_done(&mut mac, &mut pc).await;
    same(&pc, &src);
}

/// Quit while paused: the next launch asks (Resume or Cancel), and nothing
/// continues by itself on either side meanwhile.
#[tokio::test]
async fn quitting_while_paused_asks_at_the_next_launch() {
    let (mut mac, mut pc) = pair_up(slow, |_| {}).await;
    let src = start_sending(&mut mac, &mut pc).await;
    let t = tid(&pc).await;
    pc.core.pause(t).await;
    both_paused(&mut pc, &mut mac, Duration::ZERO).await;

    let (name, port) = (pc.name.clone(), pc.port);
    pc.core.shutdown_for(Stopped::Quit).await;
    let TestNode { dir, .. } = pc;
    let mut pc = start_in(&name, dir, |c| c.port = port).await;
    pc.wait_for("back", common::paired_online).await;
    let (before, _) = both_paused(&mut pc, &mut mac, Duration::from_secs(3)).await;
    assert!(before > 0, "what had arrived is kept");

    pc.core.resume(t).await;
    both_done(&mut mac, &mut pc).await;
    same(&pc, &src);
}

/// The PC never listens, so every link is the PC dialing the Mac through
/// the relay.
fn pc_only_dials(c: &mut Config) {
    c.port = free_tcp_port();
    c.fault_listen_after = Some(Duration::from_secs(3600));
}

#[tokio::test]
async fn a_drop_while_paused_stays_paused() {
    let mut mac = start("MacBook Pro", slow).await;
    let relay = Relay::start(mac.addr().parse().unwrap(), Shape::default()).await;
    let mut pc = start("Desk PC", pc_only_dials).await;
    pair_via(&mut mac, &mut pc, &relay.addr.to_string()).await;
    pc.core.shutdown().await;
    set_known_addrs(pc.dir.path(), &[relay.addr.to_string()]);
    let mut pc = start_in("Desk PC", pc.dir, pc_only_dials).await;
    pc.wait_for("back through the relay", common::paired_online).await;

    let src = start_sending(&mut mac, &mut pc).await;
    let t = tid(&mac).await;
    mac.core.pause(t).await;
    let kept = both_paused(&mut mac, &mut pc, Duration::ZERO).await;

    // The network goes: each side notices the silence and the link closes
    relay.drop_out();
    mac.wait_for("the link is gone", |s| s.peers.iter().all(|p| !p.online)).await;
    relay.come_back();
    pc.wait_for("back after the drop", common::paired_online).await;
    mac.wait_for("back after the drop", common::paired_online).await;

    // Still paused on both, by the same side, and nothing moved
    assert_eq!(both_paused(&mut mac, &mut pc, Duration::from_secs(3)).await, kept);

    mac.core.resume(t).await;
    both_done(&mut mac, &mut pc).await;
    same(&pc, &src);
}

/// Liveness keeps running underneath a pause, and a pause far longer than
/// the transfer's stall limit and the link's silence limit is neither.
#[tokio::test]
async fn a_long_pause_never_trips_liveness() {
    let short = |c: &mut Config| c.stall = Duration::from_secs(2);
    let (mut mac, mut pc) = pair_up(
        |c| {
            slow(c);
            short(c);
        },
        short,
    )
    .await;
    let src = start_sending(&mut mac, &mut pc).await;
    let t = tid(&pc).await;
    pc.core.pause(t).await;
    pc.drain_logs();
    mac.drain_logs();
    // Five stall limits, and more than three times the link's silence limit
    both_paused(&mut pc, &mut mac, Duration::from_secs(10)).await;
    for node in [&mut mac, &mut pc] {
        let s = node.core.snapshot().await.unwrap();
        assert!(s.peers.iter().all(|p| p.online), "the link stayed up");
        let logs = node.drain_logs();
        assert!(!logs.iter().any(|l| l.contains("Lost the connection")), "{logs:#?}");
    }
    pc.core.resume(t).await;
    both_done(&mut mac, &mut pc).await;
    same(&pc, &src);
}

/// A pause while the sender re-reads what the receiver already has (after
/// a drop): it stops there, and resuming re-checks again.
#[tokio::test]
async fn pausing_during_the_recheck_after_a_resume() {
    let (mut mac, mut pc) = pair_up(
        |c| {
            slow(c);
            c.fault_cut_at = Some(8 * MB as u64);
            // Re-reading the 8 MB already there takes about 4 s
            c.fault_hash_rate = Some(2 * MB as u64);
        },
        |_| {},
    )
    .await;
    let src = start_sending(&mut mac, &mut pc).await;
    let t = tid(&mac).await;
    // The cut, then the resume: the sender is re-reading
    let mut checking = false;
    for _ in 0..300 {
        if mac.drain_logs().iter().any(|l| l.contains("Resumed at")) {
            checking = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(checking, "the drop and the resume happened");
    mac.core.pause(t).await;
    both_paused(&mut mac, &mut pc, Duration::from_secs(5)).await;
    mac.core.resume(t).await;
    both_done(&mut mac, &mut pc).await;
    same(&pc, &src);
}

#[tokio::test]
async fn cancel_while_paused_cleans_up_both_from_either_side() {
    for cancel_on_pauser in [true, false] {
        let (mut mac, mut pc) = pair_up(slow, |_| {}).await;
        start_sending(&mut mac, &mut pc).await;
        let t = tid(&pc).await;
        pc.core.pause(t).await;
        both_paused(&mut pc, &mut mac, Duration::ZERO).await;
        if cancel_on_pauser {
            pc.cancel().await;
        } else {
            mac.cancel().await;
        }
        let ended = |s: &Snapshot| matches!(phase(s), Some(TransferPhase::Cancelled | TransferPhase::Failed));
        mac.wait_for("ended on the Mac", ended).await;
        pc.wait_for("ended on the PC", ended).await;
        common::assert_nothing_partial(&pc.received()).await;
    }
}
