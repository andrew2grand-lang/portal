//! A trusted but malicious peer must not write outside the receive folder
//! (brief §8: reject path traversal).

mod common;

use std::ops::Range;
use std::time::Duration;

use common::{TestNode, Transfers, start_in};
use portal_core::events::{Snapshot, TransferView};
use portal_core::identity::Identity;
use portal_core::model::{Incoming, Os, Role};
use portal_core::net::dial;
use portal_core::net::link::{self, Inbound, Link, LinkEvent};
use portal_core::proto::{
    self, AddedThing, B32, CancelReason, Hello, ItemKind, Msg, NotSent, Offer, OfferItem, SkipReason, TransferId,
};
use portal_core::store::{Store, TrustedPeer};
use portal_core::tls;
use tokio::sync::mpsc;

const TID: TransferId = TransferId::from_number(7);

/// These files, of five bytes each.
fn offer(names: &[&str]) -> Offer {
    let item = |name: &&str| OfferItem { name: (*name).into(), kind: ItemKind::File, bytes: 5, files: 1 };
    Offer {
        tid: TID,
        items: names.iter().map(item).collect(),
        total_bytes: 5 * names.len() as u64,
        file_count: names.len() as u64,
        dir_count: 0,
        skipped: vec![],
        sender_role: Role::Both,
        chosen: vec![],
    }
}

/// The victim, and the connection that a computer it trusts has with it.
struct Evil {
    victim: TestNode,
    link: Link,
    sink: mpsc::Receiver<Inbound>,
    _events: mpsc::Receiver<LinkEvent>,
    _dir: tempfile::TempDir,
}

impl Evil {
    /// It has offered these; with `Incoming::Always` the victim has said yes.
    async fn offers(incoming: Incoming, names: &[&str]) -> Evil {
        let evil_dir = tempfile::tempdir().unwrap();
        let evil = Identity::load_or_create(evil_dir.path()).unwrap();
        // The victim trusts the attacker.
        let victim_dir = tempfile::tempdir().unwrap();
        Store::open(victim_dir.path())
            .unwrap()
            .upsert_peer(TrustedPeer {
                id: evil.device_id.clone(),
                name: "Evil".into(),
                os: Os::Windows,
                fingerprint: evil.fingerprint,
                addrs: vec![],
                known: vec![],
                trusted: true,
                incoming,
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
            })
            .unwrap();
        let mut victim = start_in("Victim", victim_dir, |_| {}).await;
        let victim_id = Identity::load_or_create(victim.dir.path()).unwrap();

        let tcp = dial::dial(victim.addr().parse().unwrap(), None, Duration::from_secs(3)).await.unwrap();
        let tls =
            link::connect_tls(tcp, tls::client_config(&evil, Some(victim_id.fingerprint)).unwrap()).await.unwrap();
        let hello = Hello {
            proto: proto::PROTOCOL_VERSION,
            id: evil.device_id.clone(),
            name: "Evil".into(),
            os: Os::Windows,
            role: Role::Both,
            app: "x".into(),
            port: 1,
            can: vec![proto::CAN_GROW.into(), proto::CAN_TAKE_OFF.into()],
            now: None,
        };
        let (events_tx, mut events) = mpsc::channel(64);
        let link = link::handshake(tls, true, hello, events_tx).await.unwrap();
        let (sink_tx, sink) = mpsc::channel(64);
        link.set_sink(Some(sink_tx));

        link.send(Msg::Offer(offer(names))).await.unwrap();
        if incoming == Incoming::Always {
            // Wait for the automatic accept.
            let accepted = tokio::time::timeout(Duration::from_secs(5), async {
                while let Some(ev) = events.recv().await {
                    if let LinkEvent::Msg(_, Msg::Accept { .. }) = ev {
                        return true;
                    }
                }
                false
            })
            .await
            .unwrap_or(false);
            assert!(accepted, "victim auto-accepts from a trusted device");
        }
        victim.wait_for("the offer", |s| s.transfer().is_some()).await;
        Evil { victim, link, sink, _events: events, _dir: evil_dir }
    }

    async fn sends(&self, idx: u64, path: Vec<String>) {
        let file = Msg::File { tid: TID, idx, path, size: 5, mtime: None, from: 0, bundle: false };
        self.link.send_ordered(file).await.unwrap();
        self.link.send_data(b"pwned".to_vec()).await.unwrap();
        let blake3 = B32(*blake3::hash(b"pwned").as_bytes());
        self.link.send_ordered(Msg::FileEnd { tid: TID, idx, blake3, changing: false }).await.unwrap();
    }

    async fn leaves_out(&self, idx: u64, name: &str, why: Option<NotSent>) {
        let (path, reason) = (vec![name.to_owned()], SkipReason::Unreadable);
        self.link.send_ordered(Msg::Skip { tid: TID, idx, path, size: 0, reason, why, cloud: None }).await.unwrap();
    }

    /// Lists what was added; `n` things wait in all, and once the victim shows that, it has read everything before it.
    async fn adds(&mut self, lists: Vec<Vec<AddedThing>>, n: u64) -> TransferView {
        for things in lists {
            self.link.send(Msg::Added { tid: TID, things, more: 0 }).await.unwrap();
        }
        self.counts(n).await
    }

    async fn counts(&mut self, n: u64) -> TransferView {
        self.link.send(Msg::More { tid: TID, items: n, files: n, bytes: n }).await.unwrap();
        self.shows("it has read all that", |t| t.added.as_ref().is_some_and(|a| a.items == n)).await
    }

    async fn shows(&mut self, what: &str, is: impl Fn(&TransferView) -> bool) -> TransferView {
        let s: Snapshot = self.victim.wait_for(what, |s| s.transfer().is_some_and(&is)).await;
        s.transfer().unwrap().clone()
    }

    /// The offer has these now; what has joined, by name, and can be taken off again.
    async fn grows(&mut self, offer: Offer) -> Vec<String> {
        let n = offer.items.len();
        self.link.send_ordered(Msg::Grown(offer)).await.unwrap();
        let t = self.shows("they've joined", |t| t.items.len() == n).await;
        t.added.map(|a| a.joined.into_iter().map(|j| j.name).collect()).unwrap_or_default()
    }

    /// How it ends for the victim.
    async fn answer(&mut self) -> Option<Msg> {
        let over = async {
            while let Some(m) = self.sink.recv().await {
                if let Inbound::Msg(m @ (Msg::Cancel { .. } | Msg::Complete { .. })) = m {
                    return Some(m);
                }
            }
            None
        };
        tokio::time::timeout(Duration::from_secs(5), over).await.unwrap_or(None)
    }
}

async fn attack(path: Vec<String>) -> (tempfile::TempDir, Option<Msg>) {
    let mut evil = Evil::offers(Incoming::Always, &["x"]).await;
    evil.sends(0, path).await;
    evil.link.send_ordered(Msg::Done { tid: TID }).await.unwrap();
    let reply = evil.answer().await;
    (evil.victim.dir, reply)
}

/// Traversal from `<victim>/Received/.ithmo-incoming/<transfer>/` could land
/// anywhere up the tree: check the victim folder, its parent and grandparent.
fn nothing_escaped(victim: &std::path::Path) {
    fn walk(dir: &std::path::Path, depth: usize, out: &mut Vec<std::path::PathBuf>) {
        if let Ok(rd) = std::fs::read_dir(dir) {
            for e in rd.flatten() {
                let p = e.path();
                if p.file_name().is_some_and(|n| n == "evil.txt") {
                    out.push(p.clone());
                }
                if depth > 0 && p.is_dir() {
                    walk(&p, depth - 1, out);
                }
            }
        }
    }
    let mut found = Vec::new();
    walk(victim, 8, &mut found);
    for up in victim.ancestors().skip(1).take(2) {
        walk(up, 0, &mut found);
    }
    assert!(found.is_empty(), "attacker wrote {found:?}");
}

#[tokio::test]
async fn dot_dot_paths_are_refused_and_nothing_is_written() {
    for path in [
        vec!["..".to_string(), "..".into(), "evil.txt".into()],
        vec!["a/../../evil.txt".to_string()],
        vec!["Trip".to_string(), "..".into(), "..".into(), "evil.txt".into()],
        vec!["Trip".to_string(), "../../evil.txt".into()],
        vec!["".to_string(), "evil.txt".into()],
        vec![".".to_string(), "evil.txt".into()],
    ] {
        let (victim, reply) = attack(path.clone()).await;
        match reply {
            Some(Msg::Cancel { reason: CancelReason::Error { code, .. }, .. }) => {
                assert_eq!(code, "protocol", "{path:?}")
            }
            other => panic!("{path:?}: expected a protocol cancel, got {other:?}"),
        }
        nothing_escaped(victim.path());
        let staging = victim.path().join("Received/.ithmo-incoming");
        // (it may go this very moment)
        let clean = || std::fs::read_dir(&staging).map_or(true, |mut left| left.next().is_none());
        for _ in 0..50 {
            if clean() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert!(clean(), "staging cleaned");
    }
}

/// On Windows a `\` or a `C:` would lead somewhere else; on a Mac they're letters
/// like any other, so they aren't refused (Mission 11 §13). Wherever this runs, what
/// comes under such a name lands in the receive folder, as one name for each part.
#[tokio::test]
async fn names_that_would_lead_elsewhere_on_windows_land_in_the_folder() {
    for path in [
        vec!["a\\..\\..\\evil.txt".to_string()],
        vec!["..\\..\\..\\evil.txt".to_string()],
        vec!["C:".to_string(), "evil.txt".into()],
        vec!["C:\\evil.txt".to_string()],
        vec!["\\\\server\\share".to_string(), "evil.txt".into()],
        vec!["Trip".to_string(), "C:evil.txt".into()],
    ] {
        let (victim, reply) = attack(path.clone()).await;
        assert!(matches!(reply, Some(Msg::Complete { .. })), "{path:?}: {reply:?}");
        let received = victim.path().join("Received");
        let mut at = received.clone();
        for part in &path {
            let part = if cfg!(windows) { part.replace([':', '\\'], "_") } else { part.clone() };
            at = at.join(part);
        }
        assert_eq!(std::fs::read(&at).ok().as_deref(), Some(&b"pwned"[..]), "{path:?} isn't at {at:?}");
        assert_eq!(at.strip_prefix(&received).unwrap().components().count(), path.len());
        // …and nowhere else
        std::fs::remove_file(&at).unwrap();
        nothing_escaped(victim.path());
    }
}

// ---- what's said about files that were added (Mission 12 §17) -----------------------------------
// Only a computer that's paired can say it. One that's broken, or worse, still can't fill this one's
// memory with it, or bring it down.

/// As many as this computer keeps of each kind.
const MOST: usize = 65_536;

/// Things with these numbers, each a file of five bytes that's called "t" and its number.
fn things(ids: Range<u64>) -> Vec<AddedThing> {
    ids.map(|id| AddedThing { id, name: format!("t{id}"), kind: ItemKind::File, bytes: 5, files: 1 }).collect()
}

/// Nobody has said yes to it: its list is nobody's business yet.
#[tokio::test]
async fn a_list_before_the_yes_isnt_kept() {
    let mut evil = Evil::offers(Incoming::Ask, &["x"]).await;
    let t = evil.adds(vec![things(0..1000), things(1000..2000)], 3).await;
    assert_eq!(t.added.unwrap().things.len(), 0);
}

/// One list that's as long as a message can be: so many are shown, and the others are counted.
#[tokio::test]
async fn a_list_without_an_end_is_cut() {
    let mut evil = Evil::offers(Incoming::Always, &["x"]).await;
    let mut all = things(0..67_000);
    all.iter_mut().for_each(|t| t.name = "a".into());
    let n = all.len() as u64;
    evil.link.send(Msg::Added { tid: TID, things: all, more: 0 }).await.unwrap();
    let t = evil.shows("the list", |t| t.added.as_ref().is_some_and(|a| a.items == n)).await;
    assert_eq!(t.added.unwrap().things.len(), MOST);
}

/// A new list every time: the ones before are kept only up to a limit.
#[tokio::test]
async fn list_after_list_is_forgotten() {
    let mut evil = Evil::offers(Incoming::Always, &["film"]).await;
    // (one that has another name by then is known by its size: the last one's is its own)
    let mut last = things(60_000..90_000);
    last[29_999].bytes = 6;
    evil.adds(vec![things(0..30_000), things(30_000..60_000), last, vec![]], 7).await;
    // (what was listed and has joined can be taken off; the last one is beyond the limit)
    let mut grown = offer(&["film", "t0", "t89999"]);
    (grown.items[2].bytes, grown.total_bytes) = (6, 16);
    assert_eq!(evil.grows(grown).await, ["t0"]);
}

#[tokio::test]
async fn numbers_that_were_taken_off_are_kept_up_to_a_limit() {
    let mut evil = Evil::offers(Incoming::Always, &["film"]).await;
    evil.adds(vec![things(0..1), things(99_999..100_000)], 7).await;
    evil.link.send(Msg::TakeOff { tid: TID, ids: Some((0..100_000).collect()) }).await.unwrap();
    evil.counts(8).await;
    assert_eq!(evil.grows(offer(&["film", "t0", "t99999"])).await, ["t99999"]);
}

/// Sizes that don't fit into any number together: nothing wraps round, and nothing falls over.
#[tokio::test]
async fn sizes_beyond_all_numbers_end_nothing() {
    let mut evil = Evil::offers(Incoming::Always, &["film"]).await;
    let mut huge = things(0..3);
    huge.iter_mut().for_each(|t| (t.bytes, t.files) = (u64::MAX, u64::MAX));
    evil.link.send(Msg::Added { tid: TID, things: huge, more: 0 }).await.unwrap();
    let t = evil.shows("the list", |t| t.added.as_ref().is_some_and(|a| a.items == 3)).await;
    let added = t.added.unwrap();
    assert_eq!((added.bytes, added.files), (u64::MAX, u64::MAX));
    let mut grown = offer(&["film", "t0", "t1"]);
    grown.items[1..].iter_mut().for_each(|i| (i.bytes, i.files) = (u64::MAX, u64::MAX));
    assert_eq!(evil.grows(grown).await, ["t0", "t1"]);
}

/// "Taken off" is only heard of what was offered: other names aren't kept, nor saved with it.
#[tokio::test]
async fn names_that_nobody_offered_cant_be_taken_off() {
    let mut evil = Evil::offers(Incoming::Always, &["x", "y"]).await;
    evil.sends(0, vec!["x".into()]).await;
    for n in 0..500 {
        evil.leaves_out(0, &format!("zz-{n}"), Some(NotSent::TakenOff)).await;
    }
    evil.leaves_out(0, "x", Some(NotSent::TakenOff)).await;
    let saved = evil.victim.dir.path().join("transfers").join(format!("{TID}.json"));
    let read = || std::fs::read_to_string(&saved).unwrap_or_default();
    for _ in 0..100 {
        if read().contains(r#""off":["x""#) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let saved = read();
    assert!(saved.contains(r#""off":["x"]"#), "{}", &saved[saved.len().saturating_sub(600)..]);
}

/// More files left out than there are: that's no transfer any more. (Each would be kept with its name.)
#[tokio::test]
async fn more_left_out_than_was_offered_is_refused() {
    let mut evil = Evil::offers(Incoming::Always, &["x"]).await;
    evil.leaves_out(0, "x", None).await;
    evil.leaves_out(1, "more", None).await;
    match evil.answer().await {
        Some(Msg::Cancel { reason: CancelReason::Error { code, .. }, .. }) => assert_eq!(code, "protocol"),
        other => panic!("{other:?}"),
    }
}
