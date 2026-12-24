//! Receiving onto a stick (Mission 11 §13): exFAT and FAT have no "rename, but
//! never over anything", no links and no rights, and a stick can be pulled out.
//!
//! It takes real drives, so this only ever runs on GitHub's Mac, which makes
//! them (`check.yml`): `cargo test -p portal-core --test other_drives -- --ignored`.
//! `ITHMO_OTHER_DRIVES`: disk images, with a ":" between them.
#![cfg(target_os = "macos")]

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use common::{TestNode, Transfers, pair_ours, start};
use portal_core::events::{Asks, Snapshot, TransferPhase, TransferView};

const MB: usize = 1024 * 1024;
const LONG: Duration = Duration::from_secs(90);

fn view(s: &Snapshot) -> TransferView {
    s.transfer().cloned().expect("a transfer")
}

fn hdiutil(args: &[&str]) -> String {
    let out = Command::new("hdiutil").args(args).output().expect("runs");
    let said = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(out.status.success(), "hdiutil {args:?}: {said}{}", String::from_utf8_lossy(&out.stderr));
    said
}

/// A disk image, and where it's mounted.
struct Stick {
    image: PathBuf,
    at: PathBuf,
}

impl Stick {
    /// None: not on GitHub's Mac.
    fn all() -> Vec<Stick> {
        if std::env::var("GITHUB_ACTIONS").as_deref() != Ok("true") {
            return Vec::new(); // never on somebody's own computer
        }
        let images = std::env::var("ITHMO_OTHER_DRIVES").expect("the images");
        images.split(':').map(|image| Stick::put_in(Path::new(image))).collect()
    }

    fn put_in(image: &Path) -> Stick {
        let said = hdiutil(&["attach", image.to_str().unwrap(), "-nobrowse"]);
        let at = said.lines().find_map(|l| l.find("/Volumes/").map(|i| l[i..].trim().to_owned())).expect("mounted");
        Stick { image: image.to_owned(), at: at.into() }
    }

    fn pull_out(&self) {
        hdiutil(&["detach", self.at.to_str().unwrap(), "-force"]);
    }

    fn name(&self) -> String {
        self.at.file_name().unwrap().to_string_lossy().into_owned()
    }
}

struct Two {
    mac: TestNode,
    pc: TestNode,
    there: PathBuf,
}

impl Two {
    /// What the second one gets lands on the stick.
    async fn on(stick: &Stick, rate: Option<u64>) -> Two {
        let there = stick.at.join("Received");
        let mut mac = start("MacBook Pro", |c| c.fault_rate = rate).await;
        let mut pc = start("Mac mini", |c| c.receive_dir = Some(there.clone())).await;
        let addr = mac.addr().parse().unwrap();
        pair_ours(&mut mac, &mut pc, addr).await;
        Two { mac, pc, there }
    }

    fn file(&self, name: &str, data: &[u8]) -> PathBuf {
        let path = self.mac.dir.path().join("out").join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, data).unwrap();
        path
    }

    async fn send(&self, names: &[&str]) {
        let paths = names.iter().map(|n| self.mac.dir.path().join("out").join(n)).collect();
        self.mac.core.send(&self.pc.id().await, paths).await.unwrap();
    }

    async fn both_done(&mut self, what: &str) -> TransferView {
        let over = |s: &Snapshot| s.transfer().is_some_and(|t| t.shown.is_none());
        let got = view(&self.pc.wait_for_within(LONG, "it's over", over).await);
        assert_eq!(got.phase, TransferPhase::Done, "{what}: {:?}", got.failure);
        let sent = view(&self.mac.wait_for_within(LONG, "it's over", over).await);
        assert_eq!(sent.phase, TransferPhase::Done, "{what}: {:?}", sent.failure);
        got
    }
}

#[tokio::test]
#[ignore = "needs drives of another kind: only on GitHub's Mac"]
async fn everything_lands_on_a_stick_and_nothing_is_replaced() {
    for stick in Stick::all() {
        let name = stick.name();
        let mut two = Two::on(&stick, None).await;
        std::fs::create_dir_all(two.there.join("Trip")).unwrap();
        std::fs::write(two.there.join("notes.txt"), "somebody else's").unwrap();
        two.file("notes.txt", b"mine");
        two.file("Trip/a.jpg", &[7; 3000]);
        two.file("film.mov", &vec![9; 9 * MB]);
        // An app with a link in it, and a folder with one: these drives have no links, but macOS keeps
        // them there in a way of its own
        let app = two.file("Tool.app/Contents/MacOS/tool", b"#!/bin/sh");
        std::os::unix::fs::symlink("MacOS/tool", app.parent().unwrap().parent().unwrap().join("link")).unwrap();
        two.file("Plan.pages/Index.xml", b"no links in here");
        std::os::unix::fs::symlink("a.jpg", two.mac.dir.path().join("out/Trip/link.jpg")).unwrap();
        two.send(&["notes.txt", "Trip", "film.mov", "Tool.app", "Plan.pages"]).await;
        let got = two.both_done(&name).await;
        let is = |path: &str| std::fs::read(two.there.join(path)).ok();
        assert_eq!(is("notes.txt").as_deref(), Some(&b"somebody else's"[..]), "{name}: replaced");
        assert_eq!(is("notes (2).txt").as_deref(), Some(&b"mine"[..]), "{name}");
        assert_eq!(is("Trip (2)/a.jpg"), Some(vec![7; 3000]), "{name}");
        assert_eq!(is("film.mov"), Some(vec![9; 9 * MB]), "{name}");
        // Whole with its link, or as an archive: never an app with a hole in it
        let tool = Some(&b"#!/bin/sh"[..]);
        let whole =
            is("Tool.app/Contents/MacOS/tool").as_deref() == tool && is("Tool.app/Contents/link").as_deref() == tool;
        let kept = is("Tool.app.tar").is_some_and(|tar| tar.windows(9).any(|w| w == b"#!/bin/sh"));
        eprintln!("{name}: the app is {}", if whole { "opened, with its link" } else { "kept as an archive" });
        assert!(whole != kept, "{name}: whole {whole}, an archive {kept}");
        assert!(is("Plan.pages/Index.xml").is_some() || is("Plan.pages.tar").is_some(), "{name}");
        assert!(!two.there.join(".ithmo-incoming").exists(), "{name}: something hidden is left");
        eprintln!("{name}: {:?}", got.result.unwrap().notes);
        drop(two);
        stick.pull_out();
    }
}

#[tokio::test]
#[ignore = "needs drives of another kind: only on GitHub's Mac"]
async fn a_stick_thats_pulled_out_is_waited_for() {
    for stick in Stick::all() {
        let name = stick.name();
        let mut two = Two::on(&stick, Some(8 * MB as u64)).await;
        let clip = |n: usize| format!("clip {n:02}.mov");
        let names: Vec<String> = (0..12).map(clip).collect();
        for (n, clip) in names.iter().enumerate() {
            two.file(clip, &vec![n as u8 + 1; 3 * MB]);
        }
        two.send(&names.iter().map(String::as_str).collect::<Vec<_>>()).await;
        two.pc.wait_for("some of it", |s| s.transfer().is_some_and(|t| t.bytes >= 14 * MB as u64)).await;
        stick.pull_out();
        let away = |s: &Snapshot| view(s).asks == Some(Asks::Away { name: name.clone() });
        let s = two.pc.wait_for_within(LONG, "it says what's missing", away).await;
        assert_eq!(view(&s).phase, TransferPhase::Paused);
        let again = Stick::put_in(&stick.image);
        assert_eq!(again.at, stick.at);
        two.both_done(&name).await;
        for (n, clip) in names.iter().enumerate() {
            assert!(std::fs::read(two.there.join(clip)).unwrap() == vec![n as u8 + 1; 3 * MB], "{name}: {clip}");
        }
        let kept = view(&two.mac.core.snapshot().await.unwrap()).result.unwrap().kept_bytes;
        assert!(kept >= 3 * MB as u64, "{name}: only {kept} bytes were kept");
        drop(two);
        again.pull_out();
    }
}
