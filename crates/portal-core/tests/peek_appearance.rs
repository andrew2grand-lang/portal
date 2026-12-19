//! Mission 10 §1.0: the window is built in the saved appearance, so the
//! saved value is read before the core starts, and a missing, old or
//! unreadable settings file must never get in the way of starting.

use portal_core::model::Appearance;
use portal_core::store::{SETTINGS_FILE, peek_appearance};

fn peek(contents: Option<&str>) -> Appearance {
    let dir = tempfile::tempdir().unwrap();
    if let Some(c) = contents {
        std::fs::write(dir.path().join(SETTINGS_FILE), c).unwrap();
    }
    peek_appearance(dir.path())
}

#[test]
fn reads_what_was_saved() {
    assert_eq!(peek(Some(r#"{"appearance":"light"}"#)), Appearance::Light);
    assert_eq!(peek(Some(r#"{"appearance":"dark","device_name":"x"}"#)), Appearance::Dark);
    assert_eq!(peek(Some(r#"{"appearance":"system"}"#)), Appearance::System);
}

#[test]
fn anything_else_is_system() {
    assert_eq!(peek(None), Appearance::System, "a first run has no file");
    assert_eq!(peek(Some("{}")), Appearance::System, "saved before the setting existed");
    assert_eq!(peek(Some(r#"{"appearance":"sepia"}"#)), Appearance::System, "a value from a newer version");
    assert_eq!(peek(Some(r#"{"appearance":7}"#)), Appearance::System);
    assert_eq!(peek(Some("not json at all {")), Appearance::System, "an unreadable file");
    assert_eq!(peek(Some("")), Appearance::System, "an empty file");
}

#[test]
fn a_folder_where_the_file_should_be_is_system_too() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join(SETTINGS_FILE)).unwrap();
    assert_eq!(peek_appearance(dir.path()), Appearance::System);
}
