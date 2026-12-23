//! The system tells of a real change of network at once (Mission 11 §2.2).
//!
//! It takes an administrator to change an address, so this only ever runs on
//! GitHub's computers: `cargo test -p portal-sys --test netevents -- --ignored`.
#![cfg(any(target_os = "macos", windows))]

use std::process::Command;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use portal_sys::netevents::NetworkEvents;

/// Gives this computer one more loopback address, or takes it away.
fn change(add: bool) {
    let mut c = if cfg!(windows) {
        let mut c = Command::new("netsh");
        c.args(["interface", "ipv4", if add { "add" } else { "delete" }, "address"]);
        c.args(["Loopback Pseudo-Interface 1", "127.0.0.9"]);
        if add {
            c.arg("255.255.255.255");
        }
        c.arg("store=active");
        c
    } else {
        let mut c = Command::new("sudo");
        c.args(["-n", "ifconfig", "lo0", if add { "alias" } else { "-alias" }, "127.0.0.9"]);
        c
    };
    let out = c.output().expect("runs");
    assert!(out.status.success(), "{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
}

#[test]
#[ignore = "changes an address: only on GitHub's computers"]
fn a_real_change_of_address_is_heard_at_once() {
    if std::env::var("GITHUB_ACTIONS").as_deref() != Ok("true") {
        return; // never on somebody's own computer
    }
    let (tell, heard) = mpsc::channel();
    let _events = NetworkEvents::listen(move || {
        let _ = tell.send(Instant::now());
    })
    .expect("listens");
    for add in [true, false, true, false] {
        while heard.try_recv().is_ok() {}
        let before = Instant::now();
        change(add);
        let at = heard.recv_timeout(Duration::from_secs(2)).expect("the system told of it");
        eprintln!("{}: heard after {:?}", if add { "added" } else { "removed" }, at.duration_since(before));
        std::thread::sleep(Duration::from_millis(500));
    }
}
