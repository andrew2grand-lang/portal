//! History (Mission 07 §4.4.2): every delivered transfer, sent and received,
//! newest first, kept on this computer only (at most 200, paths and names,
//! never contents). Send again goes to the same computer only while every
//! item is still where it was; a received entry can be shown while its files
//! are still there. Loopback between two cores in one process, plus the
//! store's own rules.

mod common;

use std::path::{Path, PathBuf};
use std::time::Duration;

use common::{TestNode, Transfers, pair, start, start_in};
use portal_core::events::{Direction, Snapshot, TransferPhase};
use portal_core::history::{Entry, History, Item, MAX_ENTRIES};
use portal_core::ids::HistoryId;

fn phase(s: &Snapshot) -> Option<TransferPhase> {
    s.transfer().map(|t| t.phase)
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// What's on the drive, once so many entries are: they're saved beside
/// everything else, a moment after the window shows them.
async fn saved(data_dir: &Path, entries: usize) -> History {
    for _ in 0..200 {
        let kept = History::open(data_dir);
        if kept.entries().len() == entries {
            return kept;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("not saved after 5 s");
}

async fn deliver(mac: &mut TestNode, pc: &mut TestNode, paths: Vec<PathBuf>) {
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
    let id = s0.id;
    mac.core.dismiss(mac.tid_where("done", |t| t.phase == TransferPhase::Done).await).await;
    pc.core.dismiss(pc.tid_where("done", |t| t.phase == TransferPhase::Done).await).await;
    mac.core.history_send_again(id).await.unwrap();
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
    let id = mac.wait_for("history", |s| !s.history.is_empty()).await.history[0].id;

    std::fs::rename(&a, a.with_file_name("moved.txt")).unwrap();
    // Received copies deleted on the other side
    let saved = pc.received().join("notes.txt");
    std::fs::remove_file(&saved).unwrap();

    let s = mac.wait_for("no longer available", |s| s.history.first().is_some_and(|e| !e.available)).await;
    assert!(!s.history[0].can_send_again);
    let err = mac.core.history_send_again(id).await.unwrap_err();
    assert_eq!(err, "That was moved or deleted.");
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
            id: HistoryId::from_number(n),
            at_ms: 1_000 + n,
            direction: Direction::Out,
            peer: portal_core::model::DeviceId::random(),
            peer_name: "Desk PC".into(),
            items: vec![Item { name: format!("{n}.txt"), folder: false, path: dir.path().join(format!("{n}.txt")) }],
            files: 1,
            bytes: 1,
            missed: 0,
        })
        .unwrap();
    }
    assert_eq!(h.entries().len(), MAX_ENTRIES);
    assert_eq!(h.entries()[0].id, HistoryId::from_number(MAX_ENTRIES as u64 + 24), "newest first");
    let again = History::open(dir.path());
    assert_eq!(again.entries().len(), MAX_ENTRIES, "saved");
    // An unreadable file is an empty history, not a failure
    std::fs::write(dir.path().join("history.json"), b"{not json").unwrap();
    assert!(History::open(dir.path()).entries().is_empty());
}

/// A name that had to change here, and one a Mac wrote its own way (é as e
/// and an accent): the entry still knows where the file is, so Show works.
#[tokio::test]
async fn an_entry_knows_where_a_renamed_file_is() {
    let mut mac = start("MacBook Pro", |_| {}).await;
    let mut pc = start("Desk PC", |c| c.name_rules = Some(portal_core::fsafe::Target::Windows)).await;
    pair(&mut mac, &mut pc).await;
    let mut names = vec!["Cafe\u{301} menu.txt", "plain.txt", "taken.txt"];
    if cfg!(unix) {
        names.extend(["what? when?.txt", "aux.txt", "Photos: 2026/a.txt"]);
    }
    let paths: Vec<PathBuf> = names.iter().map(|n| mac.dir.path().join("out").join(n)).collect();
    for p in &paths {
        write(p, "x");
    }
    write(&pc.received().join("taken.txt"), "somebody else's");
    // (a folder goes as itself, not as the file in it)
    let sent = paths.iter().map(|p| if p.ends_with("a.txt") { p.parent().unwrap().into() } else { p.clone() });
    deliver(&mut mac, &mut pc, sent.collect()).await;
    pc.wait_for("in History", |s| s.history_count == 1).await;

    let kept = saved(pc.dir.path(), 1).await;
    let items = &kept.entries()[0].items;
    assert_eq!(items.len(), names.len());
    for i in items {
        assert!(i.path.exists(), "{}: {}", i.name, i.path.display());
    }
    let taken = items.iter().find(|i| i.name == "taken.txt").unwrap();
    assert!(taken.path.ends_with("taken (2).txt"), "ours, not the one that was there");
}

/// Two files of one name from different folders, and a folder with nothing in
/// it: each item's own place is known, so the send can be made again. (They're
/// listed as they were sent, smallest first: Mission 11 §3.4.)
#[tokio::test]
async fn items_that_share_a_name_can_be_sent_again() {
    let mut mac = start("MacBook Pro", |_| {}).await;
    let mut pc = start("Desk PC", |_| {}).await;
    pair(&mut mac, &mut pc).await;
    let at = |p: &str| mac.dir.path().join("out").join(p);
    let sizes = [("may/report.txt", 40), ("june/report.txt", 30), ("may/Trip/deep/a.txt", 20), ("june/Trip/b.txt", 10)];
    for (p, size) in sizes {
        write(&at(p), &"x".repeat(size));
    }
    std::fs::create_dir_all(at("empty")).unwrap();
    let paths = ["empty", "june/Trip", "may/Trip", "june/report.txt", "may/report.txt"].map(at);
    deliver(&mut mac, &mut pc, paths.iter().rev().cloned().collect()).await;
    let entry = mac.wait_for("in History", |s| s.history_count == 1).await.history[0].clone();

    let kept = saved(mac.dir.path(), 1).await;
    let from: Vec<PathBuf> = kept.entries()[0].items.iter().map(|i| i.path.clone()).collect();
    assert_eq!(from, paths);
    assert!(entry.can_send_again);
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
    let first = s.history.iter().find(|e| e.items[0].name == "a.txt").unwrap().id;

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
