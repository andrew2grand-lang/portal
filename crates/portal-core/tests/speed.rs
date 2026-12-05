//! Mission 04 §1.2: the sender's progress is what the receiver confirmed,
//! "Working out time left…" comes first, and the speed shown is close to the
//! real one. Two cores in one process, loopback, the sender held to 8 MB/s.

mod common;

use std::time::{Duration, Instant};

use portal_core::events::{Event, ProgressView};
use portal_core::transfer::estimate::Eta;

const MB: u64 = 1_000_000;

#[tokio::test]
async fn the_sender_measures_what_arrived_and_works_out_time_left_first() {
    let mut mac = common::start("Mac", |c| c.fault_rate = Some(8 * MB)).await;
    let mut pc = common::start("PC", |c| c.fault_free_space = Some(u64::MAX / 4)).await;
    common::pair(&mut mac, &mut pc).await;
    pc.core.set_incoming(&mac.id().await, portal_core::model::Incoming::Always).await;
    let src = mac.dir.path().join("big.bin");
    std::fs::write(&src, vec![7u8; (72 * MB) as usize]).unwrap();
    mac.drain_logs();
    let to = pc.id().await;
    mac.core.send(&to, vec![src]).await.unwrap();

    let started = Instant::now();
    let mut seen: Vec<(Duration, ProgressView)> = Vec::new();
    let deadline = started + Duration::from_secs(30);
    while Instant::now() < deadline {
        match tokio::time::timeout(Duration::from_millis(200), mac.events.recv()).await {
            Ok(Some(Event::Progress(p))) => {
                let done = p.bytes == p.total;
                seen.push((started.elapsed(), p));
                if done {
                    break;
                }
            }
            Ok(Some(_)) | Err(_) => {}
            Ok(None) => panic!("core stopped"),
        }
    }
    assert!(seen.len() > 20, "progress events: {}", seen.len());
    let first = seen[0].0;
    // The first seconds of the run: time left is being worked out, speed not shown yet.
    for (at, p) in &seen {
        if *at < first + Duration::from_secs(4) {
            assert_eq!(p.eta, Eta::WorkingOut, "at {at:?}");
        }
        if *at < first + Duration::from_millis(1500) {
            assert_eq!(p.speed, None, "at {at:?}");
        }
    }
    // Later: a speed within 25 % of the 8 MB/s it's held to, from confirmed bytes.
    let late: Vec<f64> =
        seen.iter().filter(|(at, _)| *at > first + Duration::from_secs(4)).filter_map(|(_, p)| p.speed).collect();
    assert!(!late.is_empty(), "a speed is shown after a few seconds");
    for s in &late {
        assert!((*s - 8e6).abs() < 2e6, "speed {s} vs 8 MB/s");
    }
    assert!(seen.iter().any(|(_, p)| p.eta != Eta::WorkingOut), "time left is shown once worked out");
}

/// §3: the single-stream path, measured (not a pass/fail check): one 512 MiB
/// file, send → saved, over loopback, five times, each run's files removed
/// and a short rest between runs (the disk dominates otherwise). Prints each
/// run and the median. Run by hand on a quiet machine:
/// `cargo test --release -p portal-core --test speed single_stream -- --ignored --nocapture`.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "a measurement: run by hand on a quiet machine"]
async fn single_stream_loopback_throughput() {
    let mut mac = common::start("Mac", |_| {}).await;
    let mut pc = common::start("PC", |c| c.fault_free_space = Some(u64::MAX / 4)).await;
    common::pair(&mut mac, &mut pc).await;
    pc.core.set_incoming(&mac.id().await, portal_core::model::Incoming::Always).await;
    let size = 512 * 1024 * 1024usize;
    // Not all one byte: a pattern nothing along the way could shortcut
    let data: Vec<u8> = (0..size).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8).collect();
    let to = pc.id().await;
    let received = pc.dir.path().join("Received");
    let mut rates = Vec::new();
    for run in 0..5 {
        let src = mac.dir.path().join(format!("big-{run}.bin"));
        std::fs::write(&src, &data).unwrap();
        tokio::time::sleep(Duration::from_secs(2)).await;
        let before = pc.core.snapshot().await.unwrap().history_count;
        let started = Instant::now();
        mac.core.send(&to, vec![src.clone()]).await.unwrap();
        pc.wait_for_within(Duration::from_secs(120), "saved", |s| s.history_count > before).await;
        rates.push((size as f64 / started.elapsed().as_secs_f64() / MB as f64).round());
        let _ = std::fs::remove_file(&src);
        let _ = std::fs::remove_dir_all(&received);
    }
    let mut sorted = rates.clone();
    sorted.sort_by(f64::total_cmp);
    println!("512 MiB over loopback, send → saved: {rates:?} MB/s, median {}", sorted[2]);
}
