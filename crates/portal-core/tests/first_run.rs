//! Mission 09 §2.1 and §3: the welcome and the tour, once. A new install
//! starts on the welcome; an existing one (settings saved before Mission 09)
//! doesn't get it by itself; finishing or skipping marks it done; Help's
//! "Show the tour again" brings it back.

mod common;

use common::*;
use portal_core::model::FirstRun;
use portal_core::node::SettingsPatch;
use portal_core::store::Store;

#[tokio::test]
async fn a_new_install_starts_on_the_welcome_and_skipping_marks_it_done() {
    let mut fresh = start("MacBook Air", |_| {}).await;
    assert_eq!(fresh.core.snapshot().await.unwrap().me.first_run, FirstRun::Welcome);
    fresh.core.update_settings(SettingsPatch { first_run: Some(FirstRun::Done), ..Default::default() }).await;
    fresh.wait_for("done", |s| s.me.first_run == FirstRun::Done).await;
    // Help → Show the tour again
    fresh.core.update_settings(SettingsPatch { first_run: Some(FirstRun::Welcome), ..Default::default() }).await;
    fresh.wait_for("the welcome again", |s| s.me.first_run == FirstRun::Welcome).await;
}

#[test]
fn an_existing_install_doesnt_get_the_welcome_by_itself() {
    let dir = tempfile::tempdir().unwrap();
    // Settings as 0.6.0-beta.2 saved them: no first_run
    std::fs::write(
        dir.path().join("settings.json"),
        r#"{"device_name":"Studio","receive_mode":"loose","receive_dir":"/tmp","skip_junk":true}"#,
    )
    .unwrap();
    assert_eq!(Store::open(dir.path()).unwrap().settings().first_run, FirstRun::Done);
    // …and it's kept, not asked again at every start
    assert_eq!(Store::open(dir.path()).unwrap().settings().first_run, FirstRun::Done);
}

#[test]
fn a_first_run_never_saved_stays_on_the_welcome() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(Store::open(dir.path()).unwrap().settings().first_run, FirstRun::Welcome);
}

#[test]
fn a_settings_file_that_cant_be_read_is_an_existing_install() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("settings.json"), "{ not json").unwrap();
    assert_eq!(Store::open(dir.path()).unwrap().settings().first_run, FirstRun::Done);
}
