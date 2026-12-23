//! The shared clipboard between two paired cores (Mission 03 §4), with an
//! in-memory clipboard on each side so tests never touch the real one.

mod common;

use common::Transfers;

use std::sync::Arc;
use std::time::Duration;

use common::{TestNode, pair, start};
use portal_core::clip::{self, Contents, MemoryClipboard, Read};
use portal_core::events::{Event, NoticeKind, TransferPhase};
use portal_core::node::SettingsPatch;

async fn pair_up() -> (TestNode, Arc<MemoryClipboard>, TestNode, Arc<MemoryClipboard>) {
    let (mac_clip, pc_clip) = (Arc::new(MemoryClipboard::default()), Arc::new(MemoryClipboard::default()));
    let (a, b) = (mac_clip.clone(), pc_clip.clone());
    let mut mac = start("MacBook Pro", move |c| c.clipboard = a).await;
    let mut pc = start("Desk PC", move |c| c.clipboard = b).await;
    pair(&mut mac, &mut pc).await;
    (mac, mac_clip, pc, pc_clip)
}

/// This computer sends its copies to `other` (its own switch, Mission 08 §2.6).
async fn send_mine(node: &mut TestNode, other: &portal_core::model::DeviceId, on: bool) {
    node.core.set_clip_sync(other, on).await;
    node.wait_for("my switch", |s| {
        s.peers.iter().any(|p| &p.id == other && p.clip.as_ref().is_some_and(|c| c.mine == on))
    })
    .await;
}

fn text(s: &str) -> Contents {
    Contents { text: Some(s.into()), ..Default::default() }
}

/// What arrived from other computers (Recent holds this computer's own
/// copies too, the owner's round)
fn received(s: &portal_core::events::Snapshot) -> usize {
    s.clips.iter().filter(|c| c.from_id.as_ref() != Some(&s.me.id)).count()
}

/// Waits (up to 5 s) for the clipboard to hold something matching `pred`.
async fn arrives(clip: &MemoryClipboard, pred: impl Fn(&Read) -> bool) -> Read {
    for _ in 0..100 {
        let now = clip.current();
        if pred(&now) {
            return now;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("never arrived; clipboard holds {:?}", clip.current());
}

fn holds(c: &Contents) -> impl Fn(&Read) -> bool + '_ {
    move |r| matches!(r, Read::Contents { contents, .. } if contents == c)
}

#[tokio::test]
async fn text_sent_from_one_computer_is_ready_to_paste_on_the_other() {
    let (mut mac, mac_clip, mut pc, pc_clip) = pair_up().await;
    mac_clip.copy(text("meeting notes"));

    let said = mac.core.send_clipboard(None).await.unwrap().said;
    // Both test computers run this OS, so the paste key is this OS's.
    let paste = if cfg!(windows) { "Ctrl+V" } else { "⌘V" };
    assert_eq!(said, format!("Sent to Desk PC (text, 13 bytes). Paste it there with {paste}."));
    let got = arrives(&pc_clip, holds(&text("meeting notes"))).await;
    assert!(matches!(got, Read::Contents { ours: true, .. }), "marked as arrived, so it isn't sent back");

    // The history, a log that never quotes it, and (Mission 07 §4.6: ready
    // to paste is expected) no notification.
    let s = pc.wait_for("history", |s| !s.clips.is_empty()).await;
    assert_eq!(s.clips[0].from, "MacBook Pro");
    assert_eq!(s.clips[0].summary, "text, 13 bytes");
    let mut pc_logs = pc.drain_logs_keeping(|ev| matches!(ev, Event::Notice(_)));
    assert!(
        !pc_logs.1.iter().any(|ev| matches!(ev, Event::Notice(n) if n.kind == NoticeKind::Clipboard)),
        "no notice for a copy that arrived"
    );
    for logs in [mac.drain_logs(), std::mem::take(&mut pc_logs.0)] {
        assert!(logs.iter().any(|l| l.starts_with("clipboard") && l.contains("text, 13 bytes")), "{logs:#?}");
        assert!(!logs.iter().any(|l| l.contains("meeting")), "no contents in the log: {logs:#?}");
    }
}

#[tokio::test]
async fn rich_text_and_images_arrive_whole() {
    let (mac, mac_clip, _pc, pc_clip) = pair_up().await;
    let rich = Contents {
        text: Some("Budget".into()),
        rtf: Some(b"{\\rtf1 \\b Budget}".to_vec()),
        html: Some("<b>Budget</b>".into()),
        png: None,
    };
    mac_clip.copy(rich.clone());
    mac.core.send_clipboard(None).await.unwrap();
    arrives(&pc_clip, holds(&rich)).await;

    let png = portal_sys::clipboard::convert::png_from_rgba(64, 64, &vec![200; 64 * 64 * 4]).unwrap();
    let image = Contents { png: Some(png), ..Default::default() };
    mac_clip.copy(image.clone());
    mac.core.send_clipboard(None).await.unwrap();
    arrives(&pc_clip, holds(&image)).await;
}

#[tokio::test]
async fn an_empty_clipboard_says_what_to_do() {
    let (mac, _mac_clip, _pc, _pc_clip) = pair_up().await;
    assert_eq!(mac.core.send_clipboard(None).await.unwrap_err(), "The clipboard is empty. Copy something first.");
}

/// Mission 04 §4.2: files copied in Finder or Explorer are offered as a
/// transfer ("2 files on the clipboard · Send them to Desk PC"); nothing is
/// sent until that's pressed.
#[tokio::test]
async fn files_on_the_clipboard_are_offered_to_send() {
    let (mac, mac_clip, pc, _pc_clip) = pair_up().await;
    let (a, b) = (mac.dir.path().join("a.txt"), mac.dir.path().join("b.txt"));
    mac_clip.copy_files(vec![a.clone(), b.clone()]);
    let sent = mac.core.send_clipboard(None).await.unwrap();
    assert_eq!(sent.said, "2 files on the clipboard");
    assert_eq!(sent.files, vec![a, b]);
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(pc.core.snapshot().await.unwrap().transfers.is_empty(), "nothing sent yet");
}

/// What a password manager copies never leaves the computer, and the
/// window says so in the brief's words (no "we detected"; no Send anyway).
#[tokio::test]
async fn private_content_is_never_sent() {
    let (mut mac, mac_clip, _pc, pc_clip) = pair_up().await;
    mac_clip.copy_private();
    let err = mac.core.send_clipboard(None).await.unwrap_err();
    assert_eq!(
        err,
        "The app you copied this from marked it as private, so it wasn’t sent. To send it anyway, paste it into the Shelf’s text box."
    );
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(pc_clip.current(), Read::Empty);
    let logs = mac.drain_logs();
    assert!(
        logs.iter().any(|l| l.contains("marked it as private") && l.contains("org.nspasteboard.ConcealedType")),
        "{logs:#?}"
    );
}

/// Mission 04 §4.3: Details names what marked it, in plain words, with the
/// marker's name as the detail; a browser's private window says so.
#[tokio::test]
async fn details_says_who_marked_a_copy_private() {
    let (mut mac, mac_clip, _pc, _pc_clip) = pair_up().await;
    let cases = [
        (
            "ExcludeClipboardContentFromMonitorProcessing",
            Some("firefox.exe"),
            "Firefox marked this copy as private (for example a password), so it wasn’t sent",
        ),
        (
            "CanUploadToCloudClipboard = 0",
            Some("msedge.exe"),
            "Edge marked this copy as private (for example a password), so it wasn’t sent",
        ),
        (
            "org.nspasteboard.ConcealedType",
            Some("com.agilebits.onepassword7"),
            "1Password marked this copy as private (for example a password), so it wasn’t sent",
        ),
        (
            "Clipboard Viewer Ignore",
            None,
            "The app you copied this from marked it as private (for example a password), so it wasn’t sent",
        ),
    ];
    for (marker, source, words) in cases {
        mac_clip.copy_private_from(marker, source);
        let _ = mac.core.send_clipboard(None).await.unwrap_err();
        let lines = mac.drain_lines();
        let line = lines.iter().find(|l| l.text.ends_with("so it wasn’t sent")).expect("a Details line");
        assert_eq!(line.text, words);
        assert!(line.detail.as_deref().is_some_and(|d| d.contains(marker)), "{:?}", line.detail);
    }
}

#[tokio::test]
async fn huge_text_and_big_images_go_as_a_file_instead() {
    let (mac, mac_clip, mut pc, pc_clip) = pair_up().await;
    mac_clip.copy(text(&"x".repeat(clip::TEXT_LIMIT + 10)));
    let said = mac.core.send_clipboard(None).await.unwrap().said;
    assert!(said.contains("as a file"), "{said}");
    let offer = pc.wait_for("an offer", |s| s.transfer().is_some_and(|t| t.phase == TransferPhase::Offered)).await;
    assert_eq!(offer.transfer().cloned().unwrap().items[0].name, "Clipboard text.txt");
    assert_eq!(pc_clip.current(), Read::Empty, "the clipboard itself is left alone");
}

/// Mission 08 §2.6 replaces the two-sided consent (decisions 155/180):
/// pairing is the trust. Each computer has one switch per paired computer,
/// "Send my copies to <device>"; it decides only what this computer sends,
/// and nothing waits for the other side.
#[tokio::test]
async fn each_computer_decides_only_what_it_sends() {
    let (mut mac, mac_clip, mut pc, pc_clip) = pair_up().await;
    let (idm, idp) = (mac.id().await, pc.id().await);
    mac_clip.copy(text("before"));
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert_eq!(pc_clip.current(), Read::Empty, "off by default: nothing syncs");

    // The Mac sends its copies to the PC: at once, nothing asked of the PC.
    send_mine(&mut mac, &idp, true).await;
    tokio::time::sleep(Duration::from_millis(800)).await;
    assert_eq!(pc_clip.current(), Read::Empty, "what was copied before isn't sent");
    mac_clip.copy(text("first copy"));
    arrives(&pc_clip, holds(&text("first copy"))).await;
    let s = pc.core.snapshot().await.unwrap();
    assert!(!s.peers.iter().any(|p| p.clip.as_ref().is_some_and(|c| c.mine)), "the PC's own switch is untouched");

    // The PC's copies don't go to the Mac until the PC's own switch is on.
    pc_clip.copy(text("from the PC"));
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert!(!matches!(mac_clip.current(), Read::Contents { contents, .. } if contents == text("from the PC")));
    send_mine(&mut pc, &idm, true).await;
    tokio::time::sleep(Duration::from_millis(600)).await;
    pc_clip.copy(text("reply from the PC"));
    arrives(&mac_clip, holds(&text("reply from the PC"))).await;

    // No echo, private copies stay.
    tokio::time::sleep(Duration::from_millis(1500)).await;
    let s = pc.core.snapshot().await.unwrap();
    assert_eq!(received(&s), 1, "the PC received one item, nothing came back");
    mac_clip.copy_private();
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert!(matches!(pc_clip.current(), Read::Contents { contents, .. } if contents == text("reply from the PC")));

    // Off on the PC changes only what the PC sends.
    send_mine(&mut pc, &idm, false).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    let s = mac.core.snapshot().await.unwrap();
    assert!(
        s.peers.iter().any(|p| p.id == idp && p.clip.as_ref().is_some_and(|c| c.mine)),
        "the Mac's switch stays on"
    );
    mac_clip.copy(text("after"));
    arrives(&pc_clip, holds(&text("after"))).await;
    let logs = [mac.drain_logs(), pc.drain_logs()].concat();
    let dance: Vec<_> = logs.iter().filter(|l| l.contains("agree") || l.contains("asks to sync")).collect();
    assert!(dance.is_empty(), "no consent dance: {dance:#?}");
}

/// Stands in for the paired Mac (after stopping the real one) on a raw link.
async fn fake_mac(
    mac: TestNode,
    pc: &mut TestNode,
) -> (portal_core::net::link::Link, tokio::sync::mpsc::Receiver<portal_core::net::link::LinkEvent>) {
    let identity = portal_core::identity::Identity::load_or_create(mac.dir.path()).unwrap();
    mac.core.shutdown().await;
    let tcp = portal_core::net::dial::dial(pc.addr().parse().unwrap(), None, Duration::from_secs(3)).await.unwrap();
    let tls = portal_core::net::link::connect_tls(tcp, portal_core::tls::client_config(&identity, None).unwrap())
        .await
        .unwrap();
    let hello = portal_core::proto::Hello {
        proto: portal_core::proto::PROTOCOL_VERSION,
        id: identity.device_id.clone(),
        name: "MacBook Pro".into(),
        os: portal_core::model::Os::Macos,
        role: portal_core::model::Role::Both,
        app: "test".into(),
        port: 1,
        can: vec![],
    };
    let (tx, rx) = tokio::sync::mpsc::channel(64);
    let link = portal_core::net::link::handshake(tls, true, hello, tx).await.unwrap();
    pc.wait_for("the paired Mac is back", common::paired_online).await;
    (link, rx)
}

/// Receiving needs no switch: a paired computer that sends copies is one
/// you paired. Pause here still stops them for a while.
#[tokio::test]
async fn automatic_copies_from_a_paired_computer_are_taken() {
    let (mac, _mac_clip, mut pc, pc_clip) = pair_up().await;
    let (link, _rx) = fake_mac(mac, &mut pc).await;
    for m in clip::parts(1, &text("pushed"), true) {
        link.send(m).await.unwrap();
    }
    arrives(&pc_clip, holds(&text("pushed"))).await;
    pc.core.pause_clip_sync(Some(Duration::from_secs(3600))).await;
    pc.wait_for("paused", |s| s.me.clipboard_paused.is_some()).await;
    for m in clip::parts(2, &text("while paused"), true) {
        link.send(m).await.unwrap();
    }
    tokio::time::sleep(Duration::from_millis(800)).await;
    assert!(matches!(pc_clip.current(), Read::Contents { contents, .. } if contents == text("pushed")));
}

/// Right after pairing: one question, "Send your copies to <device>?" (Yes
/// / Not now), asked once. Pairings made before this version aren't asked.
#[tokio::test]
async fn a_new_pairing_asks_once_whether_to_send_copies() {
    let (mut mac, _mac_clip, mut pc, _pc_clip) = pair_up().await;
    let idp = pc.id().await;
    let s = mac.wait_for("asked", |s| s.peers.iter().any(|p| p.clip.as_ref().is_some_and(|c| c.ask))).await;
    assert!(s.peers.iter().any(|p| p.id == idp && p.clip.as_ref().is_some_and(|c| !c.mine)), "off until Yes");
    // Yes
    send_mine(&mut mac, &idp, true).await;
    mac.wait_for("answered", |s| s.peers.iter().all(|p| p.clip.as_ref().is_none_or(|c| !c.ask))).await;
    // Not now
    let idm = mac.id().await;
    pc.core.clip_not_now(&idm).await;
    let s = pc.wait_for("answered", |s| s.peers.iter().all(|p| p.clip.as_ref().is_none_or(|c| !c.ask))).await;
    assert!(s.peers.iter().all(|p| p.clip.as_ref().is_none_or(|c| !c.mine)));
}

#[tokio::test]
async fn sending_to_a_computer_that_is_away_says_so() {
    let (mac, mac_clip, pc, _pc_clip) = pair_up().await;
    pc.core.shutdown().await;
    mac_clip.copy(text("hello"));
    let mut tries = 0;
    let err = loop {
        match mac.core.send_clipboard(None).await {
            Err(e) => break e,
            Ok(_) if tries < 50 => tries += 1,
            Ok(_) => panic!("sent to a computer that's off"),
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    };
    assert_eq!(err, "Desk PC isn’t connected right now.");
}

#[tokio::test]
async fn recent_keeps_the_last_seven_and_can_be_cleared_or_copied_again() {
    let (mac, mac_clip, mut pc, pc_clip) = pair_up().await;
    for i in 0..12 {
        mac_clip.copy(text(&format!("item {i}")));
        mac.core.send_clipboard(None).await.unwrap();
        arrives(&pc_clip, holds(&text(&format!("item {i}")))).await;
    }
    assert_eq!(clip::HISTORY, 7, "the owner's round: the last 7");
    let s = pc.wait_for("seven kept", |s| s.clips.len() == clip::HISTORY && s.clips[0].preview == "“item 11”").await;
    assert_eq!(s.clips.last().unwrap().preview, "“item 5”", "newest first, oldest dropped");

    pc_clip.copy(text("something else"));
    pc.core.copy_clip(s.clips[2].id).await.unwrap();
    arrives(&pc_clip, holds(&text("item 9"))).await;

    pc.core.clear_clips().await;
    pc.wait_for("cleared", |s| s.clips.is_empty()).await;
}

/// Mission 04 §1.6: Copy technical log puts the log on this computer's
/// clipboard only; automatic sync doesn't carry it to the other computer.
#[tokio::test]
async fn the_technical_log_copied_here_stays_here() {
    let (mut mac, mac_clip, mut pc, pc_clip) = pair_up().await;
    sync_both(&mut mac, &mut pc).await;

    mac.core.copy_text("Ithmo technical log".into()).await.unwrap();
    assert!(holds(&text("Ithmo technical log"))(&mac_clip.current()));
    tokio::time::sleep(Duration::from_millis(2000)).await;
    assert_eq!(pc_clip.current(), Read::Empty, "the log isn't synced");

    // Sync itself still works afterwards
    mac_clip.copy(text("a real copy"));
    arrives(&pc_clip, holds(&text("a real copy"))).await;
}

/// Mission 04 §4.1: text typed (or pasted) into the Shelf's box goes like a
/// copy: on the other computer's Shelf, and its clipboard as its setting
/// says. What's copied here stays as it is. This is also the deliberate way
/// to send something an app marked as private.
#[tokio::test]
async fn text_typed_on_the_shelf_arrives_like_a_copy() {
    let (mac, mac_clip, mut pc, pc_clip) = pair_up().await;
    mac_clip.copy_private();
    let typed = "typed by hand ✓ 日本語 🙂";
    let said = mac.core.send_text(None, typed.into(), false).await.unwrap();
    assert!(said.starts_with("Sent to Desk PC"), "{said}");
    arrives(&pc_clip, holds(&text(typed))).await;
    pc.wait_for("on the shelf", |s| s.clips.first().is_some_and(|c| c.preview.contains("typed by hand"))).await;
    assert!(matches!(mac_clip.current(), Read::Private { .. }), "this computer's clipboard is untouched");
    assert_eq!(mac.core.send_text(None, "  \n ".into(), false).await.unwrap_err(), "Type something to send first.");
}

/// Review 04 (privacy): text sent as private arrives marked the way password
/// managers mark theirs, shows no preview on the Shelf, and keeps the mark
/// when copied again from there
#[tokio::test]
async fn text_sent_as_private_arrives_marked_and_without_a_preview() {
    let (mut mac, _mac_clip, mut pc, pc_clip) = pair_up().await;
    let secret = "hunter2 is the password";
    let said = mac.core.send_text(None, secret.into(), true).await.unwrap();
    assert!(said.contains("private"), "{said}");
    arrives(&pc_clip, |r| matches!(r, Read::Private { .. })).await;
    // Ready to paste, and never in Recent (the owner's round: no private copies there)
    tokio::time::sleep(Duration::from_millis(800)).await;
    let s = pc.core.snapshot().await.unwrap();
    assert!(s.clips.iter().all(|c| !c.private && !c.preview.contains("hunter2")), "{:?}", s.clips);
    for logs in [mac.drain_logs(), pc.drain_logs()] {
        assert!(!logs.iter().any(|l| l.contains("hunter2")), "{logs:#?}");
    }
}

/// Review 04 (privacy): one item can be taken off the Shelf, and removing a
/// device clears what it sent
#[tokio::test]
async fn one_item_can_be_removed_and_removing_a_device_clears_what_it_sent() {
    let (mac, mac_clip, mut pc, pc_clip) = pair_up().await;
    for t in ["one", "two"] {
        mac_clip.copy(text(t));
        mac.core.send_clipboard(None).await.unwrap();
        arrives(&pc_clip, holds(&text(t))).await;
    }
    let s = pc.wait_for("two", |s| s.clips.len() == 2).await;
    pc.core.remove_clip(s.clips[0].id).await;
    let s = pc.wait_for("one left", |s| s.clips.len() == 1).await;
    assert_eq!(s.clips[0].preview, "“one”");
    pc.core.remove_peer(&mac.id().await).await;
    pc.wait_for("cleared", |s| s.clips.is_empty()).await;
    // And the other way: removed there, so what it sent here goes too
    let (mut mac, mac_clip, mut pc, pc_clip) = pair_up().await;
    mac_clip.copy(text("three"));
    mac.core.send_clipboard(None).await.unwrap();
    arrives(&pc_clip, holds(&text("three"))).await;
    pc.wait_for("one", |s| s.clips.len() == 1).await;
    mac.core.remove_peer(&pc.id().await).await;
    pc.wait_for("cleared after being removed", |s| s.clips.is_empty()).await;
    let _ = mac.drain_logs();
}

/// Mission 05 §1.9: a browser's copy button (or any app) can hold the
/// clipboard while the watcher reads. That copy must still sync once it can
/// be read, and a copy that can't be read at all is said, not dropped.
#[tokio::test]
async fn a_copy_held_by_another_app_for_a_moment_still_syncs() {
    let (mut mac, mac_clip, mut pc, pc_clip) = pair_up().await;
    sync_both(&mut mac, &mut pc).await;

    // The next 4 reads (about 2 s) find the clipboard busy.
    mac_clip.copy(text("VERCEL_TOKEN=abc123"));
    mac_clip.busy_for(4);
    arrives(&pc_clip, holds(&text("VERCEL_TOKEN=abc123"))).await;

    // One that stays busy past every retry: said once, not dropped silently.
    mac_clip.copy(text("never readable"));
    mac_clip.busy_for(1000);
    let said = |l: &String| l.contains("Couldn’t read that copy");
    for _ in 0..100 {
        if mac.drain_logs().iter().any(said) {
            mac_clip.busy_for(0);
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("a copy that couldn't be read was never mentioned");
}

/// A copy an app marked private is never synced. Mission 07 §4.1 said nothing
/// about it in the window; Mission 10 §3.2 does (the owner copied from Tor Browser,
/// nothing arrived, and "I thought, oh no, the app's broken again"): one small
/// "Not shared" note in the window, never a system notification, and still one
/// line in Details, once per copy (not on every tick). Both come once the copy
/// has stayed for a second and a half: before that a program may have made it
/// (Mission 11 §7.3, `dictation.rs`).
#[tokio::test]
async fn a_private_copy_is_never_synced_and_says_so_once_in_the_window_only() {
    let (mut mac, mac_clip, mut pc, pc_clip) = pair_up().await;
    sync_both(&mut mac, &mut pc).await;
    let _ = mac.drain_logs_keeping(|_| true);

    mac_clip.copy_private_text("hunter2-from-1password");
    let note = mac.wait_for("the Not shared note", |s| s.clip_notice.is_some()).await.clip_notice;
    assert!(matches!(&note, Some(n) if n.kind == portal_core::events::ClipNoticeKind::Private), "{note:?}");
    tokio::time::sleep(Duration::from_millis(1200)).await;
    assert_eq!(pc_clip.current(), Read::Empty, "not synced");
    let (lines, events) = mac.drain_logs_keeping(|e| matches!(e, Event::Notice(_)));
    assert_eq!(lines.iter().filter(|l| l.contains("private")).count(), 1, "one line in Details, once per copy");
    assert!(events.is_empty(), "never a system notification: {events:?}");
}

// ---- Mission 08 §1.1–1.2: privacy -------------------------------------------

/// Automatic sync on between the two (both switches on).
async fn sync_both(mac: &mut TestNode, pc: &mut TestNode) {
    // Each sends its copies to the other (Mission 08 §2.6: two one-way switches).
    mac.core.update_settings(SettingsPatch { clipboard_sync: Some(true), ..Default::default() }).await;
    pc.core.update_settings(SettingsPatch { clipboard_sync: Some(true), ..Default::default() }).await;
    mac.wait_for("sending", |s| s.me.clipboard_sync).await;
    pc.wait_for("sending", |s| s.me.clipboard_sync).await;
    tokio::time::sleep(Duration::from_millis(800)).await;
}

fn rich(plain: &str) -> Contents {
    Contents {
        text: Some(plain.into()),
        rtf: Some(format!("{{\\rtf1\\ansi\\ansicpg1252\\cocoartf2822 {{\\fonttbl}} \\f0\\fs24 {plain}}}").into_bytes()),
        html: None,
        png: None,
    }
}

/// §1.2 (Air log 12:52:39–12:56:19, 14:18:32–14:26:46): after a private copy
/// was skipped, the clipboard went back to the copy synced before it, and
/// that went out again, half a second later, every time. The other
/// computers already have it: it isn't sent again. A new copy is, once.
#[tokio::test]
async fn after_a_private_copy_the_previous_copy_is_not_sent_again() {
    let (mut mac, mac_clip, mut pc, pc_clip) = pair_up().await;
    sync_both(&mut mac, &mut pc).await;
    let a = rich("The previous ordinary copy");
    mac_clip.copy(a.clone());
    arrives(&pc_clip, holds(&a)).await;
    pc.wait_for("A arrived", |s| s.clips.len() == 1).await;

    mac_clip.copy_private();
    tokio::time::sleep(Duration::from_millis(600)).await;
    // What the Air's clipboard did: back to A (a new change, not marked ours).
    mac_clip.copy(a.clone());
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert_eq!(pc.core.snapshot().await.unwrap().clips.len(), 1, "A wasn't sent a second time");

    let b = text("A new copy");
    mac_clip.copy(b.clone());
    arrives(&pc_clip, holds(&b)).await;
    tokio::time::sleep(Duration::from_millis(1200)).await;
    let s = pc.core.snapshot().await.unwrap();
    assert_eq!(s.clips.len(), 2, "B sent once: {:?}", s.clips.iter().map(|c| &c.summary).collect::<Vec<_>>());
}

/// §1.1 (the owner’s Mac 12:35:44): what arrived from another computer went back
/// to it 17 s later as rich text. Whatever arrived is never sent back out,
/// in any form: compared on its plain text, not on one format's bytes.
#[tokio::test]
async fn a_received_item_copied_again_as_rich_text_is_not_sent_back() {
    let (mut mac, mac_clip, mut pc, pc_clip) = pair_up().await;
    sync_both(&mut mac, &mut pc).await;
    mac_clip.copy(text("s3cr3t-pa55"));
    arrives(&pc_clip, holds(&text("s3cr3t-pa55"))).await;
    pc.wait_for("arrived", |s| s.clips.len() == 1).await;

    // Pasted into a text editor on the PC and copied from there (not marked ours).
    pc_clip.copy(rich("  s3cr3t-pa55\n"));
    tokio::time::sleep(Duration::from_millis(1500)).await;
    // And copied again as plain text.
    pc_clip.copy(text("s3cr3t-pa55"));
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert_eq!(received(&mac.core.snapshot().await.unwrap()), 0, "nothing came back to the Mac");
    let logs = pc.drain_logs();
    assert!(logs.iter().any(|l| l.contains("came from MacBook Pro")), "said why: {logs:#?}");
}

/// §1.1: Apple's Passwords app doesn't mark every copy. A copy made while a
/// password app is in front is private, whatever it carries.
#[tokio::test]
async fn a_copy_made_in_a_password_app_is_private() {
    let (mut mac, mac_clip, mut pc, pc_clip) = pair_up().await;
    sync_both(&mut mac, &mut pc).await;
    mac.drain_logs();
    for app in ["com.apple.Passwords", "com.apple.keychainaccess", "KeePass.exe"] {
        mac_clip.set_source_app(Some(app));
        mac_clip.copy(text("hunter2"));
        tokio::time::sleep(Duration::from_millis(1200)).await;
        assert_eq!(pc_clip.current(), Read::Empty, "{app}: not synced");
        // Send clipboard refuses it too, and says why.
        let err = mac.core.send_clipboard(None).await.unwrap_err();
        assert!(err.contains("marked it as private"), "{app}: {err}");
    }
    let logs = mac.drain_logs();
    assert!(logs.iter().any(|l| l.contains("Passwords marked this copy as private")), "{logs:#?}");
    // Another app in front: syncs as usual.
    mac_clip.set_source_app(Some("com.apple.TextEdit"));
    mac_clip.copy(text("a shopping list"));
    arrives(&pc_clip, holds(&text("a shopping list"))).await;
}

/// §1.1.3: every path that reads the clipboard to send it goes through the
/// one gate: the watcher, its retry while another app holds the clipboard,
/// and Send clipboard (window, tray and shortcut share it).
#[tokio::test]
async fn every_send_path_goes_through_the_gate() {
    let (mut mac, mac_clip, mut pc, pc_clip) = pair_up().await;
    sync_both(&mut mac, &mut pc).await;
    // The retry: busy for two reads, then readable and private.
    mac_clip.copy_private();
    mac_clip.busy_for(2);
    tokio::time::sleep(Duration::from_millis(2000)).await;
    assert_eq!(pc_clip.current(), Read::Empty, "the retry found it private");
    // A password app in front, busy first, then readable.
    mac_clip.set_source_app(Some("com.apple.Passwords"));
    mac_clip.copy(text("from the retry"));
    mac_clip.busy_for(2);
    tokio::time::sleep(Duration::from_millis(2000)).await;
    assert_eq!(pc_clip.current(), Read::Empty, "the retry used the gate");
    // Send clipboard.
    assert!(mac.core.send_clipboard(None).await.is_err());
    assert_eq!(pc_clip.current(), Read::Empty);
    assert!(pc.core.snapshot().await.unwrap().clips.is_empty());
}

/// §1.9: "<app> marked this copy as private (for example a password)", for
/// browsers too (a copy from Brave's password manager isn't a private window).
#[tokio::test]
async fn the_private_words_are_general() {
    assert_eq!(
        clip::private_words(Some("brave.exe")),
        "Brave marked this copy as private (for example a password), so it wasn’t sent"
    );
    assert_eq!(
        clip::private_words(Some("com.apple.Passwords")),
        "Passwords marked this copy as private (for example a password), so it wasn’t sent"
    );
}

/// §1.9: pasting a private copy onto the Shelf turns its lock on by itself.
#[tokio::test]
async fn a_private_copy_pasted_on_the_shelf_is_locked() {
    let (mut mac, mac_clip, _pc, _pc_clip) = pair_up().await;
    mac_clip.copy_private_text("hunter2-from-1password");
    mac.core.shelf_add("", "hunter2-from-1password", false).await.unwrap();
    let s = mac.wait_for("kept", |s| !s.shelf.is_empty()).await;
    assert!(s.shelf[0].private, "locked by itself");
    // Ordinary text stays unlocked.
    mac.core.shelf_add("", "a note", false).await.unwrap();
    let s = mac.wait_for("two", |s| s.shelf.len() == 2).await;
    assert!(s.shelf.iter().any(|i| !i.private));
}

/// The owner's Clipboard round: Recent is the clipboard's own short
/// history, what was copied here as well as what arrived, newest first,
/// at most 7 (the 8th pushes the oldest off). A private copy never shows.
#[tokio::test]
async fn copies_made_here_are_in_recent_up_to_seven_and_never_a_private_one() {
    let clip = Arc::new(MemoryClipboard::default());
    let mine = clip.clone();
    let mut mac = start("MacBook Pro", move |c| c.clipboard = mine).await;
    let me = mac.id().await;
    for n in 1..=9 {
        clip.copy(text(&format!("copy {n}")));
        let want = format!("copy {n}");
        mac.wait_for("seen", move |s| s.clips.first().is_some_and(|c| c.preview.contains(&want))).await;
    }
    let s = mac.core.snapshot().await.unwrap();
    assert_eq!(s.clips.len(), 7, "seven at most");
    assert!(s.clips[0].preview.contains("copy 9") && s.clips[6].preview.contains("copy 3"), "newest first");
    assert!(s.clips.iter().all(|c| c.from_id.as_ref() == Some(&me)), "copied here");

    // The same thing copied again moves to the top, not a second row
    clip.copy(text("copy 5"));
    mac.wait_for("moved up", |s| s.clips.first().is_some_and(|c| c.preview.contains("copy 5"))).await;
    let s = mac.core.snapshot().await.unwrap();
    assert_eq!(s.clips.iter().filter(|c| c.preview.contains("copy 5")).count(), 1);

    clip.copy_private_text("hunter2");
    tokio::time::sleep(Duration::from_millis(1500)).await;
    let s = mac.core.snapshot().await.unwrap();
    assert!(s.clips.iter().all(|c| !c.preview.contains("hunter2") && !c.private), "no private copy in Recent");
}

/// Mission 10 §1.6: on Windows each private copy was noted twice, half a
/// second apart: the system reported two changes for one copy. One copy, one
/// decision, one line.
#[tokio::test]
async fn a_private_copy_the_system_reports_twice_is_decided_and_noted_once() {
    let (mut mac, mac_clip, pc, _pc_clip) = pair_up().await;
    let idp = pc.id().await;
    send_mine(&mut mac, &idp, true).await;
    mac.drain_lines();
    let marker = "ExcludeClipboardContentFromMonitorProcessing";
    mac_clip.copy_private_from(marker, Some("keepass.exe"));
    // The next watch tick has read it; then the second change for the same copy.
    tokio::time::sleep(Duration::from_millis(700)).await;
    mac_clip.copy_private_from(marker, Some("keepass.exe"));
    tokio::time::sleep(Duration::from_millis(1600)).await;
    let noted = |lines: &[portal_core::events::LogLine]| {
        lines.iter().filter(|l| l.text.contains("marked this copy as private")).count()
    };
    let lines = mac.drain_lines();
    assert_eq!(noted(&lines), 1, "{lines:#?}");

    // A copy made later by another app, or the same one a while later, is a
    // new copy and is noted, as long as it stays (Mission 11 §7.3).
    mac_clip.copy_private_from(marker, Some("bitwarden.exe"));
    tokio::time::sleep(Duration::from_millis(2300)).await;
    mac_clip.copy_private_from(marker, Some("keepass.exe"));
    tokio::time::sleep(Duration::from_millis(2300)).await;
    let lines = mac.drain_lines();
    assert_eq!(noted(&lines), 2, "{lines:#?}");
}

/// The same for what is sent: a copy the system reports twice goes once.
#[tokio::test]
async fn a_copy_the_system_reports_twice_is_sent_once() {
    let (mut mac, mac_clip, pc, pc_clip) = pair_up().await;
    let idp = pc.id().await;
    send_mine(&mut mac, &idp, true).await;
    mac_clip.copy(text("quarterly numbers"));
    tokio::time::sleep(Duration::from_millis(700)).await;
    mac_clip.copy(text("quarterly numbers"));
    arrives(&pc_clip, holds(&text("quarterly numbers"))).await;
    tokio::time::sleep(Duration::from_millis(1500)).await;
    let lines = mac.drain_lines();
    let sent = lines.iter().filter(|l| l.tag == "clipboard" && l.text.starts_with("Clipboard synced to")).count();
    let s = pc.core.snapshot().await.unwrap();
    assert_eq!(received(&s), 1, "{:#?}", s.clips);
    assert_eq!(sent, 1, "{lines:#?}");
}

/// Mission 10 §3.1: the clipboard switch on every tab is the master on/off. Off
/// is the pause that has no end ("Clipboard sync is off"): nobody's own choice
/// changes, and it stays off after Ithmo restarts (before, "until Ithmo
/// restarts" quietly turned it on again).
#[tokio::test]
async fn the_master_switch_off_survives_a_restart_and_changes_nobodys_choice() {
    let (mac, _mac_clip, mut pc, _pc_clip) = pair_up().await;
    let mac_id = mac.id().await;
    let chose = |s: &portal_core::events::Snapshot| s.peers.iter().find(|p| p.id == mac_id).and_then(|p| p.clip.as_ref().map(|c| c.mine));
    pc.core.set_clip_sync(&mac_id, true).await;
    let before = pc.wait_for("sharing with the Mac is on", |s| chose(s) == Some(true)).await;
    assert_eq!(chose(&before), Some(true));

    pc.core.pause_clip_sync(None).await;
    let off = pc.wait_for("paused", |s| s.me.clipboard_paused == Some(0)).await;
    assert_eq!(chose(&off), Some(true), "off doesn't change the computer's own choice");

    // restart on the same data folder
    let (name, port) = (pc.name.clone(), pc.port);
    pc.core.shutdown_for(portal_core::transfer::journal::Stopped::Update).await;
    let common::TestNode { dir, .. } = pc;
    let mut pc = common::start_in(&name, dir, |c| c.port = port).await;
    let again = pc.wait_for("still off", |s| s.me.clipboard_paused == Some(0)).await;
    assert_eq!(chose(&again), Some(true), "and the choice is still there");

    // on again: running, choices as they were
    pc.core.resume_clip_sync().await;
    let on = pc.wait_for("running", |s| s.me.clipboard_paused.is_none()).await;
    assert_eq!(chose(&on), Some(true));
}

/// Mission 10 §3.2: a private copy that wasn't synced says so in the window, once,
/// naming the app when we know it, and never as a system notification; an app that
/// marks copies private in the background (a dictation app) is never noted.
#[tokio::test]
async fn a_private_copy_gets_one_not_shared_note_naming_the_app_and_never_a_system_notice() {
    use portal_core::events::ClipNoticeKind;
    let (mut mac, mac_clip, pc, _pc_clip) = pair_up().await;
    let idp = pc.id().await;
    send_mine(&mut mac, &idp, true).await;
    let _ = mac.drain_logs_keeping(|_| true);
    let marker = "ExcludeClipboardContentFromMonitorProcessing";

    mac_clip.copy_private_from(marker, Some("keepassxc.exe"));
    let s = mac
        .wait_for("the Not shared note", |s| matches!(&s.clip_notice, Some(n) if n.kind == ClipNoticeKind::Private))
        .await;
    let n = s.clip_notice.unwrap();
    assert_eq!(n.app.as_deref(), Some("KeePassXC"));
    let first_id = n.id;

    // the same app a moment later: no second note
    mac_clip.copy_private_from(marker, Some("keepassxc.exe"));
    tokio::time::sleep(Duration::from_millis(2500)).await;
    let s = mac.core.snapshot().await.unwrap();
    assert_eq!(s.clip_notice.as_ref().map(|n| n.id), Some(first_id), "still the first note");

    // a dictation app marking its own copies: never
    mac_clip.copy_private_from(marker, Some("Wispr Flow Helper.exe"));
    tokio::time::sleep(Duration::from_millis(2500)).await;
    let s = mac.core.snapshot().await.unwrap();
    assert_eq!(s.clip_notice.as_ref().map(|n| n.id), Some(first_id), "nothing new for a background app");

    // never a system notification
    let (_, events) = mac.drain_logs_keeping(|e| matches!(e, Event::Notice(_)));
    assert!(events.is_empty(), "a system notification was asked for: {events:?}");

    // an app we can't name: the note without a name (macOS says "app unknown")
    mac_clip.copy_private_from(marker, None);
    let s = mac.wait_for("an unnamed note", |s| matches!(&s.clip_notice, Some(n) if n.id != first_id)).await;
    assert_eq!(s.clip_notice.unwrap().app, None);
}
