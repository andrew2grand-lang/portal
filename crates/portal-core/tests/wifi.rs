//! Same-network robustness (Wi-Fi is the product): reconnecting after
//! addresses change, links that go dead, and transfers over a link with
//! Wi-Fi-like latency and bandwidth. Two cores on one machine, with a relay
//! in between where the network itself matters.
mod common;

use common::Transfers;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use common::relay::{Relay, Shape, Tarpit};
use common::{TestNode, free_tcp_port, free_udp_port, pair, pair_via, paired_online, set_known_addrs, start, start_in};
use portal_core::events::{Snapshot, TransferPhase};
use portal_core::transfer::shown::Shown;

/// The one that measures a speed has the computer to itself: beside 2,000 files being written GitHub's Windows gave it
/// 13 MB/s of 16 (three times), and alone never less than nine tenths (0 of 120).
static ALONE: tokio::sync::RwLock<()> = tokio::sync::RwLock::const_new(());

fn phase(s: &Snapshot) -> Option<TransferPhase> {
    s.transfer().map(|t| t.phase)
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

/// `from` offers `paths`, `to` accepts; returns once both are done (or failed).
async fn send(from: &mut TestNode, to: &mut TestNode, paths: Vec<PathBuf>, within: Duration) -> (Snapshot, Snapshot) {
    let peer = to.id().await;
    from.core.send(&peer, paths).await.expect("send");
    to.wait_for("offer", |s| phase(s) == Some(TransferPhase::Offered)).await;
    to.accept(false).await;
    let a = from.wait_for_within(within, "sender finished", finished).await;
    let b = to.wait_for_within(within, "receiver finished", finished).await;
    (a, b)
}

#[tokio::test]
async fn a_device_back_at_a_new_address_reconnects_without_pairing_again() {
    let _beside = ALONE.read().await;
    // The PC's IP changed (DHCP): it still knows where the Mac is and dials it.
    let mut mac = start("MacBook Pro", |_| {}).await;
    let mut pc = start("Desk PC", |_| {}).await;
    pair(&mut mac, &mut pc).await;
    pc.core.shutdown().await;
    let started = Instant::now();
    let mut pc = start_in("Desk PC", pc.dir, |c| c.port = free_tcp_port()).await;
    let p = pc.wait_for("pc reconnected", paired_online).await;
    assert!(p.pairing.is_none(), "no code needed");
    eprintln!("back at a new address: reconnected in {:?}", started.elapsed());
    assert!(started.elapsed() < Duration::from_secs(5), "took {:?}", started.elapsed());
    // (it had said goodbye there, so the Mac's tile says so once it has stayed for five seconds: Mission 12 §21)
    mac.wait_for_within(Duration::from_secs(12), "the Mac's tile", paired_online).await;
}

#[tokio::test]
async fn a_dead_address_listed_first_does_not_hold_up_reconnecting() {
    let _beside = ALONE.read().await;
    let mut mac = start("MacBook Pro", |_| {}).await;
    let mut pc = start("Desk PC", |_| {}).await;
    pair(&mut mac, &mut pc).await;
    mac.core.shutdown().await;
    pc.core.shutdown().await;

    // Only the Mac can find the PC again, and the first address it has is
    // an old one that now belongs to something that accepts and stays silent.
    let tarpit = Tarpit::start().await;
    let pc_port = free_tcp_port();
    set_known_addrs(mac.dir.path(), &[tarpit.addr.to_string(), format!("127.0.0.1:{pc_port}")]);
    let mut pc = start_in("Desk PC", pc.dir, |c| c.port = pc_port).await;
    let started = Instant::now();
    let mut mac = start_in("MacBook Pro", mac.dir, |c| c.port = free_tcp_port()).await;
    mac.wait_for_within(Duration::from_secs(15), "mac reconnected", paired_online).await;
    pc.wait_for("pc reconnected", paired_online).await;
    eprintln!("dead address first: reconnected in {:?}", started.elapsed());
    // One address at a time, the silent one alone would take 10 s (the TLS handshake timeout).
    assert!(started.elapsed() < Duration::from_secs(5), "took {:?}", started.elapsed());
}

#[tokio::test]
async fn many_small_files_need_no_round_trip_each() {
    let _beside = ALONE.read().await;
    // 25 ms each way: one round trip per file would take 2,000 × 50 ms = 100 s.
    let mut mac = start("MacBook Pro", |_| {}).await;
    let mut pc = start("Desk PC", |_| {}).await;
    let relay = Relay::start(mac.addr().parse().unwrap(), Shape { delay: Duration::from_millis(25), rate: 0 }).await;
    pair_via(&mut mac, &mut pc, &relay.addr.to_string()).await;

    let src = pc.dir.path().join("src/many");
    for i in 0..2000 {
        write_file(&src.join(format!("file-{i}.txt")), 1024, i as u8);
    }
    let started = Instant::now();
    let (sent, received) = send(&mut pc, &mut mac, vec![src], Duration::from_secs(60)).await;
    let took = started.elapsed();
    assert_eq!(phase(&sent), Some(TransferPhase::Done), "{:?}", sent.transfer().and_then(|t| t.failure.clone()));
    assert_eq!(phase(&received), Some(TransferPhase::Done));
    assert_eq!(std::fs::read_dir(mac.received().join("many")).unwrap().count(), 2000);
    eprintln!("2,000 files over a 50 ms round trip: {took:?}");
    // Generous for slow CI disks (Defender scans every new file on Windows),
    // still far below the 100 s a round trip per file would cost.
    assert!(took < Duration::from_secs(30), "2,000 files over a 50 ms round trip took {took:?}");
}

#[tokio::test]
async fn a_slow_link_with_latency_is_used_at_close_to_full_speed() {
    let _alone = ALONE.write().await;
    // 16 MB/s with 10 ms each way: the protocol must keep the link busy.
    const RATE: u64 = 16_000_000;
    let mut mac = start("MacBook Pro", |_| {}).await;
    let mut pc = start("Desk PC", |_| {}).await;
    let relay = Relay::start(mac.addr().parse().unwrap(), Shape { delay: Duration::from_millis(10), rate: RATE }).await;
    pair_via(&mut mac, &mut pc, &relay.addr.to_string()).await;

    let file = pc.dir.path().join("src/video.mov");
    let len = 64 * 1024 * 1024;
    write_file(&file, len, 7);
    // The better of two: a shared CI runner sometimes stalls for a moment
    // (Windows Defender scans every new file), which is the runner, not the
    // protocol. 4 runs in 5 on Windows did 15.1–15.7 MB/s first time.
    let mut best = 0.0f64;
    for attempt in 1..=2 {
        let (sent, received) = send(&mut pc, &mut mac, vec![file.clone()], Duration::from_secs(60)).await;
        assert_eq!(phase(&sent), Some(TransferPhase::Done));
        assert_eq!(phase(&received), Some(TransferPhase::Done));
        let secs = sent.transfer().cloned().unwrap().elapsed_ms.unwrap() as f64 / 1000.0;
        let rate = len as f64 / secs;
        eprintln!(
            "try {attempt}: {:.1} MB/s on a {:.1} MB/s link with a 20 ms round trip",
            rate / 1e6,
            RATE as f64 / 1e6
        );
        best = best.max(rate);
        if best >= RATE as f64 * 0.9 {
            break;
        }
        pc.dismiss().await;
        mac.dismiss().await;
    }
    assert!(best >= RATE as f64 * 0.9, "{:.1} MB/s on a {:.1} MB/s link", best / 1e6, RATE as f64 / 1e6);
}

#[tokio::test]
async fn after_a_network_change_a_dead_link_is_replaced_within_seconds() {
    let _beside = ALONE.read().await;
    // Paired through a relay that then dies (the Mac moved to another
    // access point, say). The Mac also sees the PC directly on the network.
    let (um, up) = (free_udp_port(), free_udp_port());
    let mut mac = start("MacBook Pro", |c| {
        c.broadcast = true;
        c.udp_port = um;
        c.extra_targets = vec![format!("127.0.0.1:{up}").parse().unwrap()];
    })
    .await;
    let mut pc = start("Desk PC", |c| {
        c.broadcast = true;
        c.udp_port = up;
        c.extra_targets = vec![format!("127.0.0.1:{um}").parse().unwrap()];
    })
    .await;
    let relay = Relay::start(pc.addr().parse().unwrap(), Shape::default()).await;
    pair_via(&mut pc, &mut mac, &relay.addr.to_string()).await;
    let via_relay = relay.addr.to_string();
    mac.wait_for("linked through the relay", |s| {
        s.peers.iter().any(|p| p.online && p.addr.as_deref() == Some(&via_relay))
    })
    .await;

    relay.drop_out();
    let started = Instant::now();
    mac.core.network_changed().await;
    // A new link that doesn't go through the dead relay. Both computers
    // notice and dial at about the same moment, and the smaller device id
    // keeps the newer of the two links, so it may be either one (decision
    // 309: this test used to wait for the Mac's own, which lost the race now
    // and then).
    mac.wait_for_within(Duration::from_secs(12), "a new, direct link", |s| {
        s.peers.iter().any(|p| p.paired && p.online && p.addr.as_deref().is_some_and(|a| a != via_relay))
    })
    .await;
    eprintln!("dead link after a network change: replaced in {:?}", started.elapsed());
    assert!(started.elapsed() < Duration::from_secs(9), "took {:?}", started.elapsed());
    // The dead one went when the new one was there (Mission 11 §2.5), so the
    // window never said the PC was gone. (It counts until its socket is
    // closed: a moment later.)
    let new = Instant::now();
    while mac.core.link_stats().await.links.values().sum::<usize>() != 1 {
        assert!(new.elapsed() < Duration::from_secs(3), "the dead link is still open");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let logs = mac.drain_logs();
    assert!(!logs.iter().any(|l| l.contains("The connection to Desk PC closed")), "{logs:#?}");

    // And it carries files.
    let file = mac.dir.path().join("src/note.txt");
    write_file(&file, 4096, 3);
    let (sent, received) = send(&mut mac, &mut pc, vec![file], Duration::from_secs(20)).await;
    assert_eq!(phase(&sent), Some(TransferPhase::Done));
    assert_eq!(phase(&received), Some(TransferPhase::Done));
}

#[tokio::test]
async fn a_wifi_drop_mid_transfer_says_so_and_continues_when_the_network_is_back() {
    let _beside = ALONE.read().await;
    // Neither finds a way past the relay: the Mac says it's to be reached
    // there, and the PC doesn't listen
    let port = free_tcp_port();
    let to_mac = ([127, 0, 0, 1], port).into();
    let relay = Relay::start(to_mac, Shape { delay: Duration::ZERO, rate: 8_000_000 }).await;
    let mut mac = start("MacBook Pro", |c| {
        c.port = port;
        c.fault_told_port = Some(relay.addr.port());
    })
    .await;
    let mut pc = start("Desk PC", |c| {
        c.port = free_tcp_port();
        c.fault_listen_after = Some(Duration::from_secs(3600));
    })
    .await;
    pair_via(&mut mac, &mut pc, &relay.addr.to_string()).await;

    let file = pc.dir.path().join("src/big.bin");
    let len = 64 * 1024 * 1024;
    write_file(&file, len, 9);
    pc.core.send(&mac.id().await, vec![file.clone()]).await.unwrap();
    mac.wait_for("offer", |s| phase(s) == Some(TransferPhase::Offered)).await;
    mac.accept(false).await;
    mac.wait_for("a quarter in", |s| s.transfer().is_some_and(|t| t.bytes * 4 > len as u64)).await;

    relay.drop_out();
    // Both say they're reconnecting (never "Paused": nobody pressed Pause)...
    let away = |s: &Snapshot| s.transfer().and_then(|t| t.shown).is_some_and(|s| s.away());
    mac.wait_for_within(Duration::from_secs(4), "the receiver says so", away).await;
    pc.wait_for_within(Duration::from_secs(4), "the sender says so", away).await;
    mac.core.network_changed().await;
    pc.core.network_changed().await;
    // ...and once the old link is given up, what arrived is kept. (That's fifteen seconds after its last
    // word: by then it's at rest, Mission 12 §5.)
    let paused = |s: &Snapshot| phase(s) == Some(TransferPhase::Paused);
    let m = mac.wait_for_within(Duration::from_secs(20), "the receiver's link is gone", paused).await;
    pc.wait_for_within(Duration::from_secs(20), "the sender's link is gone", paused).await;
    assert!(m.transfer().is_some_and(|t| t.bytes * 4 > len as u64 && t.shown == Some(Shown::Looking)));

    relay.come_back();
    let done = |s: &Snapshot| matches!(phase(s), Some(TransferPhase::Done | TransferPhase::Failed));
    let m = mac.wait_for_within(Duration::from_secs(60), "receiver done", done).await;
    let p = pc.wait_for_within(Duration::from_secs(60), "sender done", done).await;
    assert_eq!(phase(&m), Some(TransferPhase::Done), "{:?}", m.transfer().and_then(|t| t.failure.clone()));
    assert_eq!(phase(&p), Some(TransferPhase::Done), "{:?}", p.transfer().and_then(|t| t.failure.clone()));
    assert_eq!(std::fs::read(mac.received().join("big.bin")).unwrap(), std::fs::read(&file).unwrap());
}
