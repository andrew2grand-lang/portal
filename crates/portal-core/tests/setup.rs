//! Mission 08 §1.3: the moments between an offer and the first bytes. The
//! owner’s Mac, 5 Dec 12:52: a 949-byte .ics was accepted at 12:52:06.518, but
//! "stream receiving" came only at 12:52:09.046, and the sender closed the
//! link at 12:52:08.932 ("nothing heard for 2.5 s"). Then the two looped:
//! the receiver held a resume record, the sender only an offer.
//!
//! These run on a multi-threaded runtime, like the app's.
mod common;

use std::time::{Duration, Instant};

use common::relay::{Relay, Shape};
use common::{TestNode, Transfers, start};
use portal_core::events::{Snapshot, TransferPhase};
use portal_core::model::Incoming;

fn phase(s: &Snapshot) -> Option<TransferPhase> {
    s.transfer().map(|t| t.phase)
}

fn done(s: &Snapshot) -> bool {
    phase(s) == Some(TransferPhase::Done)
}

fn ended(s: &Snapshot) -> bool {
    matches!(phase(s), Some(TransferPhase::Done | TransferPhase::Failed | TransferPhase::Cancelled))
}

async fn always_from(receiver: &mut TestNode, sender: &TestNode) {
    let id = sender.id().await;
    receiver.core.set_incoming(&id, Incoming::Always).await;
    receiver.wait_for("always", |s| s.peers.iter().any(|p| p.id == id && p.incoming == Incoming::Always)).await;
}

fn dropped(logs: &[String]) -> Vec<&String> {
    logs.iter().filter(|l| l.contains("nothing heard for") || l.contains("Lost the connection")).collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_receiver_that_takes_3s_to_set_up_does_not_drop() {
    let mut mac = start("MacBook Air", |_| {}).await;
    let mut neo = start("MacBook Neo", |c| c.fault_setup_delay = Some(Duration::from_secs(3))).await;
    common::pair(&mut neo, &mut mac).await;
    always_from(&mut neo, &mac).await;
    let file = mac.dir.path().join("20261201141302.ics");
    std::fs::write(&file, vec![b'x'; 949]).unwrap();
    let neo_id = neo.id().await;
    mac.core.send(&neo_id, vec![file]).await.unwrap();
    neo.wait_for_within(Duration::from_secs(15), "received", done).await;
    mac.wait_for_within(Duration::from_secs(5), "sent", done).await;
    let logs = [mac.drain_logs(), neo.drain_logs()].concat();
    assert!(dropped(&logs).is_empty(), "the link dropped during setup: {:#?}", dropped(&logs));
}

fn numbered(s: &str) -> bool {
    s.starts_with("Ithmo ") && s.contains(" – from ")
}

fn names_in(dir: &std::path::Path) -> Vec<String> {
    std::fs::read_dir(dir)
        .map(|r| r.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned()).collect())
        .unwrap_or_default()
}

async fn numbered_mode(node: &mut TestNode) {
    node.core
        .update_settings(portal_core::node::SettingsPatch {
            receive_mode: Some(portal_core::store::ReceiveMode::Numbered),
            ..Default::default()
        })
        .await;
    node.wait_for("numbered", |s| s.me.receive_mode == portal_core::store::ReceiveMode::Numbered).await;
}

/// The .ics case: the first transfer after switching to "a new folder each
/// time" arrives at once, in "Ithmo 001".
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_first_transfer_in_numbered_mode_is_quick() {
    let mut mac = start("MacBook Air", |_| {}).await;
    let mut neo = start("MacBook Neo", |_| {}).await;
    common::pair(&mut neo, &mut mac).await;
    always_from(&mut neo, &mac).await;
    numbered_mode(&mut neo).await;
    let file = mac.dir.path().join("20261201141302.ics");
    std::fs::write(&file, vec![b'x'; 949]).unwrap();
    let started = Instant::now();
    mac.core.send(&neo.id().await, vec![file]).await.unwrap();
    neo.wait_for("received", done).await;
    assert!(started.elapsed() < Duration::from_millis(1500), "took {:?}", started.elapsed());
    let receive = neo.received();
    assert!(names_in(&receive).iter().any(|n| n.starts_with("Ithmo 001")), "{:?}", names_in(&receive));
}

/// 12:52–12:54: after the link dropped, the receiver held a resume record and
/// the sender only its offer (the accept never reached it). Nothing moved
/// until a person cancelled. Now the sender takes the receiver's resume as
/// the accept it missed, and the file arrives.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_reconnect_where_the_sender_has_only_an_offer_finishes() {
    let mut neo = start("MacBook Neo", |_| {}).await;
    let relay = Relay::start(neo.addr().parse().unwrap(), Shape::default()).await;
    let only_dials = |c: &mut portal_core::Config| {
        c.port = common::free_tcp_port();
        c.fault_listen_after = Some(Duration::from_secs(3600));
    };
    let mut air = start("MacBook Air", only_dials).await;
    common::pair_via(&mut neo, &mut air, &relay.addr.to_string()).await;
    air.core.shutdown().await;
    common::set_known_addrs(air.dir.path(), &[relay.addr.to_string()]);
    let mut air = common::start_in("MacBook Air", air.dir, only_dials).await;
    air.wait_for("back through the relay", common::paired_online).await;

    let file = air.dir.path().join("20261201141302.ics");
    std::fs::write(&file, vec![b'x'; 949]).unwrap();
    air.core.send(&neo.id().await, vec![file]).await.unwrap();
    neo.wait_for("offered", |s| phase(s) == Some(TransferPhase::Offered)).await;
    relay.drop_out();
    neo.accept(false).await;
    // Both say so (Mission 11 §2.8), and the old link is given up in the end
    let away = |s: &Snapshot| s.transfer().and_then(|t| t.shown).is_some_and(|s| s.away());
    neo.wait_for_within(Duration::from_secs(4), "said there", away).await;
    air.wait_for_within(Duration::from_secs(4), "said here", away).await;
    let paused = |s: &Snapshot| phase(s) == Some(TransferPhase::Paused);
    neo.wait_for_within(Duration::from_secs(20), "its link gone", paused).await;
    relay.come_back();
    neo.wait_for_within(Duration::from_secs(20), "received after the reconnect", done).await;
    air.wait_for_within(Duration::from_secs(5), "sent", done).await;
}

/// Cancel while the receiver is still setting up, from the receiver: the
/// sender hears at once, and no empty numbered folder is left behind.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn cancel_during_setup_from_the_receiver() {
    let mut mac = start("MacBook Air", |_| {}).await;
    let mut neo = start("MacBook Neo", |c| c.fault_setup_delay = Some(Duration::from_millis(1500))).await;
    common::pair(&mut neo, &mut mac).await;
    always_from(&mut neo, &mac).await;
    numbered_mode(&mut neo).await;
    let file = mac.dir.path().join("notes.txt");
    std::fs::write(&file, b"hello").unwrap();
    mac.core.send(&neo.id().await, vec![file]).await.unwrap();
    neo.wait_for("accepted, setting up", |s| s.transfer().is_some_and(|t| t.accepting)).await;
    neo.cancel().await;
    mac.wait_for_within(Duration::from_secs(4), "told", |s| phase(s) == Some(TransferPhase::Cancelled)).await;
    neo.wait_for_within(Duration::from_secs(4), "ended", ended).await;
    tokio::time::sleep(Duration::from_millis(2000)).await;
    let left: Vec<String> = names_in(&neo.received()).into_iter().filter(|n| numbered(n)).collect();
    assert!(left.is_empty(), "an empty numbered folder was left: {left:?}");
    common::assert_nothing_partial(&neo.received()).await;
}

/// The same, cancelled by the sender while the receiver sets up.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn cancel_during_setup_from_the_sender() {
    let mut mac = start("MacBook Air", |_| {}).await;
    let mut neo = start("MacBook Neo", |c| c.fault_setup_delay = Some(Duration::from_millis(1500))).await;
    common::pair(&mut neo, &mut mac).await;
    always_from(&mut neo, &mac).await;
    numbered_mode(&mut neo).await;
    let file = mac.dir.path().join("notes.txt");
    std::fs::write(&file, b"hello").unwrap();
    mac.core.send(&neo.id().await, vec![file]).await.unwrap();
    neo.wait_for("offered there", |s| s.transfer().is_some()).await;
    mac.cancel().await;
    neo.wait_for_within(Duration::from_secs(5), "told", |s| {
        matches!(phase(s), Some(TransferPhase::Cancelled | TransferPhase::Failed)) || s.transfer().is_none()
    })
    .await;
    tokio::time::sleep(Duration::from_millis(2500)).await;
    let left: Vec<String> = names_in(&neo.received()).into_iter().filter(|n| numbered(n)).collect();
    assert!(left.is_empty(), "an empty numbered folder was left: {left:?}");
    common::assert_nothing_partial(&neo.received()).await;
}

/// A file that can't be read, one deleted after the offer, and an empty one:
/// the sender says which, the rest arrive, and the link stays up.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn unreadable_vanished_and_empty_files_end_cleanly() {
    use std::os::unix::fs::PermissionsExt;
    let mut mac = start("MacBook Air", |_| {}).await;
    let mut neo = start("MacBook Neo", |_| {}).await;
    common::pair(&mut neo, &mut mac).await;
    let dir = mac.dir.path().join("Trip");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.txt"), b"first").unwrap();
    std::fs::write(dir.join("empty.txt"), b"").unwrap();
    std::fs::write(dir.join("locked.txt"), b"secret").unwrap();
    std::fs::write(dir.join("gone.txt"), b"soon gone").unwrap();
    std::fs::write(dir.join("z.txt"), b"last").unwrap();
    std::fs::set_permissions(dir.join("locked.txt"), std::fs::Permissions::from_mode(0o000)).unwrap();
    mac.core.send(&neo.id().await, vec![dir.clone()]).await.unwrap();
    neo.wait_for("offered", |s| phase(s) == Some(TransferPhase::Offered)).await;
    std::fs::remove_file(dir.join("gone.txt")).unwrap();
    neo.accept(false).await;
    let s = neo.wait_for_within(Duration::from_secs(10), "ended", ended).await;
    let m = mac.wait_for_within(Duration::from_secs(5), "ended", ended).await;
    let _ = std::fs::set_permissions(dir.join("locked.txt"), std::fs::Permissions::from_mode(0o644));
    assert_eq!(phase(&s), Some(TransferPhase::Done), "{:?}", s.transfer().map(|t| &t.failure));
    let got = neo.received().join("Trip");
    assert_eq!(std::fs::read(got.join("a.txt")).unwrap(), b"first");
    assert_eq!(std::fs::read(got.join("z.txt")).unwrap(), b"last");
    assert_eq!(std::fs::read(got.join("empty.txt")).unwrap(), b"");
    assert!(!got.join("locked.txt").exists() && !got.join("gone.txt").exists());
    let logs = mac.drain_logs();
    assert!(logs.iter().any(|l| l.contains("Couldn’t read Trip/locked.txt")), "{logs:#?}");
    assert!(logs.iter().any(|l| l.contains("Couldn’t read Trip/gone.txt")), "{logs:#?}");
    assert!(common::paired_online(&m), "the link stayed up");
    // (Mission 12 §37: "Sent 3 of 5", not a line about what was left out)
    for t in [s.transfer(), m.transfer()] {
        let missed = t.and_then(|t| t.missed.as_ref()).map(|m| (m.files, m.of));
        assert_eq!(missed, Some((2, 5)), "both sides say that 2 of 5 didn't go");
    }
}

/// §1.7: a 1 KB file finishes in well under the reported second, whichever
/// side opened the connection (the Air's slow sends were on a link the other
/// computer had dialled). Here 20-25 ms; the limit is 0.5 s because a shared
/// Windows CI machine (Defender scans each new file) took up to 261 ms, and
/// half a second still catches a one-second delay. One of three may take longer
/// there (0.7 s once, between five of 0.05 to 0.2): a delay of ours is in all.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_1kb_file_finishes_quickly_whichever_side_dialled() {
    let mut a = start("MacBook Air", |_| {}).await;
    let mut b = start("MacBook Neo", |_| {}).await;
    // b dials a: a's end of the link is the accepted one.
    common::pair(&mut a, &mut b).await;
    always_from(&mut a, &b).await;
    always_from(&mut b, &a).await;
    let (ida, idb) = (a.id().await, b.id().await);
    let mut times = Vec::new();
    for round in 0..6 {
        let (from, to, to_id) = if round % 2 == 0 { (&a, &mut b, &idb) } else { (&b, &mut a, &ida) };
        let name = format!("note-{round}.txt");
        let file = from.dir.path().join(&name);
        std::fs::write(&file, vec![b'k'; 1024]).unwrap();
        // (this very one: what it has sent itself goes into its History a moment later, too)
        let here = |s: &Snapshot| {
            s.transfers.iter().any(|t| t.phase == TransferPhase::Done && t.items.iter().any(|i| i.name == name))
        };
        let started = Instant::now();
        from.core.send(to_id, vec![file]).await.unwrap();
        to.wait_for("received", here).await;
        times.push(started.elapsed());
    }
    eprintln!("1 KB, send → saved: {times:?}");
    for side in 0..2 {
        let mut its: Vec<_> = times.iter().skip(side).step_by(2).collect();
        its.sort();
        assert!(*its[1] < Duration::from_millis(500), "{times:?}");
    }
}
