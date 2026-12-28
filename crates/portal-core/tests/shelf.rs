//! The Shelf between devices (Mission 05 §3.2): shared only by mutual
//! consent, never relayed, kept on disk (encrypted), and a removed item
//! never comes back. Cores in one process over loopback.

mod common;

use std::path::Path;
use std::time::Duration;

use common::{TestNode, pair, start, start_in};
use portal_core::draft::{Draft, Drafts, Unsaved};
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

/// Quit: its folder, for whatever comes next.
async fn quit(node: TestNode) -> tempfile::TempDir {
    node.core.shutdown().await;
    let TestNode { dir, .. } = node;
    dir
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

// ---- what's typed and not kept yet (Mission 12, item 27) ---------------------

const TYPED: &str = "Flat viewing, Saturday\n\n10.30 at the corner of Example Road.\nBring: passport, payslips";

fn typed(note: &str) -> Draft {
    Draft { note: note.into(), changes: vec![] }
}

/// The data folder as it is at this moment, for a computer that goes on from
/// there: what a program that's ended by force leaves behind.
fn as_it_is(node: &TestNode) -> tempfile::TempDir {
    fn copy(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for e in std::fs::read_dir(from).unwrap().flatten() {
            let (path, to) = (e.path(), to.join(e.file_name()));
            if path.is_dir() { copy(&path, &to) } else { drop(std::fs::copy(&path, &to)) }
        }
    }
    let dir = tempfile::tempdir().unwrap();
    copy(node.dir.path(), dir.path());
    dir
}

#[tokio::test]
async fn what_was_typed_is_there_again_after_any_end() {
    let a = start("MacBook Pro", |_| {}).await;
    assert_eq!(a.core.draft(), Draft::default());
    // Quit, right after the last letter
    a.core.keep_draft(typed(TYPED));
    let a = restart(a).await;
    assert_eq!(a.core.draft(), typed(TYPED), "after Quit");
    // Ended by force: nothing is said to anybody
    a.core.shelf_add("", "Harbour walk, Sunday", false).await.unwrap();
    let id = id_of(&a, "Harbour walk, Sunday").await;
    let was = Seen { stamp: 1, text: "Harbour walk, Sunday".into(), private: false };
    let both = Draft { changes: vec![Unsaved { id, text: "Harbour walk, Monday".into(), was }], ..typed("one\ntwo") };
    a.core.keep_draft(both.clone());
    assert!(a.core.draft_written(), "it couldn’t be written");
    let next = start_in("MacBook Pro", as_it_is(&a), |_| {}).await;
    assert_eq!(next.core.draft(), both, "after it was ended by force");
}

#[tokio::test]
async fn once_its_kept_or_emptied_a_draft_never_comes_back() {
    let a = start("MacBook Pro", |_| {}).await;
    a.core.keep_draft(typed(TYPED));
    assert!(
        a.core.draft_written() && Drafts::file(a.dir.path()).exists(),
        "(nothing was written, so there’s nothing to go)"
    );
    a.core.keep_draft(Draft::default());
    assert!(a.core.draft_written());
    assert!(!Drafts::file(a.dir.path()).exists(), "the file is still there");
    let next = start_in("MacBook Pro", as_it_is(&a), |_| {}).await;
    assert_eq!(next.core.draft(), Draft::default());
    assert_eq!(restart(a).await.core.draft(), Draft::default());
}

#[tokio::test]
async fn nothing_private_that_was_typed_is_written_anywhere() {
    const SECRET: &str = "PLAINTEXT_CANARY_2718";
    let mut a = start("MacBook Pro", |_| {}).await;
    // Typed, and locked a moment later: the window hands over nothing any more
    for draft in [typed(SECRET), Draft::default()] {
        a.core.keep_draft(draft);
        assert!(a.core.draft_written());
    }
    assert!(!Drafts::file(a.dir.path()).exists());
    // The change to a private item isn't taken, even if somebody hands it over
    a.core.shelf_add("", SECRET, true).await.unwrap();
    let id = a.core.snapshot().await.unwrap().shelf[0].id.clone();
    let was = Seen { stamp: 1, text: SECRET.into(), private: true };
    let change = Unsaved { id, text: format!("{SECRET}, and more"), was };
    a.core.keep_draft(Draft { changes: vec![change], ..typed("Milk, eggs") });
    assert!(a.core.draft_written());
    let next = start_in("MacBook Pro", as_it_is(&a), |_| {}).await;
    assert_eq!(next.core.draft(), typed("Milk, eggs"));
    assert_no_plaintext(a.dir.path(), SECRET);
    // (sealed, as the Shelf is: nor can what isn't private be read there)
    assert_no_plaintext(a.dir.path(), "Milk, eggs");
    let lines: Vec<String> = a.drain_lines().iter().map(|l| format!("{l:?}")).collect();
    assert!(lines.iter().all(|l| !l.contains(SECRET) && !l.contains("Milk, eggs")), "a log line has what was typed");
}

/// "Kept" is said as soon as the Shelf has it, and the drive may take a second
/// or two longer. Until its file is there the draft still has the text: ended
/// by force in between, it was in neither of the two (the review of Mission 12).
#[tokio::test]
async fn what_went_to_the_shelf_stays_in_the_draft_until_it_is_on_the_drive() {
    let slow = Duration::from_millis(1500);
    let a = start("MacBook Pro", |_| {}).await;
    a.core.shelf_add("", "Harbour walk, Sunday", false).await.unwrap();
    let id = id_of(&a, "Harbour walk, Sunday").await;
    let dir = quit(a).await;
    let a = start_in("MacBook Pro", dir, |c| c.fault_slow_saves = Some(slow)).await;

    let was = Seen { stamp: 1, text: "Harbour walk, Sunday".into(), private: false };
    let change = Unsaved { id: id.clone(), text: "Harbour walk, Monday".into(), was };
    a.core.keep_draft(Draft { changes: vec![change], ..typed(TYPED) });
    assert!(a.core.draft_written());
    // Add, and Save on the item's page: the window empties both as soon as it hears that they're kept
    a.core.shelf_add("", TYPED, false).await.unwrap();
    a.core.shelf_edit(&id, None, Some("Harbour walk, Monday".into())).await.unwrap();
    a.core.keep_draft(typed("the next note"));
    assert_eq!(a.core.draft(), typed("the next note"), "a window that’s loaded again gets only what isn’t kept");
    a.core.draft_written();
    let ended = as_it_is(&a);
    // It's on the drive a moment later, and then it's nowhere else
    let until = std::time::Instant::now() + Duration::from_secs(20);
    loop {
        let next = start_in("MacBook Pro", as_it_is(&a), |_| {}).await;
        let there = next.core.snapshot().await.unwrap();
        if has(&there, "Harbour walk, Monday") && there.shelf.len() == 2 && next.core.draft() == typed("the next note")
        {
            break;
        }
        assert!(std::time::Instant::now() < until, "it never is on the Shelf alone: {:?}", next.core.draft());
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    // Ended by force right after "kept": nothing is lost
    let next = start_in("MacBook Pro", ended, |_| {}).await;
    let (there, draft) = (next.core.snapshot().await.unwrap(), next.core.draft());
    let kept: Vec<String> = there.shelf.iter().filter_map(|i| i.preview.clone()).collect();
    assert!(
        draft.note.contains(TYPED) || kept.iter().any(|t| t.starts_with("Flat viewing")),
        "the note is gone: {draft:?}"
    );
    assert!(draft.note.contains("the next note"), "what was typed on is gone: {draft:?}");
    let saved = kept.iter().any(|t| t == "Harbour walk, Monday");
    assert!(saved || draft.changes.iter().any(|c| c.text == "Harbour walk, Monday"), "the change is gone: {draft:?}");
}

/// Ended between the two, a text is on the Shelf and in the draft: it's kept,
/// so it isn't in the box once more.
#[tokio::test]
async fn what_is_on_the_shelf_already_is_not_in_the_box_again() {
    let a = start("MacBook Pro", |_| {}).await;
    a.core.keep_draft(typed(TYPED));
    assert!(a.core.draft_written());
    let ended = as_it_is(&a);
    a.core.shelf_add("", TYPED, false).await.unwrap();
    let dir = quit(a).await;
    for f in ["shelf.sealed", "shelf.key"] {
        std::fs::copy(dir.path().join(f), ended.path().join(f)).unwrap();
    }
    let next = start_in("MacBook Pro", ended, |_| {}).await;
    assert_eq!(next.core.snapshot().await.unwrap().shelf.len(), 1);
    assert_eq!(next.core.draft(), Draft::default());
}

/// An item that's locked on the other computer while its new text isn't saved
/// here: what was typed and what it said were both still in the draft's file.
#[tokio::test]
async fn a_text_that_is_locked_on_another_computer_leaves_the_draft() {
    let mut a = start("MacBook Pro", |_| {}).await;
    let mut b = start("Desk PC", |_| {}).await;
    pair(&mut a, &mut b).await;
    share(&a, &b).await;
    a.core.shelf_add("", "Harbour walk, Sunday", false).await.unwrap();
    let id = id_of(&a, "Harbour walk, Sunday").await;
    b.wait_for("there too", |s| has(s, "Harbour walk, Sunday")).await;
    let was = Seen { stamp: 1, text: "Harbour walk, Sunday".into(), private: false };
    let change = Unsaved { id: id.clone(), text: "Harbour walk, Monday".into(), was };
    let both = Draft { changes: vec![change], ..typed("Milk") };
    a.core.keep_draft(both.clone());
    assert!(a.core.draft_written());

    b.core.shelf_edit_page(&id, None, None, Some(true), None).await.unwrap();
    a.wait_for("locked here too", |s| s.shelf.iter().any(|i| i.private)).await;
    assert_eq!(a.core.draft(), typed("Milk"), "it’s still taken for one that may be written down");
    assert!(a.core.draft_written());
    let next = start_in("MacBook Pro", as_it_is(&a), |_| {}).await;
    assert_eq!(next.core.draft(), typed("Milk"));
    // A window that hasn't heard of the lock yet hands it over once more
    a.core.keep_draft(both);
    assert!(a.core.draft_written());
    assert_eq!(a.core.draft(), typed("Milk"));
}

/// A full disk, or a virus scanner that has the file open: the next one can't
/// be written, and that was the end of the last good one, too.
#[test]
fn a_write_that_fails_leaves_the_last_good_one() {
    let dir = tempfile::tempdir().unwrap();
    let drafts = Drafts::open(dir.path(), Duration::ZERO);
    drafts.keep(typed("Milk"));
    assert!(drafts.written(Duration::from_secs(5)));
    // (nothing can be sealed without the key: as good as a disk that's full)
    let (key, away) = (dir.path().join("draft.key"), dir.path().join("away"));
    std::fs::rename(&key, &away).unwrap();
    std::fs::create_dir(&key).unwrap();
    drafts.keep(typed("Milk, eggs"));
    assert!(!drafts.written(Duration::from_secs(5)));
    assert!(Drafts::file(dir.path()).exists(), "the last good one is gone");
    // What was taken out must go all the same: it may be private by now
    drafts.keep(Draft::default());
    drafts.written(Duration::from_secs(5));
    assert!(!Drafts::file(dir.path()).exists());
}

/// A key that can't be read for a moment (a virus scanner has it open) isn't
/// one that's no good: text and key were both deleted.
#[test]
fn a_key_that_cant_be_read_for_a_moment_costs_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let drafts = Drafts::open(dir.path(), Duration::ZERO);
    drafts.keep(typed("Milk"));
    assert!(drafts.written(Duration::from_secs(5)));
    let (key, away) = (dir.path().join("draft.key"), dir.path().join("away"));
    std::fs::rename(&key, &away).unwrap();
    std::fs::create_dir(&key).unwrap();
    let back = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        std::fs::remove_dir(&key).unwrap();
        std::fs::rename(&away, &key).unwrap();
    });
    let next = Drafts::open(dir.path(), Duration::ZERO);
    back.join().unwrap();
    assert_eq!(next.now(), typed("Milk"));
    // …nor one that isn't there for a moment: no other is made in its place
    let (key, away) = (dir.path().join("draft.key"), dir.path().join("away"));
    std::fs::rename(&key, &away).unwrap();
    let back = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        let made = key.exists();
        std::fs::rename(&away, &key).unwrap();
        made
    });
    let next = Drafts::open(dir.path(), Duration::ZERO);
    assert!(!back.join().unwrap(), "another key was made, and nobody can open the text any more");
    assert_eq!(next.now(), typed("Milk"));
}

#[test]
fn a_draft_that_cant_be_written_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let nowhere = dir.path().join("a file, not a folder");
    std::fs::write(&nowhere, "").unwrap();
    let drafts = Drafts::open(&nowhere, Duration::ZERO);
    drafts.keep(typed("Milk"));
    assert!(!drafts.written(Duration::from_secs(5)), "it says that it’s written");
    assert_eq!(drafts.now(), typed("Milk"), "a window that’s loaded again doesn’t get it");
    // Handed over once more, it's tried again: there's room by now
    assert!(!drafts.keep(typed("Milk")));
    assert!(!drafts.written(Duration::from_secs(5)));
    std::fs::remove_file(&nowhere).unwrap();
    std::fs::create_dir(&nowhere).unwrap();
    assert!(!drafts.keep(typed("Milk")), "it can’t know yet");
    assert!(drafts.written(Duration::from_secs(5)) && drafts.keep(typed("Milk")));
    assert_eq!(Drafts::open(&nowhere, Duration::ZERO).now(), typed("Milk"));
}

/// A file that nobody can open any more (a key that isn't good any more, a
/// broken drive) doesn't keep the next one from being written.
#[test]
fn a_draft_that_cant_be_opened_is_let_go_of() {
    let dir = tempfile::tempdir().unwrap();
    for broken in ["draft.sealed", "draft.key"] {
        let drafts = Drafts::open(dir.path(), Duration::ZERO);
        drafts.keep(typed("Milk"));
        assert!(drafts.written(Duration::from_secs(5)));
        std::fs::write(dir.path().join(broken), "nonsense").unwrap();
        assert_eq!(Drafts::open(dir.path(), Duration::ZERO).now(), Draft::default(), "{broken}");
    }
    let drafts = Drafts::open(dir.path(), Duration::ZERO);
    drafts.keep(typed("Eggs"));
    assert!(drafts.written(Duration::from_secs(5)));
    assert_eq!(Drafts::open(dir.path(), Duration::ZERO).now(), typed("Eggs"));
}

/// As many lines as fit the Shelf, all with the same number.
fn version(n: usize) -> Draft {
    typed(&format!("version {n:06}\n").repeat(4000))
}

/// The program that the next test ends by force: it writes one version after
/// the other. It ends by itself too, whatever becomes of that test: after half
/// a minute, or as soon as its folder is gone.
#[test]
#[ignore = "started by ended_by_force_in_the_middle…"]
fn writes_until_its_ended() {
    let Some(dir) = std::env::var_os("ITHMO_TEST_DRAFTS") else { return };
    let (dir, began) = (Path::new(&dir), std::time::Instant::now());
    let drafts = Drafts::open(dir, Duration::ZERO);
    for n in 0.. {
        if !dir.exists() || began.elapsed() > Duration::from_secs(30) {
            return;
        }
        drafts.keep(version(n));
        assert!(drafts.written(Duration::from_secs(10)) || !dir.exists(), "it couldn’t be written");
    }
}

/// A program this test has started. It's ended with whatever is going on here,
/// also when something in between panics: none is ever left running.
struct Started(std::process::Child);

impl Started {
    fn end(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Drop for Started {
    fn drop(&mut self) {
        self.end();
    }
}

/// Ends the writer by force after so many milliseconds, and looks at what's
/// there. True: it was in the middle of writing.
fn ended_after(ms: u64) -> bool {
    let halves = |dir: &Path| {
        let all = std::fs::read_dir(dir).unwrap().flatten();
        all.filter(|e| e.file_name().to_string_lossy().contains(".tmp-")).count()
    };
    let dir = tempfile::tempdir().unwrap();
    let mut it = Started(
        std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "writes_until_its_ended", "--ignored"])
            .env("ITHMO_TEST_DRAFTS", dir.path())
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap(),
    );
    let until = std::time::Instant::now() + Duration::from_secs(10);
    while !Drafts::file(dir.path()).exists() {
        assert!(std::time::Instant::now() < until, "nothing was written");
        std::thread::sleep(Duration::from_millis(5));
    }
    std::thread::sleep(Duration::from_millis(ms));
    it.end();
    let was_writing = halves(dir.path()) > 0;
    let there = Drafts::open(dir.path(), Duration::ZERO).now().note;
    let n: usize = there.get(8..14).and_then(|n| n.parse().ok()).expect("no version at all");
    assert!(there == version(n).note, "half of one: {} letters", there.len());
    assert_eq!(halves(dir.path()), 0, "what it was writing is still lying there");
    was_writing
}

/// A program really killed, wherever it is in its writing: 24 times, three
/// beside each other.
#[test]
fn ended_by_force_in_the_middle_of_writing_it_is_the_old_text_or_the_new_one() {
    let in_the_middle: usize = std::thread::scope(|all| {
        let threads: Vec<_> =
            (0..3).map(|t| all.spawn(move || (0..8).filter(|i| ended_after(10 + 7 * (3 * i + t))).count())).collect();
        threads.into_iter().map(|t| t.join().unwrap()).sum()
    });
    eprintln!("{in_the_middle} of 24 were ended in the middle of writing");
    assert!(in_the_middle > 0, "none was ended in the middle of writing: this says nothing");
}
