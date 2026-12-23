//! A real change of network reaches the core at once, not with the look every
//! three seconds (Mission 11 §2.2).
//!
//! It takes an administrator to change an address, so this only ever runs on
//! GitHub's computers: `cargo test -p portal-core --test system -- --ignored`.
//! (On Windows only the listener itself is tested, in `portal-sys`: giving the
//! runner's own network card another address can cut it off.)
#![cfg(target_os = "macos")]

mod common;

use std::process::Command;
use std::time::{Duration, Instant};

use common::start;

fn run(program: &str, args: &[&str]) -> String {
    let out = Command::new(program).args(args).output().expect("runs");
    assert!(out.status.success(), "{program} {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "changes an address: only on GitHub's computers"]
async fn a_real_change_of_network_is_noticed_at_once() {
    if std::env::var("GITHUB_ACTIONS").as_deref() != Ok("true") {
        return; // never on somebody's own computer
    }
    let route = run("route", &["-n", "get", "default"]);
    let card = route.lines().find_map(|l| l.trim().strip_prefix("interface: ")).expect("a network").to_owned();
    let mut mac = start("Moving Mac", |c| c.loopback_only = false).await;
    tokio::time::sleep(Duration::from_secs(1)).await;
    mac.drain_logs();
    // The look every 3 s would find one in five by luck, not all of them
    for round in 0..6 {
        let what = if round % 2 == 0 { "alias" } else { "-alias" };
        run("sudo", &["-n", "ifconfig", &card, what, "10.255.255.9", "netmask", "255.255.255.255"]);
        let changed = Instant::now();
        let line = loop {
            if let Some(l) = mac.drain_logs().into_iter().find(|l| l.contains("The network changed")) {
                break l;
            }
            assert!(changed.elapsed() < Duration::from_millis(700), "round {round}: not noticed");
            tokio::time::sleep(Duration::from_millis(10)).await;
        };
        eprintln!("{what}: {line} after {:?}", changed.elapsed());
        tokio::time::sleep(Duration::from_millis(1300)).await;
    }
}
