//! Where received files go, and their dates (Mission 05 §4). Two cores in
//! one process over loopback, and the settings store on its own.

mod common;

use std::path::Path;
use std::time::{Duration, SystemTime};

use common::{TestNode, Transfers, pair, start};
use portal_core::events::{Snapshot, TakenName, TransferPhase};
use portal_core::model::{FirstRun, Incoming};
use portal_core::node::SettingsPatch;
use portal_core::store::{Many, ReceiveMode, Store, default_receive_dir, downloads_dir};

fn done(s: &Snapshot, name: &str) -> bool {
    s.transfers.iter().any(|t| t.phase == TransferPhase::Done && t.items.iter().any(|i| i.name == name))
}

fn age(p: &Path) -> Duration {
    SystemTime::now().duration_since(std::fs::metadata(p).unwrap().modified().unwrap()).unwrap_or_default()
}

const OLD: i64 = 1_577_836_800; // 1 January 2020

/// `name` (a folder with a file inside, both dated 2020) from the Mac to the PC.
async fn send_old_folder(mac: &TestNode, pc: &mut TestNode, name: &str) {
    let src = mac.dir.path().join("out").join(name);
    std::fs::create_dir_all(&src).unwrap();
    let f = src.join("plan.pdf");
    std::fs::write(&f, b"plan").unwrap();
    filetime::set_file_mtime(&f, filetime::FileTime::from_unix_time(OLD, 0)).unwrap();
    filetime::set_file_mtime(&src, filetime::FileTime::from_unix_time(OLD, 0)).unwrap();
    mac.core.send(&pc.id().await, vec![src]).await.unwrap();
    pc.wait_for("arrived", |s| done(s, name)).await;
}

async fn pair_always() -> (TestNode, TestNode) {
    let mut mac = start("MacBook Pro", |_| {}).await;
    let mut pc = start("Desk PC", |_| {}).await;
    pair(&mut mac, &mut pc).await;
    pc.core.set_incoming(&mac.id().await, Incoming::Always).await;
    (mac, pc)
}

/// The owner's round: original dates are kept by default (Advanced →
/// Files); switched off, files and folders are dated when they arrive.
#[tokio::test]
async fn files_and_folders_keep_their_dates_unless_turned_off() {
    let (mac, mut pc) = pair_always().await;
    send_old_folder(&mac, &mut pc, "Old photos").await;
    let got = pc.received().join("Old photos");
    let year = Duration::from_secs(365 * 24 * 3600);
    assert!(age(&got.join("plan.pdf")) > year, "Keep original dates: the sender's date");
    assert!(age(&got) > year, "and the folder's");

    pc.core.update_settings(SettingsPatch { keep_dates: Some(false), ..Default::default() }).await;
    pc.dismiss().await;
    send_old_folder(&mac, &mut pc, "Site photos").await;
    let got = pc.received().join("Site photos");
    assert!(age(&got.join("plan.pdf")) < Duration::from_secs(120), "the file is new in the folder");
    assert!(age(&got) < Duration::from_secs(120), "the folder is new in the folder");
}

#[tokio::test]
async fn a_new_numbered_folder_for_each_delivery_keeps_sent_folders_whole() {
    let (mac, mut pc) = pair_always().await;
    pc.core.update_settings(SettingsPatch { receive_mode: Some(ReceiveMode::Numbered), ..Default::default() }).await;
    send_old_folder(&mac, &mut pc, "Site photos").await;
    pc.dismiss().await;
    send_old_folder(&mac, &mut pc, "Invoices").await;
    let first = pc.received().join("Ithmo 001 – from MacBook Pro");
    let second = pc.received().join("Ithmo 002 – from MacBook Pro");
    assert!(first.join("Site photos/plan.pdf").is_file(), "the sent folder keeps its own name inside");
    assert!(second.join("Invoices/plan.pdf").is_file());
}

#[tokio::test]
async fn in_a_ithmo_folder_with_one_per_device() {
    let (mac, mut pc) = pair_always().await;
    pc.core
        .update_settings(SettingsPatch {
            receive_mode: Some(ReceiveMode::AppFolder),
            folder_per_device: Some(true),
            ..Default::default()
        })
        .await;
    send_old_folder(&mac, &mut pc, "Site photos").await;
    // (the Ithmo folder is one inside the folder that was chosen: Mission 12 §16)
    assert!(pc.received().join("Ithmo/From MacBook Pro/Site photos/plan.pdf").is_file());
}

/// A name that's taken: Received says what it's saved as (Mission 11 §4.4).
#[tokio::test]
async fn a_taken_name_is_said_with_the_one_its_saved_under() {
    let (mac, mut pc) = pair_always().await;
    send_old_folder(&mac, &mut pc, "Photos").await;
    let first = pc.core.snapshot().await.unwrap().transfers[0].result.clone().unwrap();
    assert_eq!((first.taken, first.taken_names), (0, vec![]));
    pc.dismiss().await;
    send_old_folder(&mac, &mut pc, "Photos").await;
    let again = pc.core.snapshot().await.unwrap().transfers[0].result.clone().unwrap();
    let taken = TakenName { name: "Photos".into(), saved_as: "Photos (2)".into() };
    assert_eq!((again.taken, again.taken_names, again.notes), (1, vec![taken], vec![]));
}

fn settings_json(dir: &Path, json: serde_json::Value) {
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join("settings.json"), serde_json::to_vec(&json).unwrap()).unwrap();
}

#[test]
fn new_installs_go_straight_into_downloads() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    assert_eq!(store.settings().receive_mode, Some(ReceiveMode::Loose));
    assert_eq!(store.settings().receive_dir, downloads_dir());
    assert!(store.settings().keep_dates, "original dates kept (the owner's round)");
    assert_eq!(store.settings().receive_note, None);
    assert_eq!(store.settings().many, Many::Folder, "more than fifty: together, by itself (Mission 12 §15)");
    assert!(store.settings().ask_place, "the first delivery asks (Mission 11 §8.2)");
}

/// "An update of an app should just be an update. It shouldn't reset the preferences." Whoever had Ithmo before is
/// never asked where files go (Mission 12 §7; until then everybody was, once: Mission 11 §8.2), and finds every
/// setting as it was. With the settings beta.4 and beta.5 really write, each of them changed from what's usual.
#[test]
fn an_update_asks_nothing_and_finds_every_setting_as_it_was() {
    for (version, before) in [
        ("beta.4", include_str!("fixtures/settings-beta4.json")),
        ("beta.5", include_str!("fixtures/settings-beta5.json")),
    ] {
        let before: serde_json::Value = serde_json::from_str(before).unwrap();
        let dir = tempfile::tempdir().unwrap();
        settings_json(dir.path(), before.clone());
        let mut store = Store::open(dir.path()).unwrap();
        assert!(!store.settings().ask_place, "{version}: it asks where files go");
        assert_eq!(store.settings().first_run, FirstRun::Done, "{version}: the welcome comes up");
        assert_eq!(store.settings().receive_note, None, "{version}: there's something to say");
        store.update_settings(|_| {}).unwrap();
        let after: serde_json::Value =
            serde_json::from_slice(&std::fs::read(dir.path().join("settings.json")).unwrap()).unwrap();
        for (key, was) in before.as_object().unwrap() {
            match key.as_str() {
                // (what they said that nobody asks any more)
                "received_before" | "place_asked" => assert_eq!(after.get(key), None, "{version}: {key}"),
                // (nobody's setting: which password managers it had spoken of once; it says it every time now, §23)
                "managers_told" => {}
                // Item 15, the one exception: "Ask me" is one folder now, and Received has the way back
                "many" if was == "ask" => assert_eq!(after[key], "folder", "{version}"),
                _ => assert_eq!(&after[key], was, "{version}: {key}"),
            }
        }
        assert!(!Store::open(dir.path()).unwrap().settings().ask_place, "{version}: nor at the next start");
    }
}

/// …also when nothing had arrived before the update, and when the settings can't be read: Ithmo was here before.
#[test]
fn who_had_ithmo_before_is_never_asked() {
    for before in [r#"{"device_name":"Desk PC","place_asked":false,"first_run":"welcome"}"#, "{ not json"] {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("settings.json"), before).unwrap();
        assert!(!Store::open(dir.path()).unwrap().settings().ask_place, "{before}");
    }
    // Somebody new is, also after a restart before the first delivery
    let dir = tempfile::tempdir().unwrap();
    Store::open(dir.path()).unwrap().update_settings(|s| s.device_name = "Desk PC".into()).unwrap();
    assert!(Store::open(dir.path()).unwrap().settings().ask_place);
}

#[test]
fn the_update_moves_received_files_over_as_the_spec_says() {
    // The old default (Downloads/Ithmo): straight into Downloads, said once.
    let dir = tempfile::tempdir().unwrap();
    settings_json(dir.path(), serde_json::json!({ "device_name": "Desk PC", "receive_dir": default_receive_dir() }));
    let s = Store::open(dir.path()).unwrap().settings().clone();
    assert_eq!((s.receive_mode, s.receive_dir.clone()), (Some(ReceiveMode::Loose), downloads_dir()));
    assert!(s.receive_note.is_some(), "said once");
    // …and only once: the next start leaves it.
    let s2 = Store::open(dir.path()).unwrap().settings().clone();
    assert_eq!(s2.receive_mode, Some(ReceiveMode::Loose));

    // A chosen folder (the owner's points at Downloads): the same folder, loose, nothing to say.
    let dir = tempfile::tempdir().unwrap();
    let chosen = downloads_dir().join("From the Mac");
    settings_json(dir.path(), serde_json::json!({ "device_name": "Desk PC", "receive_dir": chosen }));
    let s = Store::open(dir.path()).unwrap().settings().clone();
    assert_eq!((s.receive_mode, s.receive_dir.clone()), (Some(ReceiveMode::Loose), chosen));
    assert_eq!(s.receive_note, None);

    // "A folder for each device" was on: the Ithmo folder, one per device.
    let dir = tempfile::tempdir().unwrap();
    settings_json(
        dir.path(),
        serde_json::json!({ "device_name": "Desk PC", "receive_dir": default_receive_dir(), "folder_per_device": true }),
    );
    let s = Store::open(dir.path()).unwrap().settings().clone();
    assert_eq!(
        (s.receive_mode, s.receive_dir.clone(), s.folder_per_device),
        (Some(ReceiveMode::AppFolder), default_receive_dir(), true)
    );
}

/// A picture this wide: its bytes.
fn picture(px: u32) -> Vec<u8> {
    let mut png = Vec::new();
    let img = image::DynamicImage::new_rgb8(px, px.div_ceil(2));
    img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
    png
}

/// An empty folder that was chosen first stands there on both computers. (It has no file to tell it by.)
#[tokio::test]
async fn an_empty_folder_that_was_chosen_first_stands_on_both() {
    let mut mac = start("MacBook Pro", |_| {}).await;
    let mut pc = start("Desk PC", |_| {}).await;
    let addr = mac.addr().parse().unwrap();
    common::pair_ours(&mut mac, &mut pc, addr).await;
    let out = mac.dir.path().join("out");
    std::fs::create_dir_all(out.join("New folder")).unwrap();
    std::fs::write(out.join("a.png"), picture(400)).unwrap();
    mac.core.send(&pc.id().await, vec![out.join("New folder"), out.join("a.png")]).await.unwrap();
    for node in [&mut mac, &mut pc] {
        node.wait_for("done", |s| s.transfer().is_some_and(|t| t.phase == TransferPhase::Done)).await;
        tokio::time::sleep(Duration::from_millis(600)).await; // (a picture would be there by now)
        let r = node.core.snapshot().await.unwrap().transfers[0].result.clone().unwrap();
        assert_eq!((r.cover.as_deref(), r.picture), (Some("New folder"), false), "{}", node.name);
        assert!(Path::new(&r.first.unwrap()).is_dir(), "{}", node.name);
    }
}

/// Show marks the one that stands on Received: not the first one, when that's a picture of a few pixels.
#[tokio::test]
async fn show_marks_the_one_that_stands_there() {
    let mut mac = start("MacBook Pro", |_| {}).await;
    let mut pc = start("Desk PC", |_| {}).await;
    let addr = mac.addr().parse().unwrap();
    common::pair_ours(&mut mac, &mut pc, addr).await;
    let out = mac.dir.path().join("out");
    std::fs::create_dir_all(&out).unwrap();
    let files = [("z.png", 16), ("m.png", 400), ("a.png", 300)].map(|(name, px)| {
        std::fs::write(out.join(name), picture(px)).unwrap();
        out.join(name)
    });
    mac.core.send(&pc.id().await, files.to_vec()).await.unwrap();
    let shown = |s: &Snapshot| s.transfer().and_then(|t| t.result.as_ref()).is_some_and(|r| r.picture);
    let r = pc.wait_for("its picture stands there", shown).await.transfers[0].result.clone().unwrap();
    assert_eq!((r.cover.as_deref(), &r.reveal), (Some("m.png"), &r.first));
    assert_eq!(r.reveal.as_deref(), pc.received().join("m.png").to_str());
}

/// Both computers show the same one, the first that was chosen, whatever it's called; and never one of a few pixels,
/// which vanished behind the tick (637 files, 26 Dec): then the next one that was chosen, or the drawing (Mission 12
/// §20). The smallest lands first.
#[tokio::test]
async fn both_show_the_same_picture_and_never_one_of_a_few_pixels() {
    let mut mac = start("MacBook Pro", |_| {}).await;
    let mut pc = start("Desk PC", |_| {}).await;
    let addr = mac.addr().parse().unwrap();
    common::pair_ours(&mut mac, &mut pc, addr).await;
    let large = picture(400);
    for (n, px) in [1, 16, 95, 96].into_iter().enumerate() {
        for many in [false, true] {
            let out = mac.dir.path().join(format!("out {n} {many}"));
            std::fs::create_dir_all(&out).unwrap();
            let first = format!("Z first one {n} {many}.png");
            let mut names = vec![first.clone()];
            std::fs::write(out.join(&names[0]), picture(px)).unwrap();
            // (the others are larger, so the small one comes first, and lands first)
            for i in 0..if many { 599 } else { 0 } {
                names.push(format!("IMG_{n}_{:03}.png", 900 - i));
                std::fs::write(out.join(names.last().unwrap()), &large).unwrap();
            }
            mac.core.send(&pc.id().await, names.iter().map(|n| out.join(n)).collect()).await.unwrap();
            let shown = match (px >= 96, many) {
                (true, _) => Some(first.clone()),
                (false, true) => Some(format!("IMG_{n}_900.png")),
                (false, false) => None,
            };
            for node in [&mut mac, &mut pc] {
                let looked = |s: &Snapshot| {
                    let r = s.transfer().filter(|t| t.phase == TransferPhase::Done).and_then(|t| t.result.as_ref());
                    r.is_some_and(|r| r.picture || shown.is_none())
                };
                node.wait_for_within(Duration::from_secs(60), "done", looked).await;
                tokio::time::sleep(Duration::from_millis(100)).await;
                let r = node.core.snapshot().await.unwrap().transfers[0].result.clone().unwrap();
                let name = shown.as_deref().unwrap_or(&first);
                assert_eq!((r.cover.as_deref(), r.picture), (Some(name), shown.is_some()), "{px} px, many: {many}");
                let at = r.first.unwrap();
                assert_eq!(Path::new(&at).file_name().unwrap().to_str(), Some(name), "{}", node.name);
                assert!(Path::new(&at).is_file(), "{at}");
                assert!(portal_core::preview::image_preview(Path::new(&at)).is_some());
            }
            for node in [&mut mac, &mut pc] {
                node.dismiss().await;
                node.wait_for("put away", |s| s.transfers.is_empty()).await;
            }
        }
    }
}
