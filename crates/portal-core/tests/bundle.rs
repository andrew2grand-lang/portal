//! Mission 08 §1.5: Excel.app (2.7 GB, 37,821 files) arrived without any of
//! its 184 symlinks ("Left out (link (shortcut), skipped)") and didn't run,
//! while the receiver said "Every file checked ✓". A bundle now travels
//! whole: links, the executable bit and extended attributes arrive, and it
//! runs. A link that points outside it is still left out, and said.
#![cfg(target_os = "macos")]
mod common;

use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;
use std::time::Duration;

use common::{Transfers, start};
use portal_core::events::TransferPhase;
use portal_core::model::Incoming;

fn tiny_app(root: &Path) {
    let c = root.join("Contents");
    std::fs::create_dir_all(c.join("MacOS")).unwrap();
    std::fs::write(
        c.join("Info.plist"),
        b"<plist><dict><key>CFBundleExecutable</key><string>tiny</string></dict></plist>",
    )
    .unwrap();
    let exe = c.join("MacOS/tiny");
    std::fs::write(&exe, "#!/bin/sh\ncat \"$(dirname \"$0\")/../Frameworks/Tiny.framework/Resources/hello.txt\"\n")
        .unwrap();
    std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
    let fw = c.join("Frameworks/Tiny.framework");
    std::fs::create_dir_all(fw.join("Versions/A/Resources")).unwrap();
    std::fs::write(fw.join("Versions/A/Resources/hello.txt"), b"hello from Tiny\n").unwrap();
    std::fs::write(fw.join("Versions/A/Tiny"), b"\xcf\xfa\xed\xfe not really a binary").unwrap();
    symlink("A", fw.join("Versions/Current")).unwrap();
    symlink("Versions/Current/Tiny", fw.join("Tiny")).unwrap();
    symlink("Versions/Current/Resources", fw.join("Resources")).unwrap();
    // Points outside the bundle: never sent.
    std::fs::create_dir_all(c.join("Resources")).unwrap();
    symlink("/etc", c.join("Resources/escape")).unwrap();
    // An extended attribute, kept.
    let status = std::process::Command::new("xattr")
        .args(["-w", "com.ithmo.test", "kept"])
        .arg(c.join("Info.plist"))
        .status()
        .unwrap();
    assert!(status.success());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_app_bundle_arrives_whole_and_runs() {
    let mut air = start("Katie’s MacBook Air", |_| {}).await;
    let mut neo = start("My MacBook Neo", |_| {}).await;
    common::pair(&mut neo, &mut air).await;
    let air_id = air.id().await;
    neo.core.set_incoming(&air_id, Incoming::Always).await;
    neo.wait_for("always", |s| s.peers.iter().any(|p| p.id == air_id && p.incoming == Incoming::Always)).await;

    let app = air.dir.path().join("Tiny.app");
    tiny_app(&app);
    air.core.send(&neo.id().await, vec![app]).await.unwrap();
    let s = neo
        .wait_for_within(Duration::from_secs(20), "received", |s| {
            s.transfer().is_some_and(|t| matches!(t.phase, TransferPhase::Done | TransferPhase::Failed))
        })
        .await;
    let t = s.transfer().unwrap();
    assert_eq!(t.phase, TransferPhase::Done, "{:?}", t.failure);
    let r = t.result.as_ref().unwrap();
    assert_eq!(r.skipped, 1, "the link pointing outside is left out, and counted: {:?}", r.skipped_items);
    assert!(r.skipped_items.iter().any(|i| i.path.ends_with("Resources/escape")), "{:?}", r.skipped_items);

    let got = neo.received().join("Tiny.app");
    let fw = got.join("Contents/Frameworks/Tiny.framework");
    assert_eq!(std::fs::read_link(fw.join("Versions/Current")).unwrap(), Path::new("A"));
    assert_eq!(std::fs::read_link(fw.join("Tiny")).unwrap(), Path::new("Versions/Current/Tiny"));
    assert_eq!(std::fs::read_link(fw.join("Resources")).unwrap(), Path::new("Versions/Current/Resources"));
    assert!(!got.join("Contents/Resources/escape").exists() && got.join("Contents/Resources").is_dir());
    let mode = std::fs::metadata(got.join("Contents/MacOS/tiny")).unwrap().permissions().mode();
    assert_eq!(mode & 0o111, 0o111, "still executable: {mode:o}");
    let xattr = std::process::Command::new("xattr")
        .args(["-p", "com.ithmo.test"])
        .arg(got.join("Contents/Info.plist"))
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&xattr.stdout).trim(), "kept");
    // It runs, reading through the framework's links.
    let out = std::process::Command::new(got.join("Contents/MacOS/tiny")).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), "hello from Tiny\n");
    // Nothing of the stream is left beside it.
    let names: Vec<String> = std::fs::read_dir(neo.received())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| !n.starts_with('.'))
        .collect();
    assert_eq!(names, vec!["Tiny.app".to_string()]);
}

/// The link drops partway through a bundle: it resumes inside the stream and
/// the app still arrives whole.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_bundle_resumes_partway() {
    let mut air = start("Katie’s MacBook Air", |c| c.fault_cut_at = Some(3 * 1024 * 1024)).await;
    let mut neo = start("My MacBook Neo", |_| {}).await;
    common::pair(&mut neo, &mut air).await;
    let air_id = air.id().await;
    neo.core.set_incoming(&air_id, Incoming::Always).await;
    neo.wait_for("always", |s| s.peers.iter().any(|p| p.id == air_id && p.incoming == Incoming::Always)).await;
    let app = air.dir.path().join("Tiny.app");
    tiny_app(&app);
    let big: Vec<u8> = (0..8 * 1024 * 1024u32).map(|i| (i % 253) as u8).collect();
    std::fs::write(app.join("Contents/Frameworks/Tiny.framework/Versions/A/Resources/big.bin"), &big).unwrap();
    air.core.send(&neo.id().await, vec![app]).await.unwrap();
    let s = neo
        .wait_for_within(Duration::from_secs(30), "received after a drop", |s| {
            s.transfer().is_some_and(|t| matches!(t.phase, TransferPhase::Done | TransferPhase::Failed))
        })
        .await;
    assert_eq!(s.transfer().unwrap().phase, TransferPhase::Done, "{:?}", s.transfer().unwrap().failure);
    let logs = neo.drain_logs();
    assert!(logs.iter().any(|l| l.contains("Resuming")), "it really dropped and resumed: {logs:#?}");
    let got = neo.received().join("Tiny.app/Contents/Frameworks/Tiny.framework");
    assert_eq!(std::fs::read(got.join("Resources/big.bin")).unwrap(), big, "read through the link");
    let out = std::process::Command::new(neo.received().join("Tiny.app/Contents/MacOS/tiny")).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), "hello from Tiny\n");
}

/// In a plain folder, Mac to Mac: a relative link that stays inside the
/// folder arrives as a link; one that leaves it is left out and listed.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn safe_links_in_a_folder_arrive_as_links() {
    let mut air = start("Katie’s MacBook Air", |_| {}).await;
    let mut neo = start("My MacBook Neo", |_| {}).await;
    common::pair(&mut neo, &mut air).await;
    let air_id = air.id().await;
    neo.core.set_incoming(&air_id, Incoming::Always).await;
    neo.wait_for("always", |s| s.peers.iter().any(|p| p.id == air_id && p.incoming == Incoming::Always)).await;
    let docs = air.dir.path().join("Project");
    std::fs::create_dir_all(docs.join("src")).unwrap();
    std::fs::write(docs.join("src/main.rs"), b"fn main() {}").unwrap();
    symlink("src/main.rs", docs.join("main.rs")).unwrap();
    symlink("../../outside", docs.join("src/escape")).unwrap();
    air.core.send(&neo.id().await, vec![docs]).await.unwrap();
    let s = neo
        .wait_for_within(Duration::from_secs(20), "received", |s| {
            s.transfer().is_some_and(|t| matches!(t.phase, TransferPhase::Done | TransferPhase::Failed))
        })
        .await;
    let t = s.transfer().unwrap();
    assert_eq!(t.phase, TransferPhase::Done, "{:?}", t.failure);
    let got = neo.received().join("Project");
    assert_eq!(std::fs::read_link(got.join("main.rs")).unwrap(), Path::new("src/main.rs"));
    assert_eq!(std::fs::read(got.join("main.rs")).unwrap(), b"fn main() {}");
    assert!(std::fs::symlink_metadata(got.join("src/escape")).is_err());
    let r = t.result.as_ref().unwrap();
    assert_eq!(r.skipped, 1, "{:?}", r.skipped_items);
}
