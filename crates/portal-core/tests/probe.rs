//! What a cloud file does to a send of beta.5's kind (Mission 12 §36): looked at before anything is changed.
mod common;
use std::sync::{Arc, Mutex};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};
use common::{TestNode, Transfers, pair_ours, start};
use portal_core::events::{Snapshot, TransferPhase, TransferView};
use portal_core::node::Config;
use portal_core::transfer::journal::Stopped;
use portal_core::transfer::send::InCloud;
const S: Duration = Duration::from_secs(1);
fn view(s: &Snapshot) -> TransferView { s.transfer().cloned().expect("a transfer") }
fn over(s: &Snapshot) -> bool { s.transfer().is_some_and(|t| matches!(t.phase, TransferPhase::Done | TransferPhase::Failed | TransferPhase::Cancelled) && t.shown.is_none()) }
async fn two(takes: Duration, stall: Duration) -> (TestNode, TestNode, Arc<InCloud>) {
    let cloud = Arc::new(InCloud { file: "b.heic".into(), takes, fails: None, came: AtomicBool::new(false), read: Mutex::default() });
    let up = cloud.clone();
    let mut mac = start("MacBook Pro", move |c: &mut Config| (c.stall, c.fault_cloud) = (stall, Some(up))).await;
    let mut pc = start("Desk PC", move |c| c.stall = stall).await;
    let addr = mac.addr().parse().unwrap();
    pair_ours(&mut mac, &mut pc, addr).await;
    let out = mac.dir.path().join("out");
    std::fs::create_dir_all(&out).unwrap();
    for (n, len) in [("a.heic", 1000), ("b.heic", 2000), ("c.heic", 3000)] { std::fs::write(out.join(n), vec![1u8; len]).unwrap(); }
    let id = pc.id().await;
    mac.core.send(&id, ["a.heic", "b.heic", "c.heic"].map(|n| out.join(n)).to_vec()).await.unwrap();
    for _ in 0..300 { if !cloud.read.lock().unwrap().is_empty() { break } tokio::time::sleep(Duration::from_millis(10)).await; }
    (mac, pc, cloud)
}
fn reads(c: &InCloud) -> usize { c.read.lock().unwrap().len() }
#[tokio::test]
#[should_panic(expected = "never")]
async fn a_sent_before_b_came() {
    let (_mac, pc, cloud) = two(3 * S, 60 * S).await;
    tokio::time::sleep(S).await;
    let t = view(&pc.core.snapshot().await.unwrap());
    eprintln!("PROBE order: {} bytes are there while b.heic is still being fetched ({} readings)", t.bytes, reads(&cloud));
    panic!("looked");
}
#[tokio::test]
#[should_panic(expected = "never")]
async fn cancel() {
    let (mut mac, mut pc, cloud) = two(20 * S, 60 * S).await;
    let t = Instant::now();
    mac.cancel().await;
    mac.wait_for_within(30 * S, "over", over).await; let here = t.elapsed();
    pc.wait_for_within(30 * S, "over", over).await;
    eprintln!("PROBE cancel: here after {here:?}, there after {:?}; the reading still runs: {}", t.elapsed(), cloud.read.lock().unwrap()[0].1.is_none());
    panic!("looked");
}
#[tokio::test]
#[should_panic(expected = "never")]
async fn pause_and_resume() {
    let (mut mac, mut pc, cloud) = two(6 * S, 60 * S).await;
    let tid = view(&mac.core.snapshot().await.unwrap()).id;
    mac.core.pause(tid).await;
    mac.wait_for("paused", |s| view(s).phase == TransferPhase::Paused).await;
    pc.wait_for("paused", |s| view(s).phase == TransferPhase::Paused).await;
    mac.core.resume(tid).await;
    mac.wait_for_within(40 * S, "over", over).await;
    eprintln!("PROBE pause and resume: {} readings of one file", reads(&cloud));
    panic!("looked");
}
#[tokio::test]
#[should_panic(expected = "never")]
async fn quit() {
    let (mac, _pc, cloud) = two(20 * S, 60 * S).await;
    let t = Instant::now();
    mac.core.shutdown_for(Stopped::Quit).await;
    eprintln!("PROBE quit: after {:?}; the reading still runs: {}", t.elapsed(), cloud.read.lock().unwrap()[0].1.is_none());
    panic!("looked");
}
#[tokio::test]
#[should_panic(expected = "never")]
async fn ten_times_the_patience() {
    let (mut mac, mut pc, _c) = two(20 * S, 2 * S).await;
    let mut seen = Vec::new();
    let t = Instant::now();
    while t.elapsed() < 45 * S {
        let (m, p) = (view(&mac.core.snapshot().await.unwrap()), view(&pc.core.snapshot().await.unwrap()));
        let now = (m.phase, m.shown, m.cloud.is_some(), p.phase, p.shown);
        if seen.last() != Some(&now) { seen.push(now); eprintln!("PROBE long wait, {:.1} s: {now:?}", t.elapsed().as_secs_f32()); }
        if m.phase == TransferPhase::Done { break }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    mac.wait_for_within(30 * S, "over", over).await;
    pc.wait_for_within(30 * S, "over", over).await;
    let o: u64 = mac.core.link_stats().await.outages.values().sum();
    eprintln!("PROBE long wait: over after {:?}, {o} outages, {:?}", t.elapsed(), view(&mac.core.snapshot().await.unwrap()).phase);
    panic!("looked");
}
