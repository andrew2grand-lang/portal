//! Mission 10 §8: "Get test builds" is hidden while every release is a beta, so a
//! beta build always checks the beta feed ("why would anyone want to get 'test
//! builds' from the updates tab. that just increases chance for error"), including
//! an install that had it switched off. A stable build keeps whatever was saved.

mod common;

use common::start_in;

async fn test_builds_with(version: &str, saved: Option<bool>) -> bool {
    let dir = tempfile::tempdir().unwrap();
    if let Some(on) = saved {
        std::fs::write(dir.path().join(portal_core::store::SETTINGS_FILE), format!(r#"{{"test_builds":{on}}}"#))
            .unwrap();
    }
    let version = version.to_owned();
    let node = start_in("Desk PC", dir, move |c| c.app_version = version).await;
    node.core.snapshot().await.unwrap().me.test_builds
}

#[tokio::test]
async fn a_beta_build_checks_the_beta_feed_even_if_it_was_switched_off() {
    assert!(test_builds_with("0.6.0-beta.4", Some(false)).await, "an install that had it off");
    assert!(test_builds_with("0.6.0-beta.4", None).await, "a fresh install");
    assert!(test_builds_with("0.6.0-beta.4", Some(true)).await);
}

#[tokio::test]
async fn a_stable_build_keeps_what_was_saved() {
    assert!(!test_builds_with("1.0.0", None).await, "a stable build starts with it off");
    assert!(!test_builds_with("1.0.0", Some(false)).await);
    assert!(test_builds_with("1.0.0", Some(true)).await, "someone who chose it keeps it");
}
