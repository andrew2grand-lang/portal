//! Computers on different protocol versions (Portal: 1, SeamDrop 0.3: 2,
//! Mission 04: 3, SeamDrop 0.5: 4) refuse each other, and Ithmo says which
//! one to update, on each side, from the app version each sends.

mod common;

use std::time::Duration;

use common::{TestNode, free_tcp_port, pair, start, start_in};
use portal_core::events::{Outdated, Snapshot};
use portal_core::identity::Identity;
use portal_core::model::{Os, Role};
use portal_core::net::{dial, link};
use portal_core::node::{Behind, behind, update_advice};
use portal_core::proto::{Hello, PROTOCOL_VERSION};
use portal_core::tls;
use tokio::sync::mpsc;

fn old_hello(proto: u32, id: portal_core::model::DeviceId, name: &str) -> Hello {
    Hello {
        proto,
        id,
        name: name.into(),
        os: Os::Windows,
        role: Role::Both,
        app: "0.3.1".into(),
        port: 1,
        can: vec![],
        now: None,
    }
}

/// The owner's bug: the MacBook Air, still on beta.1, said "My MacBook Neo:
/// older version" when the Neo was the newer one. Each side now says which
/// computer to update, from the app versions (Mission 09 §9.2's words).
#[test]
fn the_advice_says_on_each_side_which_computer_to_update() {
    assert_eq!(PROTOCOL_VERSION, 6, "Mission 08 speaks protocol 6");
    assert_eq!(update_advice("Desk PC", Behind::Them), "Update Ithmo on Desk PC: Settings, then Check for updates.");
    assert_eq!(update_advice("My MacBook Neo", Behind::Me), "Update this computer to use Ithmo with My MacBook Neo.");
    assert_eq!(update_advice("Desk PC", Behind::Neither), "Desk PC isn’t compatible with this version.");
}

/// Which side is behind: the app version each sends (in its hello and its
/// sighting), then the protocol number when there's no version to read.
#[test]
fn which_side_is_behind_comes_from_the_app_version_then_the_protocol() {
    // The owner's case: the Air on beta.1 (protocol 5), the Neo on beta.2 (6)
    assert_eq!(behind("0.6.0-beta.1", 5, Some("0.6.0-beta.2"), 6), Behind::Me);
    assert_eq!(behind("0.6.0-beta.2", 6, Some("0.6.0-beta.1"), 5), Behind::Them);
    // A release is newer than its test builds; numbers compare as numbers
    assert_eq!(behind("0.6.0-beta.9", 6, Some("0.6.0"), 6), Behind::Me);
    assert_eq!(behind("0.10.0", 7, Some("0.9.3"), 7), Behind::Them);
    assert_eq!(behind("0.6.0-beta.10", 6, Some("0.6.0-beta.9"), 6), Behind::Them);
    // A future version that kept the protocol number but turns this one away
    assert_eq!(behind("0.6.0", 6, Some("0.7.0"), 6), Behind::Me);
    // No version (a sighting from before 0.6.0-beta.3) or one that can't be read: the protocol decides
    assert_eq!(behind("0.6.0-beta.2", 6, None, 4), Behind::Them);
    assert_eq!(behind("0.6.0-beta.2", 6, Some("dev"), 7), Behind::Me);
    // Nothing to go on (protocol 0: the oldest apps sent none): theirs is older
    assert_eq!(behind("0.6.0-beta.2", 6, None, 0), Behind::Them);
    // Mission 09 §9.2: a computer that sends no version is the older one,
    // whatever protocol it speaks
    assert_eq!(behind("0.6.0-beta.3", 6, None, 7), Behind::Them);
    // The same version and still no common protocol: neither is behind
    assert_eq!(behind("0.6.0-beta.3", 6, Some("0.6.0-beta.3"), 7), Behind::Neither);
}

fn the_peer<'a>(s: &'a Snapshot, name: &str) -> &'a portal_core::events::PeerView {
    s.peers.iter().find(|p| p.name == name).expect(name)
}

/// Two real computers, paired, then one comes back on a version the other
/// can't talk to (`newer`: ahead of it, or behind). Returns both, mismatched.
async fn mismatched(newer: bool) -> (TestNode, TestNode) {
    let (proto, app) = if newer { (PROTOCOL_VERSION + 1, "0.7.0") } else { (PROTOCOL_VERSION - 1, "0.6.0-beta.1") };
    mismatched_on(proto, app).await
}

/// The Neo comes back speaking `proto` as app version `app`
async fn mismatched_on(proto: u32, app: &str) -> (TestNode, TestNode) {
    let mut air = start("MacBook Air", |c| c.app_version = "0.6.0-beta.3".into()).await;
    let mut neo = start("My MacBook Neo", |c| c.app_version = "0.6.0-beta.3".into()).await;
    pair(&mut air, &mut neo).await;
    neo.core.shutdown().await;
    air.wait_for("the Neo gone", |s| s.peers.iter().all(|p| !p.online)).await;
    let neo = start_in("My MacBook Neo", neo.dir, |c| {
        c.port = free_tcp_port();
        c.app_version = app.into();
        c.fault_proto = Some(proto);
    })
    .await;
    (air, neo)
}

/// The Neo is newer: the Air says to update the Air, the Neo says the Air
/// needs updating. Both directions of the owner's bug, over loopback.
#[tokio::test]
async fn the_older_computer_says_to_update_itself_and_the_newer_says_to_update_the_other() {
    let (mut air, mut neo) = mismatched(true).await;
    let err = air.core.connect(&neo.addr()).await.unwrap_err();
    assert_eq!(err, "Update this computer to use Ithmo with My MacBook Neo.");

    let a = air.wait_for("the Air marks the Neo", |s| the_peer(s, "My MacBook Neo").incompatible.is_some()).await;
    let p = the_peer(&a, "My MacBook Neo");
    assert_eq!(p.outdated, Some(Outdated::ThisComputer), "the Air is the one behind");
    assert_eq!(p.their_app.as_deref(), Some("0.7.0"));

    let n = neo.wait_for("the Neo marks the Air", |s| the_peer(s, "MacBook Air").incompatible.is_some()).await;
    let p = the_peer(&n, "MacBook Air");
    assert_eq!(p.outdated, Some(Outdated::Peer), "the Air is the one behind");
    assert_eq!(p.their_app.as_deref(), Some("0.6.0-beta.3"));
}

/// The other way round: the Neo comes back on an older version.
#[tokio::test]
async fn the_newer_computer_says_the_older_one_needs_updating() {
    let (mut air, mut neo) = mismatched(false).await;
    let err = air.core.connect(&neo.addr()).await.unwrap_err();
    assert_eq!(err, "Update Ithmo on My MacBook Neo: Settings, then Check for updates.");

    let a = air.wait_for("the Air marks the Neo", |s| the_peer(s, "My MacBook Neo").incompatible.is_some()).await;
    let p = the_peer(&a, "My MacBook Neo");
    assert_eq!(p.outdated, Some(Outdated::Peer), "the Neo is the one behind");
    assert_eq!(p.their_app.as_deref(), Some("0.6.0-beta.1"));

    let n = neo.wait_for("the Neo marks the Air", |s| the_peer(s, "MacBook Air").incompatible.is_some()).await;
    assert_eq!(the_peer(&n, "MacBook Air").outdated, Some(Outdated::ThisComputer), "the Neo is the one behind");
}

/// Connect by IP to a computer still running the old app.
#[tokio::test]
async fn connecting_to_an_old_app_says_to_update_it() {
    let mac = start("MacBook Pro", |_| {}).await;
    let old_dir = tempfile::tempdir().unwrap();
    let old = Identity::load_or_create(old_dir.path()).unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tls::server_config(&old).unwrap();
    let id = old.device_id.clone();
    tokio::spawn(async move {
        let (tcp, _) = listener.accept().await.unwrap();
        let tls = link::accept_tls(tcp, server).await.unwrap();
        let (tx, _rx) = mpsc::channel(8);
        let _ = link::handshake(tls, false, old_hello(1, id, "Old PC"), tx).await;
    });

    let err = mac.core.connect(&addr.to_string()).await.unwrap_err();
    assert_eq!(err, "Update Ithmo on Old PC: Settings, then Check for updates.");
}

/// Mission 09 §9.2: the same app version on both and still no common
/// protocol (a test build, say): neither is told to update; a neutral line,
/// with the details in the technical log.
#[tokio::test]
async fn equal_versions_that_cant_talk_say_so_without_blaming_either() {
    let (mut air, mut neo) = mismatched_on(PROTOCOL_VERSION + 1, "0.6.0-beta.3").await;
    let err = air.core.connect(&neo.addr()).await.unwrap_err();
    assert_eq!(err, "My MacBook Neo isn’t compatible with this version.");
    let a = air.wait_for("the Air marks the Neo", |s| the_peer(s, "My MacBook Neo").incompatible.is_some()).await;
    assert_eq!(the_peer(&a, "My MacBook Neo").outdated, Some(Outdated::Neither));
    let want = format!("protocol {}", PROTOCOL_VERSION + 1);
    assert!(
        air.drain_logs().iter().any(|l| l.contains("0.6.0-beta.3") && l.contains(&want)),
        "the versions and protocols are in the technical log"
    );
    let n = neo.wait_for("the Neo marks the Air", |s| the_peer(s, "MacBook Air").incompatible.is_some()).await;
    assert_eq!(the_peer(&n, "MacBook Air").outdated, Some(Outdated::Neither));
}

/// A computer that sends no version is taken for the older one (Mission 09
/// §9.2), even when its protocol number is higher.
#[tokio::test]
async fn a_computer_that_sends_no_version_is_the_one_to_update() {
    let mac = start("MacBook Pro", |_| {}).await;
    let old_dir = tempfile::tempdir().unwrap();
    let old = Identity::load_or_create(old_dir.path()).unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tls::server_config(&old).unwrap();
    let id = old.device_id.clone();
    tokio::spawn(async move {
        let (tcp, _) = listener.accept().await.unwrap();
        let tls = link::accept_tls(tcp, server).await.unwrap();
        let (tx, _rx) = mpsc::channel(8);
        let hello = Hello { app: String::new(), ..old_hello(PROTOCOL_VERSION + 1, id, "Odd PC") };
        let _ = link::handshake(tls, false, hello, tx).await;
    });
    let err = mac.core.connect(&addr.to_string()).await.unwrap_err();
    assert_eq!(err, "Update Ithmo on Odd PC: Settings, then Check for updates.");
}

/// A paired computer comes back running SeamDrop 0.3 (protocol 2): it shows
/// as needing an update, not as offline.
#[tokio::test]
async fn a_paired_computer_back_on_the_old_version_is_marked_for_update() {
    let mut mac = start("MacBook Pro", |_| {}).await;
    let mut pc = start("Desk PC", |_| {}).await;
    pair(&mut mac, &mut pc).await;
    let pc_identity = Identity::load_or_create(pc.dir.path()).unwrap();
    pc.core.shutdown().await;
    mac.wait_for("pc gone", |s| s.peers.iter().all(|p| !p.online)).await;

    let tcp = dial::dial(mac.addr().parse().unwrap(), None, Duration::from_secs(3)).await.unwrap();
    let tls = link::connect_tls(tcp, tls::client_config(&pc_identity, None).unwrap()).await.unwrap();
    let (tx, _rx) = mpsc::channel(8);
    // (This side's own check runs against protocol 6; the Mac is the one that refuses.)
    let _ = link::handshake(tls, true, old_hello(2, pc_identity.device_id.clone(), "Desk PC"), tx).await;

    let s = mac
        .wait_for("marked incompatible", |s| s.peers.iter().any(|p| p.name == "Desk PC" && p.incompatible == Some(2)))
        .await;
    assert_eq!(s.me.proto, 6);
    assert_eq!(the_peer(&s, "Desk PC").outdated, Some(Outdated::Peer));
}
