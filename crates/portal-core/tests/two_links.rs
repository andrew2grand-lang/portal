//! Two or three connections between two computers at once, message by message
//! (Mission 11 §2.5): the other computer is scripted, so what crosses on the
//! way crosses every time. `outages.rs` has the same with two real ones.

mod common;

use std::sync::Arc;
use std::time::Duration;

use common::{TestNode, Transfers, start_in};
use portal_core::clip::{self, Contents, MemoryClipboard, Read};
use portal_core::events::TransferPhase;
use portal_core::identity::Identity;
use portal_core::model::{Incoming, Os, Role};
use portal_core::net::dial;
use portal_core::net::link::{self, Inbound, Link, LinkEvent};
use portal_core::node::Config;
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
        };
        Store::open(dir.path()).unwrap().upsert_peer(trusted).unwrap();
        Script { me, node: start_in("Desk PC", dir, tweak).await }
    }

    async fn connect(&self) -> Conn {
        self.connect_as(&[CAN_MOVE]).await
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
            can: can.iter().map(|c| c.to_string()).collect(),
            now: None,
        };
        let (events_tx, events) = mpsc::channel(64);
        let link = link::handshake(tls, true, hello, events_tx).await.unwrap();
        let (sink_tx, sink) = mpsc::channel(64);
        link.set_sink(Some(sink_tx));
        Conn { link, events, sink }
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
