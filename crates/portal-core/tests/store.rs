use portal_core::model::{DeviceId, Fingerprint, Incoming, Os};
use portal_core::net::networks::NetId;
use portal_core::store::{KnownAddr, Many, Settings, Store, TrustedPeer};

fn peer(id: &str) -> TrustedPeer {
    TrustedPeer {
        id: DeviceId::parse(id).unwrap(),
        name: "Desk PC".into(),
        os: Os::Windows,
        fingerprint: Fingerprint::from_bytes([7; 32]),
        addrs: vec!["192.168.1.20:47920".into()],
        known: vec![],
        trusted: true,
        incoming: Incoming::Ask,
        paired_at: 1_700_000_000,
        renamed: false,
        kind: None,
        app: None,
        system: None,
        disconnected: false,
        clip_sync: false,
        clip_sync_at: 0,
        clip_asked: true,
        clip_to: Default::default(),
        shelf_share: false,
        shelf_share_at: 0,
        shelf_answered: false,
        yours: None,
        folder: None,
        went: None,
    }
}

const ID_A: &str = "0123456789abcdef0123456789abcdef";
const ID_B: &str = "fedcba9876543210fedcba9876543210";

#[test]
fn settings_have_the_defaults_from_the_brief() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let s = store.settings();
    assert!(s.skip_junk);
    // The owner's round: both file settings on by default (Advanced → Files)
    assert!(s.keep_dates, "original dates kept");
    // Mission 05 §4: new installs receive straight into Downloads
    assert_eq!(s.receive_dir, portal_core::store::downloads_dir());
    assert!(!s.device_name.trim().is_empty());
    // Mission 05 §8.2: "Get test builds" is off until switched on
    assert!(!s.test_builds);
}

#[test]
fn settings_survive_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    {
        let mut store = Store::open(dir.path()).unwrap();
        store
            .update_settings(|s: &mut Settings| {
                s.device_name = "Studio Mac".into();
                s.skip_junk = false;
            })
            .unwrap();
    }
    let store = Store::open(dir.path()).unwrap();
    assert_eq!(store.settings().device_name, "Studio Mac");
    assert!(!store.settings().skip_junk);
}

#[test]
fn corrupt_settings_fall_back_to_defaults() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("settings.json"), b"{not json").unwrap();
    let store = Store::open(dir.path()).unwrap();
    assert!(store.settings().skip_junk);
}

#[test]
fn trusted_peers_can_be_added_renamed_flagged_and_removed() {
    let dir = tempfile::tempdir().unwrap();
    {
        let mut store = Store::open(dir.path()).unwrap();
        store.upsert_peer(peer(ID_A)).unwrap();
        store.upsert_peer(peer(ID_B)).unwrap();
        store.rename_peer(&DeviceId::parse(ID_A).unwrap(), "Office PC").unwrap();
        store.set_incoming(&DeviceId::parse(ID_A).unwrap(), Incoming::Never).unwrap();
        store.remove_peer(&DeviceId::parse(ID_B).unwrap()).unwrap();
    }
    let store = Store::open(dir.path()).unwrap();
    let peers = store.peers();
    assert_eq!(peers.len(), 1);
    assert_eq!(peers[0].name, "Office PC");
    assert_eq!(peers[0].incoming, Incoming::Never);
    assert!(store.peer(&DeviceId::parse(ID_B).unwrap()).is_none());
}

#[test]
fn upserting_a_known_peer_replaces_it_instead_of_duplicating() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    store.upsert_peer(peer(ID_A)).unwrap();
    let mut again = peer(ID_A);
    again.name = "Renamed".into();
    store.upsert_peer(again).unwrap();
    assert_eq!(store.peers().len(), 1);
    assert_eq!(store.peers()[0].name, "Renamed");
}

#[test]
fn device_ids_must_be_32_lowercase_hex_chars() {
    assert!(DeviceId::parse(ID_A).is_some());
    assert!(DeviceId::parse("0123").is_none());
    assert!(DeviceId::parse("0123456789ABCDEF0123456789abcdef").is_none());
    assert!(DeviceId::parse("0123456789abcdef0123456789abcdeg").is_none());
}

/// A Mission 01 peers.json / settings.json, as written on the owner's computers.
fn mission_01_files(dir: &std::path::Path, role: &str, always: [bool; 2]) {
    let peers = serde_json::json!([
        {"id": ID_A, "name": "Desk PC", "os": "windows", "fingerprint": "07".repeat(32), "addrs": [],
         "trusted": true, "always_accept": always[0], "paired_at": 1_700_000_000u64, "renamed": false, "disconnected": false},
        {"id": ID_B, "name": "Studio PC", "os": "windows", "fingerprint": "08".repeat(32), "addrs": [],
         "trusted": true, "always_accept": always[1], "paired_at": 1_700_000_000u64},
    ]);
    std::fs::write(dir.join("peers.json"), serde_json::to_vec(&peers).unwrap()).unwrap();
    let settings = serde_json::json!({"device_name": "MacBook Pro", "receive_dir": "/tmp/Portal", "role": role, "skip_junk": true});
    std::fs::write(dir.join("settings.json"), serde_json::to_vec(&settings).unwrap()).unwrap();
}

fn incoming_of(store: &Store) -> Vec<Incoming> {
    store.peers().iter().map(|p| p.incoming).collect()
}

#[test]
fn always_accept_from_mission_01_becomes_always_accept() {
    let dir = tempfile::tempdir().unwrap();
    mission_01_files(dir.path(), "both", [true, false]);
    let store = Store::open(dir.path()).unwrap();
    assert_eq!(incoming_of(&store), [Incoming::Always, Incoming::Ask]);
}

#[test]
fn a_computer_set_to_send_now_refuses_files_from_every_device() {
    let dir = tempfile::tempdir().unwrap();
    mission_01_files(dir.path(), "send", [true, false]);
    let store = Store::open(dir.path()).unwrap();
    assert_eq!(incoming_of(&store), [Incoming::Never, Incoming::Never], "Send meant it never received");
}

#[test]
fn a_computer_set_to_receive_keeps_asking() {
    let dir = tempfile::tempdir().unwrap();
    mission_01_files(dir.path(), "receive", [false, true]);
    let store = Store::open(dir.path()).unwrap();
    assert_eq!(incoming_of(&store), [Incoming::Ask, Incoming::Always], "Receive limited sending, not receiving");
}

#[test]
fn migrated_files_are_saved_once_and_the_old_role_is_dropped() {
    let dir = tempfile::tempdir().unwrap();
    mission_01_files(dir.path(), "send", [true, false]);
    drop(Store::open(dir.path()).unwrap());
    let peers = std::fs::read_to_string(dir.path().join("peers.json")).unwrap();
    let settings = std::fs::read_to_string(dir.path().join("settings.json")).unwrap();
    assert!(peers.contains("\"incoming\": \"never\""), "{peers}");
    assert!(!settings.contains("role"), "{settings}");
    // Opening again doesn't apply the old role a second time
    let mut store = Store::open(dir.path()).unwrap();
    store.set_incoming(&DeviceId::parse(ID_A).unwrap(), Incoming::Ask).unwrap();
    let store = Store::open(dir.path()).unwrap();
    assert_eq!(incoming_of(&store), [Incoming::Ask, Incoming::Never]);
}

/// Going back to a Mission 01 build mustn't lose the pairings: it needs
/// `always_accept` in every saved peer.
#[test]
fn older_builds_can_still_read_the_saved_devices() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    store.upsert_peer(peer(ID_A)).unwrap();
    store.upsert_peer(peer(ID_B)).unwrap();
    store.set_incoming(&DeviceId::parse(ID_A).unwrap(), Incoming::Always).unwrap();
    store.set_incoming(&DeviceId::parse(ID_B).unwrap(), Incoming::Never).unwrap();
    let saved: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.path().join("peers.json")).unwrap()).unwrap();
    let always: Vec<_> = saved.as_array().unwrap().iter().map(|p| p["always_accept"].clone()).collect();
    assert_eq!(always, [serde_json::json!(true), serde_json::json!(false)]);
    // ...and that mirror never overrides the real setting when read back
    let store = Store::open(dir.path()).unwrap();
    assert_eq!(incoming_of(&store), [Incoming::Always, Incoming::Never]);
}

#[cfg(unix)]
#[test]
fn a_migration_that_cannot_be_saved_still_opens_with_the_migrated_settings() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    mission_01_files(dir.path(), "send", [true, false]);
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o555)).unwrap();
    let opened = Store::open(dir.path());
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o755)).unwrap();
    let store = opened.expect("the app still starts");
    assert_eq!(incoming_of(&store), [Incoming::Never, Incoming::Never]);
}

#[test]
fn updates_install_automatically_unless_turned_off() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("settings.json"), br#"{"device_name":"Mac","skip_junk":true}"#).unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    assert!(store.settings().auto_update, "on for settings saved before the option existed");
    store.update_settings(|s| s.auto_update = false).unwrap();
    assert!(!Store::open(dir.path()).unwrap().settings().auto_update, "kept");
}

/// Mission 07 §6.3, changed by Mission 10 §8: a test build always gets test builds (the switch
/// is hidden while every release is a beta, so an install that had it off is turned on too);
/// a stable build keeps its choice (`tests/test_builds.rs` has the rest).
#[tokio::test]
async fn a_test_build_gets_test_builds() {
    for (version, fresh, want) in [("0.6.0-beta.1", true, true), ("0.6.0", true, false), ("0.6.0-beta.2", false, true)]
    {
        let dir = tempfile::tempdir().unwrap();
        if !fresh {
            let mut store = portal_core::store::Store::open(dir.path()).unwrap();
            store.update_settings(|s| s.test_builds = false).unwrap();
        }
        let mut cfg = portal_core::Config::new(dir.path(), version);
        cfg.port = 0;
        cfg.loopback_only = true;
        let (core, _events) = portal_core::Core::start(cfg).await.unwrap();
        assert_eq!(core.snapshot().await.unwrap().me.test_builds, want, "{version}, fresh: {fresh}");
        core.shutdown().await;
    }
}

/// Mission 08 §2.6: a pairing that had clipboard sync on keeps sending; one
/// that didn't stays off; pairings from before aren't asked the new
/// question (only a new pairing is).
#[test]
fn clipboard_switches_survive_the_move_to_one_way_sync() {
    let dir = tempfile::tempdir().unwrap();
    let mut on = serde_json::to_value(peer(ID_A)).unwrap();
    let mut off = serde_json::to_value(peer(ID_B)).unwrap();
    for (p, sync) in [(&mut on, true), (&mut off, false)] {
        let o = p.as_object_mut().unwrap();
        o.insert("clip_sync".into(), sync.into());
        o.insert("clip_sync_at".into(), 1_733_400_000_000u64.into());
        o.remove("clip_asked");
    }
    std::fs::write(dir.path().join("peers.json"), serde_json::to_vec(&vec![on, off]).unwrap()).unwrap();
    let store = Store::open(dir.path()).unwrap();
    let got: Vec<(bool, bool)> = store.peers().iter().map(|p| (p.clip_sync, p.clip_asked)).collect();
    assert_eq!(got, vec![(true, true), (false, true)]);
}

/// Mission 08 §1.9: a fresh install puts received files straight into
/// Downloads (Mission 05 §4), not Downloads/Ithmo.
#[test]
fn a_fresh_install_receives_straight_into_downloads() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let s = store.settings();
    assert_eq!(s.receive_mode, Some(portal_core::store::ReceiveMode::Loose));
    assert!(!s.receive_dir.ends_with("Ithmo"), "{}", s.receive_dir.display());
    assert!(!s.folder_per_device);
}

// ---- the addresses of a paired computer (Mission 11 §2.4) ----------------------------------

const DAY: u64 = 24 * 3600 * 1000;

/// (address, network, worked) of everything kept for the one computer.
/// "Ask me" is gone (Mission 12 §15): whoever had it, the default until beta.5, gets one folder. Whoever chose Loose
/// keeps it.
#[test]
fn ask_me_becomes_one_folder_and_loose_stays() {
    let of = |many: &str| {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("settings.json"), format!(r#"{{"device_name":"Desk PC"{many}}}"#)).unwrap();
        let mut store = Store::open(dir.path()).unwrap();
        // (and it's saved so: the next start, and an older version, read one that there is)
        store.update_settings(|_| {}).unwrap();
        let saved = std::fs::read_to_string(dir.path().join("settings.json")).unwrap();
        assert!(!saved.contains("ask\""), "{saved}");
        assert_eq!(store.settings().device_name, "Desk PC", "nothing else is lost");
        store.settings().many
    };
    assert_eq!(of(r#","many":"ask""#), Many::Folder);
    assert_eq!(of(r#","many":"folder""#), Many::Folder);
    assert_eq!(of(r#","many":"loose""#), Many::Loose);
    assert_eq!(of(""), Many::Folder, "from before there was a choice");
}

fn kept(store: &Store) -> Vec<(String, Option<NetId>, bool)> {
    store.peers()[0].known.iter().map(|a| (a.addr.clone(), a.net.clone(), a.worked.is_some())).collect()
}

fn addr(s: &str) -> std::net::SocketAddr {
    s.parse().unwrap()
}

#[test]
fn an_address_is_kept_with_its_network_and_survives_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let (id, home) = (DeviceId::parse(ID_A).unwrap(), NetId::named("home"));
    {
        let mut store = Store::open(dir.path()).unwrap();
        store.upsert_peer(TrustedPeer { addrs: vec![], ..peer(ID_A) }).unwrap();
        store.addrs_told(&id, &[addr("192.168.1.20:47920"), addr("[fe80::20%7]:47920")], &home, DAY).unwrap();
        store.addr_worked(&id, &addr("192.168.1.20:47920"), Some(&home), DAY + 5).unwrap();
        store.addr_worked(&id, &addr("169.254.7.7:47920"), None, DAY + 9).unwrap();
    }
    let store = Store::open(dir.path()).unwrap();
    let mut all = kept(&store);
    all.sort_by(|a, b| a.0.cmp(&b.0));
    let want = [
        ("169.254.7.7:47920".to_owned(), None, true),
        ("192.168.1.20:47920".to_owned(), Some(home.clone()), true),
        ("[fe80::20]:47920".to_owned(), Some(home), false), // (which interface is this computer's own business)
    ];
    assert_eq!(all, want);
    assert_eq!(
        store.peers()[0].addrs,
        ["169.254.7.7:47920", "192.168.1.20:47920"],
        "and older versions still find the ones that worked"
    );
}

#[test]
fn only_the_last_eight_addresses_are_kept_and_for_thirty_days() {
    let dir = tempfile::tempdir().unwrap();
    let (id, home) = (DeviceId::parse(ID_A).unwrap(), NetId::named("home"));
    let mut store = Store::open(dir.path()).unwrap();
    store.upsert_peer(TrustedPeer { addrs: vec![], ..peer(ID_A) }).unwrap();
    store.addr_worked(&id, &addr("192.168.1.99:47920"), Some(&home), DAY).unwrap();
    for n in 1..=12u64 {
        store.addrs_told(&id, &[addr(&format!("192.168.1.{n}:47920"))], &home, 2 * DAY + n).unwrap();
    }
    let all = kept(&store);
    assert_eq!(all.len(), 8);
    assert!(all.iter().any(|a| a.0 == "192.168.1.99:47920"), "the one that worked stays: {all:?}");
    assert!(all.iter().any(|a| a.0 == "192.168.1.12:47920") && !all.iter().any(|a| a.0 == "192.168.1.1:47920"));
    // A month on, only what was heard of since
    store.addr_worked(&id, &addr("192.168.1.50:47920"), Some(&home), 40 * DAY).unwrap();
    assert_eq!(kept(&store), [("192.168.1.50:47920".to_owned(), Some(home), true)]);
}

#[test]
fn addresses_from_before_are_kept_until_one_is_known_to_work() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("peers.json");
    let mut old = serde_json::to_value(vec![peer(ID_A)]).unwrap();
    old[0]["addrs"] = serde_json::json!(["192.168.1.20:47920", "192.168.1.8:47920"]);
    old[0].as_object_mut().unwrap().remove("known");
    std::fs::write(&file, serde_json::to_vec(&old).unwrap()).unwrap();

    let mut store = Store::open(dir.path()).unwrap();
    let known: Vec<KnownAddr> = store.peers()[0].known.clone();
    assert_eq!(known.len(), 2);
    assert!(known.iter().all(|a| a.net == Some(NetId::from_before())), "{known:?}");
    assert!(known[0].worked > known[1].worked, "the most recent first");
    let (id, home) = (DeviceId::parse(ID_A).unwrap(), NetId::named("home"));
    let now = known[0].seen + 1000;
    store.addr_worked(&id, &addr("192.168.1.20:47920"), Some(&home), now).unwrap();
    assert_eq!(kept(&store), [("192.168.1.20:47920".to_owned(), Some(home), true)]);
}

#[test]
fn an_address_filed_before_the_network_was_known_gets_its_network_then() {
    let dir = tempfile::tempdir().unwrap();
    let (id, home) = (DeviceId::parse(ID_A).unwrap(), NetId::named("home"));
    let mut store = Store::open(dir.path()).unwrap();
    store.upsert_peer(TrustedPeer { addrs: vec![], ..peer(ID_A) }).unwrap();
    store.addr_worked(&id, &addr("192.168.1.20:47920"), None, DAY).unwrap();
    store.addr_worked(&id, &addr("192.168.1.20:47920"), Some(&home), DAY + 900).unwrap();
    assert_eq!(kept(&store), [("192.168.1.20:47920".to_owned(), Some(home), true)]);
}
