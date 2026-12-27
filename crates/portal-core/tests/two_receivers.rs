//! Mission 08 §1.4: a Mac sent one 3.2 GB file to the PC and the Air
//! at once; the Air got ~2.8 MB/s while the PC was receiving and didn't
//! recover after. Each receiver has its own reader, encryption and send loop:
//! a slow one never holds back a fast one, and speeds up as soon as its own
//! link does.
mod common;

use std::time::{Duration, Instant};

use common::relay::{Relay, Shape};
use common::{TestNode, Transfers, start};
use portal_core::events::{Snapshot, TransferPhase};
use portal_core::model::Incoming;

fn done(s: &Snapshot) -> bool {
    s.transfer().is_some_and(|t| t.phase == TransferPhase::Done)
}

fn bytes(s: &Snapshot) -> u64 {
    s.transfer().map(|t| t.bytes).unwrap_or(0)
}

async fn always(rx: &mut TestNode, from: &portal_core::model::DeviceId) {
    rx.core.set_incoming(from, Incoming::Always).await;
    rx.wait_for("always", |s| s.peers.iter().any(|p| &p.id == from && p.incoming == Incoming::Always)).await;
}

/// A computer that reaches `neo` only through a relay of `rate` bytes/s.
async fn through(neo: &mut TestNode, name: &str, rate: u64) -> (TestNode, Relay) {
    let relay = Relay::start(neo.addr().parse().unwrap(), Shape { rate, ..Default::default() }).await;
    let only_dials = |c: &mut portal_core::Config| {
        c.port = common::free_tcp_port();
        c.fault_listen_after = Some(Duration::from_secs(3600));
    };
    let mut other = start(name, only_dials).await;
    common::pair_via(neo, &mut other, &relay.addr.to_string()).await;
    other.core.shutdown().await;
    common::set_known_addrs(other.dir.path(), &[relay.addr.to_string()]);
    let mut other = common::start_in(name, other.dir, only_dials).await;
    other.wait_for("back through the relay", common::paired_online).await;
    let neo_id = neo.id().await;
    always(&mut other, &neo_id).await;
    (other, relay)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_slow_receiver_never_holds_back_a_fast_one_and_speeds_up_when_it_can() {
    const SIZE: u64 = 48 * 1024 * 1024;
    let mut neo = start("MacBook Neo", |_| {}).await;
    let (mut pc, pc_link) = through(&mut neo, "Robin1_ROG_PC", 20_000_000).await;
    let (mut air, air_link) = through(&mut neo, "Robin’s MacBook Air", 4_000_000).await;

    let file = neo.dir.path().join("3gb.bin");
    std::fs::write(&file, vec![7u8; SIZE as usize]).unwrap();
    let started = Instant::now();
    let results = neo.core.send_many(vec![pc.id().await, air.id().await], vec![file.clone()]).await;
    assert!(results.iter().all(|(_, r)| r.is_ok()), "{results:?}");

    // Each gets what its own link carries, together.
    pc.wait_for_within(Duration::from_secs(20), "the PC has it", done).await;
    let pc_secs = started.elapsed().as_secs_f64();
    let air_then = bytes(&air.core.snapshot().await.unwrap());
    let pc_rate = SIZE as f64 / pc_secs / 1e6;
    let air_rate = air_then as f64 / pc_secs / 1e6;

    // The Air's link gets fast: it speeds up at once and finishes.
    air_link.set_rate(0);
    let freed = Instant::now();
    air.wait_for_within(Duration::from_secs(40), "the Air has it", done).await;
    let rest = (SIZE - air_then) as f64 / freed.elapsed().as_secs_f64() / 1e6;

    // How fast this computer is just now: the same file once more, over a link that was never slow. (GitHub's
    // Windows has half minutes in which everything takes ten times as long: 27 Dec, two of them in the same one.)
    let first = pc.core.snapshot().await.unwrap().transfer().map(|t| t.id);
    pc_link.set_rate(0);
    let again = Instant::now();
    neo.core.send(&pc.id().await, vec![file]).await.unwrap();
    let done_again = |s: &Snapshot| done(s) && s.transfer().map(|t| t.id) != first;
    pc.wait_for_within(Duration::from_secs(30), "the PC has it again", done_again).await;
    let can = SIZE as f64 / again.elapsed().as_secs_f64() / 1e6;
    eprintln!(
        "together: PC {pc_rate:.1} MB/s (link 20), Air {air_rate:.1} MB/s (link 4); the Air's rest {rest:.0} MB/s (it can: {can:.0})"
    );
    assert!(pc_rate > 14.0, "the PC was held back: {pc_rate:.1} MB/s");
    assert!(air_rate > 2.8, "the Air got less than its link carries: {air_rate:.1} MB/s");
    assert!(
        rest > f64::min(20.0, can / 4.0),
        "the Air didn't recover: {rest:.1} MB/s, and this computer does {can:.0}"
    );
}
