//! Mission 10 §1: reconnecting after a drop is quick, steady and can be
//! read from the log. Cores in one process on loopback, with a tarpit (an
//! old address that accepts and stays silent) and a relay (a network that
//! can go quiet) where the network itself matters.
//!
//! The log lines these tests read are the technical log's (`tracing`, target
//! `portal`), captured by the subscriber below.
mod common;

use std::sync::{Mutex, Once};
use std::time::{Duration, Instant};

use common::relay::{Relay, Shape, Tarpit};
use common::{TestNode, free_tcp_port, free_udp_port, pair, pair_via, paired_online, set_known_addrs, start, start_in};
use portal_core::Config;
use portal_core::events::{Snapshot, TransferPhase};

// ---- the technical log, captured ---------------------------------------------

static LINES: Mutex<Vec<String>> = Mutex::new(Vec::new());

#[derive(Clone)]
struct Capture;

struct Line(Vec<u8>);

impl std::io::Write for Line {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Drop for Line {
    fn drop(&mut self) {
        let text = String::from_utf8_lossy(&self.0).trim().to_owned();
        if !text.is_empty() {
            LINES.lock().unwrap_or_else(|e| e.into_inner()).push(text);
        }
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for Capture {
    type Writer = Line;
    fn make_writer(&'a self) -> Line {
        Line(Vec::new())
    }
}

fn capture_logs() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let _ = tracing_subscriber::fmt()
            .with_ansi(false)
            .with_max_level(tracing::Level::INFO)
            .with_writer(Capture)
            .try_init();
    });
}

/// Technical-log lines so far that mention every one of `words`.
fn lines_with(words: &[&str]) -> Vec<String> {
    LINES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .filter(|l| words.iter().all(|w| l.contains(w)))
        .cloned()
        .collect()
}

// ---- helpers -----------------------------------------------------------------

/// Pairs two cores, stops them, and leaves their data folders as they were.
async fn paired_and_stopped(mac: &str, pc: &str) -> (TestNode, TestNode) {
    let mut mac = start(mac, |_| {}).await;
    let mut pc = start(pc, |_| {}).await;
    pair(&mut mac, &mut pc).await;
    mac.core.shutdown().await;
    pc.core.shutdown().await;
    (mac, pc)
}

// ---- §1.1: a sighting connects now ---------------------------------------------

/// The Mac's only address for the PC is an old one that now belongs to
/// something that accepts and says nothing: that dial is under way for 10 s
/// (the TLS handshake timeout). The PC then shows up, announcing itself at
/// its real address: the Mac must dial that at once, not when the first dial
/// has run out.
#[tokio::test]
async fn a_sighting_connects_at_once_even_while_a_dial_is_still_under_way() {
    capture_logs();
    let (mac, pc) = paired_and_stopped("Sighted Mac", "Sighting PC").await;
    let tarpit = Tarpit::start().await;
    set_known_addrs(mac.dir.path(), &[tarpit.addr.to_string()]);
    // The PC can't find the Mac by itself: the stale address is refused.
    set_known_addrs(pc.dir.path(), &["127.0.0.1:9".to_string()]);

    let mac_udp = free_udp_port();
    let mut mac =
        start_in("Sighted Mac", mac.dir, |c| (c.port, c.broadcast, c.udp_port) = (free_tcp_port(), true, mac_udp))
            .await;
    // Long enough for the Mac's first dial (and any follower delay) to be under way.
    tokio::time::sleep(Duration::from_secs(3)).await;

    let started = Instant::now();
    let announce_to = format!("127.0.0.1:{mac_udp}").parse().unwrap();
    let mut pc = start_in("Sighting PC", pc.dir, |c: &mut Config| {
        c.port = free_tcp_port();
        c.udp_port = free_udp_port();
        c.broadcast = true;
        c.extra_targets = vec![announce_to];
        c.fault_blind = true;
    })
    .await;
    mac.wait_for_within(Duration::from_secs(5), "connected soon after the sighting", paired_online).await;
    let took = started.elapsed();
    eprintln!("sighted while a dial was under way: connected in {took:?}");
    assert!(took < Duration::from_secs(4), "took {took:?}");
    pc.wait_for("the PC sees it too", paired_online).await;
    drop(tarpit);
}

// ---- §1.5: what was tried can be read -------------------------------------------

#[tokio::test]
async fn the_log_says_which_addresses_were_tried_and_why_each_failed() {
    capture_logs();
    let (mac, pc) = paired_and_stopped("Logging Mac", "Unlogged PC").await;
    // The PC is gone: nothing listens at the one address the Mac has for it.
    set_known_addrs(mac.dir.path(), &["127.0.0.1:9".to_string()]);
    drop(pc);
    let _mac = start_in("Logging Mac", mac.dir, |c| c.port = free_tcp_port()).await;
    // Dials every second: a long outage mustn't write a line for each.
    tokio::time::sleep(Duration::from_secs(8)).await;
    let lines = lines_with(&["Unlogged PC", "127.0.0.1:9"]);
    eprintln!("{lines:#?}");
    assert!(!lines.is_empty(), "nothing says which address was tried for Unlogged PC");
    assert!(lines.iter().any(|l| l.contains("refused")), "no reason: {lines:#?}");
    assert!(lines.len() <= 2, "a line for every attempt floods the log: {lines:#?}");
    assert!(lines.iter().all(|l| l.len() < 300), "lines stay short: {lines:#?}");
}

// ---- §1.7: a new link gets a moment ---------------------------------------------

/// The PC only dials (it never listens), so its link is always through `relay`.
fn pc_only_dials(c: &mut Config) {
    c.port = free_tcp_port();
    c.fault_listen_after = Some(Duration::from_secs(3600));
}

/// Right after connecting a link may go quiet for a few seconds while the
/// network settles; with something on offer (strict silence) that must not
/// close it. (A dead peer in steady state is still noticed within 3 s: see
/// `liveness.rs`.)
#[tokio::test]
async fn a_new_link_that_goes_quiet_for_three_seconds_is_not_taken_for_dead() {
    capture_logs();
    let mut mac = start("Graceful Mac", |_| {}).await;
    let relay = Relay::start(mac.addr().parse().unwrap(), Shape::default()).await;
    let mut pc = start("Graceful PC", pc_only_dials).await;
    pair_via(&mut mac, &mut pc, &relay.addr.to_string()).await;

    // An offer nobody has answered yet: both sides keep strict watch.
    let file = pc.dir.path().join("src/note.txt");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, b"hello").unwrap();
    pc.core.send(&mac.id().await, vec![file]).await.unwrap();
    mac.wait_for("offer", |s| s.transfers.iter().any(|t| t.phase == portal_core::events::TransferPhase::Offered))
        .await;

    relay.drop_out();
    tokio::time::sleep(Duration::from_millis(3000)).await;
    relay.come_back();
    tokio::time::sleep(Duration::from_millis(1500)).await;
    let logs = [mac.drain_logs(), pc.drain_logs()].concat();
    let dropped: Vec<_> = logs.iter().filter(|l| l.contains("nothing heard for")).collect();
    assert!(dropped.is_empty(), "a new link was taken for dead after 3 s of quiet: {dropped:?}");
    assert!(paired_online(&mac.core.snapshot().await.unwrap()));
}

// ---- §1.9: no storm ----------------------------------------------------------------

/// Three computers, all paired with each other, every link dropped at the
/// same moment: each pair ends with exactly one link, after a handful of
/// dials, not a storm of them.
#[tokio::test]
async fn three_computers_that_lose_every_link_at_once_end_with_one_link_per_pair() {
    capture_logs();
    let mut a = start("Storm A", |_| {}).await;
    let mut b = start("Storm B", |_| {}).await;
    let mut c = start("Storm C", |_| {}).await;
    pair(&mut a, &mut b).await;
    pair(&mut a, &mut c).await;
    pair(&mut b, &mut c).await;
    let ids = [a.id().await, b.id().await, c.id().await];
    for n in [&mut a, &mut b, &mut c] {
        n.wait_for("both others connected", |s| s.peers.iter().filter(|p| p.paired && p.online).count() == 2).await;
    }

    let before: Vec<_> = vec![a.core.link_stats().await, b.core.link_stats().await, c.core.link_stats().await];
    for n in [&a, &b, &c] {
        n.core.fault_drop_links().await;
    }
    let dropped_at = Instant::now();

    // Settled: two connections each, one per computer, and it stays so.
    let nodes = [&a, &b, &c];
    let settled = |stats: &[portal_core::node::LinkStats]| {
        stats.iter().enumerate().all(|(i, s)| {
            ids.iter().enumerate().filter(|(j, _)| *j != i).all(|(_, other)| s.links.get(other) == Some(&1))
        })
    };
    let mut stats = Vec::new();
    loop {
        stats.clear();
        for n in &nodes {
            stats.push(n.core.link_stats().await);
        }
        if settled(&stats) {
            break;
        }
        assert!(dropped_at.elapsed() < Duration::from_secs(15), "not reconnected after 15 s: {stats:#?}");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    eprintln!("every pair back with one link after {:?}", dropped_at.elapsed());
    // …and no second link turns up or lingers a few seconds later.
    tokio::time::sleep(Duration::from_secs(4)).await;
    stats.clear();
    for n in &nodes {
        stats.push(n.core.link_stats().await);
    }
    assert!(settled(&stats), "a pair ended with two links or none: {stats:#?}");

    // Dials made since: a handful per computer pair, not one a second from each side.
    for (i, (now, was)) in stats.iter().zip(&before).enumerate() {
        for (j, other) in ids.iter().enumerate().filter(|(j, _)| *j != i) {
            let made = now.dials.get(other).copied().unwrap_or(0) - was.dials.get(other).copied().unwrap_or(0);
            eprintln!("node {i} dialled node {j} {made} times");
            assert!(made <= 3, "node {i} dialled node {j} {made} times in the 4 s after everything dropped");
        }
    }
}

// ---- §1.8: no "0.0 MB/s" after a resume ---------------------------------------------

fn write_file(path: &std::path::Path, len: usize, seed: u8) {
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

fn phase(s: &Snapshot) -> Option<TransferPhase> {
    s.transfers.last().map(|t| t.phase)
}

/// The speed lines are measured from bytes that moved since the transfer
/// (re)started. The first resume line used to be measured from a mark left
/// over from before the pause, and read "0.0 MB/s over the last 10 s".
#[tokio::test]
async fn a_resume_after_a_long_pause_logs_no_speed_until_bytes_move() {
    capture_logs();
    let mut mac = start("Resumed Mac", |_| {}).await;
    let relay = Relay::start(mac.addr().parse().unwrap(), Shape { delay: Duration::ZERO, rate: 3_000_000 }).await;
    let mut pc = start("Resumed PC", pc_only_dials).await;
    pair_via(&mut mac, &mut pc, &relay.addr.to_string()).await;
    pc.core.shutdown().await;
    set_known_addrs(pc.dir.path(), &[relay.addr.to_string()]);
    let mut pc = start_in("Resumed PC", pc.dir, pc_only_dials).await;
    pc.wait_for("back through the relay", paired_online).await;

    let file = pc.dir.path().join("src/long.bin");
    write_file(&file, 60 * 1024 * 1024, 3);
    pc.core.send(&mac.id().await, vec![file]).await.unwrap();
    mac.wait_for("offer", |s| phase(s) == Some(TransferPhase::Offered)).await;
    mac.accept(false).await;
    mac.wait_for_within(Duration::from_secs(20), "moving", |s| s.transfers.last().is_some_and(|t| t.bytes > 4_000_000))
        .await;
    // Past the link's grace, so it's judged strictly; then it goes quiet.
    tokio::time::sleep(portal_core::net::link::GRACE + Duration::from_millis(500)).await;
    relay.drop_out();
    for n in [&mac, &pc] {
        let paused = |s: &Snapshot| phase(s) == Some(TransferPhase::Paused);
        let started = Instant::now();
        while !paused(&n.core.snapshot().await.unwrap()) {
            assert!(started.elapsed() < Duration::from_secs(15), "{} not paused", n.name);
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }
    // Paused for longer than a speed line's window, then back.
    tokio::time::sleep(Duration::from_secs(11)).await;
    let speed_lines = || {
        [lines_with(&["Resumed Mac", "MB/s over the last 10 s"]), lines_with(&["Resumed PC", "MB/s over the last 10 s"])]
            .concat()
    };
    let before = speed_lines();
    relay.come_back();
    mac.wait_for_within(Duration::from_secs(20), "running again", |s| phase(s) == Some(TransferPhase::Running)).await;
    // Well under the ten seconds a speed line needs bytes to move for.
    tokio::time::sleep(Duration::from_secs(6)).await;
    let after = speed_lines();
    eprintln!("{after:#?}");
    assert!(after.iter().all(|l| !l.contains(": 0.0 MB/s")), "a zero speed after the resume: {after:#?}");
    assert_eq!(
        after.len(),
        before.len(),
        "a speed line within 6 s of the resume, measured from before the pause: {:#?}",
        &after[before.len().min(after.len())..]
    );
}
