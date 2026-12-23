//! Mission 08 §1.6: many small files (Excel.app: 37,821 files averaging
//! ~71 KB) stopped and went: "Nothing has moved for 2 seconds… waiting" at 1 %,
//! 24 % and 25 %, for up to 13 s. Over loopback, `SMALL_FILES` files of
//! 1–100 KB (default 3,000; the brief's run is 20,000) must move without the
//! window saying anything else than that they do. Prints the throughput.
mod common;

use std::time::{Duration, Instant};

use common::{Transfers, start};
use portal_core::events::{Snapshot, TransferPhase};
use portal_core::model::Incoming;

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn many_small_files_move_without_waiting() {
    let n: usize = std::env::var("SMALL_FILES").ok().and_then(|v| v.parse().ok()).unwrap_or(3000);
    let mut mac = start("MacBook Air", |_| {}).await;
    let mut neo = start("MacBook Neo", |_| {}).await;
    common::pair(&mut neo, &mut mac).await;
    let mac_id = mac.id().await;
    neo.core.set_incoming(&mac_id, Incoming::Always).await;
    neo.wait_for("always", |s| s.peers.iter().any(|p| p.id == mac_id && p.incoming == Incoming::Always)).await;

    let root = mac.dir.path().join("Microsoft Excel.app");
    let mut x: u32 = 0x9e37_79b9;
    let mut total = 0u64;
    for i in 0..n {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        let len = 1024 + (x as usize % (99 * 1024));
        let dir = root.join(format!("Contents/Frameworks/F{}/Resources", i / 400));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(format!("r{i}.dat")), vec![(i % 251) as u8; len]).unwrap();
        total += len as u64;
    }
    let started = Instant::now();
    mac.core.send(&neo.id().await, vec![root]).await.unwrap();
    // Every state either window showed on the way
    let seen = std::cell::RefCell::new(std::collections::BTreeSet::new());
    let watched = |s: &Snapshot| {
        seen.borrow_mut().extend(s.transfer().and_then(|t| t.shown).map(|x| format!("{x:?}")));
        s.transfer().is_some_and(|t| matches!(t.phase, TransferPhase::Done | TransferPhase::Failed))
    };
    let (sent, s) = tokio::join!(
        mac.wait_for_within(Duration::from_secs(900), "sent", watched),
        neo.wait_for_within(Duration::from_secs(900), "received", watched),
    );
    drop(sent);
    let secs = started.elapsed().as_secs_f64();
    assert_eq!(s.transfer().unwrap().phase, TransferPhase::Done);
    eprintln!(
        "{n} files, {:.1} MB in {secs:.1} s: {:.1} MB/s, {:.0} files/s; shown: {:?}",
        total as f64 / 1e6,
        total as f64 / 1e6 / secs,
        n as f64 / secs,
        seen.borrow()
    );
    assert_eq!(seen.into_inner().into_iter().collect::<Vec<_>>(), ["Moving"]);
}
