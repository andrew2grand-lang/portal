//! Two or three connections between two computers at once, message by message
//! (Mission 11 §2.5): the other computer is scripted, so what crosses on the
//! way crosses every time. `outages.rs` has the same with two real ones.

mod common;

use std::time::Duration;

use common::{TestNode, Transfers, start_in};
use portal_core::events::TransferPhase;
use portal_core::identity::Identity;
use portal_core::model::{Incoming, Os, Role};
use portal_core::net::dial;
use portal_core::net::link::{self, Inbound, Link, LinkEvent};
use portal_core::proto::{
    self, CAN_MOVE, CancelReason, DeclineReason, Hello, ItemKind, Msg, Offer, OfferItem, TransferId,
};
use portal_core::store::{Store, TrustedPeer};
use portal_core::tls;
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
        };
        Store::open(dir.path()).unwrap().upsert_peer(trusted).unwrap();
        Script { me, node: start_in("Desk PC", dir, |_| {}).await }
    }

    async fn connect(&self) -> Conn {
        let theirs = Identity::load_or_create(self.node.dir.path()).unwrap();
        let tcp = dial::dial(self.node.addr().parse().unwrap(), None, Duration::from_secs(3)).await.unwrap();
        let tls = tls::client_config(&self.me, Some(theirs.fingerprint)).unwrap();
        let tls = link::connect_tls(tcp, tls).await.unwrap();
        let hello = Hello {
            proto: proto::PROTOCOL_VERSION,
            id: self.me.device_id.clone(),
            name: "Script".into(),
            os: Os::Macos,
            role: Role::Both,
            app: "test".into(),
            port: 1,
            can: vec![CAN_MOVE.into()],
            now: None,
        };
        let (events_tx, events) = mpsc::channel(64);
        let link = link::handshake(tls, true, hello, events_tx).await.unwrap();
        let (sink_tx, sink) = mpsc::channel(64);
        link.set_sink(Some(sink_tx));
        let mut conn = Conn { link, events, sink };
        assert!(conn.hears(|m| matches!(m, Msg::Welcome { paired: true })).await, "taken in");
        conn
    }

    /// Open connections, as the real one counts them.
    async fn open(&self) -> usize {
        self.node.core.link_stats().await.links.values().sum()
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
    second.link.try_send(Msg::LinkUse { quiet: true });
    sleep(A_MOMENT).await;
    assert!(third.is_open(), "the third is still there to be chosen");
    assert!(old.is_open(), "closing is for the side that decides");
    // …which has changed its mind: the second went quiet over there
    third.link.try_send(Msg::LinkUse { quiet: true });
    second.link.close();
    old.link.close();
    sleep(A_MOMENT).await;
    assert_eq!(s.open().await, 1);
    assert!(third.hears_within(ALIVE, |m| matches!(m, Msg::Ping)).await || third.is_open(), "the third is in use");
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
