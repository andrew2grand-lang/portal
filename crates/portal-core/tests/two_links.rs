//! Two or three connections between two computers at once, message by message
//! (Mission 11 §2.5): the other computer is scripted, so what crosses on the
//! way crosses every time. `outages.rs` has the same with two real ones.

mod common;

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use common::air::{Air, Front};
use common::{TestNode, Transfers, free_tcp_port, pair_ours, paired_online, set_known_addrs, start_in, within};
use portal_core::clip::{self, Contents, MemoryClipboard, Read};
use portal_core::events::{Event, ReachState, Snapshot, TransferPhase, WhyAway};
use portal_core::identity::Identity;
use portal_core::model::{Incoming, Os, Role};
use portal_core::net::dial;
use portal_core::net::link::{self, Inbound, Link, LinkEvent};
use portal_core::node::Config;
use portal_core::proto::{
    self, ByeWhy, CAN_GROW, CAN_MOVE, CancelReason, DeclineReason, Hello, ItemKind, Msg, Offer, OfferItem, TransferId,
};
use portal_core::store::{Store, TrustedPeer};
use portal_core::tls;
use portal_core::transfer::cloud::InCloud;
use portal_core::transfer::shown::Shown;
use tokio::sync::mpsc;
use tokio::time::sleep;

const fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// Long enough for anything said to have been acted on.
const A_MOMENT: Duration = ms(300);
/// A connection that spoke within this is alive (`Link::alive_within`, at most).
const ALIVE: Duration = ms(1700);

/// The scripted computer, and a real one that knows it as its own.
struct Script {
    me: Identity,
    node: TestNode,
}

struct Conn {
    link: Link,
    events: mpsc::Receiver<LinkEvent>,
    sink: mpsc::Receiver<Inbound>,
}

impl Script {
    /// `decides`: the real one has the smaller id, so it's the one that decides.
    async fn new(decides: bool) -> Script {
        Script::with(decides, |_| {}).await
    }

    async fn with(decides: bool, tweak: impl FnOnce(&mut Config)) -> Script {
        let dir = tempfile::tempdir().unwrap();
        let node = Identity::load_or_create(dir.path()).unwrap();
        let me = loop {
            let mine = tempfile::tempdir().unwrap();
            let me = Identity::load_or_create(mine.path()).unwrap();
            if (node.device_id < me.device_id) == decides {
                break me;
            }
        };
        let trusted = TrustedPeer {
            id: me.device_id.clone(),
            name: "Script".into(),
            os: Os::Macos,
            fingerprint: me.fingerprint,
            addrs: vec![],
            known: vec![],
            trusted: true,
            incoming: Incoming::Always,
            paired_at: 0,
            renamed: false,
            kind: None,
            app: None,
            system: None,
            disconnected: false,
            clip_sync: false,
            clip_sync_at: 0,
            clip_asked: true,
            shelf_share: false,
            shelf_share_at: 0,
            shelf_answered: false,
            clip_to: Default::default(),
            yours: None,
            folder: None,
            went: None,
        };
        Store::open(dir.path()).unwrap().upsert_peer(trusted).unwrap();
        Script { me, node: start_in("Desk PC", dir, tweak).await }
    }

    async fn connect(&self) -> Conn {
        self.connect_as(&[CAN_MOVE]).await
    }

    /// Files from the real one are always accepted there, and can join a send that runs: only then does the real one
    /// look at the end of a send how much of it is there.
    async fn connect_and_take_by_itself(&self) -> Conn {
        let c = self.connect_as(&[CAN_MOVE, CAN_GROW]).await;
        let (role, name) = (Role::Both, "Script".to_owned());
        let always = Some(Incoming::Always);
        c.link
            .send(Msg::Status { role, name, accepts: always, kind: None, system: None, one_folder: None })
            .await
            .unwrap();
        c
    }

    /// As 0.6.0-beta.4 and older ones do: they can't move to another connection.
    async fn connect_older(&self) -> Conn {
        self.connect_as(&[]).await
    }

    async fn connect_as(&self, can: &[&str]) -> Conn {
        let mut conn = self.knock(can).await;
        assert!(conn.hears(|m| matches!(m, Msg::Welcome { paired: true })).await, "taken in");
        conn
    }

    /// Connected, and not taken in yet.
    async fn knock(&self, can: &[&str]) -> Conn {
        self.go_in(self.at_the_door().await, can).await.unwrap()
    }

    /// In the doorway: each knows who the other is, and nobody has said hello yet.
    async fn at_the_door(&self) -> tokio_rustls::TlsStream<tokio::net::TcpStream> {
        let theirs = Identity::load_or_create(self.node.dir.path()).unwrap();
        let tcp = dial::dial(self.node.addr().parse().unwrap(), None, Duration::from_secs(3)).await.unwrap();
        let tls = tls::client_config(&self.me, Some(theirs.fingerprint)).unwrap();
        link::connect_tls(tcp, tls).await.unwrap()
    }

    async fn go_in(
        &self,
        tls: tokio_rustls::TlsStream<tokio::net::TcpStream>,
        can: &[&str],
    ) -> Result<Conn, link::HandshakeError> {
        let hello = Hello {
            proto: proto::PROTOCOL_VERSION,
            id: self.me.device_id.clone(),
            name: "Script".into(),
            os: Os::Macos,
            role: Role::Both,
            app: "test".into(),
            port: 1,
            can: can.iter().map(|c| c.to_string()).collect(),
            now: None,
        };
        let (events_tx, events) = mpsc::channel(64);
        let link = link::handshake(tls, true, hello, events_tx).await?;
        let (sink_tx, sink) = mpsc::channel(64);
        link.set_sink(Some(sink_tx));
        Ok(Conn { link, events, sink })
    }

    /// Open connections, as the real one counts them.
    async fn open(&self) -> usize {
        self.node.core.link_stats().await.links.values().sum()
    }

    async fn until_none_is_open(&self, what: &str) {
        for _ in 0..100 {
            if self.open().await == 0 {
                return;
            }
            sleep(ms(20)).await;
        }
        panic!("still open: {what}");
    }

    /// Exactly these are on the real one's screen, in such a phase.
    async fn shows(&self, within: Duration, what: &[(TransferId, TransferPhase)]) {
        let began = std::time::Instant::now();
        loop {
            let now: Vec<_> =
                self.node.core.snapshot().await.unwrap().transfers.iter().map(|t| (t.id, t.phase)).collect();
            if now == what {
                return;
            }
            assert!(began.elapsed() < within, "it shows {now:?}, not {what:?}");
            sleep(ms(20)).await;
        }
    }
}

impl Script {
    /// The first one on the real one's screen that's in such a phase, once there is one.
    async fn until_one_is(&self, phase: TransferPhase) -> TransferId {
        for _ in 0..200 {
            let now = self.node.core.snapshot().await.unwrap();
            if let Some(t) = now.transfers.iter().find(|t| t.phase == phase) {
                return t.id;
            }
            sleep(ms(20)).await;
        }
        panic!("none is ever {phase:?}");
    }
}

impl Conn {
    /// Such a message comes within two seconds.
    async fn hears(&mut self, what: impl Fn(&Msg) -> bool) -> bool {
        self.hears_within(ms(2000), what).await
    }

    async fn hears_within(&mut self, within: Duration, what: impl Fn(&Msg) -> bool) -> bool {
        tokio::time::timeout(within, async {
            loop {
                let msg = tokio::select! {
                    ev = self.events.recv() => match ev {
                        Some(LinkEvent::Msg(_, m)) => m,
                        Some(LinkEvent::Closed(..)) | None => return false,
                    },
                    m = self.sink.recv() => match m {
                        Some(Inbound::Msg(m)) => m,
                        Some(Inbound::Data(_)) => continue,
                        None => return false,
                    },
                };
                if what(&msg) {
                    return true;
                }
            }
        })
        .await
        .unwrap_or(false)
    }

    /// "The connection I use has been quiet here for so long."
    fn says_quiet(&self, about: &Conn, quiet: Duration) {
        let (about, ms) = (about.link.info().name, quiet.as_millis() as u64);
        self.link.try_send(Msg::LinkHeard { about, ms, spare: false, better: None });
    }

    fn is_open(&self) -> bool {
        !self.link.is_closed()
    }
}

fn is_use(m: &Msg) -> bool {
    matches!(m, Msg::LinkUse { .. })
}

/// Three connections, and the report about the first one, on the third, comes
/// when the second has already replaced it. (As it was: taken for a report
/// about the second, which then closed.)
#[tokio::test]
async fn a_word_about_the_old_connection_says_nothing_about_the_new_one() {
    let s = Script::new(true).await;
    let old = s.connect().await;
    let mut second = s.connect().await;
    second.says_quiet(&old, ms(3000));
    assert!(second.hears(is_use).await, "it moves over to the second");
    // Made at the same moment, and said before "it moves over" was heard there
    let mut third = s.connect().await;
    third.says_quiet(&old, ms(3000));
    assert!(!third.hears_within(A_MOMENT, is_use).await, "not to the third");
    assert!(second.is_open(), "and the second stays open");
    // Now it has been heard, and this is how the new one does over there
    third.says_quiet(&second, ms(10));
    sleep(A_MOMENT).await;
    assert!(second.is_open() && !third.is_open(), "one stays: the one in use");
    assert_eq!(s.open().await, 1);
}

/// What was said on a connection before it closed can still wait to be read.
/// (As it was: it could be chosen again, and the one that works was closed.)
#[tokio::test(flavor = "multi_thread")]
async fn nothing_said_on_a_closed_connection_decides_anything() {
    let s = Script::new(true).await;
    let old = s.connect().await;
    let mut second = s.connect().await;
    s.node.core.fault_busy(ms(400)).await;
    sleep(ms(100)).await;
    second.says_quiet(&old, ms(3000));
    sleep(ms(100)).await;
    old.says_quiet(&second, ms(3000));
    assert!(second.hears(is_use).await, "it moves over to the second");
    sleep(A_MOMENT).await;
    assert!(second.is_open(), "and stays there");
    assert_eq!(s.open().await, 1);
}

/// The one that decides may be choosing just the one that the other side
/// would close. (As it was: "we talk on the second one" closed the third.)
#[tokio::test]
async fn the_side_that_doesnt_decide_closes_nothing_that_works() {
    let s = Script::new(false).await;
    let old = s.connect().await;
    let (second, mut third) = (s.connect().await, s.connect().await);
    second.says_quiet(&old, ms(3000)); // (it names the one it takes the place of, Mission 12 §35)
    second.link.try_send(Msg::LinkUse { quiet: true });
    sleep(A_MOMENT).await;
    assert!(third.is_open(), "the third is still there to be chosen");
    assert!(old.is_open(), "closing is for the side that decides");
    // …which has changed its mind: the second went quiet over there
    third.says_quiet(&second, ms(3000));
    third.link.try_send(Msg::LinkUse { quiet: true });
    second.link.close();
    old.link.close();
    sleep(A_MOMENT).await;
    assert_eq!(s.open().await, 1);
    assert!(third.hears_within(ALIVE, |m| matches!(m, Msg::Ping)).await || third.is_open(), "the third is in use");
}

/// Two Ithmos on one PC, and the one that decides is on that side: the second one was here before, and names an
/// earlier connection of its own. That's no word about the one in use. (As it was: any name that had been here once
/// was believed, and the second one took over.)
#[tokio::test]
async fn a_second_program_that_was_here_before_takes_nothing_over() {
    let s = Script::new(false).await;
    let earlier = s.connect().await;
    earlier.link.close();
    s.until_none_is_open("the second program's first one").await;
    let used = s.connect().await;
    sleep(A_MOMENT).await;
    let since = async || s.node.core.link_stats().await.since[&s.me.device_id];
    let before = since().await;
    let again = s.connect().await;
    again.says_quiet(&earlier, ms(3000));
    again.link.try_send(Msg::LinkUse { quiet: true });
    sleep(A_MOMENT).await;
    assert_eq!(since().await, before, "it goes on over the same one");
    assert!(used.is_open());
    // The word of the program at the other end of the one in use still counts
    let next = s.connect().await;
    next.says_quiet(&used, ms(3000));
    next.link.try_send(Msg::LinkUse { quiet: true });
    sleep(A_MOMENT).await;
    assert_ne!(since().await, before, "over to the one it names");
}

/// The other side asks about a transfer on a connection that isn't in use
/// here. (As it was: the one in use closed for it, transfer and all.)
#[tokio::test]
async fn a_question_on_another_connection_doesnt_close_the_one_in_use() {
    let s = Script::new(true).await;
    let mut used = s.connect().await;
    let tid = TransferId::from_number(0xabc);
    let len = 4 * 1024 * 1024u64;
    let item = OfferItem { name: "big.bin".into(), kind: ItemKind::File, bytes: len, files: 1 };
    let offer = Offer {
        tid,
        items: vec![item],
        total_bytes: len,
        file_count: 1,
        dir_count: 0,
        skipped: vec![],
        sender_role: Role::Both,
        chosen: vec![],
    };
    used.link.send(Msg::Offer(offer)).await.unwrap();
    assert!(used.hears(|m| matches!(m, Msg::Accept { .. })).await, "accepted");
    let other = s.connect().await;
    other.link.try_send(Msg::ResumeAsk { tid });
    sleep(A_MOMENT).await;
    assert!(used.is_open(), "the one in use stays");
    assert_eq!(s.open().await, 2);
}

/// …and about one that has ended here, on that other connection: it hears so at once, on that
/// one. When both dial each other in the same instant, that connection may be the one they'll
/// use in a moment, and nobody here asks again about something that's over. (As it was: no
/// answer; a cancel made just as the other computer came back was never heard there.)
#[tokio::test]
async fn a_question_about_one_thats_over_is_answered_on_any_connection() {
    let s = Script::new(true).await;
    let _used = s.connect().await;
    let mut other = s.connect().await;
    let tid = TransferId::from_number(0xabc);
    let ends = |m: &Msg| matches!(m, Msg::Cancel { tid: of, .. } if *of == tid);
    other.link.try_send(Msg::ResumeFrom { tid, dirs: 0, file: 0, offset: 0, bytes: 0, prefix: None });
    assert!(other.hears(ends).await, "from the computer that receives");
    other.link.try_send(Msg::ResumeAsk { tid });
    assert!(other.hears(ends).await, "and from the one that sends");
}

fn offer_of(tid: TransferId, len: u64) -> Msg {
    let item = OfferItem { name: format!("{tid}.bin"), kind: ItemKind::File, bytes: len, files: 1 };
    Msg::Offer(Offer {
        tid,
        items: vec![item],
        total_bytes: len,
        file_count: 1,
        dir_count: 0,
        skipped: vec![],
        sender_role: Role::Both,
        chosen: vec![],
    })
}

/// Cancelled over there, and something else sent right after it. On a full line the word of the
/// cancel comes behind the data, the new offer before that: it waits for the old one to be over.
/// (As it was: "busy with another transfer".)
#[tokio::test]
async fn a_new_send_right_behind_a_cancel_isnt_turned_down() {
    let s = Script::new(true).await;
    let mut c = s.connect().await;
    let [first, second, third] = [1, 2, 3].map(TransferId::from_number);
    let yes = |tid| move |m: &Msg| matches!(m, Msg::Accept { tid: of } if *of == tid);
    c.link.send(offer_of(first, 1 << 22)).await.unwrap();
    assert!(c.hears(yes(first)).await, "the first is under way");
    // One that's withdrawn before its turn never shows
    c.link.send(offer_of(third, 5)).await.unwrap();
    c.link.send(Msg::Cancel { tid: third, reason: CancelReason::User }).await.unwrap();
    c.link.send(offer_of(second, 5)).await.unwrap();
    let said = |m: &Msg| matches!(m, Msg::Decline { .. } | Msg::Accept { .. });
    assert!(!c.hears_within(A_MOMENT, said).await, "it waits");
    c.link.send(Msg::Cancel { tid: first, reason: CancelReason::User }).await.unwrap();
    assert!(c.hears(yes(second)).await, "and goes on once the first is over");
    let on_screen: Vec<_> = s.node.core.snapshot().await.unwrap().transfers.iter().map(|t| t.id).collect();
    assert_eq!(on_screen, [second]);
}

/// …but not for ever: the first one isn't over at all.
#[tokio::test]
async fn a_second_send_beside_one_thats_under_way_is_turned_down_after_a_while() {
    let s = Script::new(true).await;
    let mut c = s.connect().await;
    let [first, second] = [1, 2].map(TransferId::from_number);
    c.link.send(offer_of(first, 1 << 22)).await.unwrap();
    assert!(c.hears(|m| matches!(m, Msg::Accept { .. })).await);
    c.link.send(offer_of(second, 5)).await.unwrap();
    let busy = |m: &Msg| matches!(m, Msg::Decline { tid, reason: DeclineReason::Busy } if *tid == second);
    assert!(c.hears_within(ms(8000), busy).await);
}

/// Paused over there and then cancelled, before it has come to a stop here. (As it was: "Paused
/// by Script", with what had arrived, until the next offer from there.) The core is kept busy so
/// that the cancel is there when the run has just stopped; which of the two it looks at first is
/// up to it, so this is played a few times.
#[tokio::test(flavor = "multi_thread")]
async fn a_cancel_right_behind_a_pause_is_heard() {
    let s = Script::new(true).await;
    let mut c = s.connect().await;
    for round in 1..=12 {
        let tid = TransferId::from_number(round);
        c.link.send(offer_of(tid, 1 << 22)).await.unwrap();
        assert!(c.hears(|m| matches!(m, Msg::Accept { tid: of } if *of == tid)).await, "round {round}");
        s.node.core.fault_busy(ms(30)).await;
        c.link.send(Msg::Pause { tid, on: true, rev: 1 }).await.unwrap();
        s.node.core.fault_busy(ms(90)).await;
        sleep(ms(70)).await;
        c.link.send(Msg::Cancel { tid, reason: CancelReason::User }).await.unwrap();
        // (it never came at all, before: a busy computer may take its time)
        let mut last = None;
        for _ in 0..60 {
            sleep(ms(50)).await;
            let now = s.node.core.snapshot().await.unwrap();
            let t = now.transfer().expect("it’s on the screen");
            last = Some((t.phase, t.cancelled_by.clone()));
            if t.phase == TransferPhase::Cancelled {
                break;
            }
        }
        assert_eq!(last, Some((TransferPhase::Cancelled, Some("Script".into()))), "round {round}");
    }
}

// ---- fresh eyes on the connection (Mission 11 §15.11) ----

const SOON: Duration = ms(3000);

/// 0.6.0-beta.4 takes an answer only on the connection its offer went over, and two and a half
/// seconds of silence close that one while a person still thinks about it. (As it was: Yes, and
/// then nothing for a minute.)
#[tokio::test]
async fn an_older_version_hears_a_yes_after_its_connection_broke() {
    let s = Script::new(true).await;
    s.node.core.set_incoming(&s.me.device_id, Incoming::Ask).await;
    let first = s.connect_older().await;
    let tid = TransferId::from_number(1);
    first.link.send(offer_of(tid, 5)).await.unwrap();
    s.shows(SOON, &[(tid, TransferPhase::Offered)]).await;
    first.link.close();
    s.until_none_is_open("the first").await;
    let mut second = s.connect_older().await;
    s.node.core.accept(tid, false).await;
    let from_the_start =
        |m: &Msg| matches!(m, Msg::ResumeFrom { tid: of, file: 0, offset: 0, bytes: 0, .. } if *of == tid);
    assert!(second.hears(from_the_start).await, "it says so in the one way that's heard there");
}

/// It took its offer back while the two couldn't talk, and sends something else. (As it was: "busy
/// with another transfer", for as long as the old question stood here.)
#[tokio::test]
async fn a_new_offer_takes_the_place_of_one_nobody_answered() {
    let s = Script::new(true).await;
    s.node.core.set_incoming(&s.me.device_id, Incoming::Ask).await;
    let first = s.connect_older().await;
    let [old, new] = [1, 2].map(TransferId::from_number);
    first.link.send(offer_of(old, 5)).await.unwrap();
    s.shows(SOON, &[(old, TransferPhase::Offered)]).await;
    first.link.close();
    s.until_none_is_open("the first").await;
    let mut second = s.connect_older().await;
    second.link.send(offer_of(new, 5)).await.unwrap();
    s.shows(SOON, &[(new, TransferPhase::Offered)]).await;
    assert!(!second.hears_within(A_MOMENT, |m| matches!(m, Msg::Decline { .. })).await);
}

/// One of ours, to such a version: nobody there can answer it on another connection. (As it was: it
/// waited until somebody pressed Cancel, and all that came after it with it.)
#[tokio::test]
async fn an_offer_an_older_version_cant_answer_any_more_ends() {
    let s = Script::new(true).await;
    let tid = offered_to_an_older_one(&s).await;
    let _second = s.connect_older().await;
    // (somebody there may have said yes in the last moment: that comes now)
    sleep(ms(2000)).await;
    s.shows(ms(0), &[(tid, TransferPhase::Offered)]).await;
    s.shows(ms(15_000), &[(tid, TransferPhase::Failed)]).await;
    let now = s.node.core.snapshot().await.unwrap();
    let why = now.transfer().and_then(|t| t.failure.clone()).unwrap_or_default();
    assert!(why.contains("nothing was sent") && why.contains("send it again"), "{why}");
}

/// …and there was a yes, lost with the connection: it goes on.
#[tokio::test]
async fn a_yes_that_was_lost_with_the_connection_still_counts() {
    let s = Script::new(true).await;
    let tid = offered_to_an_older_one(&s).await;
    let second = s.connect_older().await;
    second.link.send(Msg::ResumeFrom { tid, dirs: 0, file: 0, offset: 0, bytes: 0, prefix: None }).await.unwrap();
    s.shows(SOON, &[(tid, TransferPhase::Running)]).await;
}

/// The real one has offered something, and the connection it went over has gone.
async fn offered_to_an_older_one(s: &Script) -> TransferId {
    let mut first = s.connect_older().await;
    let file = s.node.dir.path().join("a.txt");
    std::fs::write(&file, "hello").unwrap();
    s.node.core.send(&s.me.device_id, vec![file]).await.unwrap();
    assert!(first.hears(|m| matches!(m, Msg::Offer(_))).await, "it's offered");
    let tid = s.node.core.snapshot().await.unwrap().transfers[0].id;
    first.link.close();
    s.until_none_is_open("the first").await;
    tid
}

/// An offer waits here for the one before it to be over; the connection changes, and it's made again on the
/// new one. (As it was: "busy with another transfer".)
#[tokio::test]
async fn an_offer_that_waits_here_may_come_again_on_another_connection() {
    let s = Script::new(true).await;
    let mut c = s.connect().await;
    let [first, second] = [1, 2].map(TransferId::from_number);
    c.link.send(offer_of(first, 1 << 22)).await.unwrap();
    assert!(c.hears(|m| matches!(m, Msg::Accept { .. })).await, "the first is under way");
    c.link.send(offer_of(second, 5)).await.unwrap();
    sleep(A_MOMENT).await;
    let mut other = s.connect().await;
    other.link.send(offer_of(second, 5)).await.unwrap();
    assert!(!other.hears_within(A_MOMENT, |m| matches!(m, Msg::Decline { .. })).await, "it still waits");
    c.link.send(Msg::Cancel { tid: first, reason: CancelReason::User }).await.unwrap();
    let yes = |m: &Msg| matches!(m, Msg::Accept { tid } if *tid == second);
    assert!(other.hears(yes).await, "and is answered where it was made last");
}

/// Both found each other again at the same moment, and the cancel comes on the other of the two connections.
/// (As it was: noted, and the transfer stood there "waiting" for a minute.)
#[tokio::test]
async fn a_cancel_on_another_connection_ends_it_too() {
    let s = Script::new(true).await;
    let mut c = s.connect().await;
    let tid = TransferId::from_number(1);
    c.link.send(offer_of(tid, 1 << 22)).await.unwrap();
    assert!(c.hears(|m| matches!(m, Msg::Accept { .. })).await, "under way");
    s.shows(SOON, &[(tid, TransferPhase::Running)]).await;
    let other = s.connect().await;
    other.link.send(Msg::Cancel { tid, reason: CancelReason::User }).await.unwrap();
    s.shows(SOON, &[(tid, TransferPhase::Cancelled)]).await;
}

/// Cancelled here at the very moment when the other side, on a new connection, asks to go on: the run on the old
/// one is still winding down, and the question waits for that. (As it was: it was forgotten when the run ended as
/// cancelled, and over there the transfer stood there "waiting" for a minute.) Which comes first is up to chance,
/// so this is played a few times.
#[tokio::test(flavor = "multi_thread")]
async fn who_asks_to_go_on_hears_that_its_cancelled_meanwhile() {
    let s = Script::new(false).await;
    let film = s.node.dir.path().join("film.mov");
    std::fs::File::create(&film).unwrap().set_len(64 << 20).unwrap();
    let mut old = s.connect().await;
    for round in 1..=8 {
        s.node.core.send(&s.me.device_id, vec![film.clone()]).await.unwrap();
        let tid = s.until_one_is(TransferPhase::Offered).await;
        old.link.send(Msg::Accept { tid }).await.unwrap();
        assert_eq!(s.until_one_is(TransferPhase::Running).await, tid);
        let mut new = s.connect().await;
        // (what comes while it's busy waits together, and is looked at in one go)
        s.node.core.fault_busy(ms(60)).await;
        new.says_quiet(&old, ms(0)); // (it names the one it takes the place of, Mission 12 §35)
        new.link.send(Msg::LinkUse { quiet: false }).await.unwrap();
        new.link.send(Msg::ResumeFrom { tid, dirs: 0, file: 0, offset: 0, bytes: 0, prefix: None }).await.unwrap();
        s.node.core.cancel(tid).await;
        let over = |m: &Msg| matches!(m, Msg::Cancel { tid: of, .. } if *of == tid);
        assert!(new.hears(over).await, "round {round}");
        old = new;
    }
}

/// A connection that closes at once: that it closed can be read before the connection itself. (As it was: it
/// was taken in then, and stayed, "connected", until the next real one.) Which comes first is up to chance,
/// so this is played a few times.
#[tokio::test(flavor = "multi_thread")]
async fn a_connection_that_closed_before_it_was_taken_in_doesnt_stay() {
    let s = Script::new(true).await;
    for round in 1..=12 {
        s.node.core.fault_busy(ms(120)).await;
        s.knock(&[CAN_MOVE]).await.link.close();
        sleep(ms(150)).await;
        s.until_none_is_open(&format!("round {round}")).await;
    }
}

/// Resumed here while it's still paused over there: that's said a few times, not once a second all night.
#[tokio::test]
async fn what_stands_isnt_said_over_and_over() {
    let s = Script::new(true).await;
    let mut c = s.connect().await;
    let tid = TransferId::from_number(1);
    c.link.send(offer_of(tid, 1 << 22)).await.unwrap();
    assert!(c.hears(|m| matches!(m, Msg::Accept { .. })).await);
    c.link.send(Msg::Pause { tid, on: true, rev: 1 }).await.unwrap();
    s.shows(SOON, &[(tid, TransferPhase::Paused)]).await;
    s.node.core.pause(tid).await;
    s.node.core.resume(tid).await;
    let (began, mut said) = (std::time::Instant::now(), 0);
    while began.elapsed() < ms(9000) {
        said += usize::from(c.hears_within(ms(500), |m| matches!(m, Msg::Pause { on: false, .. })).await);
    }
    assert!((1..=4).contains(&said), "said {said} times in nine seconds");
}

/// A copy had arrived, and only the word of that was lost with the connection: it's sent once more. (As it
/// was: it took the place of whatever had been copied here since.)
#[tokio::test]
async fn a_copy_that_comes_twice_doesnt_replace_a_newer_one() {
    let clipboard = Arc::new(MemoryClipboard::default());
    let mine = clipboard.clone();
    let s = Script::with(true, |c| c.clipboard = mine).await;
    let text = |t: &str| Contents { text: Some(t.into()), ..Default::default() };
    let first = s.connect().await;
    for part in clip::parts(7, &text("one"), false) {
        first.link.send(part).await.unwrap();
    }
    assert!(holds(&clipboard, "one").await, "it arrives");
    clipboard.copy(text("newer"));
    first.link.close();
    s.until_none_is_open("the first").await;
    let second = s.connect().await;
    for part in clip::parts(7, &text("one"), false) {
        second.link.send(part).await.unwrap();
    }
    sleep(A_MOMENT).await;
    assert!(holds(&clipboard, "newer").await, "the newer one stays");
    // The same words copied over there again are another copy
    for part in clip::parts(8, &text("one"), false) {
        second.link.send(part).await.unwrap();
    }
    assert!(holds(&clipboard, "one").await);
}

/// Within two seconds this is on the clipboard.
async fn holds(clipboard: &MemoryClipboard, words: &str) -> bool {
    for _ in 0..100 {
        if matches!(clipboard.current(), Read::Contents { contents, .. } if contents.text.as_deref() == Some(words)) {
            return true;
        }
        sleep(ms(20)).await;
    }
    false
}

/// It says that it goes to sleep, and closes. That it has closed and why is read a moment later, and in
/// between it looked as if nothing had been heard from it for hours: "Lost the connection; reconnecting by
/// itself", and a second and a half later "asleep" (GitHub's Windows, 27 Dec, 1 of 20). A lot is said before
/// the goodbye here, so that the look at what's shown always comes while that's being read.
#[tokio::test(flavor = "multi_thread")]
async fn a_goodbye_never_shows_as_a_loss() {
    let mut s = Script::new(true).await;
    for round in 1..=4 {
        let mut c = s.connect().await;
        let tid = TransferId::from_number(round);
        c.link.send(offer_of(tid, 1 << 22)).await.unwrap();
        assert!(c.hears(|m| matches!(m, Msg::Accept { tid: of } if *of == tid)).await, "round {round}");
        s.shows(SOON, &[(tid, TransferPhase::Running)]).await;
        // (longer than one look at what's shown takes to be due again)
        s.node.core.fault_busy(ms(120)).await;
        for _ in 0..100 {
            c.link.try_send(Msg::LinkQuiet { ms: 0 });
        }
        c.link.close_saying(Some(ByeWhy::Asleep));
        sleep(ms(400)).await;
        let (_, snapshots) = s.node.drain_logs_keeping(|e| matches!(e, Event::Snapshot(_)));
        let mut seen: Vec<Option<Shown>> = Vec::new();
        for e in snapshots {
            let Event::Snapshot(now) = e else { continue };
            seen.extend(now.transfers.iter().filter(|t| t.id == tid).map(|t| t.shown));
        }
        seen.dedup();
        assert_eq!(seen, [Some(Shown::Moving), Some(Shown::Asleep)], "round {round}");
        s.node.core.cancel(tid).await;
        s.node.core.dismiss(tid).await;
    }
}

/// It's closed there while nothing moves: it says goodbye, and in the same moment this side dials again and
/// is let in once more, for as long as the program takes to end. That connection ends without a word, and
/// the goodbye was forgotten: "Lost the connection; reconnecting" for 20 s (the walk on GitHub's Windows, 27
/// Dec, 19:06:15). Every version before this one lets somebody in like that.
#[tokio::test(flavor = "multi_thread")]
async fn a_goodbye_counts_also_when_somebody_was_let_in_while_it_closed() {
    let mut s = Script::new(true).await;
    let mut c = s.connect().await;
    let tid = TransferId::from_number(7);
    c.link.send(offer_of(tid, 1 << 22)).await.unwrap();
    assert!(c.hears(|m| matches!(m, Msg::Accept { tid: of } if *of == tid)).await);
    s.node
        .wait_for_within(ms(10_000), "that nothing moves", |s| {
            s.transfer().is_some_and(|t| t.shown == Some(Shown::Waiting))
        })
        .await;
    s.node.drain_logs();
    c.link.close_saying(Some(ByeWhy::Closed));
    let again = s.connect().await;
    sleep(ms(50)).await;
    again.link.cut();
    sleep(ms(4000)).await;
    let (_, snapshots) = s.node.drain_logs_keeping(|e| matches!(e, Event::Snapshot(_)));
    let mut seen: Vec<Option<Shown>> = Vec::new();
    for e in snapshots {
        let Event::Snapshot(now) = e else { continue };
        seen.extend(now.transfers.iter().map(|t| t.shown));
    }
    seen.dedup();
    assert_eq!(seen.last(), Some(&Some(Shown::Closed)), "{seen:?}");
    assert!(!seen.contains(&Some(Shown::Reconnecting)) && !seen.contains(&Some(Shown::Looking)), "{seen:?}");
    let now = s.node.core.snapshot().await.unwrap();
    assert_eq!(now.peers[0].reach.as_ref().map(|r| r.why), Some(WhyAway::Closed));
}

/// 0.6.0-beta.4 says goodbye without a reason whenever it closes a connection, also one of two, and it's open
/// all the time. That's no reason: it's looked for, and then it's only not found.
#[tokio::test(flavor = "multi_thread")]
async fn a_goodbye_without_a_reason_says_nothing_about_ithmo_there() {
    let mut s = Script::new(true).await;
    let c = s.connect_older().await;
    s.node.wait_for("it's there", paired_online).await;
    c.link.close();
    let gone = std::time::Instant::now();
    let why = |s: &Snapshot| {
        let reach = s.peers[0].reach.as_ref()?;
        (reach.state == ReachState::Unreachable).then_some(reach.why)
    };
    let now = s.node.wait_for_within(ms(15_000), "why it isn't there", |s| why(s).is_some()).await;
    assert_eq!(why(&now), Some(WhyAway::NotFound));
    assert!(gone.elapsed() > ms(9000), "it's looked for first: {:?}", gone.elapsed());
}

/// …and this version lets nobody in any more once it has said goodbye. Whoever is in the doorway just then
/// hears why, too, or isn't connected at all; never a connection that's gone in a moment without a word.
#[tokio::test(flavor = "multi_thread")]
async fn whoever_is_in_the_doorway_when_it_closes_hears_goodbye_too() {
    for why in [ByeWhy::Closed, ByeWhy::Asleep] {
        let s = Script::new(true).await;
        let c = s.connect().await;
        let tls = s.at_the_door().await;
        let core = s.node.core.clone();
        let closing = tokio::spawn(async move {
            match why {
                ByeWhy::Asleep => core.will_sleep().await,
                _ => core.shutdown().await,
            }
        });
        tokio::time::timeout(ms(3000), c.link.closed()).await.expect("it says goodbye");
        assert_eq!(c.link.goodbye(), Some(Some(why)));
        if let Ok(late) = s.go_in(tls, &[CAN_MOVE]).await {
            tokio::time::timeout(ms(1000), late.link.closed()).await.expect("it closes at once");
            assert_eq!(late.link.goodbye(), Some(Some(why)), "with a goodbye");
        }
        closing.await.unwrap();
    }
}

// ---- two programs with one pairing key (Mission 12 §35) ----

/// What the scripted computer has of a file that's sent to it, byte by byte.
#[derive(Default)]
struct Holds {
    bytes: Vec<u8>,
    /// The hash that came at its end.
    end: Option<[u8; 32]>,
}

impl Holds {
    fn goes_on_from(&self, tid: TransferId) -> Msg {
        let (n, hash) = (self.bytes.len() as u64, *blake3::hash(&self.bytes).as_bytes());
        Msg::ResumeFrom { tid, dirs: 0, file: 0, offset: n, bytes: n, prefix: Some(proto::B32(hash)) }
    }

    /// Takes what comes, as a real one does, until `enough` or the connection has gone. False: gone.
    async fn takes(&mut self, c: &mut Conn, enough: impl Fn(&Self, &Inbound) -> bool) -> bool {
        while let Some(m) = c.sink.recv().await {
            match &m {
                Inbound::Data(d) => self.bytes.extend_from_slice(d),
                Inbound::Msg(Msg::File { from, .. }) => {
                    assert!([0, self.bytes.len() as u64].contains(from), "from {from}, of {} here", self.bytes.len());
                    self.bytes.truncate(*from as usize);
                }
                Inbound::Msg(Msg::FileEnd { blake3, .. }) => self.end = Some(blake3.0),
                Inbound::Msg(Msg::Progress { tid, .. }) => {
                    let _ = c.link.try_send(Msg::Progress { tid: *tid, bytes: self.bytes.len() as u64 });
                }
                _ => {}
            }
            if enough(self, &m) {
                return true;
            }
        }
        false
    }
}

/// The file changed there while the connection was gone, so it comes from its start; and while that first answer
/// is looked at, or has just begun, a second connection takes over. Never a mix of two versions: what arrives is
/// checked against what was read there. And it ends at once. (As it was: the sender still counted the half it had
/// sent before, so it waited a minute at 100 % for that much to arrive; outage case 15.)
#[tokio::test(flavor = "multi_thread")]
async fn a_file_that_changed_meanwhile_comes_whole_even_when_the_connection_changes_too() {
    const SIZE: usize = 24 << 20;
    // After how long the second one takes over: none does; at once; while it's under way
    for over in [None, Some(ms(0)), Some(ms(4)), Some(ms(60)), Some(ms(350))] {
        let s = Script::with(true, |c| c.fault_rate = Some(24 << 20)).await;
        let film = s.node.dir.path().join("film.mov");
        write_marked(&film, SIZE as u64);
        let mut c = s.connect_and_take_by_itself().await;
        s.node.core.send(&s.me.device_id, vec![film.clone()]).await.unwrap();
        let tid = s.until_one_is(TransferPhase::Offered).await;
        c.link.send(Msg::Accept { tid }).await.unwrap();
        let mut has = Holds::default();
        assert!(has.takes(&mut c, |h, _| h.bytes.len() >= SIZE / 2).await, "half of it");
        c.link.close();
        s.until_none_is_open("the first").await;
        let mut now = std::fs::read(&film).unwrap();
        now[1 << 20] ^= 1;
        std::fs::write(&film, &now).unwrap();

        let asks = |m: &Msg| matches!(m, Msg::ResumeAsk { tid: of } if *of == tid);
        let mut c = s.connect_and_take_by_itself().await;
        assert!(c.hears(asks).await, "{over:?}: it asks what's here");
        c.link.send(has.goes_on_from(tid)).await.unwrap();
        if let Some(after) = over {
            sleep(after).await;
            let mut second = s.connect_and_take_by_itself().await;
            second.says_quiet(&c, ms(3000));
            assert!(second.hears(is_use).await, "{over:?}: it moves over to the second");
            c.link.close();
            has.takes(&mut c, |_, _| false).await;
            second.link.send(has.goes_on_from(tid)).await.unwrap();
            c = second;
        }
        let all = has.takes(&mut c, |h, _| h.end.is_some());
        assert!(tokio::time::timeout(ms(6000), all).await.unwrap(), "{over:?}: its end comes");
        assert_eq!(has.end, Some(*blake3::hash(&has.bytes).as_bytes()), "{over:?}: what's here is what was read there");
        assert!(has.bytes == now, "{over:?}: and that's the file as it is now");
        let done = has.takes(&mut c, |_, m| matches!(m, Inbound::Msg(Msg::Done { .. })));
        assert!(tokio::time::timeout(ms(1500), done).await.unwrap_or(false), "{over:?}: and that this was all");
    }
}

/// Both come back at once while something is sent: the sender asks what already arrived, the receiver says so by
/// itself in the same moment, and the sender goes on. A receiver that was busy just then read the question only
/// when bytes were coming already, took it for a new one and closed the connection that worked (outage case 17, 3
/// times in 40, always on the side that receives). A question while bytes keep coming is from before.
#[tokio::test]
async fn a_question_from_before_it_went_on_doesnt_end_the_connection() {
    let s = Script::new(true).await;
    let mut c = s.connect().await;
    let tid = TransferId::from_number(5);
    begins_to_send(&s, &mut c, tid, 24 << 18).await;
    c.link.send(Msg::ResumeAsk { tid }).await.unwrap();
    for _ in 0..20 {
        c.link.send_data(vec![7; 1 << 18]).await.unwrap();
        sleep(ms(150)).await;
        assert!(c.is_open(), "it goes on over the connection it's on");
    }
    until_there_are(&s, 21 << 18).await;
}

/// …and one that asks and sends nothing more has really begun anew: a new connection sorts it out.
#[tokio::test]
async fn a_question_after_which_nothing_comes_still_gets_a_fresh_connection() {
    let s = Script::new(true).await;
    let mut c = s.connect().await;
    let tid = TransferId::from_number(5);
    begins_to_send(&s, &mut c, tid, 1 << 22).await;
    c.link.send(Msg::ResumeAsk { tid }).await.unwrap();
    let asked = std::time::Instant::now();
    while c.is_open() {
        assert!(asked.elapsed() < ms(4000), "the two stay out of step");
        sleep(ms(20)).await;
    }
    let mut again = s.connect().await;
    assert!(again.hears(|m| matches!(m, Msg::ResumeFrom { tid: of, .. } if *of == tid)).await, "and it goes on there");
}

/// The script offers so many bytes, and a quarter of a megabyte of them has arrived.
async fn begins_to_send(s: &Script, c: &mut Conn, tid: TransferId, size: u64) {
    c.link.send(offer_of(tid, size)).await.unwrap();
    assert!(c.hears(|m| matches!(m, Msg::Accept { .. })).await);
    let name = format!("{tid}.bin");
    let begins = Msg::File { tid, idx: 0, path: vec![name], size, mtime: None, from: 0, bundle: false };
    c.link.send_ordered(begins).await.unwrap();
    c.link.send_data(vec![7; 1 << 18]).await.unwrap();
    until_there_are(s, 1 << 18).await;
}

/// So many bytes of the one that's under way have arrived at the real one.
async fn until_there_are(s: &Script, bytes: u64) {
    let there = |s: &Snapshot| s.transfer().map_or(0, |t| t.bytes);
    for _ in 0..100 {
        if there(&s.node.core.snapshot().await.unwrap()) == bytes {
            return;
        }
        sleep(ms(20)).await;
    }
    panic!("there are never {bytes} bytes of it");
}

/// "Which one of the two": never that one, for as long as the one in use is there.
const NOT_KNOWN: &str = "unknown";

fn not_known(tid: TransferId) -> Msg {
    Msg::Cancel { tid, reason: CancelReason::Error { code: NOT_KNOWN.into(), msg: String::new() } }
}

/// One computer, and another one that has Ithmo open more than once: each of them says it's that
/// computer, and only the first knows the transfer. (26 Dec: five of them on the PC.)
struct Doubled {
    one: TestNode,
    first: TestNode,
    second: TestNode,
    /// Between the one and the first: a network that can go. (The second has its own way.)
    air: Air,
    ways: [Front; 2],
}

impl Doubled {
    /// `one_decides`: between two connections the computer that's there once decides.
    /// `rate`: of that network, in bytes a second.
    async fn start(one_decides: bool, rate: u64) -> Doubled {
        Self::with(one_decides, rate, |_| {}).await
    }

    async fn with(one_decides: bool, rate: u64, on_one: impl FnOnce(&mut Config)) -> Doubled {
        let (one_dir, other_dir) = loop {
            let dirs = [(); 2].map(|()| tempfile::tempdir().unwrap());
            let [a, b] = [0, 1].map(|n: usize| Identity::load_or_create(dirs[n].path()).unwrap().device_id);
            if (a < b) == one_decides {
                break dirs.into();
            }
        };
        let (air, ports) = (Air::new(), [free_tcp_port(), free_tcp_port()]);
        air.set_rate(rate);
        let local = |port| SocketAddr::from(([127, 0, 0, 1], port));
        let ways = [air.front(local(ports[0])).await, air.front(local(ports[1])).await];
        let at = |n: usize| {
            let (port, told, gate) = (ports[n], ways[n].port(), air.no_answer());
            move |c: &mut Config| {
                (c.port, c.fault_told_port, c.fault_no_answer) = (port, Some(told), Some(gate));
            }
        };
        let on_the_one = |c: &mut Config| {
            at(0)(c);
            on_one(c);
        };
        let mut one = start_in("MacBook Pro", one_dir, on_the_one).await;
        let mut first = start_in("Desk PC", other_dir, at(1)).await;
        pair_ours(&mut one, &mut first, ways[0].addr).await;
        let second = Self::another(&one, &first).await;
        Doubled { one, first, second, air, ways }
    }

    /// Another program of the first one's, with its key and what it knows, but for its transfers.
    async fn another(one: &TestNode, first: &TestNode) -> TestNode {
        let dir = second_folder(first, &one.id().await.to_string()).await;
        set_known_addrs(dir.path(), &[one.addr()]);
        start_in("Desk PC", dir, |_| {}).await
    }

    /// Since when the connection that the one computer uses has been in use.
    async fn in_use_since(&self) -> std::time::Instant {
        self.one.core.link_stats().await.since[&self.first.id().await]
    }

    /// The second program connects, and again each time that's gone, this many times. (It can be back
    /// within a millisecond: each connection is told by when it was made.)
    async fn connects(&mut self, times: usize) {
        let (one, mut last) = (self.one.id().await, None);
        for n in 1..=times + 1 {
            let began = std::time::Instant::now();
            last = loop {
                let made = self.second.core.link_stats().await.since.get(&one).copied();
                if made != last && paired_online(&self.second.core.snapshot().await.unwrap()) {
                    break made;
                }
                assert!(began.elapsed() < ms(20_000), "the second program doesn't connect, time {n}");
                sleep(ms(20)).await;
            };
            if n <= times {
                sleep(ms(300)).await;
                self.second.core.fault_drop_links().await;
            }
        }
    }
}

/// A folder with the same key and the same paired computers as this one has, and nothing else.
async fn second_folder(of: &TestNode, knows: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let peers = of.dir.path().join("peers.json");
    for _ in 0..100 {
        if std::fs::read_to_string(&peers).is_ok_and(|s| s.contains(knows) && s.contains("always")) {
            break;
        }
        sleep(ms(20)).await;
    }
    for f in std::fs::read_dir(of.dir.path()).unwrap().flatten().filter(|f| f.path().is_file()) {
        // (a file that's only there while another one is being saved can be gone by now)
        if let Err(e) = std::fs::copy(f.path(), dir.path().join(f.file_name())) {
            assert_eq!(e.kind(), std::io::ErrorKind::NotFound, "{:?}: {e}", f.path());
        }
    }
    dir
}

fn same_bytes(a: &std::path::Path, b: &std::path::Path) -> bool {
    use std::io::Read;
    let hash = |p: &std::path::Path| {
        let (mut file, mut hash, mut buf) = (std::fs::File::open(p).ok()?, blake3::Hasher::new(), vec![0u8; 1 << 20]);
        loop {
            match file.read(&mut buf).ok()? {
                0 => return Some(hash.finalize()),
                n => hash.update(&buf[..n]),
            };
        }
    };
    hash(a).is_some() && hash(a) == hash(b)
}

/// So many bytes, quickly made, and not the same all over: a piece in the wrong place shows.
fn write_marked(file: &std::path::Path, size: u64) {
    use std::io::{Seek, Write};
    let mut out = std::fs::File::create(file).unwrap();
    out.set_len(size).unwrap();
    for at in (0..size).step_by(1 << 20) {
        out.seek(std::io::SeekFrom::Start(at)).unwrap();
        out.write_all(&at.to_le_bytes()).unwrap();
    }
}

/// A gigabyte (or a quarter), and while it goes a second program with the same key connects ten times: the
/// connection that carries it stays the one in use, and the file is right. (As it was: over to the
/// newest one, which knew nothing of the transfer: "no longer has this transfer", at 8 %.)
async fn while_a_second_program_connects_ten_times(one_decides: bool, one_sends: bool, size: u64) {
    // (for half a minute, unless it's let go: ten connections take 3 to 20 s)
    let mut d = Doubled::start(one_decides, size / 32).await;
    let (from, to) = if one_sends { (&d.one, &d.first) } else { (&d.first, &d.one) };
    let file = from.dir.path().join("video.mov");
    write_marked(&file, size);
    let received = to.received().join("video.mov");
    from.core.send(&to.id().await, vec![file.clone()]).await.unwrap();
    let moving = |s: &Snapshot| s.transfer().is_some_and(|t| t.phase == TransferPhase::Running && t.bytes > 1 << 20);
    d.one.wait_for("bytes moving", moving).await;
    let tid = d.one.core.snapshot().await.unwrap().transfers[0].id;
    let since = d.in_use_since().await;
    d.connects(10).await;
    let still = d.one.core.snapshot().await.unwrap();
    assert!(
        moving(&still),
        "it's under way all that time: {:?}",
        still.transfer().map(|t| (t.phase, t.failure.clone()))
    );
    assert_eq!(d.in_use_since().await, since, "over the connection it began on");
    d.air.set_rate(0);
    let done = |s: &Snapshot| s.transfers.iter().any(|t| t.id == tid && t.phase == TransferPhase::Done);
    d.one.wait_for_within(ms(60_000), "the end", done).await;
    d.first.wait_for("the end there", done).await;
    assert!(same_bytes(&file, &received), "the file isn't right");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_second_program_costs_a_send_nothing_when_the_sender_decides() {
    while_a_second_program_connects_ten_times(true, true, 1 << 30).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_second_program_costs_a_send_nothing_when_the_doubled_receiver_decides() {
    while_a_second_program_connects_ten_times(false, true, 1 << 28).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_second_program_costs_a_receive_nothing_when_the_receiver_decides() {
    while_a_second_program_connects_ten_times(true, false, 1 << 28).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_second_program_costs_a_receive_nothing_when_the_doubled_sender_decides() {
    while_a_second_program_connects_ten_times(false, false, 1 << 28).await;
}

/// The files are only in the cloud, and while they're fetched no byte moves for seconds (§36): a second program
/// that connects again and again gets no more out of that than out of one that moves.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_second_program_costs_nothing_while_files_come_from_the_cloud() {
    for one_decides in [true, false] {
        let photos = ["IMG_1.heic", "IMG_2.heic"];
        let cloud = InCloud::with(photos.map(|name| (name, ms(9000), None)));
        let mut d = Doubled::with(one_decides, 0, |c| c.fault_cloud = Some(Arc::new(cloud))).await;
        let files = photos.map(|name| d.one.dir.path().join(name));
        files.iter().for_each(|f| write_marked(f, 3 << 20));
        d.one.core.send(&d.first.id().await, files.to_vec()).await.unwrap();
        let fetched = |s: &Snapshot| s.transfer().is_some_and(|t| t.from_cloud.is_some_and(|c| !c.over));
        d.one.wait_for("they come first", fetched).await;
        d.first.wait_for("and it's said there", fetched).await;
        let since = d.in_use_since().await;
        d.connects(5).await;
        assert_eq!(d.in_use_since().await, since, "over the connection it began on");
        let done = |s: &Snapshot| s.transfer().is_some_and(|t| t.phase == TransferPhase::Done);
        d.one.wait_for_within(ms(30_000), "the end", done).await;
        d.first.wait_for("the end there", done).await;
        for f in &files {
            assert!(same_bytes(f, &d.first.received().join(f.file_name().unwrap())), "{}", f.display());
        }
    }
}

/// The connection that carries it goes silent, the next one is the second program's, and that one
/// knows nothing of the transfer: it isn't the end. The first one comes back a little later, asks to
/// go on, and does. (As it was: over at once here, and over there, asking, it heard "cancelled" and
/// deleted all that had arrived.)
async fn the_first_program_comes_back(one_decides: bool, one_sends: bool) {
    let mut d = Doubled::start(one_decides, 20_000_000).await;
    let (from, to) = if one_sends { (&d.one, &d.first) } else { (&d.first, &d.one) };
    let file = from.dir.path().join("video.mov");
    write_marked(&file, 100 << 20);
    let received = to.received().join("video.mov");
    from.core.send(&to.id().await, vec![file.clone()]).await.unwrap();
    let far = |s: &Snapshot| s.transfer().is_some_and(|t| t.phase == TransferPhase::Running && t.bytes > 30 << 20);
    d.one.wait_for("a third of it", far).await;
    d.second.wait_for("the second program is there too", paired_online).await;
    let (since, cut) = (d.in_use_since().await, std::time::Instant::now());
    d.ways.iter().for_each(Front::cut);
    let at_least = d.one.core.snapshot().await.unwrap().transfer().unwrap().bytes;
    // One that has gone silent is still replaced within two seconds
    while d.in_use_since().await == since {
        assert!(cut.elapsed() < within(ms(2000)), "it stays with the silent one");
        sleep(ms(20)).await;
    }
    sleep(ms(4000).saturating_sub(cut.elapsed())).await;
    for (who, n) in [("here", &d.one), ("there", &d.first)] {
        let now = n.core.snapshot().await.unwrap();
        let t = now.transfer().unwrap();
        assert!(
            !matches!(t.phase, TransferPhase::Failed | TransferPhase::Cancelled),
            "{who} it's {:?}: {:?}",
            t.phase,
            t.failure
        );
    }
    d.ways.iter().for_each(Front::heal);
    let done = |s: &Snapshot| s.transfer().is_some_and(|t| t.phase == TransferPhase::Done);
    d.one.wait_for_within(ms(25_000), "it to go on and finish", done).await;
    d.first.wait_for("the end there", done).await;
    assert!(same_bytes(&file, &received), "the file isn't right");
    let kept = d.one.core.snapshot().await.unwrap().transfer().unwrap().result.as_ref().unwrap().kept_bytes;
    assert!(kept + (4 << 20) >= at_least, "what had arrived was kept: {kept} of {at_least}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_send_waits_for_the_program_that_knows_it() {
    the_first_program_comes_back(true, true).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_send_waits_for_the_program_that_knows_it_when_the_other_side_decides() {
    the_first_program_comes_back(false, true).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_receive_waits_for_the_program_that_knows_it() {
    the_first_program_comes_back(true, false).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_receive_waits_for_the_program_that_knows_it_when_the_other_side_decides() {
    the_first_program_comes_back(false, false).await;
}

/// "Unknown", and nobody else comes: asked again for ten seconds, on every connection, and only then
/// it's over. Nobody cancelled anything, so nobody is said to have.
#[tokio::test]
async fn an_answer_of_unknown_is_asked_about_for_ten_seconds() {
    let s = Script::new(true).await;
    let c = s.connect().await;
    let file = s.node.dir.path().join("film.mov");
    write_marked(&file, 64 << 20);
    s.node.core.send(&s.me.device_id, vec![file]).await.unwrap();
    let tid = s.until_one_is(TransferPhase::Offered).await;
    c.link.send(Msg::Accept { tid }).await.unwrap();
    assert_eq!(s.until_one_is(TransferPhase::Running).await, tid);
    c.link.close();
    s.until_none_is_open("the first").await;
    // Both are a second program's: neither knows it
    let (mut a, mut b) = (s.connect().await, s.connect().await);
    let asks = |m: &Msg| matches!(m, Msg::ResumeAsk { tid: of } if *of == tid);
    assert!(a.hears(asks).await, "asked on the first of them");
    let (began, mut asked_b) = (std::time::Instant::now(), 0);
    a.link.send(not_known(tid)).await.unwrap();
    while began.elapsed() < ms(9000) {
        if a.hears_within(ms(300), asks).await {
            a.link.send(not_known(tid)).await.unwrap();
        }
        if b.hears_within(ms(300), asks).await {
            asked_b += 1;
            b.link.try_send(not_known(tid));
        }
        let now = s.node.core.snapshot().await.unwrap();
        let t = now.transfer().unwrap();
        assert!(t.failure.is_none(), "after {:?}: {:?}", began.elapsed(), t.failure);
    }
    assert!((5..=12).contains(&asked_b), "the other connection was asked {asked_b} times");
    let failed = loop {
        if a.hears_within(ms(300), asks).await {
            a.link.send(not_known(tid)).await.unwrap();
        }
        let now = s.node.core.snapshot().await.unwrap();
        let t = now.transfer().unwrap();
        if let Some(why) = &t.failure {
            break (t.phase, why.clone(), t.cancelled_by.clone());
        }
        assert!(began.elapsed() < ms(14_000), "it never ends");
    };
    assert_eq!((failed.0, failed.2), (TransferPhase::Failed, None));
    assert!(failed.1.contains("Script no longer has this transfer"), "{}", failed.1);
    // Whoever does know it finds it, also now…
    let goes_on = Msg::ResumeFrom { tid, dirs: 0, file: 0, offset: 0, bytes: 0, prefix: None };
    let mut b = s.connect().await;
    b.link.send(goes_on).await.unwrap();
    assert!(b.hears(|m| matches!(m, Msg::File { tid: of, .. } if *of == tid)).await, "it goes on");
}

/// …until the person has put it away: whoever asks then hears that it isn't here any more, and not
/// that somebody cancelled it (it would delete what it has).
#[tokio::test]
async fn one_that_was_given_up_is_over_once_its_put_away() {
    let s = Script::new(true).await;
    let c = s.connect().await;
    let file = s.node.dir.path().join("film.mov");
    write_marked(&file, 64 << 20);
    s.node.core.send(&s.me.device_id, vec![file]).await.unwrap();
    let tid = s.until_one_is(TransferPhase::Offered).await;
    c.link.send(Msg::Accept { tid }).await.unwrap();
    assert_eq!(s.until_one_is(TransferPhase::Running).await, tid);
    c.link.close();
    s.until_none_is_open("the first").await;
    let mut a = s.connect().await;
    let asks = |m: &Msg| matches!(m, Msg::ResumeAsk { tid: of } if *of == tid);
    let began = std::time::Instant::now();
    while s.node.core.snapshot().await.unwrap().transfer().unwrap().phase != TransferPhase::Failed {
        assert!(began.elapsed() < ms(14_000), "it never ends");
        if a.hears_within(ms(300), asks).await {
            a.link.send(not_known(tid)).await.unwrap();
        }
    }
    s.node.core.dismiss(tid).await;
    sleep(A_MOMENT).await;
    a.link.send(Msg::ResumeFrom { tid, dirs: 0, file: 0, offset: 0, bytes: 0, prefix: None }).await.unwrap();
    let gone = |m: &Msg| matches!(m, Msg::Cancel { reason: CancelReason::Error { code, .. }, .. } if code == NOT_KNOWN);
    assert!(a.hears(gone).await);
}

/// A receiver that asks to go on wins, on whichever connection, while another one says "unknown".
#[tokio::test]
async fn whoever_asks_to_go_on_wins_over_unknown() {
    for decides in [true, false] {
        let s = Script::new(decides).await;
        let c = s.connect().await;
        let file = s.node.dir.path().join("film.mov");
        write_marked(&file, 64 << 20);
        s.node.core.send(&s.me.device_id, vec![file]).await.unwrap();
        let tid = s.until_one_is(TransferPhase::Offered).await;
        c.link.send(Msg::Accept { tid }).await.unwrap();
        assert_eq!(s.until_one_is(TransferPhase::Running).await, tid);
        c.link.close();
        s.until_none_is_open("the first").await;
        let mut a = s.connect().await;
        let asks = |m: &Msg| matches!(m, Msg::ResumeAsk { tid: of } if *of == tid);
        assert!(a.hears(asks).await, "asked");
        a.link.send(not_known(tid)).await.unwrap();
        sleep(ms(100)).await;
        let mut b = s.connect().await;
        b.link.send(Msg::ResumeFrom { tid, dirs: 0, file: 0, offset: 0, bytes: 0, prefix: None }).await.unwrap();
        let begins = |m: &Msg| matches!(m, Msg::File { tid: of, .. } if *of == tid);
        assert!(b.hears(begins).await, "it goes on there (decides here: {decides})");
        assert_eq!(s.until_one_is(TransferPhase::Running).await, tid);
    }
}

/// The receiver hears "unknown" from the sender's computer: what has arrived stays, for ten seconds
/// of asking and after that. Somebody who asks to go on with it later finds it.
#[tokio::test]
async fn what_has_arrived_stays_when_the_sender_doesnt_know_it() {
    let s = Script::new(true).await;
    let tid = TransferId::from_number(5);
    let mut a = given_up_with_a_megabyte_there(&s, tid).await;
    // The program that knows it is back after all
    a.link.send(Msg::ResumeAsk { tid }).await.unwrap();
    assert!(a.hears(|m| goes_on_from_there(m, tid)).await, "all of it is still there");
}

fn goes_on_from_there(m: &Msg, tid: TransferId) -> bool {
    matches!(m, Msg::ResumeFrom { tid: of, bytes, .. } if *of == tid && *bytes == 1 << 20)
}

/// Four megabytes come here, and after one of them nobody there knows them any more, for ten seconds.
async fn given_up_with_a_megabyte_there(s: &Script, tid: TransferId) -> Conn {
    let mut c = s.connect().await;
    let size = 1u64 << 22;
    c.link.send(offer_of(tid, size)).await.unwrap();
    assert!(c.hears(|m| matches!(m, Msg::Accept { .. })).await);
    let name = format!("{tid}.bin");
    let begins = Msg::File { tid, idx: 0, path: vec![name], size, mtime: None, from: 0, bundle: false };
    c.link.send_ordered(begins).await.unwrap();
    c.link.send_data(vec![7; 1 << 20]).await.unwrap();
    until_there_are(s, 1 << 20).await;
    c.link.close();
    s.until_none_is_open("the first").await;
    let mut a = s.connect().await;
    let began = std::time::Instant::now();
    let mut asked = 0;
    let why = loop {
        if a.hears_within(ms(300), |m| goes_on_from_there(m, tid)).await {
            asked += 1;
            a.link.send(not_known(tid)).await.unwrap();
        }
        let now = s.node.core.snapshot().await.unwrap();
        let t = now.transfer().unwrap();
        if let Some(why) = &t.failure {
            assert!(t.cancelled_by.is_none());
            break why.clone();
        }
        assert!(began.elapsed() < ms(14_000), "it never ends");
    };
    assert!(began.elapsed() > ms(9500), "it ended after {:?}: {why}", began.elapsed());
    assert!((8..=14).contains(&asked), "asked {asked} times");
    assert!(why.contains("Script no longer has this transfer"), "{why}");
    a
}

/// What's kept in case somebody still asks for it never keeps something new from coming: it goes first.
#[tokio::test]
async fn what_was_kept_goes_before_something_new_is_refused_for_space() {
    // (64 MB always stay free: room for the first four megabytes, and not for five)
    let s = Script::with(true, |c| c.fault_free_space = Some(68 << 20)).await;
    let (tid, new) = (TransferId::from_number(5), TransferId::from_number(6));
    let mut a = given_up_with_a_megabyte_there(&s, tid).await;
    a.link.send(offer_of(new, 5 << 20)).await.unwrap();
    let taken = std::cell::Cell::new(None);
    let answer = |m: &Msg| {
        match m {
            Msg::Accept { tid: of } if *of == new => taken.set(Some(true)),
            Msg::Decline { tid: of, .. } if *of == new => taken.set(Some(false)),
            _ => {}
        }
        taken.get().is_some()
    };
    assert!(a.hears(answer).await, "an answer");
    assert_eq!(taken.get(), Some(true), "it's taken");
    a.link.send(Msg::ResumeAsk { tid }).await.unwrap();
    let gone = |m: &Msg| matches!(m, Msg::Cancel { tid: of, .. } if *of == tid);
    assert!(a.hears(gone).await, "what was kept is gone");
}

/// …and when it wouldn't be enough, it isn't touched.
#[tokio::test]
async fn what_was_kept_stays_when_something_new_is_refused_all_the_same() {
    let s = Script::with(true, |c| c.fault_free_space = Some(68 << 20)).await;
    let (tid, new) = (TransferId::from_number(5), TransferId::from_number(6));
    let mut a = given_up_with_a_megabyte_there(&s, tid).await;
    a.link.send(offer_of(new, 6 << 20)).await.unwrap();
    let no = |m: &Msg| matches!(m, Msg::Decline { tid: of, reason: DeclineReason::NoSpace { .. } } if *of == new);
    assert!(a.hears(no).await, "there's no room for it");
    a.link.send(Msg::ResumeAsk { tid }).await.unwrap();
    assert!(a.hears(|m| goes_on_from_there(m, tid)).await, "all of the first one is still there");
}

/// Given up, Ithmo opened again, and the same file sent once more: that's the one that counts. Whoever still
/// knows the first one hears that it's over, or the file would arrive twice.
#[tokio::test]
async fn one_that_was_given_up_doesnt_come_beside_the_same_sent_again() {
    assert!(
        ends_when_the_film_is_sent_again(&["film.mov"]).await,
        "whoever asks for the first one hears that it's over"
    );
}

/// …but not when it was only a part of it: the rest would come nowhere.
#[tokio::test]
async fn one_that_was_given_up_can_still_go_on_when_only_a_part_of_it_is_sent_again() {
    assert!(
        !ends_when_the_film_is_sent_again(&["film.mov", "sound.wav"]).await,
        "it's over, and the sound came nowhere"
    );
}

/// These are sent and given up, and the film alone is sent once more. Is the first send over with that?
async fn ends_when_the_film_is_sent_again(first: &[&str]) -> bool {
    let s = Script::new(true).await;
    let c = s.connect().await;
    let files: Vec<_> = first.iter().map(|n| s.node.dir.path().join(n)).collect();
    files.iter().for_each(|f| write_marked(f, 64 << 20));
    let file = files[0].clone();
    s.node.core.send(&s.me.device_id, files).await.unwrap();
    let tid = s.until_one_is(TransferPhase::Offered).await;
    c.link.send(Msg::Accept { tid }).await.unwrap();
    assert_eq!(s.until_one_is(TransferPhase::Running).await, tid);
    c.link.close();
    s.until_none_is_open("the first").await;
    let mut a = s.connect().await;
    let asks = |m: &Msg| matches!(m, Msg::ResumeAsk { tid: of } if *of == tid);
    let began = std::time::Instant::now();
    while s.node.core.snapshot().await.unwrap().transfer().unwrap().phase != TransferPhase::Failed {
        assert!(began.elapsed() < ms(14_000), "it never ends");
        if a.hears_within(ms(300), asks).await {
            a.link.send(not_known(tid)).await.unwrap();
        }
    }
    let Script { me, node } = s;
    node.core.shutdown().await;
    let s = Script { me, node: start_in("Desk PC", node.dir, |_| {}).await };
    let mut b = s.connect().await;
    s.node.core.send(&s.me.device_id, vec![file]).await.unwrap();
    let again = s.until_one_is(TransferPhase::Offered).await;
    assert_ne!(again, tid);
    b.link.send(Msg::ResumeFrom { tid, dirs: 0, file: 0, offset: 0, bytes: 0, prefix: None }).await.unwrap();
    let over = std::cell::Cell::new(None);
    let answer = |m: &Msg| {
        match m {
            Msg::Cancel { tid: of, .. } if *of == tid => over.set(Some(true)),
            Msg::File { tid: of, .. } if *of == tid => over.set(Some(false)),
            _ => {}
        }
        over.get().is_some()
    };
    assert!(b.hears(answer).await, "an answer");
    over.get().unwrap()
}

/// It ended here because something went wrong over there: whoever asks later hears that it isn't here
/// any more, and never that somebody cancelled it. (As it was: "Cancelled by Desk PC", though nobody had.)
#[tokio::test]
async fn a_failure_is_never_told_as_a_cancel() {
    let s = Script::new(true).await;
    let mut c = s.connect().await;
    let tid = TransferId::from_number(5);
    c.link.send(offer_of(tid, 1 << 22)).await.unwrap();
    assert!(c.hears(|m| matches!(m, Msg::Accept { .. })).await);
    c.link.send(Msg::Pause { tid, on: true, rev: 1 }).await.unwrap();
    s.shows(SOON, &[(tid, TransferPhase::Paused)]).await;
    let broke = CancelReason::Error { code: "read_failed".into(), msg: "a.bin".into() };
    c.link.send(Msg::Cancel { tid, reason: broke }).await.unwrap();
    s.shows(SOON, &[(tid, TransferPhase::Failed)]).await;
    assert_eq!(s.node.core.snapshot().await.unwrap().transfer().unwrap().cancelled_by, None);
    c.link.send(Msg::ResumeAsk { tid }).await.unwrap();
    let said = std::cell::RefCell::new(Vec::new());
    let listen = |m: &Msg| {
        if let Msg::Cancel { reason, .. } = m {
            said.borrow_mut().push(reason.clone());
        }
        false
    };
    c.hears_within(ms(500), listen).await;
    let said = said.into_inner();
    assert!(matches!(said.as_slice(), [CancelReason::Error { code, .. }] if code == NOT_KNOWN), "it hears {said:?}");
}

/// "Over there it's this one", and "we talk here", move nothing while the one in use answers, whether
/// something runs on it or not: it's another program that says so. (As it was: the one in use changed
/// with every word, thousands of times a second when this side doesn't decide.)
#[tokio::test]
async fn nothing_takes_the_place_of_a_connection_that_answers() {
    for (decides, runs) in [(true, true), (false, true), (true, false), (false, false)] {
        let s = Script::new(decides).await;
        let mut c = s.connect().await;
        let tid = TransferId::from_number(5);
        if runs {
            c.link.send(offer_of(tid, 1 << 22)).await.unwrap();
            assert!(c.hears(|m| matches!(m, Msg::Accept { .. })).await);
            s.shows(SOON, &[(tid, TransferPhase::Running)]).await;
        }
        let since = s.node.core.link_stats().await.since[&s.me.device_id];
        let other = s.connect().await;
        for _ in 0..12 {
            other.says_quiet(&other, ms(0)); // "I talk on this one"
            if !decides {
                other.link.try_send(Msg::LinkUse { quiet: true });
            }
            sleep(ms(200)).await;
        }
        let now = s.node.core.link_stats().await;
        assert_eq!(now.since[&s.me.device_id], since, "it stays where it is (decides here: {decides}, runs: {runs})");
        assert!(c.is_open() && other.is_open(), "and nobody closes anything");
        let still = if runs { vec![(tid, TransferPhase::Running)] } else { vec![] };
        s.shows(ms(0), &still).await;
    }
}
