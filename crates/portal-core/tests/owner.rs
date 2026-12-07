//! Your computer or someone else's (the owner's round after the success
//! screen): people pair other people's computers too. A computer that's
//! yours gets files, the clipboard and the Shelf; someone else's gets files
//! and only what you send by hand. Until the question is answered a
//! computer counts as someone else's. Private Shelf items go only to your
//! own computers, whatever else is set. Cores in one process over loopback,
//! with in-memory clipboards.

mod common;

use std::sync::Arc;
use std::time::Duration;

use common::{TestNode, start};
use portal_core::clip::{Contents, MemoryClipboard, Read};
use portal_core::events::Snapshot;
use portal_core::model::DeviceId;

fn text(s: &str) -> Contents {
    Contents { text: Some(s.into()), ..Default::default() }
}

fn has(s: &Snapshot, text: &str) -> bool {
    s.shelf.iter().any(|i| i.preview.as_deref() == Some(text))
}

fn private_count(s: &Snapshot) -> usize {
    s.shelf.iter().filter(|i| i.private).count()
}

/// Stays false for `for_` (nothing arrives that shouldn't).
async fn never(node: &TestNode, what: &str, for_: Duration, pred: impl Fn(&Snapshot) -> bool) {
    let until = tokio::time::Instant::now() + for_;
    while tokio::time::Instant::now() < until {
        let s = node.core.snapshot().await.unwrap();
        assert!(!pred(&s), "{}: {what}", node.name);
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

fn holds(clip: &MemoryClipboard, s: &str) -> bool {
    matches!(clip.current(), Read::Contents { contents, .. } if contents.text.as_deref() == Some(s))
}

async fn arrives(clip: &MemoryClipboard, s: &str) {
    for _ in 0..100 {
        if holds(clip, s) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("{s:?} never arrived; the clipboard holds {:?}", clip.current());
}

/// Two computers paired, nothing answered yet, with in-memory clipboards.
async fn two() -> (TestNode, Arc<MemoryClipboard>, TestNode, Arc<MemoryClipboard>, DeviceId, DeviceId) {
    let (ca, cb) = (Arc::new(MemoryClipboard::default()), Arc::new(MemoryClipboard::default()));
    let (a_clip, b_clip) = (ca.clone(), cb.clone());
    let mut a = start("MacBook Pro", move |c| c.clipboard = a_clip).await;
    let mut b = start("Desk PC", move |c| c.clipboard = b_clip).await;
    let addr = a.addr();
    common::pair_via_keeping_defaults(&mut a, &mut b, &addr).await;
    let (ida, idb) = (a.id().await, b.id().await);
    (a, ca, b, cb, ida, idb)
}

async fn answer(node: &mut TestNode, other: &DeviceId, yours: bool) {
    node.core.set_yours(other, yours).await;
    node.wait_for("answered", |s| s.peers.iter().any(|p| &p.id == other && p.yours == Some(yours))).await;
}

#[tokio::test]
async fn nothing_but_files_until_both_say_its_theirs() {
    let (mut a, _, mut b, _, ida, idb) = two().await;
    a.core.shelf_add("", "wifi password", false).await.unwrap();
    never(&b, "the Shelf went to an unanswered computer", Duration::from_secs(2), |s| has(s, "wifi password")).await;

    answer(&mut a, &idb, true).await;
    never(&b, "shared before the other side said it's theirs", Duration::from_secs(1), |s| has(s, "wifi password"))
        .await;
    answer(&mut b, &ida, true).await;
    b.wait_for("shared once both say yours", |s| has(s, "wifi password")).await;
    // Yours: the clipboard question comes up
    let s = a.core.snapshot().await.unwrap();
    assert!(s.peers.iter().any(|p| p.id == idb && p.clip.as_ref().is_some_and(|c| c.ask)), "asked about the clipboard");
}

#[tokio::test]
async fn someone_elses_computer_gets_no_shelf_and_no_automatic_clipboard() {
    let (mut a, a_clip, mut b, b_clip, ida, idb) = two().await;
    // B is yours to A? No: A says B is someone else's. B thinks A is its own.
    answer(&mut a, &idb, false).await;
    answer(&mut b, &ida, true).await;
    a.core.shelf_add("", "for my own computers", false).await.unwrap();
    a.core.shelf_add("", "secret", true).await.unwrap();
    // Its clipboard switch can't be turned on
    a.core.set_clip_sync(&idb, true).await;
    a_clip.copy(text("my copy"));
    never(&b, "the Shelf or a private item went to someone else's", Duration::from_secs(2), |s| {
        has(s, "for my own computers") || private_count(s) > 0
    })
    .await;
    assert!(!holds(&b_clip, "my copy"), "no automatic clipboard to someone else's");
    let s = a.core.snapshot().await.unwrap();
    let p = s.peers.iter().find(|p| p.id == idb).unwrap();
    assert!(p.clip.as_ref().is_some_and(|c| !c.mine && !c.ask), "its switch stays off");

    // By hand it goes
    a_clip.copy(text("sent by hand"));
    a.core.send_clipboard(Some(vec![idb.clone()])).await.unwrap();
    arrives(&b_clip, "sent by hand").await;
}

#[tokio::test]
async fn an_automatic_copy_from_someone_elses_computer_is_not_taken() {
    let (mut a, a_clip, mut b, b_clip, ida, idb) = two().await;
    // A thinks B is its own and sends its clipboard by itself; B says A is
    // someone else's, so B's clipboard isn't overwritten by A's copies
    answer(&mut a, &idb, true).await;
    answer(&mut b, &ida, false).await;
    a.core.set_clip_sync(&idb, true).await;
    a.wait_for("a sends by itself", |s| s.peers.iter().any(|p| p.id == idb && p.clip.as_ref().is_some_and(|c| c.mine)))
        .await;
    a_clip.copy(text("automatic"));
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert!(!holds(&b_clip, "automatic"), "B didn't take A's automatic copy");
    // Sent by hand it's taken
    a_clip.copy(text("by hand"));
    a.core.send_clipboard(Some(vec![idb.clone()])).await.unwrap();
    arrives(&b_clip, "by hand").await;
}

#[tokio::test]
async fn switching_to_someone_elses_takes_the_shelf_back() {
    let (mut a, _, mut b, _, ida, idb) = two().await;
    answer(&mut a, &idb, true).await;
    answer(&mut b, &ida, true).await;
    a.core.shelf_add("", "on both", false).await.unwrap();
    a.core.shelf_add("", "hidden", true).await.unwrap();
    b.wait_for("shared", |s| has(s, "on both") && private_count(s) == 1).await;

    answer(&mut a, &idb, false).await;
    b.wait_for("taken back from B", |s| !has(s, "on both") && private_count(s) == 0).await;
    let s = a.core.snapshot().await.unwrap();
    assert!(has(&s, "on both"), "A keeps its own");
}
