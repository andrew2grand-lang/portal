//! The Shelf between devices (Mission 05 §3.2): shared only by mutual
//! consent, never relayed, kept on disk (encrypted), and a removed item
//! never comes back. Cores in one process over loopback.

mod common;

use std::path::Path;
use std::time::Duration;

use common::{TestNode, pair, start, start_in};
use portal_core::events::Snapshot;
use portal_core::ids::ShelfId;
use portal_core::shelf::{self, Edited, Seen};

async fn share(a: &TestNode, b: &TestNode) {
    a.core.set_shelf_share(&b.id().await, true).await;
    b.core.set_shelf_share(&a.id().await, true).await;
}

fn texts(s: &Snapshot) -> Vec<String> {
    let mut v: Vec<String> = s.shelf.iter().filter_map(|i| i.preview.clone()).collect();
    v.sort();
    v
}

fn has(s: &Snapshot, text: &str) -> bool {
    s.shelf.iter().any(|i| i.preview.as_deref() == Some(text))
}

fn named(s: &Snapshot, name: &str) -> bool {
    s.shelf.iter().any(|i| i.name == name)
}

async fn id_of(node: &TestNode, text: &str) -> ShelfId {
    let s = node.core.snapshot().await.unwrap();
    s.shelf.iter().find(|i| i.preview.as_deref() == Some(text)).map(|i| i.id.clone()).expect("on the shelf")
}

/// Stays false for `for_` (nothing arrives that shouldn't).
async fn never(node: &TestNode, what: &str, for_: Duration, pred: impl Fn(&Snapshot) -> bool) {
    let until = tokio::time::Instant::now() + for_;
    while tokio::time::Instant::now() < until {
        let s = node.core.snapshot().await.unwrap();
        assert!(!pred(&s), "{}: {what}: {:?}", node.name, texts(&s));
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

async fn restart(node: TestNode) -> TestNode {
    let (name, port) = (node.name.clone(), node.port);
    node.core.shutdown().await;
    let TestNode { dir, .. } = node;
    start_in(&name, dir, |c| c.port = port).await
}

/// Every file under `dir`, as text where possible: no `secret` anywhere.
fn assert_no_plaintext(dir: &Path, secret: &str) {
    fn walk(dir: &Path, secret: &str) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(&p, secret);
            } else {
                // (one that's being written has a name of its own until it's whole, and may be gone by now)
                let Ok(bytes) = std::fs::read(&p) else { continue };
                let hay = String::from_utf8_lossy(&bytes);
                assert!(!hay.contains(secret), "plaintext of a private item in {}", p.display());
            }
        }
    }
    walk(dir, secret);
}

#[tokio::test]
async fn a_triangle_converges_with_one_away_and_a_removal_never_comes_back() {
    let mut a = start("MacBook Pro", |_| {}).await;
    let mut b = start("Desk PC", |_| {}).await;
    let mut c = start("MacBook Air", |_| {}).await;
    pair(&mut a, &mut b).await;
    pair(&mut b, &mut c).await;
    pair(&mut a, &mut c).await;
    share(&a, &b).await;
    share(&b, &c).await;
    share(&a, &c).await;

    a.core.shelf_add("Vercel key", "VERCEL=one", false).await.unwrap();
    b.wait_for("b has it", |s| has(s, "VERCEL=one")).await;
    c.wait_for("c has it", |s| has(s, "VERCEL=one")).await;

    // B renames A's item: A and C both see it (C through A, the origin).
    let id = id_of(&b, "VERCEL=one").await;
    b.core.shelf_edit(&id, Some("Vercel token".into()), None).await.unwrap();
    a.wait_for("renamed on a", |s| named(s, "Vercel token")).await;
    c.wait_for("renamed on c", |s| named(s, "Vercel token")).await;

    // C goes away; meanwhile A adds one and B removes the first.
    let c_dir_name = c.name.clone();
    let c = {
        let port = c.port;
        c.core.shutdown().await;
        let TestNode { dir, .. } = c;
        (dir, port)
    };
    a.core.shelf_add("", "ADDRESS=1 Infinite Loop", false).await.unwrap();
    b.wait_for("b has the new one", |s| has(s, "ADDRESS=1 Infinite Loop")).await;
    b.core.shelf_remove(Some(vec![id.clone()])).await;
    a.wait_for("removed on a", |s| !has(s, "VERCEL=one")).await;

    // C is back: it converges, and the removed one doesn't come back anywhere.
    let mut c = start_in(&c_dir_name, c.0, move |cfg| cfg.port = c.1).await;
    let caught_up = |s: &Snapshot| has(s, "ADDRESS=1 Infinite Loop") && !has(s, "VERCEL=one");
    let until = tokio::time::Instant::now() + Duration::from_secs(15);
    loop {
        let s = c.core.snapshot().await.unwrap();
        if caught_up(&s) {
            break;
        }
        // Say what C had, so a failure shows where it stuck
        let peers: Vec<String> =
            s.peers.iter().map(|p| format!("{} online={} shelf={:?}", p.name, p.online, p.shelf)).collect();
        if tokio::time::Instant::now() >= until {
            let sa = a.core.snapshot().await.unwrap();
            let a_sees: Vec<String> =
                sa.peers.iter().map(|p| format!("{} online={} shelf={:?}", p.name, p.online, p.shelf)).collect();
            let logs: Vec<String> = c
                .drain_logs()
                .into_iter()
                .filter(|l| l.contains("helf") || l.contains("onnect") || l.contains("link"))
                .collect();
            panic!("c didn't catch up: shelf {:?}, peers {peers:?}; a sees {a_sees:?}; c's lines {logs:#?}", texts(&s));
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let _ = &mut c;
    for n in [&a, &b] {
        never(n, "the removed item came back", Duration::from_secs(2), |s| has(s, "VERCEL=one")).await;
    }
    let (sa, sb, sc) =
        (a.core.snapshot().await.unwrap(), b.core.snapshot().await.unwrap(), c.core.snapshot().await.unwrap());
    assert_eq!(texts(&sa), texts(&sb));
    assert_eq!(texts(&sb), texts(&sc));

    // Kept across a restart, and still not the removed one.
    let a = restart(a).await;
    let s = a.core.snapshot().await.unwrap();
    assert!(has(&s, "ADDRESS=1 Infinite Loop") && !has(&s, "VERCEL=one"), "{:?}", texts(&s));
    let _ = (&mut b, &mut c);
}

#[tokio::test]
async fn a_chain_never_relays() {
    // A–B and B–C paired and sharing; A and C don't know each other.
    let mut a = start("MacBook Pro", |_| {}).await;
    let mut b = start("Desk PC", |_| {}).await;
    let mut c = start("MacBook Air", |_| {}).await;
    pair(&mut a, &mut b).await;
    pair(&mut b, &mut c).await;
    share(&a, &b).await;
    share(&b, &c).await;

    a.core.shelf_add("", "from A", false).await.unwrap();
    b.core.shelf_add("", "from B", false).await.unwrap();
    c.core.shelf_add("", "from C", false).await.unwrap();
    b.wait_for("b has both neighbours'", |s| has(s, "from A") && has(s, "from C")).await;
    a.wait_for("a has b's", |s| has(s, "from B")).await;
    c.wait_for("c has b's", |s| has(s, "from B")).await;
    never(&a, "C's item reached A through B", Duration::from_secs(2), |s| has(s, "from C")).await;
    never(&c, "A's item reached C through B", Duration::from_secs(1), |s| has(s, "from A")).await;

    // B removes A's item: back at A (its origin), gone on B, never on C.
    let id = id_of(&b, "from A").await;
    b.core.shelf_remove(Some(vec![id])).await;
    a.wait_for("removed at its origin", |s| !has(s, "from A")).await;
}

#[tokio::test]
async fn nothing_is_shared_unless_both_say_yes_and_unsharing_takes_it_back() {
    let mut a = start("MacBook Pro", |_| {}).await;
    let mut b = start("Desk PC", |_| {}).await;
    let addr = a.addr();
    common::pair_via_keeping_defaults(&mut a, &mut b, &addr).await;
    // A new pairing shares nothing until each says it's theirs (the
    // owner's "your computer or someone else's"): only A says yes
    a.core.set_shelf_share(&b.id().await, true).await;
    a.wait_for("a says yes, b hasn't", |s| {
        s.peers.iter().any(|p| p.shelf.as_ref().is_some_and(|x| x.mine && !x.theirs))
    })
    .await;
    a.core.shelf_add("", "only here", false).await.unwrap();
    b.core.shelf_add("", "only there", false).await.unwrap();
    never(&b, "shared without B's yes", Duration::from_secs(2), |s| has(s, "only here")).await;
    never(&a, "shared without B's yes", Duration::from_millis(500), |s| has(s, "only there")).await;

    // B says yes: both ways now.
    b.core.set_shelf_share(&a.id().await, true).await;
    b.wait_for("shared", |s| has(s, "only here")).await;
    a.wait_for("shared", |s| has(s, "only there")).await;

    // B stops sharing: A's items leave B, B's leave A.
    b.core.set_shelf_share(&a.id().await, false).await;
    b.wait_for("a's left b", |s| !has(s, "only here")).await;
    a.wait_for("b's left a", |s| !has(s, "only there")).await;
    assert!(has(&a.core.snapshot().await.unwrap(), "only here"), "a keeps its own");
}

#[tokio::test]
async fn private_items_leave_no_plaintext_in_the_data_folders_or_the_logs() {
    let mut a = start("MacBook Pro", |_| {}).await;
    let mut b = start("Desk PC", |_| {}).await;
    pair(&mut a, &mut b).await;
    share(&a, &b).await;
    const SECRET: &str = "sk_live_PLAINTEXT_CANARY_9431";
    a.core.shelf_add("Stripe key", SECRET, true).await.unwrap();
    let s = b.wait_for("b has it", |s| s.shelf.iter().any(|i| i.private)).await;
    let item = s.shelf.iter().find(|i| i.private).unwrap();
    assert_eq!(item.preview, None, "no preview of a private item");
    // Reveal and Copy work, through the core only.
    assert_eq!(b.core.shelf_reveal(&item.id).await.as_deref(), Some(SECRET));
    b.core.shelf_copy(&item.id).await.unwrap();

    // Every log line, with its technical detail (what Details shows and the
    // saved technical log holds), on both computers.
    let mut lines: Vec<String> = a.drain_lines().iter().map(|l| format!("{l:?}")).collect();
    lines.extend(b.drain_lines().iter().map(|l| format!("{l:?}")));
    let restarted = restart(a).await;
    for n in [&restarted, &b] {
        assert_no_plaintext(n.dir.path(), SECRET);
    }
    assert!(!lines.is_empty());
    assert!(lines.iter().all(|l| !l.contains("PLAINTEXT_CANARY")), "a log line has the secret");
}

/// Mission 08 §5.2: the row shows the first two lines; the item's page
/// changes the whole text and the lock, and both reach the computer it's
/// shared with.
#[tokio::test]
async fn an_items_page_changes_the_text_and_the_lock_everywhere() {
    let mut a = start("MacBook Pro", |_| {}).await;
    let mut b = start("Desk PC", |_| {}).await;
    pair(&mut a, &mut b).await;
    share(&a, &b).await;

    a.core.shelf_add("", "first line\n\nsecond line\nthird line", false).await.unwrap();
    a.wait_for("two lines in the row", |s| has(s, "first line\nsecond line…")).await;
    b.wait_for("b has it", |s| has(s, "first line\nsecond line…")).await;
    let id = id_of(&b, "first line\nsecond line…").await;

    // B locks it and changes the text: A sees a private item with the new text
    b.core.shelf_edit_page(&id, None, Some("NEW=secret".into()), Some(true), None).await.unwrap();
    a.wait_for("private on a", |s| s.shelf.iter().any(|i| i.id == id && i.private && i.preview.is_none())).await;
    assert_eq!(a.core.shelf_reveal(&id).await.as_deref(), Some("NEW=secret"));

    // Unlocked again from A: B shows the text in the row
    a.core.shelf_edit_page(&id, None, None, Some(false), None).await.unwrap();
    b.wait_for("not private on b", |s| has(s, "NEW=secret")).await;
}

/// What the page of an item is opened with on this computer: its version, and
/// what it says.
async fn opened(node: &TestNode, id: &ShelfId) -> Seen {
    let s = node.core.snapshot().await.unwrap();
    let item = s.shelf.iter().find(|i| i.id == *id).expect("on the Shelf");
    let text = node.core.shelf_reveal(id).await.unwrap();
    Seen { stamp: item.stamp, text, private: item.private }
}

/// Mission 11 §6: an item's page may stay open for days. What was changed on
/// the other computer in the meantime was overwritten by Save, on both
/// computers, and nobody was told.
#[tokio::test]
async fn a_text_changed_on_the_other_computer_meanwhile_is_never_overwritten() {
    let mut a = start("MacBook Pro", |_| {}).await;
    let mut b = start("Desk PC", |_| {}).await;
    pair(&mut a, &mut b).await;
    share(&a, &b).await;
    a.core.shelf_add("", "the first draft", false).await.unwrap();
    b.wait_for("b has it", |s| has(s, "the first draft")).await;
    let id = id_of(&a, "the first draft").await;

    // The page is open on A when B saves another text
    let seen = opened(&a, &id).await;
    b.core.shelf_edit_page(&id, None, Some("written on B".into()), None, None).await.unwrap();
    a.wait_for("B's text on a", |s| has(s, "written on B")).await;
    let said = a.core.shelf_edit_page(&id, None, Some("written on A".into()), None, Some(seen)).await;
    assert_eq!(said, Ok(Edited::Beside));
    for n in [&mut a, &mut b] {
        n.wait_for("both texts", |s| has(s, "written on A") && has(s, "written on B")).await;
    }

    // Nobody changed it meanwhile: it's saved, and nothing stands beside it
    let seen = opened(&a, &id).await;
    let said = a.core.shelf_edit_page(&id, None, Some("the second draft".into()), None, Some(seen)).await;
    assert_eq!(said, Ok(Edited::Saved));
    let s = b.wait_for("saved", |s| has(s, "the second draft")).await;
    assert_eq!(texts(&s), ["the second draft", "written on A"]);
}

/// …and when only its lock was turned there, the text is saved and the lock
/// stays: a stale "not private" took it off again on both computers.
#[tokio::test]
async fn a_lock_put_on_at_the_other_computer_meanwhile_stays_on() {
    let mut a = start("MacBook Pro", |_| {}).await;
    let mut b = start("Desk PC", |_| {}).await;
    pair(&mut a, &mut b).await;
    share(&a, &b).await;
    a.core.shelf_add("", "TOKEN=one", false).await.unwrap();
    b.wait_for("b has it", |s| has(s, "TOKEN=one")).await;
    let id = id_of(&a, "TOKEN=one").await;

    let seen = opened(&a, &id).await;
    b.core.shelf_edit_page(&id, None, None, Some(true), None).await.unwrap();
    a.wait_for("locked on a", |s| s.shelf.iter().all(|i| i.private)).await;
    let said = a.core.shelf_edit_page(&id, None, Some("TOKEN=two".into()), Some(false), Some(seen)).await;
    assert_eq!(said, Ok(Edited::Saved));
    let until = tokio::time::Instant::now() + Duration::from_secs(10);
    while b.core.shelf_reveal(&id).await.as_deref() != Some("TOKEN=two") {
        assert!(tokio::time::Instant::now() < until, "b never heard the new text");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    for n in [&a, &b] {
        let s = n.core.snapshot().await.unwrap();
        assert_eq!(s.shelf.len(), 1, "{}: nothing stands beside it", n.name);
        assert!(s.shelf[0].private, "{}: the lock came off again", n.name);
    }
}

/// …and one that was removed there says so, and nothing is kept behind
/// anybody's back: the page still has the text.
#[tokio::test]
async fn a_change_to_an_item_that_is_gone_says_so() {
    let mut a = start("MacBook Pro", |_| {}).await;
    let mut b = start("Desk PC", |_| {}).await;
    pair(&mut a, &mut b).await;
    share(&a, &b).await;
    a.core.shelf_add("", "short-lived", false).await.unwrap();
    b.wait_for("b has it", |s| has(s, "short-lived")).await;
    let id = id_of(&a, "short-lived").await;
    let seen = opened(&a, &id).await;
    b.core.shelf_remove(Some(vec![id.clone()])).await;
    a.wait_for("removed on a", |s| s.shelf.is_empty()).await;
    let said = a.core.shelf_edit_page(&id, None, Some("changed".into()), None, Some(seen)).await;
    assert_eq!(said, Ok(Edited::Gone));
    assert!(a.core.snapshot().await.unwrap().shelf.is_empty());
}

/// More than one message can hold (4 MB, `MAX_CONTROL_LEN`): the Shelf went
/// out in one piece, so the connection ended right after it came up, every
/// time, and nothing said why.
#[tokio::test]
async fn a_shelf_of_long_notes_reaches_the_other_computer() {
    let mut a = start("MacBook Pro", |_| {}).await;
    let mut b = start("Desk PC", |_| {}).await;
    // (quotes and line ends take two bytes each on the way)
    let long = "\"a line\"\n".repeat(shelf::MAX_TEXT / 9 - 1);
    for i in 0..70 {
        a.core.shelf_add("", &format!("note {i}\n{long}"), false).await.unwrap();
    }
    pair(&mut a, &mut b).await;
    share(&a, &b).await;
    b.wait_for_within(Duration::from_secs(20), "all of them", |s| s.shelf.len() == 70).await;
    never(&b, "the connection went", Duration::from_secs(2), |s| s.peers.iter().any(|p| !p.online)).await;
}
