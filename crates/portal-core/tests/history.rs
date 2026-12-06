//! History (Mission 07 §4.4.2): every delivered transfer, sent and received,
//! newest first, kept on this computer only (at most 200, paths and names,
//! never contents). Send again goes to the same computer only while every
//! item is still where it was; a received entry can be shown while its files
//! are still there. Loopback between two cores in one process, plus the
//! store's own rules.

mod common;

use std::path::Path;
use std::time::Duration;

use common::{TestNode, Transfers, pair, start, start_in};
use portal_core::events::{Direction, Snapshot, TransferPhase};
use portal_core::history::{Entry, History, Item, MAX_ENTRIES};

fn phase(s: &Snapshot) -> Option<TransferPhase> {
    s.transfer().map(|t| t.phase)
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

async fn deliver(mac: &mut TestNode, pc: &mut TestNode, paths: Vec<std::path::PathBuf>) {
    mac.core.send(&pc.id().await, paths).await.unwrap();
    pc.wait_for("offer", |s| phase(s) == Some(TransferPhase::Offered)).await;
    pc.accept(false).await;
    let done = |s: &Snapshot| phase(s) == Some(TransferPhase::Done);
    mac.wait_for_within(Duration::from_secs(30), "sent", done).await;
    pc.wait_for_within(Duration::from_secs(30), "received", done).await;
}

#[tokio::test]
async fn both_sides_keep_an_entry_newest_first_and_send_again_works() {
    let mut mac = start("MacBook Pro", |_| {}).await;
    let mut pc = start("Desk PC", |_| {}).await;
    pair(&mut mac, &mut pc).await;
    let a = mac.dir.path().join("out/plan.pdf");
    let b = mac.dir.path().join("out/Site photos/one.jpg");
    write(&a, "plan");
    write(&b, "photo");
    deliver(&mut mac, &mut pc, vec![a.clone(), b.parent().unwrap().to_path_buf()]).await;

    let sent = mac.wait_for("history here", |s| !s.history.is_empty()).await.history;
    let got = pc.wait_for("history there", |s| !s.history.is_empty()).await.history;
    assert_eq!(sent.len(), 1);
    let (s0, g0) = (&sent[0], &got[0]);
    assert_eq!((s0.direction, g0.direction), (Direction::Out, Direction::In));
    assert_eq!(s0.peer_name, "Desk PC");
    assert_eq!(g0.peer_name, "MacBook Pro");
    assert_eq!(
        s0.items.iter().map(|i| (i.name.as_str(), i.folder)).collect::<Vec<_>>(),
        [("plan.pdf", false), ("Site photos", true)]
    );
    assert_eq!((s0.files, s0.bytes), (2, 9));
    assert!(s0.available && s0.can_send_again, "everything is still where it was");
    assert!(g0.available && g0.reveal.as_deref().is_some_and(|p| p.ends_with("plan.pdf")), "{:?}", g0.reveal);

    // Send again: the same items, to the same computer
    let id = s0.id.clone();
    mac.core.dismiss(mac.tid_where("done", |t| t.phase == TransferPhase::Done).await).await;
    pc.core.dismiss(pc.tid_where("done", |t| t.phase == TransferPhase::Done).await).await;
    mac.core.history_send_again(&id).await.unwrap();
    pc.wait_for("offered again", |s| phase(s) == Some(TransferPhase::Offered)).await;
    pc.accept(false).await;
    let done = |s: &Snapshot| phase(s) == Some(TransferPhase::Done);
    mac.wait_for_within(Duration::from_secs(30), "sent again", done).await;
    let s = mac.wait_for("two entries", |s| s.history.len() == 2).await;
    assert!(s.history[0].at_ms >= s.history[1].at_ms, "newest first");
    assert_eq!(s.history_count, 2);
}

#[tokio::test]
async fn moved_or_deleted_items_cannot_be_sent_again() {
    let mut mac = start("MacBook Pro", |_| {}).await;
    let mut pc = start("Desk PC", |_| {}).await;
    pair(&mut mac, &mut pc).await;
    let a = mac.dir.path().join("out/notes.txt");
    write(&a, "notes");
    deliver(&mut mac, &mut pc, vec![a.clone()]).await;
    let id = mac.wait_for("history", |s| !s.history.is_empty()).await.history[0].id.clone();

    std::fs::rename(&a, a.with_file_name("moved.txt")).unwrap();
    // Received copies deleted on the other side
    let saved = pc.received().join("notes.txt");
    std::fs::remove_file(&saved).unwrap();

    let s = mac.wait_for("no longer available", |s| s.history.first().is_some_and(|e| !e.available)).await;
    assert!(!s.history[0].can_send_again);
    let err = mac.core.history_send_again(&id).await.unwrap_err();
    assert_eq!(err, "Moved or deleted");
    let s = pc.wait_for("gone there too", |s| s.history.first().is_some_and(|e| !e.available)).await;
    assert_eq!(s.history[0].reveal, None);
}

#[tokio::test]
async fn history_survives_a_restart_and_clear_empties_it() {
    let mut mac = start("MacBook Pro", |_| {}).await;
    let mut pc = start("Desk PC", |_| {}).await;
    pair(&mut mac, &mut pc).await;
    let a = mac.dir.path().join("out/a.txt");
    write(&a, "a");
    deliver(&mut mac, &mut pc, vec![a]).await;
    mac.wait_for("history", |s| !s.history.is_empty()).await;

    let (name, port) = (mac.name.clone(), mac.port);
    mac.core.shutdown().await;
    let TestNode { dir, .. } = mac;
    // Nothing but names and paths on disk
    let saved = std::fs::read_to_string(dir.path().join("history.json")).unwrap();
    assert!(saved.contains("a.txt") && !saved.contains("\"a\"\n"), "{saved}");
    let mut mac = start_in(&name, dir, |c| c.port = port).await;
    mac.wait_for("kept through a restart", |s| s.history.len() == 1).await;

    mac.core.clear_history().await;
    let s = mac.wait_for("cleared", |s| s.history.is_empty()).await;
    assert_eq!(s.history_count, 0);
}

#[test]
fn at_most_200_entries_newest_first() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = History::open(dir.path());
    for n in 0..(MAX_ENTRIES as u64 + 25) {
        h.add(Entry {
            id: n,
            at_ms: 1_000 + n,
            direction: Direction::Out,
            peer: portal_core::model::DeviceId::random(),
            peer_name: "Desk PC".into(),
            items: vec![Item { name: format!("{n}.txt"), folder: false, path: dir.path().join(format!("{n}.txt")) }],
            files: 1,
            bytes: 1,
        })
        .unwrap();
    }
    assert_eq!(h.entries().len(), MAX_ENTRIES);
    assert_eq!(h.entries()[0].id, MAX_ENTRIES as u64 + 24, "newest first");
    let again = History::open(dir.path());
    assert_eq!(again.entries().len(), MAX_ENTRIES, "saved");
    // An unreadable file is an empty history, not a failure
    std::fs::write(dir.path().join("history.json"), b"{not json").unwrap();
    assert!(History::open(dir.path()).entries().is_empty());
}

/// Mission 08 §6.1: Copy on a delivery (its Received moment, or History)
/// puts the received files on the clipboard as files, to paste in Finder,
/// File Explorer or an app.
#[tokio::test]
async fn copy_puts_received_files_on_the_clipboard() {
    use portal_core::clip::{MemoryClipboard, Read};
    let clip = std::sync::Arc::new(MemoryClipboard::default());
    let c2 = clip.clone();
    let mut mac = common::start("MacBook Pro", |_| {}).await;
    let mut pc = common::start("Desk PC", move |c| c.clipboard = c2).await;
    common::pair(&mut mac, &mut pc).await;
    let src = mac.dir.path().join("out/report.pdf");
    std::fs::create_dir_all(src.parent().unwrap()).unwrap();
    std::fs::write(&src, b"%PDF").unwrap();
    mac.core.send(&pc.id().await, vec![src]).await.unwrap();
    pc.wait_for("offer", |s| s.transfers.iter().any(|t| t.phase == portal_core::events::TransferPhase::Offered)).await;
    pc.accept(false).await;
    let s = pc.wait_for("received", |s| s.history_count == 1).await;
    let id = s.history[0].id.clone();
    pc.core.copy_received(&id).await.unwrap();
    assert_eq!(clip.current(), Read::Files(vec![pc.received().join("report.pdf")]));
    assert!(pc.core.copy_received("ffffffffffffffff").await.is_err(), "an unknown delivery says so");
}

/// The owner's History fix: a row's ✕ takes one entry off the list and its
/// files stay where they are; Clear all takes the rest, and Undo (a few
/// seconds after) brings them back; after that, nothing to undo.
#[tokio::test]
async fn removing_an_entry_keeps_its_files_and_clear_all_can_be_undone() {
    let mut mac = start("MacBook Pro", |_| {}).await;
    let mut pc = start("Desk PC", |_| {}).await;
    pair(&mut mac, &mut pc).await;
    let a = mac.dir.path().join("out/a.txt");
    let b = mac.dir.path().join("out/b.txt");
    write(&a, "a");
    write(&b, "b");
    deliver(&mut mac, &mut pc, vec![a.clone()]).await;
    deliver(&mut mac, &mut pc, vec![b.clone()]).await;
    let s = mac.wait_for("two entries", |s| s.history.len() == 2).await;
    let first = s.history.iter().find(|e| e.items[0].name == "a.txt").unwrap().id.clone();

    mac.core.history_remove(Some(vec![first])).await;
    let s = mac.wait_for("one removed", |s| s.history.len() == 1).await;
    assert_eq!(s.history[0].items[0].name, "b.txt");
    assert!(a.exists() && b.exists(), "the files stay where they are");

    mac.core.history_remove(None).await;
    mac.wait_for("cleared", |s| s.history.is_empty()).await;
    mac.core.history_undo().await.expect("undo right after");
    let s = mac.wait_for("back", |s| s.history.len() == 1).await;
    assert_eq!(s.history[0].items[0].name, "b.txt");
    assert!(mac.core.history_undo().await.is_err(), "nothing left to undo");

    // Kept on disk: the removal and the undo survive a restart
    let (name, port) = (mac.name.clone(), mac.port);
    mac.core.shutdown().await;
    let TestNode { dir, .. } = mac;
    let mut mac = start_in(&name, dir, |c| c.port = port).await;
    mac.wait_for("still one after a restart", |s| s.history.len() == 1).await;
}
