//! Mission 11 §13.6: big numbers, again and again. Ten deliveries of a
//! thousand files in a row, there and back: what one of them took is free
//! again afterwards. Both computers are in this process, and nothing else is.

#![cfg(target_os = "linux")]

mod common;

use std::path::{Path, PathBuf};
use std::time::Duration;

use common::{TestNode, pair, start};
use portal_core::events::{Snapshot, TransferPhase};
use portal_core::model::Incoming;

const FILES: usize = 1000;

/// What this process holds in memory (MB)
fn holds() -> f64 {
    let pages: f64 = std::fs::read_to_string("/proc/self/statm").unwrap().split(' ').nth(1).unwrap().parse().unwrap();
    pages * 4096.0 / 1_000_000.0
}

fn folder(node: &TestNode, name: &str) -> PathBuf {
    let at = node.dir.path().join("out").join(name);
    std::fs::create_dir_all(&at).unwrap();
    for i in 0..FILES {
        std::fs::write(at.join(format!("photo {i:04}.jpg")), vec![i as u8; 2000]).unwrap();
    }
    at
}

fn over(s: &Snapshot) -> bool {
    s.next.is_empty() && s.transfers.iter().all(|t| t.phase == TransferPhase::Done)
}

async fn goes(from: &mut TestNode, to: &mut TestNode, name: &str) {
    let what = folder(from, name);
    let there = to.received().join(name).join(format!("photo {:04}.jpg", FILES - 1));
    let whole = |at: &Path| at.metadata().is_ok_and(|m| m.len() == 2000);
    from.core.send(&to.id().await, vec![what]).await.unwrap();
    let long = Duration::from_secs(60);
    to.wait_for_within(long, "it's there", |s| over(s) && whole(there.as_path())).await;
    from.wait_for_within(long, "it's sent", over).await;
}

#[tokio::test]
async fn ten_deliveries_in_a_row_leave_nothing_in_memory() {
    let mut a = start("Mac", |_| {}).await;
    let mut b = start("PC", |_| {}).await;
    pair(&mut a, &mut b).await;
    a.core.set_incoming(&b.id().await, Incoming::Always).await;
    b.core.set_incoming(&a.id().await, Incoming::Always).await;
    let mut held = Vec::new();
    for i in 0..10 {
        if i % 2 == 0 {
            goes(&mut a, &mut b, &format!("delivery {i}")).await;
        } else {
            goes(&mut b, &mut a, &format!("delivery {i}")).await;
        }
        (a.drain_logs(), b.drain_logs());
        held.push(holds());
    }
    println!("after each of ten deliveries of {FILES} files: {held:.0?} MB");
    // (the first few fill what's kept for the next one)
    let (early, late) = (held[3], held[9]);
    assert!(late - early < 25.0, "it grows with every delivery: {held:.0?} MB");
}
