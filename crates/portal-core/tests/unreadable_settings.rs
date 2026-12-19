//! Mission 10 §10b: a saved file that can't be read never keeps Ithmo from starting
//! (defaults are used), and never destroys what was there: the unreadable file is
//! kept beside it, because the next save would write over it.

mod common;

use common::start_in;

#[tokio::test]
async fn an_unreadable_settings_file_starts_with_defaults_and_is_kept() {
    let dir = tempfile::tempdir().unwrap();
    let settings = dir.path().join(portal_core::store::SETTINGS_FILE);
    std::fs::write(&settings, "{ \"device_name\": \"Mine\", this is not json").unwrap();
    let node = start_in("Desk PC", dir, |_| {}).await;
    let snap = node.core.snapshot().await.expect("it started");
    assert_eq!(snap.me.appearance, portal_core::model::Appearance::System);
    let kept = node.dir.path().join(format!("{}.unreadable", portal_core::store::SETTINGS_FILE));
    assert!(kept.exists(), "the unreadable file was kept beside the new one");
    assert!(std::fs::read_to_string(&kept).unwrap().contains("this is not json"));
}

#[tokio::test]
async fn an_unreadable_peers_file_starts_with_nobody_paired_and_is_kept() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("peers.json"), "[ {\"id\": ").unwrap();
    let node = start_in("Desk PC", dir, |_| {}).await;
    let snap = node.core.snapshot().await.expect("it started");
    assert!(snap.peers.iter().all(|p| !p.paired));
    assert!(node.dir.path().join("peers.json.unreadable").exists());
}
