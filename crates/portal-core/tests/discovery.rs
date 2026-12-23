//! Discovery: mDNS and the UDP broadcast fallback (brief §6.1).

use std::net::SocketAddr;
use std::time::Duration;

use portal_core::model::{DeviceId, Os};
use portal_core::net::discovery::{self, Announce, DiscoveryConfig, Sighting, Via};
use tokio::sync::mpsc;

fn free_udp_port() -> u16 {
    std::net::UdpSocket::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

fn config(name: &str, tcp_port: u16, udp_port: u16) -> DiscoveryConfig {
    DiscoveryConfig {
        id: DeviceId::random(),
        name: name.into(),
        os: Os::current(),
        proto: portal_core::proto::PROTOCOL_VERSION,
        app: "0.6.0-beta.3".into(),
        kind: None,
        port: tcp_port,
        udp_port,
        mdns: false,
        broadcast: true,
        extra_targets: vec![],
        loopback: true,
    }
}

async fn first_sighting_of(rx: &mut mpsc::Receiver<Sighting>, id: &DeviceId, via: Via, wait: Duration) -> Sighting {
    tokio::time::timeout(wait, async {
        loop {
            let s = rx.recv().await.expect("discovery stopped");
            if &s.id == id && s.via == via {
                return s;
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("no {via:?} sighting within {wait:?}"))
}

#[test]
fn announcements_round_trip_and_garbage_is_ignored() {
    let a = Announce {
        proto: 1,
        app: Some("0.6.0-beta.3".into()),
        id: DeviceId::random(),
        name: "Desk PC".into(),
        os: Os::Windows,
        kind: Some(portal_core::model::DeviceKind::Desktop),
        port: 47920,
        uport: 47920,
        reply: false,
    };
    assert_eq!(discovery::decode_announce(&discovery::encode_announce(&a)), Some(a));
    assert_eq!(discovery::decode_announce(b"hello"), None);
    assert_eq!(discovery::decode_announce(b"PORTAL1\n{not json"), None);
    assert_eq!(discovery::decode_announce(&[0u8; 2000]), None);
}

/// Versions before 0.6.0-beta.3 announce no app version; theirs still reads
/// (the protocol number then says which side is newer).
#[test]
fn an_announcement_from_an_older_version_still_reads() {
    let id = DeviceId::random();
    let old = format!(
        r#"PORTAL1
{{"proto":6,"id":"{id}","name":"MacBook Air","os":"macos","port":47920,"uport":47920,"reply":false}}"#
    );
    let a = discovery::decode_announce(old.as_bytes()).expect("reads");
    assert_eq!((a.proto, a.app, a.kind), (6, None, None));
}

// Mission 09 §2.3: the kind travels as an optional field, left out when unknown
#[test]
fn an_announcement_carries_the_kind_only_when_there_is_one() {
    let id = DeviceId::random();
    let with = format!(
        r#"PORTAL1
{{"proto":6,"app":"0.6.0-beta.3","id":"{id}","name":"Desk PC","os":"windows","kind":"desktop","port":47920,"uport":47920,"reply":false}}"#
    );
    let a = discovery::decode_announce(with.as_bytes()).expect("reads");
    assert_eq!(a.kind, Some(portal_core::model::DeviceKind::Desktop));
    let again = discovery::decode_announce(&discovery::encode_announce(&a)).expect("round trip");
    assert_eq!(again.kind, a.kind);
    let none = discovery::Announce { kind: None, ..a };
    assert!(!String::from_utf8_lossy(&discovery::encode_announce(&none)).contains("kind"));
}

#[tokio::test]
async fn two_devices_find_each_other_by_udp_broadcast_and_ignore_themselves() {
    let (pa, pb) = (free_udp_port(), free_udp_port());
    let mut ca = config("Mac", 5001, pa);
    let mut cb = config("PC", 5002, pb);
    // Loopback has no broadcast; aim each side at the other directly.
    ca.extra_targets = vec![format!("127.0.0.1:{pb}").parse().unwrap()];
    cb.extra_targets = vec![format!("127.0.0.1:{pa}").parse().unwrap()];
    let (ida, idb) = (ca.id.clone(), cb.id.clone());
    let (txa, mut rxa) = mpsc::channel(64);
    let (txb, mut rxb) = mpsc::channel(64);
    let a = discovery::start(ca, txa).await.unwrap();
    let b = discovery::start(cb, txb).await.unwrap();
    a.announce();
    b.announce();

    let seen_by_a = first_sighting_of(&mut rxa, &idb, Via::Broadcast, Duration::from_secs(5)).await;
    let seen_by_b = first_sighting_of(&mut rxb, &ida, Via::Broadcast, Duration::from_secs(5)).await;

    assert_eq!(seen_by_a.name, "PC");
    // The app version travels too, so a mismatch can say which side is newer
    assert_eq!(seen_by_a.app.as_deref(), Some("0.6.0-beta.3"));
    assert_eq!(seen_by_a.addr, "127.0.0.1:5002".parse::<SocketAddr>().unwrap());
    assert_eq!(seen_by_b.addr, "127.0.0.1:5001".parse::<SocketAddr>().unwrap());
    // Nobody reports itself.
    while let Ok(s) = rxa.try_recv() {
        assert_ne!(s.id, ida);
    }
}

#[tokio::test]
async fn a_new_device_gets_an_immediate_unicast_reply() {
    // B announces only once (no extra targets on B) but A replies, so B still learns about A.
    let (pa, pb) = (free_udp_port(), free_udp_port());
    let ca = config("Mac", 5001, pa);
    let mut cb = config("PC", 5002, pb);
    cb.extra_targets = vec![format!("127.0.0.1:{pa}").parse().unwrap()];
    let ida = ca.id.clone();
    let (txa, _rxa) = mpsc::channel(64);
    let (txb, mut rxb) = mpsc::channel(64);
    let _a = discovery::start(ca, txa).await.unwrap();
    let b = discovery::start(cb, txb).await.unwrap();
    b.announce();
    let seen = first_sighting_of(&mut rxb, &ida, Via::Broadcast, Duration::from_secs(5)).await;
    assert_eq!(seen.name, "Mac");
}

/// Mission 11 §2.3: what goes out is decided in one place (`node::effort`).
/// Discovery itself sends nothing until it's told, and then exactly that.
#[tokio::test]
async fn nothing_is_sent_until_asked_for_and_then_just_that() {
    let other = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let to = other.local_addr().unwrap();
    let next = async |within: Duration| {
        let mut heard = [0u8; 2048];
        let (n, _) = tokio::time::timeout(within, other.recv_from(&mut heard)).await.ok()?.unwrap();
        discovery::decode_announce(&heard[..n])
    };
    let mut c = config("Mac", 5001, free_udp_port());
    c.extra_targets = vec![to];
    let (tx, _rx) = mpsc::channel(64);
    let d = discovery::start(c, tx).await.unwrap();
    assert_eq!(next(Duration::from_millis(1500)).await, None);

    d.announce();
    let said = next(Duration::from_secs(1)).await.expect("an announcement");
    assert_eq!((said.name.as_str(), said.reply), ("Mac", false));
    d.question(vec![to]);
    assert!(next(Duration::from_secs(1)).await.is_some(), "the question is an announcement to one address");
    assert_eq!(next(Duration::from_millis(800)).await, None, "once each");
}

/// Real multicast between two daemons on this machine. Needs a network
/// interface with multicast (not available on every CI runner).
#[tokio::test]
#[ignore = "needs a multicast-capable interface; run with --ignored"]
async fn two_devices_find_each_other_by_mdns() {
    let mut ca = config("Mac", 5101, free_udp_port());
    let mut cb = config("PC", 5102, free_udp_port());
    for c in [&mut ca, &mut cb] {
        c.mdns = true;
        c.broadcast = false;
        c.loopback = false;
    }
    let (ida, idb) = (ca.id.clone(), cb.id.clone());
    let (txa, mut rxa) = mpsc::channel(256);
    let (txb, mut rxb) = mpsc::channel(256);
    let a = discovery::start(ca, txa).await.unwrap();
    let b = discovery::start(cb, txb).await.unwrap();
    a.ask();
    b.ask();
    let seen_by_a = first_sighting_of(&mut rxa, &idb, Via::Mdns, Duration::from_secs(5)).await;
    let seen_by_b = first_sighting_of(&mut rxb, &ida, Via::Mdns, Duration::from_secs(5)).await;
    assert_eq!(seen_by_a.name, "PC");
    assert_eq!(seen_by_a.addr.port(), 5102);
    assert_eq!(seen_by_b.addr.port(), 5101);
}
