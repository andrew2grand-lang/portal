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

use common::air::{Air, Front};
use common::relay::{Relay, Shape, Tarpit};
use common::{
    TestNode, free_tcp_port, free_udp_port, pair, pair_ours, pair_via, paired_online, set_known_addrs, start, start_in,
};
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

/// The PC is gone for a while: the Mac has backed off to long gaps between
/// dials. The PC then turns up at an address the Mac has never seen and
/// announces itself: the Mac dials it at once, it doesn't wait for its turn.
#[tokio::test]
async fn a_sighting_during_a_long_backoff_connects_at_once() {
    let (mac, pc) = paired_and_stopped("Backed-off Mac", "Returning PC").await;
    let mac_udp = free_udp_port();
    let mut mac = start_in("Backed-off Mac", mac.dir, |c| {
        (c.port, c.broadcast, c.udp_port) = (free_tcp_port(), true, mac_udp);
    })
    .await;
    // The window is closed: tries after 0, 1, 3 and 7 s, the next is 8 s off.
    mac.core.set_showing(false).await;
    mac.wait_for_within(Duration::from_secs(30), "a long gap", |s| {
        gap(s).is_some_and(|(n, left)| n >= 4 && left > 5_000)
    })
    .await;

    // Back at a new address, announcing itself (and finding the Mac nowhere else).
    set_known_addrs(pc.dir.path(), &["127.0.0.1:9".to_string()]);
    let announce_to = format!("127.0.0.1:{mac_udp}").parse().unwrap();
    let started = Instant::now();
    let mut pc = start_in("Returning PC", pc.dir, |c: &mut Config| {
        c.port = free_tcp_port();
        c.udp_port = free_udp_port();
        c.broadcast = true;
        c.extra_targets = vec![announce_to];
        c.fault_blind = true;
    })
    .await;
    mac.wait_for_within(Duration::from_secs(5), "connected", paired_online).await;
    let took = started.elapsed();
    eprintln!("sighted in a long backoff: connected in {took:?}");
    assert!(took < Duration::from_secs(3), "{took:?}");
    pc.wait_for("the PC too", paired_online).await;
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

// ---- Mission 11 §2.8: an outage can be explained afterwards ------------------------

/// One line per outage says how long it was, what was tried, what came of it,
/// whether the router was there, and what ended it. The computer stays awake
/// meanwhile.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_outage_is_one_line_that_explains_it() {
    capture_logs();
    let air = Air::new();
    air.set_rate(8_000_000);
    let (mac_port, pc_port, router) = (free_tcp_port(), free_tcp_port(), free_tcp_port());
    let here = |port: u16| std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let (to_mac, to_pc) = (air.front(here(mac_port)).await, air.front(here(pc_port)).await);
    let config = |port: u16, front: &Front| {
        let (gate, told) = (air.no_answer(), front.port());
        move |c: &mut Config| {
            c.port = port;
            c.fault_told_port = Some(told);
            c.fault_no_answer = Some(gate);
            c.fault_router = Some(here(router));
        }
    };
    let mut mac = start("Explaining Mac", config(mac_port, &to_mac)).await;
    let mut pc = start("Vanished PC", config(pc_port, &to_pc)).await;
    pair_ours(&mut mac, &mut pc, to_mac.addr).await;
    assert!(!mac.core.link_stats().await.awake, "nothing moves: it may sleep");
    let file = pc.dir.path().join("out/video.mov");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, vec![7u8; 80_000_000]).unwrap();
    pc.core.send(&mac.id().await, vec![file]).await.unwrap();
    let moved = |n: u64| move |s: &Snapshot| s.transfers.iter().any(|t| t.bytes > n);
    let before = mac.wait_for("bytes", moved(4_000_000)).await.transfers[0].bytes;
    assert!(mac.core.link_stats().await.awake, "kept awake while files move");

    to_mac.cut();
    to_pc.cut();
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert!(mac.core.link_stats().await.awake, "and while it looks for the other computer");
    assert!(lines_with(&["outage", "Vanished PC"]).is_empty(), "it isn't over yet");
    to_mac.heal();
    to_pc.heal();
    mac.wait_for("bytes again", moved(before + 4_000_000)).await;

    let lines = lines_with(&["outage", "Vanished PC"]);
    eprintln!("{lines:#?}");
    assert_eq!(lines.len(), 1, "one line per outage");
    for words in ["s without a connection", "to 1 address", "no answer", "the router answered 1 of 1 time", "ended: a"]
    {
        assert!(lines[0].contains(words), "“{words}” is missing: {}", lines[0]);
    }
    let tid = mac.core.snapshot().await.unwrap().transfers[0].id;
    mac.core.cancel(tid).await;
    mac.wait_for("the end", |s| s.transfers.iter().all(|t| t.phase == TransferPhase::Cancelled)).await;
    assert!(!mac.core.link_stats().await.awake, "it's over: it may sleep again");
}

// ---- Mission 11 §2.3: what really goes out ------------------------------------------

/// The schedule is tested with a clock of its own (`effort`); here the packets
/// themselves are counted: a paired computer that's away gets four small
/// broadcasts, and nobody asks address after address.
#[tokio::test]
async fn a_computer_thats_away_gets_four_broadcasts_and_never_a_sweep() {
    let (mac, pc) = paired_and_stopped("Quiet Mac", "Absent PC").await;
    drop(pc);
    let ear = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let hears = ear.local_addr().unwrap();
    let started = Instant::now();
    let mac = start_in("Quiet Mac", mac.dir, |c: &mut Config| {
        c.port = free_tcp_port();
        c.udp_port = free_udp_port();
        c.broadcast = true;
        c.extra_targets = vec![hears];
    })
    .await;
    let (mut heard, mut buf) = (Vec::new(), [0u8; 2048]);
    while let Some(left) = Duration::from_secs(16).checked_sub(started.elapsed()) {
        if let Ok(Ok(_)) = tokio::time::timeout(left, ear.recv_from(&mut buf)).await {
            heard.push(started.elapsed().as_secs_f32().round() as u32);
        }
    }
    let sent = mac.core.link_stats().await.sent;
    eprintln!("heard at {heard:?} s; {sent:?}");
    assert_eq!(heard, [0, 1, 3, 10], "broadcasts after a start, and none after them");
    assert_eq!((sent.announces, sent.sweeps), (4, 0));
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
    mac.wait_for("offer", |s| s.transfers.iter().any(|t| t.phase == portal_core::events::TransferPhase::Offered)).await;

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
    relay.drop_out();
    for n in [&mac, &pc] {
        let away = |s: &Snapshot| s.transfers.last().and_then(|t| t.shown).is_some_and(|s| s.away());
        let started = Instant::now();
        while !away(&n.core.snapshot().await.unwrap()) {
            assert!(started.elapsed() < Duration::from_secs(5), "{} doesn't say it's away", n.name);
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }
    // Away for longer than a speed line's window (and until the old link is
    // given up), then back.
    tokio::time::sleep(Duration::from_secs(14)).await;
    let speed_lines = || {
        [
            lines_with(&["Resumed Mac", "MB/s over the last 10 s"]),
            lines_with(&["Resumed PC", "MB/s over the last 10 s"]),
        ]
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

// ---- §1.7: the check of what already arrived never starves the link -------------------

/// The receiver re-reads what it already has before it continues. That work
/// runs off the link's tasks, so pings keep flowing however long it takes:
/// here it takes 8 s, longer than a new link's grace and the silence limit
/// together (4 s + 2.5 s).
#[tokio::test]
async fn a_slow_check_of_what_already_arrived_does_not_drop_the_link() {
    capture_logs();
    let mut mac = start("Cutting Mac", |c| c.fault_cut_at = Some(5 * 1024 * 1024)).await;
    let mut pc = start("Checking PC", |c| c.fault_restore_delay = Some(Duration::from_secs(8))).await;
    pair(&mut mac, &mut pc).await;
    let src = mac.dir.path().join("out/video.bin");
    write_file(&src, 12 * 1024 * 1024, 9);
    mac.core.send(&pc.id().await, vec![src.clone()]).await.unwrap();
    pc.wait_for("offer", |s| phase(s) == Some(TransferPhase::Offered)).await;
    pc.accept(false).await;

    let long = Duration::from_secs(60);
    let done = |s: &Snapshot| matches!(phase(s), Some(TransferPhase::Done | TransferPhase::Failed));
    let sent = mac.wait_for_within(long, "sender done", done).await;
    let got = pc.wait_for_within(long, "receiver done", done).await;
    assert_eq!(phase(&got), Some(TransferPhase::Done), "{:?}", got.transfers.last().and_then(|t| t.failure.clone()));
    assert_eq!(phase(&sent), Some(TransferPhase::Done));
    assert_eq!(std::fs::read(pc.received().join("video.bin")).unwrap(), std::fs::read(&src).unwrap());
    let logs = [mac.drain_logs(), pc.drain_logs()].concat();
    assert!(mac.core.link_stats().await.outages.values().sum::<u64>() > 0, "the cut came first");
    let dropped: Vec<_> = logs.iter().filter(|l| l.contains("nothing heard for")).collect();
    assert!(dropped.is_empty(), "the link was dropped during the check: {dropped:?}");
}

// ---- how often it's tried (Mission 11 §2.4; `effort.rs` has the table) ----------------------

/// How many rounds of tries there were, and how far off the next is (ms).
fn gap(s: &Snapshot) -> Option<(u32, u64)> {
    let r = s.peers.iter().find(|p| p.paired)?.reach.as_ref()?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as u64;
    Some((r.attempts, r.next_try_ms?.saturating_sub(now)))
}

/// While a transfer waits for the computer it's tried every second, with the
/// window closed too (without a transfer the fifth try is 15 s after the first).
#[tokio::test]
async fn a_transfer_that_waits_is_tried_every_second_with_the_window_closed() {
    let mut mac = start("Waiting Mac", |c| c.fault_rate = Some(2 * 1024 * 1024)).await;
    let mut pc = start("Away PC", |_| {}).await;
    pair(&mut mac, &mut pc).await;
    let src = mac.dir.path().join("out/long.bin");
    write_file(&src, 30 * 1024 * 1024, 4);
    mac.core.send(&pc.id().await, vec![src]).await.unwrap();
    pc.wait_for("offer", |s| phase(s) == Some(TransferPhase::Offered)).await;
    pc.accept(false).await;
    mac.wait_for_within(Duration::from_secs(20), "moving", |s| s.transfers.last().is_some_and(|t| t.bytes > 1_000_000))
        .await;
    mac.core.set_showing(false).await;
    // The PC goes away (its app quits): the transfer waits on the Mac.
    pc.core.shutdown().await;
    mac.wait_for_within(Duration::from_secs(10), "paused", |s| phase(s) == Some(TransferPhase::Paused)).await;
    let began = Instant::now();
    let seen =
        mac.wait_for_within(Duration::from_secs(12), "seven rounds", |s| gap(s).is_some_and(|(n, _)| n >= 7)).await;
    let (n, wait_ms) = gap(&seen).unwrap();
    eprintln!("{n} rounds in {:?}, the next is {wait_ms} ms away", began.elapsed());
    // (A second apart by plan; one may go out up to a quarter second early: `effort::EARLY`)
    assert!(wait_ms <= 1_300, "a transfer waits, but the next try is {wait_ms} ms away");
}

/// The window is closed, so the tries have thinned out; opening it tries at once.
#[tokio::test]
async fn opening_the_window_tries_at_once_instead_of_waiting_out_the_gap() {
    let mut mac = start("Trying Mac", |_| {}).await;
    let mut pc = start("Trying PC", |_| {}).await;
    pair(&mut mac, &mut pc).await;
    mac.core.set_showing(false).await;
    let (pc_id, port) = (pc.id().await, pc.port);
    pc.core.shutdown().await;
    mac.wait_for_within(Duration::from_secs(30), "a long gap", |s| {
        gap(s).is_some_and(|(n, left)| n >= 4 && left > 5_000)
    })
    .await;
    // The PC is back (nothing tells the Mac; the PC itself looks for the Mac
    // nowhere useful).
    set_known_addrs(pc.dir.path(), &["127.0.0.1:9".to_string()]);
    let mut pc = start_in("Trying PC", pc.dir, |c| c.port = port).await;
    let started = Instant::now();
    mac.core.set_showing(true).await;
    while mac.core.link_stats().await.links.get(&pc_id).is_none_or(|n| *n == 0) {
        assert!(started.elapsed() < Duration::from_secs(3), "not connected yet");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    eprintln!("the window opened: connected in {:?}", started.elapsed());
    // (it was shown as away, so the tile says so once it has stayed for five seconds: Mission 12 §21)
    mac.wait_for_within(Duration::from_secs(8), "the tile", paired_online).await;
    pc.wait_for("the PC too", paired_online).await;
    // …and the connecting period is over: nothing to report.
    assert!(mac.core.snapshot().await.unwrap().peers.iter().all(|p| p.reach.is_none()));
    // Harmless once connected: nothing is dialled, nothing changes.
    let before = mac.core.link_stats().await;
    mac.core.set_showing(false).await;
    mac.core.set_showing(true).await;
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert_eq!(mac.core.link_stats().await, before, "no try, no second link");
    // One disconnected on purpose is left alone.
    mac.core.set_connected(&pc_id, false).await;
    mac.wait_for("disconnected", |s| s.peers.iter().any(|p| p.disconnected)).await;
    let before = mac.core.link_stats().await.dials;
    mac.core.set_showing(false).await;
    mac.core.set_showing(true).await;
    mac.core.retry_discovery().await;
    tokio::time::sleep(Duration::from_millis(1200)).await;
    assert_eq!(mac.core.link_stats().await.dials, before, "disconnected on purpose: nothing connects it");
}

// ---- an address that doesn't answer (Mission 11 §2.4) ---------------------------------------------------

/// The Mac's only address for the PC accepts and says nothing: a try there
/// waits for seconds. The next one doesn't wait for it (the network may be
/// back since), but there are never more than two at once; and when the
/// network changes, the ones from the old network end and new ones start.
#[tokio::test]
async fn an_address_that_says_nothing_has_two_tries_at_most_and_a_network_change_starts_over() {
    let (mac, pc) = paired_and_stopped("Changing Mac", "Silent PC").await;
    drop(pc);
    let tarpit = Tarpit::start().await;
    set_known_addrs(mac.dir.path(), &[tarpit.addr.to_string()]);
    let mac = start_in("Changing Mac", mac.dir, |c| c.port = free_tcp_port()).await;
    tokio::time::sleep(Duration::from_millis(4500)).await;
    let made = tarpit.made();
    assert!(made >= 2, "the second didn't wait for the first: {made} in 4.5 s");
    assert_eq!(tarpit.most_open(), 2, "never more than two at once");

    mac.core.network_changed().await;
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(tarpit.open(), 1, "the old ones ended, a new one began");
    assert!(tarpit.made() > made);
}

/// A key that gets mashed mustn't start a round of tries and a broadcast for
/// every press: presses within a second of the last one are one press.
#[tokio::test]
async fn pressing_look_again_over_and_over_is_one_press_not_thirty() {
    let mut mac = start("Mashing Mac", |_| {}).await;
    let mut pc = start("Mashed PC", |_| {}).await;
    pair(&mut mac, &mut pc).await;
    pc.core.shutdown().await;
    mac.wait_for_within(Duration::from_secs(20), "the PC to be lost", |s| {
        s.peers.iter().any(|p| p.paired && !p.online)
    })
    .await;
    let _ = mac.drain_logs();
    for _ in 0..30 {
        mac.core.retry_discovery().await;
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    let rounds = mac.drain_logs().iter().filter(|l| l.contains("Looking again")).count();
    assert_eq!(rounds, 1, "for 30 presses in half a second");
}

// ---- Mission 12 §43: what the network card says when a send changes pace -------------

/// The owner's 10 GB began at 3 MB/s and went at 20 a minute later, and the log couldn't say why. Both
/// sides write down how fast their connection is when it begins, when its speed has doubled, and when it
/// has halved. (Between two programs on one computer there's no card to ask: that's what it says then.)
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_send_that_changes_pace_says_so_on_both_sides() {
    capture_logs();
    let (air, port) = (Air::new(), free_tcp_port());
    let front = air.front(format!("127.0.0.1:{port}").parse().unwrap()).await;
    let told = front.port();
    let mut mac = start("Pacing Mac", |_| {}).await;
    let mut pc = start("Pacing PC", |c| (c.port, c.fault_told_port) = (port, Some(told))).await;
    pair_via(&mut pc, &mut mac, &front.addr.to_string()).await;
    let file = mac.dir.path().join("long.mov");
    std::fs::write(&file, vec![7u8; 200_000_000]).unwrap();
    air.set_rate(3_000_000);
    mac.core.send(&pc.id().await, vec![file]).await.unwrap();
    pc.wait_for("the offer", |s| s.transfers.first().is_some_and(|t| t.phase == TransferPhase::Offered)).await;
    pc.accept(false).await;
    for rate in [3_000_000, 12_000_000, 3_000_000] {
        air.set_rate(rate);
        tokio::time::sleep(Duration::from_secs(9)).await;
    }
    mac.cancel().await;
    for other in ["Pacing PC", "Pacing Mac"] {
        let begins = lines_with(&[&format!("speed {other}: begins, over ")]);
        assert_eq!(begins.len(), 1, "{begins:?}");
        let changes = lines_with(&[&format!("speed {other}: from "), " MB/s, over "]);
        let of = |l: &String| -> (f64, f64) {
            let mut numbers = l.split("from ").nth(1).unwrap().split(' ').filter_map(|w| w.parse().ok());
            (numbers.next().unwrap(), numbers.next().unwrap())
        };
        let changes: Vec<(f64, f64)> = changes.iter().map(of).collect();
        assert!(changes.iter().any(|(a, b)| *b >= 2.0 * a), "{other}: it never doubled: {changes:?}");
        assert!(changes.last().is_some_and(|(a, b)| *b <= a / 2.0), "{other}: it never halved: {changes:?}");
        assert!(changes.len() <= 4, "{other}: said too often: {changes:?}");
    }
}
