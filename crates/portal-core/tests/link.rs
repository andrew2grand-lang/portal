//! A link = one TLS 1.3 connection after the hello exchange.

use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use portal_core::identity::Identity;
use portal_core::model::{Os, Role};
use portal_core::net::link::{self, HandshakeError, Inbound, Link, LinkEvent};
use portal_core::net::{dial, listen};
use portal_core::proto::{self, ByeWhy, Frame, Hello, Msg, TransferId};
use portal_core::tls;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::mpsc;

fn tid(n: u64) -> TransferId {
    TransferId::from_number(n)
}

struct End {
    _dir: tempfile::TempDir,
    id: Identity,
}

fn end() -> End {
    let dir = tempfile::tempdir().unwrap();
    let id = Identity::load_or_create(dir.path()).unwrap();
    End { _dir: dir, id }
}

fn hello(id: &Identity, name: &str, proto_version: u32) -> Hello {
    Hello {
        proto: proto_version,
        id: id.device_id.clone(),
        name: name.into(),
        os: Os::current(),
        role: Role::Both,
        app: "test".into(),
        port: 1,
        can: vec![],
        now: None,
    }
}

/// Server accepts one connection, client dials it; returns both links.
async fn pair_of_links(
    server: &End,
    client: &End,
) -> (Link, mpsc::Receiver<LinkEvent>, Link, mpsc::Receiver<LinkEvent>) {
    pair_of_links_by(server, client, |addr| addr).await
}

/// The same, where the client dials another address than the server's own.
async fn pair_of_links_by(
    server: &End,
    client: &End,
    way: impl FnOnce(SocketAddr) -> SocketAddr,
) -> (Link, mpsc::Receiver<LinkEvent>, Link, mpsc::Receiver<LinkEvent>) {
    let listeners = listen::bind(0, true).await.unwrap();
    let addr = way(format!("127.0.0.1:{}", listeners.port).parse().unwrap());
    let server_cfg = tls::server_config(&server.id).unwrap();
    let server_hello = hello(&server.id, "Server", proto::PROTOCOL_VERSION);
    let (stx, srx) = mpsc::channel(64);
    let accept = tokio::spawn(async move {
        let (tcp, _) = listeners.accept().await.unwrap();
        let tls = link::accept_tls(tcp, server_cfg).await.unwrap();
        link::handshake(tls, false, server_hello, stx).await.unwrap()
    });
    let tcp = dial::dial(addr, None, Duration::from_secs(3)).await.unwrap();
    let tls =
        link::connect_tls(tcp, tls::client_config(&client.id, Some(server.id.fingerprint)).unwrap()).await.unwrap();
    let (ctx, crx) = mpsc::channel(64);
    let client_link =
        link::handshake(tls, true, hello(&client.id, "Client", proto::PROTOCOL_VERSION), ctx).await.unwrap();
    (accept.await.unwrap(), srx, client_link, crx)
}

async fn next_msg(rx: &mut mpsc::Receiver<LinkEvent>) -> Msg {
    match tokio::time::timeout(Duration::from_secs(5), rx.recv()).await.expect("timed out").expect("closed") {
        LinkEvent::Msg(_, m) => m,
        LinkEvent::Closed(_, why) => panic!("link closed: {why}"),
    }
}

#[tokio::test]
async fn both_sides_learn_who_the_other_is_and_derive_the_same_session_secret() {
    let (s, c) = (end(), end());
    let (server_link, _srx, client_link, _crx) = pair_of_links(&s, &c).await;

    assert_eq!(server_link.info().hello.name, "Client");
    assert_eq!(server_link.info().hello.id, c.id.device_id);
    assert_eq!(server_link.info().peer_fp, c.id.fingerprint);
    assert!(!server_link.info().dialer);
    assert_eq!(client_link.info().hello.name, "Server");
    assert_eq!(client_link.info().peer_fp, s.id.fingerprint);
    assert!(client_link.info().dialer);
    assert_eq!(server_link.info().exporter, client_link.info().exporter);
    assert_ne!(server_link.info().exporter, [0u8; 32]);
}

#[tokio::test]
async fn control_messages_flow_both_ways() {
    let (s, c) = (end(), end());
    let (server_link, mut srx, client_link, mut crx) = pair_of_links(&s, &c).await;
    client_link.send(Msg::PairAsk).await.unwrap();
    assert_eq!(next_msg(&mut srx).await, Msg::PairAsk);
    server_link.send(Msg::PairStop { why: None }).await.unwrap();
    assert_eq!(next_msg(&mut crx).await, Msg::PairStop { why: None });
}

#[tokio::test]
async fn transfer_messages_and_data_reach_the_sink_in_order() {
    let (s, c) = (end(), end());
    let (server_link, _srx, client_link, _crx) = pair_of_links(&s, &c).await;
    let (sink_tx, mut sink) = mpsc::channel(16);
    server_link.set_sink(Some(sink_tx));

    client_link
        .send_ordered(Msg::File {
            tid: tid(1),
            idx: 0,
            path: vec!["a".into()],
            size: 3,
            mtime: None,
            from: 0,
            bundle: false,
        })
        .await
        .unwrap();
    client_link.send_data(vec![1, 2, 3]).await.unwrap();
    client_link.send_ordered(Msg::Done { tid: tid(1) }).await.unwrap();

    let got = [sink.recv().await.unwrap(), sink.recv().await.unwrap(), sink.recv().await.unwrap()];
    assert!(matches!(&got[0], Inbound::Msg(Msg::File { idx: 0, .. })));
    assert!(matches!(&got[1], Inbound::Data(d) if d == &vec![1, 2, 3]));
    assert!(matches!(&got[2], Inbound::Msg(Msg::Done { tid: t }) if *t == tid(1)));
}

/// Case 8a of the outage table, 23 Dec: a transfer was taken up again on a connection in the
/// instant it closed. Nobody told it, and it waited for its data as long as silence is allowed.
#[tokio::test]
async fn a_transfer_put_on_a_connection_that_has_just_closed_hears_so_at_once() {
    let (s, c) = (end(), end());
    let (server_link, mut srx, client_link, _crx) = pair_of_links(&s, &c).await;
    client_link.close();
    while !matches!(srx.recv().await.expect("a close is told"), LinkEvent::Closed(..)) {}
    let (sink_tx, mut sink) = mpsc::channel::<Inbound>(16);
    server_link.set_sink(Some(sink_tx));
    let heard = tokio::time::timeout(Duration::from_secs(1), sink.recv()).await;
    assert!(matches!(heard, Ok(None)), "it waits for data that can't come");
}

/// Case 8a again: "asleep" was said behind the file data still on its way, and the socket closed.
/// The next acknowledgement to reach it was answered with a reset, and the goodbye was lost.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn last_words_arrive_behind_file_data_while_the_other_side_keeps_talking() {
    let (s, c) = (end(), end());
    let (server_link, _srx, client_link, mut crx) = pair_of_links(&s, &c).await;
    let (sink_tx, mut sink) = mpsc::channel(1);
    client_link.set_sink(Some(sink_tx));
    // As much as is taken while nobody reads, up to a megabyte (Linux takes many: more than leaves
    // in the second that last words get)
    let ms = Duration::from_millis;
    for _ in 0..4 {
        if tokio::time::timeout(ms(200), server_link.send_data(vec![7; 256 * 1024])).await.is_err() {
            break;
        }
    }
    let talks = client_link.clone();
    let talking = tokio::spawn(async move {
        loop {
            talks.ping();
            tokio::time::sleep(ms(1)).await;
        }
    });
    server_link.close_saying(Some(ByeWhy::Asleep));
    // It takes its time (a slow network, a busy disk): the goodbye waits its turn
    let reads_on = async {
        loop {
            tokio::select! {
                Some(_) = sink.recv() => tokio::time::sleep(ms(40)).await,
                Some(LinkEvent::Closed(_, why)) = crx.recv() => return why,
            }
        }
    };
    let why = tokio::time::timeout(Duration::from_secs(5), reads_on).await.expect("it hears of the close");
    talking.abort();
    assert_eq!(client_link.goodbye(), Some(Some(ByeWhy::Asleep)), "{why}");
}

/// Two computers that are just there (Mission 11 §12.5): a few bytes every ten seconds, and yet
/// each knows that the other is there; the moment something begins it's asked often again.
#[tokio::test(flavor = "multi_thread")]
async fn an_idle_connection_says_next_to_nothing_and_wakes_up_at_once() {
    let (s, c) = (end(), end());
    let (server_link, _srx, client_link, _crx) = pair_of_links(&s, &c).await;
    let asked = || client_link.pings() + server_link.pings();
    tokio::time::sleep(Duration::from_secs(1)).await;
    let before = asked();
    for _ in 0..23 {
        tokio::time::sleep(Duration::from_secs(1)).await;
        let quiet = client_link.quiet_for().max(server_link.quiet_for());
        assert!(quiet < client_link.alive_within(), "nothing is overdue: {quiet:?}");
    }
    // (one side asks, the other answers: 12 messages a minute at most, as §12.5 allows)
    assert!((1..=2).contains(&(asked() - before)), "{} pings in 23 seconds", asked() - before);
    assert_eq!(server_link.pings(), 1, "only the side that made the connection asks");
    assert!(!client_link.is_closed() && !server_link.is_closed());
    // Ten seconds of silence don't count against it when something begins
    let before = client_link.pings();
    client_link.set_busy(true);
    assert!(client_link.quiet_for() < Duration::from_millis(100));
    tokio::time::sleep(Duration::from_millis(1700)).await;
    assert!((3..=6).contains(&(client_link.pings() - before)), "{}", client_link.pings() - before);
}

/// Review of §12.5: a large copy marks nothing as under way. The side that gets it heard all it wanted
/// and never spoke, so the one that sent it took the connection for dead and dropped the rest.
#[tokio::test(flavor = "multi_thread")]
async fn whoever_gets_a_lot_on_an_idle_connection_keeps_speaking_up() {
    let (s, c) = (end(), end());
    let (server_link, _srx, client_link, _crx) = pair_of_links(&s, &c).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    let before = client_link.pings();
    for _ in 0..40 {
        let part = Msg::Clip { id: 1, n: 0, of: 1, auto: false, data: "x".repeat(64 * 1024), private: false };
        server_link.send(part).await.unwrap();
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(server_link.quiet_for() < Duration::from_millis(500), "{:?}", server_link.quiet_for());
    }
    let pings = client_link.pings() - before;
    assert!((3..=6).contains(&pings), "{pings} pings in 4 seconds of it");
    assert!(server_link.delivered(Duration::from_secs(5)).await);
    client_link.close();
    assert!(!server_link.delivered(Duration::from_secs(5)).await, "it closed before that arrived");
}

#[tokio::test]
async fn closing_one_side_is_reported_on_the_other() {
    let (s, c) = (end(), end());
    let (server_link, mut srx, client_link, _crx) = pair_of_links(&s, &c).await;
    client_link.close();
    let closed = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if let Some(LinkEvent::Closed(id, _)) = srx.recv().await {
                return id;
            }
        }
    })
    .await
    .unwrap();
    assert_eq!(closed, server_link.info().id);
    assert!(client_link.is_closed());
}

#[tokio::test]
async fn a_peer_on_another_protocol_version_gets_a_clear_error() {
    let (s, c) = (end(), end());
    let listeners = listen::bind(0, true).await.unwrap();
    let addr: SocketAddr = format!("127.0.0.1:{}", listeners.port).parse().unwrap();
    let server_cfg = tls::server_config(&s.id).unwrap();
    let server_hello = hello(&s.id, "Server", proto::PROTOCOL_VERSION);
    let accept = tokio::spawn(async move {
        let (tcp, _) = listeners.accept().await.unwrap();
        let tls = link::accept_tls(tcp, server_cfg).await.unwrap();
        link::handshake(tls, false, server_hello, mpsc::channel(4).0).await
    });
    let tcp = dial::dial(addr, None, Duration::from_secs(3)).await.unwrap();
    let mut tls = link::connect_tls(tcp, tls::client_config(&c.id, None).unwrap()).await.unwrap();
    proto::write_frame(&mut tls, &Frame::Control(Msg::Hello(hello(&c.id, "Future", 99)))).await.unwrap();
    tls.flush().await.unwrap();

    match accept.await.unwrap() {
        Err(HandshakeError::Incompatible { theirs, name, .. }) => {
            assert_eq!(theirs, 99);
            assert_eq!(name, "Future");
        }
        other => panic!("expected Incompatible, got {:?}", other.map(|l| l.info().hello.name.clone())),
    }
    // The client got the server's hello and then an explicit error.
    let mut seen = Vec::new();
    while let Ok(Ok(frame)) = tokio::time::timeout(Duration::from_secs(2), proto::read_frame(&mut tls)).await {
        seen.push(frame);
    }
    assert!(
        seen.iter()
            .any(|f| matches!(f, Frame::Control(Msg::Error { code: proto::ErrorCode::IncompatibleVersion, .. }))),
        "{seen:?}"
    );
}

/// Cancel must be the last thing of a transfer the other side hears: file
/// data still queued when it's cancelled is dropped, not sent after it (the
/// other side has left the transfer by then, and a new one may be starting).
#[tokio::test]
async fn data_queued_when_a_transfer_is_cancelled_is_never_sent_after_the_cancel() {
    let (s, c) = (end(), end());
    let (server, _srx, client, _crx) = pair_of_links(&s, &c).await;
    // The receiver isn't reading: its sink holds one item, so the socket and
    // then the sender's queue fill up.
    let (sink_tx, mut sink) = mpsc::channel(1);
    server.set_sink(Some(sink_tx));
    let chunk = vec![7u8; 1024 * 1024];
    let mut queued = 0;
    while tokio::time::timeout(Duration::from_millis(300), client.send_data(chunk.clone())).await.is_ok() {
        queued += 1;
        assert!(queued < 1000, "the queue never filled");
    }
    client.discard_queued();
    let cancel = Msg::Cancel { tid: tid(9), reason: proto::CancelReason::User };
    client.send(cancel).await.unwrap();

    let mut seen = Vec::new();
    while let Ok(Some(item)) = tokio::time::timeout(Duration::from_secs(2), sink.recv()).await {
        seen.push(match item {
            Inbound::Data(_) => "data",
            Inbound::Msg(Msg::Cancel { .. }) => "cancel",
            Inbound::Msg(_) => "other",
        });
    }
    let at = seen.iter().position(|k| *k == "cancel").expect("the cancel arrived");
    assert!(seen[at + 1..].iter().all(|k| *k != "data"), "data after the cancel: {seen:?}");
}

/// Stray file data outside a transfer (from one that just ended) is dropped;
/// the connection stays up.
#[tokio::test]
async fn stray_file_data_outside_a_transfer_keeps_the_connection() {
    let (s, c) = (end(), end());
    let (server, mut srx, client, _crx) = pair_of_links(&s, &c).await;
    client.send_data(vec![1u8; 4096]).await.unwrap();
    client.send(Msg::Ping).await.unwrap();
    client.send(Msg::Accept { tid: tid(3) }).await.unwrap();
    assert!(matches!(next_msg(&mut srx).await, Msg::Accept { tid: t } if t == tid(3)));
    assert!(!server.is_closed());
}

/// Mission 11 §2.8: at 1 Mbit/s a whole megabyte in one frame is one sign of
/// life every 8 s, and every message waits behind it. File data leaves in
/// small frames, with what else is to be said in between.
#[tokio::test]
async fn file_data_leaves_in_small_pieces_and_a_message_overtakes_it() {
    let (s, c) = (end(), end());
    let (server_link, mut srx, client_link, _crx) = pair_of_links(&s, &c).await;
    let (sink_tx, mut sink) = mpsc::channel(4096);
    server_link.set_sink(Some(sink_tx));
    // Far more than the two sockets hold, so most of it is still here when
    // the message is said
    let chunk: Vec<u8> = (0..1024 * 1024u32).map(|n| (n * 31 / 7) as u8).collect();
    let sending = tokio::spawn({
        let (link, chunk) = (client_link.clone(), chunk.clone());
        async move {
            for _ in 0..24 {
                link.send_data(chunk.clone()).await.unwrap();
            }
        }
    });
    let mut got: Vec<u8> = Vec::new();
    let mut take = |i: Inbound| match i {
        Inbound::Data(d) => {
            assert!(d.len() <= 64 * 1024, "a piece of {} bytes", d.len());
            got.extend(d);
            got.len()
        }
        other => panic!("{other:?}"),
    };
    take(sink.recv().await.unwrap());
    client_link.send(Msg::PairAsk).await.unwrap();
    let mut before = 0;
    let said = loop {
        tokio::select! {
            m = next_msg(&mut srx) => break m,
            i = sink.recv() => before = take(i.unwrap()),
        }
    };
    assert_eq!(said, Msg::PairAsk);
    assert!(before < 20 * 1024 * 1024, "the message waited behind {before} bytes");
    while take(sink.recv().await.unwrap()) < 24 * chunk.len() {}
    sending.await.unwrap();
    assert!(got == chunk.repeat(24), "every byte, in order");
}

/// A line in front of `to` that lets through 1,000 bytes every tenth of a second towards it, once `slow` says so.
fn a_trickle(to: SocketAddr, slow: Arc<AtomicBool>) -> SocketAddr {
    let door = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = door.local_addr().unwrap();
    door.set_nonblocking(true).unwrap();
    let door = tokio::net::TcpListener::from_std(door).unwrap();
    tokio::spawn(async move {
        let (near, _) = door.accept().await.unwrap();
        let far = tokio::net::TcpStream::connect(to).await.unwrap();
        far.set_nodelay(true).unwrap();
        let ((mut from, mut back), (mut answers, mut on)) = (near.into_split(), far.into_split());
        tokio::spawn(async move { tokio::io::copy(&mut answers, &mut back).await });
        let mut buf = vec![0; 64 * 1024];
        loop {
            let slow = slow.load(Ordering::Relaxed);
            let most = if slow { 1000 } else { buf.len() };
            let Ok(n @ 1..) = from.read(&mut buf[..most]).await else { return };
            if slow {
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            if on.write_all(&buf[..n]).await.is_err() {
                return;
            }
        }
    });
    addr
}

/// Outage case 9b: on a poor network the bytes of one encrypted record (16 KB) come over more than a second, and
/// the next one is held up as well. They're a sign of life when they arrive, not when their record is whole. That
/// the records are late still says how slow this network is, and how long it may be quiet.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn bytes_that_trickle_in_are_a_sign_of_life() {
    let (s, c) = (end(), end());
    let slow = Arc::new(AtomicBool::new(false));
    let (server_link, _srx, client_link, _crx) = pair_of_links_by(&s, &c, |to| a_trickle(to, slow.clone())).await;
    server_link.set_busy(true);
    let (sink_tx, _sink) = mpsc::channel(16);
    server_link.set_sink(Some(sink_tx));
    slow.store(true, Ordering::Relaxed);
    client_link.send_data(vec![7; 160 * 1024]).await.unwrap();
    // (what was on its way before it became slow)
    tokio::time::sleep(Duration::from_millis(500)).await;
    let (from, mut longest) = (Instant::now(), Duration::ZERO);
    while from.elapsed() < Duration::from_secs(11) {
        longest = longest.max(server_link.quiet_for());
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let limit = server_link.quiet_limit();
    eprintln!("a trickle of 10 KB/s: quiet for {longest:?} at most, and it may be for {limit:?}");
    assert!(longest < Duration::from_millis(800), "it counts as quiet for {longest:?} while bytes come all the time");
    assert!(limit > Duration::from_secs(4), "a slow network, and only {limit:?} are allowed");
}
