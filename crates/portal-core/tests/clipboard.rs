//! The shared clipboard between two paired cores (Mission 03 §4), with an
//! in-memory clipboard on each side so tests never touch the real one.

mod common;

use common::Transfers;

use std::sync::Arc;
use std::time::Duration;

use common::relay::{Relay, Shape};
use common::{TestNode, pair, pair_via, start};
use portal_core::clip::{self, Contents, MemoryClipboard, Read};
use portal_core::events::{Event, TransferPhase};
use portal_core::news::News;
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
    let paste = if cfg!(windows) {
        "with Ctrl+V"
    } else if cfg!(target_os = "macos") {
        "with ⌘V"
    } else {
        "as usual"
    };
    assert_eq!(said, format!("Sent to Desk PC (text, 13 bytes). Paste it there {paste}."));
    let got = arrives(&pc_clip, holds(&text("meeting notes"))).await;
    assert!(matches!(got, Read::Contents { ours: true, .. }), "marked as arrived, so it isn't sent back");

    // The history, a log that never quotes it, and (Mission 07 §4.6: ready
    // to paste is expected) no notification.
    let s = pc.wait_for("history", |s| !s.clips.is_empty()).await;
    assert_eq!(s.clips[0].from, "MacBook Pro");
    assert_eq!(s.clips[0].summary, "text, 13 bytes");
    let mut pc_logs = pc.drain_logs_keeping(|ev| matches!(ev, Event::News(_)));
    assert!(pc_logs.1.is_empty(), "nothing is said about a copy that arrived: {:?}", pc_logs.1);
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

/// What a password manager copies never leaves the computer by itself, and the
/// window is told that it was private, so it can offer the two ways out.
#[tokio::test]
async fn private_content_is_never_sent() {
    let (mut mac, mac_clip, _pc, pc_clip) = pair_up().await;
    mac_clip.copy_private();
    let sent = mac.core.send_clipboard(None).await.unwrap();
    assert!(sent.private.is_some() && sent.to.is_empty(), "{sent:?}");
    assert_eq!(
        sent.said,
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
            "“Firefox” marked this copy as private (for example a password), so it wasn’t sent",
        ),
        (
            "CanUploadToCloudClipboard = 0",
            Some("msedge.exe"),
            "“Edge” marked this copy as private (for example a password), so it wasn’t sent",
        ),
        (
            "org.nspasteboard.ConcealedType",
            Some("com.agilebits.onepassword7"),
            "“1Password” marked this copy as private (for example a password), so it wasn’t sent",
        ),
        (
            "Clipboard Viewer Ignore",
            None,
            "The app you copied this from marked it as private (for example a password), so it wasn’t sent",
        ),
    ];
    for (marker, source, words) in cases {
        mac_clip.copy_private_from(marker, source);
        assert!(mac.core.send_clipboard(None).await.unwrap().private.is_some());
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

/// "Send as a file" (the owner, 24 Dec): text that's too long for the Shelf
/// becomes a file, and that one is sent like any other.
#[tokio::test]
async fn text_too_long_for_the_shelf_goes_as_a_file() {
    let (mac, _mac_clip, mut pc, _pc_clip) = pair_up().await;
    let name = "Note 2026-12-24 07.15.00";
    let long = "é\n".repeat(40_000);
    let path = mac.core.text_file(name, long.clone()).await.unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), long);
    // Twice in the same second: two files, and the first is as it was
    let other = mac.core.text_file(name, "another".into()).await.unwrap();
    assert_ne!(path, other);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), long);
    // Never anywhere else, whatever it's called
    let out = std::path::Path::new(&path).parent().unwrap();
    for sly in ["../../sly", "..\\sly", "/sly", ""] {
        let path = mac.core.text_file(sly, "x".into()).await.unwrap();
        assert_eq!(std::path::Path::new(&path).parent(), Some(out), "{sly:?} is at {path}");
    }

    let to = pc.id().await;
    mac.core.send(&to, vec![path.into()]).await.unwrap();
    let offer = pc.wait_for("an offer", |s| s.transfer().is_some_and(|t| t.phase == TransferPhase::Offered)).await;
    assert_eq!(offer.transfer().cloned().unwrap().items[0].name, format!("{name}.txt"));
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
        now: None,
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

    mac.core.copy_text("Ithmo technical log".into(), false).await.unwrap();
    assert!(holds(&text("Ithmo technical log"))(&mac_clip.current()));
    tokio::time::sleep(Duration::from_millis(2000)).await;
    assert_eq!(pc_clip.current(), Read::Empty, "the log isn't synced");

    // Sync itself still works afterwards
    mac_clip.copy(text("a real copy"));
    arrives(&pc_clip, holds(&text("a real copy"))).await;
}

/// Mission 11 §6: words copied with ⌘C or Ctrl+C from a private note on the
/// Shelf. As an ordinary copy they stood in Recent for a day, and with
/// automatic sharing on, on the other computer too.
#[tokio::test]
async fn words_copied_from_a_private_note_stay_private() {
    let (mut mac, mac_clip, mut pc, pc_clip) = pair_up().await;
    sync_both(&mut mac, &mut pc).await;
    mac.core.copy_text("hunter2".into(), true).await.unwrap();
    assert!(matches!(mac_clip.current(), Read::Private { .. }), "marked, as password managers mark theirs");
    tokio::time::sleep(Duration::from_millis(2000)).await;
    assert_eq!(pc_clip.current(), Read::Empty, "it isn't shared");
    for node in [&mac, &pc] {
        let s = node.core.snapshot().await.unwrap();
        assert!(s.clips.is_empty(), "in Recent on {}: {:?}", node.name, s.clips);
    }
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
    tokio::time::sleep(Duration::from_millis(3500)).await;
    assert_eq!(pc_clip.current(), Read::Empty, "not synced");
    let (lines, events) = mac.drain_logs_keeping(|e| matches!(e, Event::News(_)));
    assert_eq!(lines.iter().filter(|l| l.contains("private")).count(), 1, "one line in Details, once per copy");
    assert!(matches!(&said(events)[..], [News::NotShared { app: None, .. }]), "said once");
}

fn said(events: Vec<Event>) -> Vec<News> {
    events.into_iter().filter_map(|e| if let Event::News(n) = e { Some(*n) } else { None }).collect()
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
        let refused = mac.core.send_clipboard(None).await.unwrap();
        assert!(refused.private.is_some() && refused.to.is_empty(), "{app}: {refused:?}");
        assert!(refused.said.contains("marked it as private"), "{app}: {refused:?}");
    }
    let logs = mac.drain_logs();
    assert!(logs.iter().any(|l| l.contains("“Passwords” marked this copy as private")), "{logs:#?}");
    // Another app in front: syncs as usual. (Who was in front in the last half second counts, too: nobody comes from a
    // password app and has marked and copied something else within that)
    mac_clip.set_source_app(Some("com.apple.TextEdit"));
    tokio::time::sleep(Duration::from_millis(600)).await;
    mac_clip.copy(text("a shopping list"));
    arrives(&pc_clip, holds(&text("a shopping list"))).await;
}

/// Mission 12, item 24, as the logs of 26 December have it: Edge's page with the
/// passwords says which page it is and marks nothing (09:06:37 on the PC); what's
/// copied in Chrome's own window has nothing beside it (09:30:48 on the Mac, five
/// times). None of them goes across, by itself or with Send clipboard.
#[tokio::test]
async fn a_password_copied_from_a_browser_stays_here_and_that_is_said() {
    let (mut mac, mac_clip, mut pc, pc_clip) = pair_up().await;
    sync_both(&mut mac, &mut pc).await;
    let _ = mac.drain_logs_keeping(|_| true);
    for (app, name, page, why) in [
        ("msedge.exe", "Edge", Some("edge:"), "copied on the browser’s own page, edge:"),
        ("com.google.Chrome", "Chrome", None, "copied in the browser’s own window"),
        ("brave.exe", "Brave", Some("brave:"), "copied on the browser’s own page, brave:"),
    ] {
        mac_clip.set_front(Some(app), Some(name));
        mac_clip.copy_from_page(text("hunter22"), page);
        tokio::time::sleep(Duration::from_millis(2600)).await;
        assert_eq!(pc_clip.current(), Read::Empty, "{name}: it went across");
        let (lines, events) = mac.drain_logs_keeping(|e| matches!(e, Event::News(_)));
        let news = said(events);
        let shown: Vec<_> = news.iter().map(News::message).map(|m| (m.title.whole(), m.line)).collect();
        assert_eq!(shown, [("Not shared".into(), format!("It may be a password from {name}"))]);
        // The log: the kind of page, the app, and nothing that was copied
        let line = format!("This copy from {name} may be a password, so it wasn’t sent");
        assert!(lines.iter().any(|l| l.contains(&line) && l.contains(why)), "{lines:#?}");
        assert!(!lines.iter().any(|l| l.contains("hunter22")), "{lines:#?}");
        // (on a Mac it's Ithmo that's in front when somebody presses Send clipboard in its window)
        mac_clip.set_front(Some("com.ithmo.desktop"), None);
        let refused = mac.core.send_clipboard(None).await.unwrap();
        assert!(refused.to.is_empty() && refused.said.starts_with("This may be a password"), "{refused:?}");
        assert!(refused.private.is_some_and(|p| p.guessed.is_some()));
        assert!(mac.core.snapshot().await.unwrap().clips.is_empty(), "never in Recent");
    }
    // It was a mistake, or it's needed there: Send anyway, marked private from then on
    let [News::NotShared { count, .. }] = said({
        mac_clip.set_front(Some("com.google.Chrome"), Some("Chrome"));
        mac_clip.copy_from_page(text("another one"), None);
        tokio::time::sleep(Duration::from_millis(2600)).await;
        mac.drain_logs_keeping(|e| matches!(e, Event::News(_))).1
    })[..] else {
        panic!("nothing was said")
    };
    mac.core.send_private(count).await.unwrap();
    arrives(&pc_clip, |r| matches!(r, Read::Private { .. })).await;
}

/// …and what people copy all day in the same browsers goes as before: from web
/// pages, their Copy keys, and links from the address bar.
#[tokio::test]
async fn links_and_what_is_copied_from_web_pages_go_as_before() {
    let (mut mac, mac_clip, mut pc, pc_clip) = pair_up().await;
    sync_both(&mut mac, &mut pc).await;
    let _ = mac.drain_logs_keeping(|_| true);
    for (app, page, what) in [
        ("com.google.Chrome", Some("https:"), "eight ch"),
        ("msedge.exe", Some("https:"), "words from a page"),
        ("brave.exe", None, "https://example.com/orders?id=42"),
        ("chrome.exe", Some("file:"), "from a page on this computer"),
        // apps that are made with a browser's engine
        ("msedgewebview2.exe", None, "hunter22"),
        ("Notion.exe", Some("https:"), "a note"),
    ] {
        mac_clip.set_source_app(Some(app));
        // (the app before it counts for half a second more)
        tokio::time::sleep(Duration::from_millis(600)).await;
        mac_clip.copy_from_page(text(what), page);
        arrives(&pc_clip, holds(&text(what))).await;
    }
    assert!(mac.drain_logs_keeping(|e| matches!(e, Event::News(_))).1.is_empty(), "nothing to say about any of them");
}

/// The rule is for passwords, and those are words (the owner, 31 December). A screenshot to the clipboard with a
/// browser in front says nothing of itself on a Mac, only which app is in front: beta.6 held every one of them back.
/// Edge's own Web capture goes as well; what's from a page of the browser's own waits, a picture too.
#[tokio::test]
async fn a_picture_goes_by_itself_whichever_browser_is_in_front() {
    let (mut mac, mac_clip, mut pc, pc_clip) = pair_up().await;
    sync_both(&mut mac, &mut pc).await;
    let _ = mac.drain_logs_keeping(|_| true);
    let shot = |n| Contents { png: Some(png_of(n)), ..Default::default() };
    for (n, app, name) in
        [(8, "com.google.Chrome", "Chrome"), (9, "com.microsoft.edgemac", "Edge"), (10, "msedge.exe", "Edge")]
    {
        mac_clip.set_front(Some(app), Some(name));
        tokio::time::sleep(Duration::from_millis(600)).await;
        mac_clip.copy_from_page(shot(n), None);
        arrives(&pc_clip, holds(&shot(n))).await;
    }
    assert!(mac.drain_logs_keeping(|e| matches!(e, Event::News(_))).1.is_empty(), "nothing to say about any of them");

    for (n, page) in [(11, "edge:"), (12, "chrome:")] {
        mac_clip.copy_from_page(shot(n), Some(page));
        tokio::time::sleep(Duration::from_millis(2600)).await;
        assert!(holds(&shot(10))(&pc_clip.current()), "{page}: it went across");
        let news = said(mac.drain_logs_keeping(|e| matches!(e, Event::News(_))).1);
        assert!(matches!(news[..], [News::NotShared { guessed: Some(clip::Guess::Picture), .. }]), "{news:?}");
    }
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
    assert!(mac.core.send_clipboard(None).await.unwrap().private.is_some());
    assert_eq!(pc_clip.current(), Read::Empty);
    assert!(pc.core.snapshot().await.unwrap().clips.is_empty());
}

/// §1.9: "<app> marked this copy as private (for example a password)", for
/// browsers too (a copy from Brave's password manager isn't a private window).
#[tokio::test]
async fn the_private_words_are_general() {
    assert_eq!(
        clip::private_words(clip::app_label(Some("brave.exe")).as_deref()),
        "“Brave” marked this copy as private (for example a password), so it wasn’t sent"
    );
    assert_eq!(
        clip::private_words(clip::app_label(Some("com.apple.Passwords")).as_deref()),
        "“Passwords” marked this copy as private (for example a password), so it wasn’t sent"
    );
    // (one that no app marked: nothing is said of anybody that isn't so)
    let maybe = |app, guess| clip::maybe_words(app, guess);
    let password = "This copy from Edge may be a password, so it wasn’t sent";
    assert_eq!(maybe(Some("Edge"), clip::Guess::Password), password);
    assert_eq!(maybe(None, clip::Guess::Unsaid), "This copy may be a password, so it wasn’t sent");
    let picture = "This picture from Edge may be private, so it wasn’t sent";
    assert_eq!(maybe(Some("Edge"), clip::Guess::Picture), picture);
}

/// Mission 12, item 24: one from a browser carries no mark; pasted into the Shelf's
/// box it's locked all the same.
#[tokio::test]
async fn a_password_from_a_browser_pasted_on_the_shelf_is_locked() {
    let (mut mac, mac_clip, _pc, _pc_clip) = pair_up().await;
    mac_clip.set_source_app(Some("com.google.Chrome"));
    mac_clip.copy_from_page(text("hunter22"), None);
    tokio::time::sleep(Duration::from_millis(900)).await;
    // (Ithmo is in front now)
    mac_clip.set_source_app(Some("com.ithmo.desktop"));
    // Pasted into a note: asked before a word of it is written down
    assert!(mac.core.is_private_copy("hunter22").await);
    assert!(!mac.core.is_private_copy("hunter22 and more").await && !mac.core.is_private_copy("a note").await);
    mac.core.shelf_add("", "hunter22", false).await.unwrap();
    let s = mac.wait_for("kept", |s| !s.shelf.is_empty()).await;
    assert!(s.shelf[0].private, "locked by itself");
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

/// Mission 12, item 28: a row in Recent opens with all of what it holds, and knows whether that's on
/// the Shelf, also when another computer takes it off.
#[tokio::test]
async fn an_item_of_recent_opens_whole_and_knows_whether_its_on_the_shelf() {
    let (mut mac, mac_clip, mut pc, _pc_clip) = pair_up().await;
    let (idm, idp) = (mac.id().await, pc.id().await);
    mac.core.set_yours(&idp, true).await;
    pc.core.set_yours(&idm, true).await;
    let shares = |s: &portal_core::events::Snapshot| {
        s.peers.iter().any(|p| p.shelf.as_ref().is_some_and(|s| s.mine && s.theirs))
    };
    mac.wait_for("the Shelf is shared", shares).await;
    pc.wait_for("the Shelf is shared", shares).await;

    let long = format!("Meeting moved to 4pm.\n\n{}", "Bring the floor plan. ".repeat(40));
    mac_clip.copy(text(&long));
    let s = mac.wait_for("in Recent", |s| s.clips.len() == 1).await;
    let id = s.clips[0].id;
    assert_eq!(s.clips[0].shelf, None);
    let whole = mac.core.clip_read(id).await.unwrap();
    assert_eq!((whole.text.as_deref(), whole.picture), (Some(&*long), None), "with its line breaks");

    mac.core.shelf_put_received(id).await.unwrap();
    let s = mac.wait_for("its bookmark is filled", |s| s.clips[0].shelf.is_some()).await;
    assert_eq!(s.clips[0].shelf.as_ref(), Some(&s.shelf[0].id));
    let there = pc.wait_for("it's on the PC's Shelf", |s| s.shelf.len() == 1).await;
    pc.core.shelf_remove(Some(vec![there.shelf[0].id.clone()])).await;
    let since = std::time::Instant::now();
    mac.wait_for("an outline again", |s| s.clips[0].shelf.is_none()).await;
    assert!(since.elapsed() < Duration::from_secs(1), "{:?}", since.elapsed());

    // A picture: no larger than it's shown, however large it is
    let mut png = std::io::Cursor::new(Vec::new());
    let photo = image::RgbImage::from_fn(3000, 2000, |x, y| image::Rgb([x as u8, y as u8, 90]));
    photo.write_to(&mut png, image::ImageFormat::Png).unwrap();
    mac_clip.copy(Contents { png: Some(png.into_inner()), ..Default::default() });
    let s = mac.wait_for("the picture", |s| s.clips.len() == 2).await;
    let picture = mac.core.clip_read(s.clips[0].id).await.unwrap().picture.expect("a picture");
    let bytes = picture.strip_prefix("data:image/png;base64,").expect("a data URL");
    let bytes = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, bytes).unwrap();
    assert_eq!(portal_sys::clipboard::convert::png_size(&bytes), Some((900, 600)));
    // A very long text: only its beginning, and that there's more. (Copy still gives all of it)
    let book = "Zürich, 4 o’clock. ".repeat(20_000);
    mac_clip.copy(text(&book));
    let s = mac.wait_for("the long text", |s| s.clips.len() == 3).await;
    let whole = mac.core.clip_read(s.clips[0].id).await.unwrap();
    let shown = whole.text.expect("a text");
    assert!(whole.more && book.starts_with(&shown) && (65_500..=65_536).contains(&shown.len()), "{}", shown.len());
    mac.core.copy_clip(s.clips[0].id).await.unwrap();
    assert!(holds(&text(&book))(&mac_clip.current()));
    let gone = mac.core.clip_read(portal_core::ids::ClipId(999)).await.unwrap_err();
    assert_eq!(gone, "That item isn’t kept any more.");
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
/// What's on the clipboard when the switch is turned on isn't sent. A copy made in that very
/// moment is: it was taken for what had been there, and never went.
#[tokio::test]
async fn a_copy_made_while_the_switch_is_turned_on_is_sent() {
    let (mut mac, mac_clip, pc, pc_clip) = pair_up().await;
    let pc_id = pc.id().await;
    mac_clip.copy(text("there before"));
    tokio::time::sleep(Duration::from_millis(800)).await; // (seen, and not to be sent)
    mac_clip.copy_at_next_read(text("copied just now"));
    send_mine(&mut mac, &pc_id, true).await;
    arrives(&pc_clip, holds(&text("copied just now"))).await;
    assert_eq!(received(&pc.core.snapshot().await.unwrap()), 1, "once, and nothing else");
}

#[tokio::test]
async fn the_master_switch_off_survives_a_restart_and_changes_nobodys_choice() {
    let (mac, _mac_clip, mut pc, _pc_clip) = pair_up().await;
    let mac_id = mac.id().await;
    let chose = |s: &portal_core::events::Snapshot| {
        s.peers.iter().find(|p| p.id == mac_id).and_then(|p| p.clip.as_ref().map(|c| c.mine))
    };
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

/// A private copy that stayed here is said with the app's name: what its mark says, else the app
/// that was in front when it was made. Every time (the owner's decision, Mission 12, item 23; it was
/// once a minute for each app and once ever for a password manager, Mission 11 §7.1), and never a
/// background app's.
#[tokio::test]
async fn not_shared_names_the_app_and_is_said_every_time() {
    let (mut mac, mac_clip, pc, _pc_clip) = pair_up().await;
    let idp = pc.id().await;
    send_mine(&mut mac, &idp, true).await;
    let _ = mac.drain_logs_keeping(|_| true);
    let marker = "ExcludeClipboardContentFromMonitorProcessing";
    // Copies something private in that app, and what's said about it until the copy has stayed
    let mut copied = async |source: Option<&str>, front: &str, called: Option<&str>| {
        mac_clip.set_front(Some(front), called);
        mac_clip.copy_private_from(marker, source);
        // (somebody has gone on to another app by the time it's said)
        tokio::time::sleep(Duration::from_millis(700)).await;
        mac_clip.set_front(Some("com.apple.finder"), Some("Finder"));
        tokio::time::sleep(Duration::from_millis(1900)).await;
        let news = said(mac.drain_logs_keeping(|e| matches!(e, Event::News(_))).1);
        news.iter().map(|n| n.message().line).collect::<Vec<_>>()
    };
    // Its mark says nothing, as most apps' on a Mac: the app in front, by the name people know
    let tor = "org.torproject.torbrowser";
    for _ in 0..2 {
        assert_eq!(copied(None, tor, Some("Tor Browser")).await, ["“Tor Browser” marks copies as private"]);
    }
    // Windows: the file is called firefox.exe, and the program says what it is
    assert_eq!(copied(Some("firefox.exe"), "firefox.exe", Some("Tor Browser")).await.len(), 1);
    // The mark comes before the app in front, which may be another one. A password manager's is said
    // the second and the third time, too
    let keepass = Some("keepassxc.exe");
    for _ in 0..3 {
        assert_eq!(copied(keepass, "notes.exe", Some("Notes")).await, ["“KeePassXC” marks copies as private"]);
    }
    for app in ["Wispr Flow Helper.exe", "svchost.exe"] {
        assert_eq!(copied(Some(app), "notes.exe", Some("Notes")).await, [""; 0], "{app}: nobody copied that");
    }
    assert_eq!(copied(None, "strange.exe", None).await, ["That app marks copies as private"]);

    // Switched off (Settings → General)
    mac.core.update_settings(SettingsPatch { say_not_shared: Some(false), ..Default::default() }).await;
    mac_clip.copy_private_from(marker, Some("another.exe"));
    tokio::time::sleep(Duration::from_millis(2500)).await;
    let (lines, events) = mac.drain_logs_keeping(|e| matches!(e, Event::News(_)));
    assert!(events.is_empty() && lines.iter().any(|l| l.contains("private")), "only a line in Details: {lines:?}");
}

/// Somebody presses Send clipboard on a private copy and is told that it's private, with the ways out.
/// "Not shared" about the same copy a second later would take that answer's place (found by the walk
/// through the real app). The next private copy is news again.
#[tokio::test]
async fn a_private_copy_that_send_clipboard_has_answered_about_isnt_said_again() {
    for clip in [MemoryClipboard::that_tells(), MemoryClipboard::default()] {
        let mac_clip = Arc::new(clip);
        let (mine, pc_clip) = (mac_clip.clone(), Arc::new(MemoryClipboard::default()));
        let mut mac = start("MacBook Pro", move |c| c.clipboard = mine).await;
        let mut pc = start("Desk PC", move |c| c.clipboard = pc_clip).await;
        pair(&mut mac, &mut pc).await;
        let idp = pc.id().await;
        send_mine(&mut mac, &idp, true).await;
        tokio::time::sleep(Duration::from_millis(800)).await;
        let _ = mac.drain_logs_keeping(|_| true);
        mac_clip.set_front(Some("com.bitwarden.desktop"), Some("Bitwarden"));
        // (before Ithmo has looked by itself, and after)
        for wait in [0, 900] {
            mac_clip.copy_private_text(&format!("secret {wait}"));
            tokio::time::sleep(Duration::from_millis(wait)).await;
            assert!(mac.core.send_clipboard(None).await.unwrap().private.is_some());
            tokio::time::sleep(Duration::from_millis(2500)).await;
            let news = said(mac.drain_logs_keeping(|e| matches!(e, Event::News(_))).1);
            assert!(news.is_empty(), "{mac_clip:?}, pressed after {wait} ms: {news:?}");
        }
        mac_clip.copy_private_text("the next one");
        tokio::time::sleep(Duration::from_millis(2500)).await;
        assert_eq!(said(mac.drain_logs_keeping(|e| matches!(e, Event::News(_))).1).len(), 1);
    }
}

/// Review of item 24: on a Mac nobody knows which app made a copy that was there before Ithmo looked, only that
/// Ithmo itself is in front now. A password from Chrome lay open in Recent then, and Send clipboard sent it
/// without a word; the same after a pause. Words with something beside them go as ever. Windows knows the app.
#[tokio::test]
async fn a_copy_from_before_ithmo_looked_may_be_a_password_on_a_mac() {
    let ithmo = Some("com.ithmo.desktop");
    let mac_clip = Arc::new(MemoryClipboard::default());
    mac_clip.set_front(ithmo, None);
    mac_clip.copy_from_page(text("hunter22"), None);
    let (mine, pc_clip) = (mac_clip.clone(), Arc::new(MemoryClipboard::default()));
    let theirs = pc_clip.clone();
    let mut mac = start("MacBook Pro", move |c| c.clipboard = mine).await;
    let mut pc = start("Desk PC", move |c| c.clipboard = theirs).await;
    pair(&mut mac, &mut pc).await;
    let idp = pc.id().await;
    send_mine(&mut mac, &idp, true).await;
    tokio::time::sleep(Duration::from_millis(1200)).await;
    assert!(mac.core.snapshot().await.unwrap().clips.is_empty(), "it lies open in Recent");
    let asks = mac.core.send_clipboard(None).await.unwrap();
    assert!(
        asks.to.is_empty() && asks.private.as_ref().is_some_and(|p| p.guessed.is_some() && p.app.is_none()),
        "{asks:?}"
    );
    assert!(asks.said.starts_with("This may be a password"), "{asks:?}");
    assert_eq!(pc_clip.current(), Read::Empty);
    // While it's paused it isn't read either, but which app was in front is known; back on, it's still what it was
    mac.core.pause_clip_sync(None).await;
    mac_clip.set_front(Some("com.google.Chrome"), Some("Google Chrome"));
    mac_clip.copy_from_page(text("hunter23"), None);
    tokio::time::sleep(Duration::from_millis(1100)).await;
    mac_clip.set_front(ithmo, None);
    assert!(mac.core.send_clipboard(None).await.unwrap().private.is_some());
    mac.core.resume_clip_sync().await;
    tokio::time::sleep(Duration::from_millis(1200)).await;
    assert!(mac.core.send_clipboard(None).await.unwrap().private.is_some());
    assert_eq!(pc_clip.current(), Read::Empty);
    // …and Put on Shelf keeps it locked
    mac.core.clip_to_shelf(None).await.unwrap();
    assert!(mac.core.snapshot().await.unwrap().shelf[0].private);
    // A Mac's own app, a web address and words from a page say enough for themselves
    mac.core.pause_clip_sync(None).await;
    for what in ["from Notes", "https://example.com/a", "from a page"] {
        match what {
            "from Notes" => mac_clip.copy(text(what)),
            "from a page" => mac_clip.copy_from_page(text(what), Some("https:")),
            _ => mac_clip.copy_from_page(text(what), None),
        }
        assert_eq!(mac.core.send_clipboard(None).await.unwrap().to, ["Desk PC"], "{what}");
        arrives(&pc_clip, holds(&text(what))).await;
    }
    mac.core.resume_clip_sync().await;
    // Somebody copies in a terminal while Ithmo looks: which app that is, it knows
    tokio::time::sleep(Duration::from_millis(1200)).await;
    mac_clip.set_front(Some("com.apple.Terminal"), Some("Terminal"));
    mac_clip.copy_from_page(text("ls -la"), None);
    arrives(&pc_clip, holds(&text("ls -la"))).await;
    // And once Ithmo is in front it's still that; also after a dictation has put it back
    for dictates in [false, true] {
        mac_clip.set_front(Some("com.apple.Terminal"), Some("Terminal"));
        if dictates {
            tokio::time::sleep(Duration::from_millis(1700)).await;
            mac_clip.copy_private_from("org.nspasteboard.TransientType", None);
            tokio::time::sleep(Duration::from_millis(700)).await;
            mac_clip.copy_from_page(text("ls -la"), None);
            tokio::time::sleep(Duration::from_millis(1200)).await;
        }
        mac_clip.set_front(ithmo, None);
        assert_eq!(mac.core.send_clipboard(None).await.unwrap().to, ["Desk PC"], "dictated: {dictates}");
    }
}

/// The review of the whole: a Mac says only which app is in front when it's looked at. Whoever had copied a password in
/// Chrome's own window, or in Passwords, and gone on to another app within half a second had copied it there.
#[tokio::test]
async fn a_password_stays_however_quickly_somebody_goes_on_to_another_app() {
    let (mut mac, mac_clip, pc, pc_clip) = pair_up().await;
    let idp = pc.id().await;
    send_mine(&mut mac, &idp, true).await;
    tokio::time::sleep(Duration::from_millis(1200)).await;
    let (chrome, notes) = (Some("com.google.Chrome"), Some("com.example.notes"));
    // (wherever between two looks it falls, by itself and with Send clipboard)
    for nth in 0..12 {
        for app in [chrome, Some("com.apple.Passwords")] {
            mac_clip.set_front(app, None);
            tokio::time::sleep(Duration::from_millis(545)).await;
            mac_clip.copy_from_page(text("hunter22"), None);
            tokio::time::sleep(Duration::from_millis(40)).await;
            mac_clip.set_front(notes, None);
            if nth % 3 == 0 {
                assert!(mac.core.send_clipboard(None).await.unwrap().private.is_some(), "{app:?}, time {nth}, at once");
            }
            tokio::time::sleep(Duration::from_millis(1460)).await;
            assert_eq!(pc_clip.current(), Read::Empty, "{app:?}, time {nth}");
            assert!(mac.core.send_clipboard(None).await.unwrap().private.is_some(), "{app:?}, time {nth}");
            mac_clip.copy_private();
        }
    }
    // What's from a page, and what a Mac's own app has written, goes though Chrome was in front a moment ago
    mac_clip.set_front(chrome, None);
    tokio::time::sleep(Duration::from_millis(600)).await;
    mac_clip.copy_from_page(text("from a page"), Some("https:"));
    mac_clip.set_front(notes, None);
    arrives(&pc_clip, holds(&text("from a page"))).await;
    mac_clip.set_front(chrome, None);
    mac_clip.set_front(notes, None);
    mac_clip.copy(text("from Notes"));
    arrives(&pc_clip, holds(&text("from Notes"))).await;
    // …and plain words of any app, once half a second has passed
    tokio::time::sleep(Duration::from_millis(1000)).await;
    mac_clip.copy_from_page(text("ls -la"), None);
    arrives(&pc_clip, holds(&text("ls -la"))).await;
}

/// The first walk on a Mac: with sharing paused, or its switch off for good, every copy was "from before Ithmo
/// looked", and Send clipboard called an ordinary app's plain words a password from the browser. Nothing has to
/// be read to know which app was in front when the clipboard changed.
#[tokio::test]
async fn send_clipboard_sends_what_an_ordinary_app_copied_while_sharing_was_off_on_a_mac() {
    let ithmo = Some("com.ithmo.desktop");
    let (terminal, chrome) = (Some("com.googlecode.iterm2"), Some("com.google.Chrome"));
    let mac_clip = Arc::new(MemoryClipboard::default());
    let (mine, pc_clip) = (mac_clip.clone(), Arc::new(MemoryClipboard::default()));
    let (theirs, again) = (pc_clip.clone(), mac_clip.clone());
    let mut mac = start("MacBook Pro", move |c| c.clipboard = mine).await;
    let mut pc = start("Desk PC", move |c| c.clipboard = theirs).await;
    pair(&mut mac, &mut pc).await;
    let idp = pc.id().await;
    send_mine(&mut mac, &idp, true).await;
    tokio::time::sleep(Duration::from_millis(1200)).await;
    let copied_in = async |app: Option<&str>, words: &str| {
        mac_clip.set_front(app, None);
        mac_clip.copy_from_page(text(words), None);
        tokio::time::sleep(Duration::from_millis(1100)).await;
        mac_clip.set_front(ithmo, None);
        // (who was in front in the last half second counts, too)
        tokio::time::sleep(Duration::from_millis(600)).await;
    };
    // Pressed at once, sooner than Ithmo looks by itself: it's no older than the last look (the second walk on a Mac)
    let at_once = async |mac: &TestNode, words: &str| {
        mac_clip.copy_from_page(text(words), None);
        let sent = mac.core.send_clipboard(None).await.unwrap();
        assert_eq!(sent.to, ["Desk PC"], "{words}: {sent:?}");
        arrives(&pc_clip, holds(&text(words))).await;
    };
    mac_clip.set_front(ithmo, None);
    at_once(&mac, "ls, at once").await;
    // Copied while it's shared, and only then is the switch pressed: Ithmo saw it come
    copied_in(terminal, "ls 1").await;
    arrives(&pc_clip, holds(&text("ls 1"))).await;
    mac.core.pause_clip_sync(None).await;
    assert_eq!(mac.core.send_clipboard(None).await.unwrap().to, ["Desk PC"]);
    mac.core.resume_clip_sync().await;
    tokio::time::sleep(Duration::from_millis(1100)).await;
    assert_eq!(mac.core.send_clipboard(None).await.unwrap().to, ["Desk PC"], "nothing has changed since");
    // While it's off, and after a restart with the switch still off
    mac.core.pause_clip_sync(None).await;
    for time in 1..=2 {
        for (app, words) in [(terminal, "ls 2"), (ithmo, "ls 3")] {
            copied_in(app, &format!("{words}, {time}")).await;
            assert!(!holds(&text(&format!("{words}, {time}")))(&pc_clip.current()), "it went by itself");
            let sent = mac.core.send_clipboard(None).await.unwrap();
            assert_eq!(sent.to, ["Desk PC"], "{app:?}, {time}: {sent:?}");
            arrives(&pc_clip, holds(&text(&format!("{words}, {time}")))).await;
        }
        at_once(&mac, &format!("ls, at once, {time}")).await;
        // (by the shortcut, with the browser still in front)
        mac_clip.set_front(chrome, None);
        mac_clip.copy_from_page(text("hunter21"), None);
        assert!(mac.core.send_clipboard(None).await.unwrap().private.is_some());
        copied_in(chrome, "hunter22").await;
        let asks = mac.core.send_clipboard(None).await.unwrap();
        assert!(
            asks.private.is_some_and(|p| p.guessed.is_some() && p.app.is_some()),
            "a password from Chrome's own window"
        );
        assert!(mac.core.snapshot().await.unwrap().clips.iter().all(|c| !c.preview.contains("hunter")));
        if time == 1 {
            let clip = again.clone();
            mac = opened_as(mac, "test", move |c| c.clipboard = clip).await;
            mac.wait_for("connected", common::paired_online).await;
            tokio::time::sleep(Duration::from_millis(800)).await;
            // (this one is from before it was opened)
            assert!(mac.core.send_clipboard(None).await.unwrap().private.is_some());
        }
    }
    // Back on: the terminal's is still the terminal's, and doesn't go by itself
    copied_in(terminal, "ls 4").await;
    mac.core.resume_clip_sync().await;
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert!(!holds(&text("ls 4"))(&pc_clip.current()));
    assert_eq!(mac.core.send_clipboard(None).await.unwrap().to, ["Desk PC"]);
}

/// Second look: those words stay "maybe a password" however a dictation puts them back. But somebody who copies
/// them again, now that Ithmo looks, has made a copy like any other.
#[tokio::test]
async fn words_from_before_ithmo_looked_are_judged_anew_when_somebody_copies_them_again() {
    let mac_clip = Arc::new(MemoryClipboard::default());
    mac_clip.set_front(Some("com.ithmo.desktop"), None);
    mac_clip.copy_from_page(text("ls -la"), None);
    let (mine, pc_clip) = (mac_clip.clone(), Arc::new(MemoryClipboard::default()));
    let theirs = pc_clip.clone();
    let mut mac = start("MacBook Pro", move |c| c.clipboard = mine).await;
    let mut pc = start("Desk PC", move |c| c.clipboard = theirs).await;
    pair(&mut mac, &mut pc).await;
    let idp = pc.id().await;
    send_mine(&mut mac, &idp, true).await;
    tokio::time::sleep(Duration::from_millis(1200)).await;
    mac_clip.set_front(Some("com.apple.Terminal"), Some("Terminal"));
    // One that's seen, one that's too quick for that, and one that takes longer than any we've seen
    for back_after in [700, 200, 3700] {
        mac_clip.copy_private_from("org.nspasteboard.TransientType", None);
        tokio::time::sleep(Duration::from_millis(back_after)).await;
        mac_clip.copy_from_page(text("ls -la"), None);
        tokio::time::sleep(Duration::from_millis(3900)).await;
        assert_eq!(pc_clip.current(), Read::Empty, "a dictation put them back after {back_after} ms");
    }
    // Copied again right there, and after something else
    mac_clip.copy_from_page(text("ls -la"), None);
    arrives(&pc_clip, holds(&text("ls -la"))).await;
    mac_clip.copy(text("something else"));
    arrives(&pc_clip, holds(&text("something else"))).await;
    tokio::time::sleep(Duration::from_millis(1600)).await;
    mac_clip.copy_from_page(text("ls -la"), None);
    arrives(&pc_clip, holds(&text("ls -la"))).await;
}

/// …and Windows knows whose a copy is, however old it is.
#[tokio::test]
async fn windows_knows_the_app_of_a_copy_from_before_ithmo_looked() {
    for (app, private) in [("chrome.exe", true), ("notepad.exe", false)] {
        let mac_clip = Arc::new(MemoryClipboard::that_tells());
        mac_clip.set_front(Some(app), None);
        mac_clip.copy_from_page(text("hunter22"), None);
        let mine = mac_clip.clone();
        let mut mac = start("Desk PC", move |c| c.clipboard = mine).await;
        let mut pc = start("Studio iMac", |_| {}).await;
        pair(&mut mac, &mut pc).await;
        tokio::time::sleep(Duration::from_millis(1200)).await;
        assert_eq!(mac.core.snapshot().await.unwrap().clips.is_empty(), private, "{app}");
        assert_eq!(mac.core.send_clipboard(None).await.unwrap().private.is_some(), private, "{app}");
    }
}

/// Review of item 23: private copies that follow each other quickly, the same and different ones, with another
/// one there already. Nobody was told of any of them. The newest is said, and Send anyway sends that one.
#[tokio::test]
async fn quick_private_copies_are_said_too_and_send_anyway_means_the_newest() {
    for clip in [MemoryClipboard::that_tells(), MemoryClipboard::default()] {
        let mac_clip = Arc::new(clip);
        let (mine, pc_clip) = (mac_clip.clone(), Arc::new(MemoryClipboard::default()));
        let theirs = pc_clip.clone();
        let mut mac = start("MacBook Pro", move |c| c.clipboard = mine).await;
        let mut pc = start("Desk PC", move |c| c.clipboard = theirs).await;
        pair(&mut mac, &mut pc).await;
        let idp = pc.id().await;
        send_mine(&mut mac, &idp, true).await;
        tokio::time::sleep(Duration::from_millis(800)).await;
        mac_clip.set_front(Some("com.bitwarden.desktop"), Some("Bitwarden"));
        let _ = mac.drain_logs_keeping(|_| true);
        for (gap, times) in [(0, 1), (200, 2), (200, 3), (700, 2), (700, 3), (1000, 2), (1000, 3)] {
            for differ in [false, true] {
                let which = format!("{times} times, {gap} ms apart, different: {differ}: {mac_clip:?}");
                let mut last = String::new();
                for n in 0..times {
                    tokio::time::sleep(Duration::from_millis(if n == 0 { 0 } else { gap })).await;
                    last = if differ { format!("secret {gap} {n}") } else { format!("secret {gap}") };
                    mac_clip.copy_private_text(&last);
                }
                tokio::time::sleep(Duration::from_millis(2300)).await;
                let news = said(mac.drain_logs_keeping(|e| matches!(e, Event::News(_))).1);
                let Some(News::NotShared { app, count, .. }) = news.last() else { panic!("nothing was said: {which}") };
                assert_eq!(app.as_deref(), Some("Bitwarden"), "{which}");
                assert!(news.len() <= times, "{news:?}: {which}");
                mac.core.send_private(*count).await.unwrap_or_else(|e| panic!("{e} {which}"));
                for _ in 0..100 {
                    tokio::time::sleep(Duration::from_millis(30)).await;
                    let there = portal_core::clip::ClipboardIo::read_marked(&*pc_clip).map(|(r, _)| r);
                    if matches!(&there, Some(Read::Contents { contents, .. }) if contents.text.as_ref() == Some(&last))
                    {
                        last.clear();
                        break;
                    }
                }
                assert!(last.is_empty(), "the newest one didn't arrive: {which}");
            }
        }
    }
}

/// Second look at item 23: a password from a password manager is on a Mac's clipboard, and somebody dictates into
/// another app, once and again. The words, and the password that comes back after them, are found while that app
/// is in front: nobody copied anything there. The next password from the manager is said.
#[tokio::test]
async fn dictating_over_a_password_never_says_not_shared() {
    let (mut mac, mac_clip, pc, _pc_clip) = pair_up().await;
    let idp = pc.id().await;
    send_mine(&mut mac, &idp, true).await;
    tokio::time::sleep(Duration::from_millis(800)).await;
    let _ = mac.drain_logs_keeping(|_| true);
    let mut news = async || {
        tokio::time::sleep(Duration::from_millis(2300)).await;
        said(mac.drain_logs_keeping(|e| matches!(e, Event::News(_))).1)
    };
    let (manager, chat) =
        ((Some("com.bitwarden.desktop"), Some("Bitwarden")), (Some("com.example.chat"), Some("Chat")));
    let dictates = async |back: &dyn Fn(), back_after: u64| {
        mac_clip.set_front(chat.0, chat.1);
        mac_clip.copy_private_from("org.nspasteboard.TransientType", None);
        tokio::time::sleep(Duration::from_millis(back_after)).await;
        back();
    };
    // (into the same app over an ordinary copy, before any of it)
    mac_clip.copy(text("a shopping list"));
    tokio::time::sleep(Duration::from_millis(1600)).await;
    dictates(&|| mac_clip.copy(text("a shopping list")), 700).await;
    assert!(news().await.is_empty());
    for n in 1..=2 {
        mac_clip.set_front(manager.0, manager.1);
        mac_clip.copy_private_text(&format!("secret {n}"));
        let told = news().await;
        assert!(matches!(&told[..], [News::NotShared { app: Some(a), .. }] if a == "Bitwarden"), "{n}: {told:?}");
        for back_after in [700, 600, 200, 900] {
            dictates(&|| mac_clip.copy_private_text(&format!("secret {n}")), back_after).await;
            let told = news().await;
            assert!(told.is_empty(), "password {n}, dictated over for {back_after} ms: {told:?}");
        }
    }
}

/// Five private copies from one app within ten seconds: five times the news, each about its own copy.
/// (That it's one pop-up which changes is `popup/stage.rs`'s.) Send anyway sends the one it names, and an
/// older one never.
#[tokio::test]
async fn five_private_copies_in_ten_seconds_are_said_five_times() {
    for clip in [MemoryClipboard::that_tells(), MemoryClipboard::default()] {
        let mac_clip = Arc::new(clip);
        let (mine, pc_clip) = (mac_clip.clone(), Arc::new(MemoryClipboard::default()));
        let theirs = pc_clip.clone();
        let mut mac = start("MacBook Pro", move |c| c.clipboard = mine).await;
        let mut pc = start("Desk PC", move |c| c.clipboard = theirs).await;
        pair(&mut mac, &mut pc).await;
        let idp = pc.id().await;
        send_mine(&mut mac, &idp, true).await;
        tokio::time::sleep(Duration::from_millis(800)).await;
        let _ = mac.drain_logs_keeping(|_| true);
        mac_clip.set_front(Some("com.bitwarden.desktop"), Some("Bitwarden"));
        for n in 1..=5 {
            mac_clip.copy_private_text(&format!("secret {n}"));
            // (a Mac is looked at twice a second: a copy has stayed after two seconds for certain)
            tokio::time::sleep(Duration::from_millis(2300)).await;
        }
        tokio::time::sleep(Duration::from_millis(600)).await;
        let news = said(mac.drain_logs_keeping(|e| matches!(e, Event::News(_))).1);
        let counts: Vec<u64> =
            news.iter().map(|n| if let News::NotShared { count, .. } = n { *count } else { panic!("{n:?}") }).collect();
        assert_eq!(counts.len(), 5, "{mac_clip:?}: {counts:?}");
        assert!(counts.windows(2).all(|c| c[0] < c[1]), "each its own: {counts:?}");
        let older = mac.core.send_private(counts[3]).await.unwrap_err();
        assert_eq!(older, "Something else has been copied since.");
        mac.core.send_private(counts[4]).await.unwrap();
        arrives(&pc_clip, |r| matches!(r, Read::Private { .. })).await;
        let there = portal_core::clip::ClipboardIo::read_marked(&*pc_clip).map(|(r, _)| r);
        assert!(
            matches!(&there, Some(Read::Contents { contents, .. }) if contents.text.as_deref() == Some("secret 5")),
            "{there:?}"
        );
    }
}

/// "Send anyway" (Mission 11 §7.2): that one copy, read at the press, to the person's own
/// computers only, and it arrives marked private there too.
#[tokio::test]
async fn a_private_copy_goes_when_the_person_says_so() {
    let (mut mac, mac_clip, mut pc, pc_clip) = pair_up().await;
    let idp = pc.id().await;
    mac_clip.copy_private_text("hunter2");
    let refused = mac.core.send_clipboard(None).await.unwrap();
    let count = refused.private.expect("it's private").count;
    // Somebody else's computer never gets one
    mac.core.set_yours(&idp, false).await;
    mac.wait_for("not mine", |s| s.peers.iter().any(|p| p.yours == Some(false))).await;
    let err = mac.core.send_private(count).await.unwrap_err();
    assert!(err.contains("your own computers"), "{err}");
    mac.core.set_yours(&idp, true).await;
    mac.wait_for("mine", |s| s.peers.iter().any(|p| p.yours == Some(true))).await;

    let sent = mac.core.send_private(count).await.unwrap();
    assert_eq!(sent.to, ["Desk PC"]);
    arrives(&pc_clip, |r| matches!(r, Read::Private { .. })).await;
    let hunter2 =
        |r: &Read| matches!(r, Read::Contents { contents, .. } if contents.text.as_deref() == Some("hunter2"));
    assert!(portal_core::clip::ClipboardIo::read_marked(&*pc_clip).is_some_and(|(r, _)| hunter2(&r)));
    for node in [&mut mac, &mut pc] {
        let logs = node.drain_logs();
        assert!(!logs.iter().any(|l| l.contains("hunter2")), "never in the log: {logs:?}");
    }
    // A picture too
    let picture = Contents { png: Some(png_of(3)), ..Default::default() };
    mac_clip.copy_private_contents(picture.clone(), None);
    let count = mac.core.send_clipboard(None).await.unwrap().private.unwrap().count;
    mac.core.send_private(count).await.unwrap();
    let same = |r: &Read| matches!(r, Read::Contents { contents, .. } if contents.png == picture.png);
    let until = std::time::Instant::now() + Duration::from_secs(5);
    while !portal_core::clip::ClipboardIo::read_marked(&*pc_clip).is_some_and(|(r, _)| same(&r)) {
        assert!(std::time::Instant::now() < until, "the picture arrives as well");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    // Something else has been copied since: the key meant the other one
    mac_clip.copy(text("a shopping list"));
    assert_eq!(mac.core.send_private(count).await.unwrap_err(), "Something else has been copied since.");
}

/// Mission 12, item 19: "I've copied an image on the Mac, but it hasn't come through to the PC." It was
/// copied in Finder: as a file. One picture goes as the picture now, once, up to the limit; everything
/// else stays, and Send clipboard offers it.
#[tokio::test]
async fn one_picture_file_goes_as_a_picture_and_other_files_wait_for_send_clipboard() {
    let (mut mac, mac_clip, mut pc, pc_clip) = pair_up().await;
    sync_both(&mut mac, &mut pc).await;
    let dir = tempfile::tempdir().unwrap();
    let at = |name: &str| dir.path().join(name);
    let (shot, photo, plan, large) = (at("Screenshot.png"), at("beach.jpg"), at("plan.pdf"), at("Scan.png"));
    std::fs::write(&shot, png_of(40)).unwrap();
    image::RgbImage::from_fn(64, 48, |x, y| image::Rgb([x as u8 * 3, y as u8 * 4, 90])).save(&photo).unwrap();
    std::fs::write(&plan, "%PDF").unwrap();
    std::fs::write(&large, [png_of(4), vec![0; clip::IMAGE_LIMIT]].concat()).unwrap();

    mac_clip.copy_files(vec![shot.clone()]);
    arrives(&pc_clip, |r| matches!(r, Read::Contents { contents, .. } if contents.png == Some(png_of(40)))).await;
    mac_clip.copy_files(vec![photo.clone()]);
    let size = |r: &Read| match r {
        Read::Contents { contents, .. } => contents.png.as_deref().and_then(portal_sys::clipboard::convert::png_size),
        _ => None,
    };
    arrives(&pc_clip, |r| size(r) == Some((64, 48))).await;
    let s = mac.wait_for("in Recent, too", |s| s.clips.len() == 2).await;
    assert!(s.clips.iter().all(|c| c.kind == "image"), "{:?}", s.clips);

    pc_clip.copy(text("what the PC has now"));
    arrives(&mac_clip, holds(&text("what the PC has now"))).await;
    for files in [vec![shot.clone(), photo.clone()], vec![plan], vec![large], vec![dir.path().to_path_buf()]] {
        mac_clip.copy_files(files.clone());
        tokio::time::sleep(Duration::from_millis(1300)).await;
        assert!(holds(&text("what the PC has now"))(&pc_clip.current()), "{files:?}: {:?}", pc_clip.current());
        assert_eq!(mac.core.send_clipboard(None).await.unwrap().files, files, "Send clipboard offers them");
    }
    // Not to a computer it isn't shared with
    let idp = pc.id().await;
    send_mine(&mut mac, &idp, false).await;
    mac_clip.copy_files(vec![shot]);
    tokio::time::sleep(Duration::from_millis(1300)).await;
    assert!(holds(&text("what the PC has now"))(&pc_clip.current()));
    // …but with Send clipboard it goes there, as a picture as well
    let sent = mac.core.send_clipboard(None).await.unwrap();
    assert!(sent.files.is_empty() && sent.said.starts_with("Sent to Desk PC (image"), "{sent:?}");
    arrives(&pc_clip, |r| matches!(r, Read::Contents { contents, .. } if contents.png == Some(png_of(40)))).await;
}

/// Closed and opened again, as this version of Ithmo.
async fn opened_as(node: TestNode, version: &str, tweak: impl FnOnce(&mut portal_core::node::Config)) -> TestNode {
    node.core.shutdown_for(portal_core::transfer::journal::Stopped::Quit).await;
    let TestNode { dir, name, port, .. } = node;
    common::start_in(&name, dir, |c| {
        (c.port, c.app_version) = (port, version.into());
        tweak(c);
    })
    .await
}

/// Second look at item 19: the owner's own case, a screenshot on a Mac's Desktop. macOS asks before Ithmo may read
/// there, so the first one waits for Send clipboard. From then on they go by themselves, also after a restart; a
/// new version has to be allowed anew. Where things arrive that's so once something has.
#[tokio::test]
async fn pictures_on_the_desktop_go_by_themselves_once_that_was_opened_also_after_a_restart() {
    let home = tempfile::tempdir().unwrap();
    let shot = |place: &str, n: u32| {
        std::fs::create_dir_all(home.path().join(place)).unwrap();
        let path = home.path().join(place).join(format!("Screenshot {n}.png"));
        std::fs::write(&path, png_of(n)).unwrap();
        path
    };
    let (mac_clip, pc_clip) = (Arc::new(MemoryClipboard::default()), Arc::new(MemoryClipboard::default()));
    let on_mac = |c: &mut portal_core::node::Config| {
        (c.clipboard, c.guarded_home) = (mac_clip.clone(), Some(home.path().into()));
        c.receive_dir = Some(home.path().join("Downloads"));
    };
    let theirs = pc_clip.clone();
    let mut mac = start("MacBook Pro", |c| {
        on_mac(c);
        c.app_version = "0.6.0-beta.6".into();
    })
    .await;
    let mut pc = start("Desk PC", move |c| c.clipboard = theirs).await;
    pair(&mut mac, &mut pc).await;
    let idp = pc.id().await;
    send_mine(&mut mac, &idp, true).await;
    tokio::time::sleep(Duration::from_millis(800)).await;
    let waits = async |path| {
        pc_clip.copy(text("what the PC has now"));
        mac_clip.copy_files(vec![path]);
        tokio::time::sleep(Duration::from_millis(1500)).await;
        holds(&text("what the PC has now"))(&pc_clip.current())
    };
    let comes = async |n: u32| {
        arrives(&pc_clip, |r| matches!(r, Read::Contents { contents, .. } if contents.png == Some(png_of(n)))).await;
    };
    // It's said each time, with the key that sends it. (Not with "Say when a copy isn't shared" off, and not of a file
    // that wouldn't go by itself anywhere)
    let news = |mac: &mut TestNode| said(mac.drain_logs_keeping(|e| matches!(e, Event::News(_))).1);
    let _ = news(&mut mac);
    for n in [39, 40] {
        assert!(waits(shot("Desktop", n)).await, "macOS would ask because of a copy in Finder");
        let why = "It’s on the Desktop, where macOS asks first".to_owned();
        assert_eq!(news(&mut mac), [News::NotSynced { why, file: false }], "picture {n}");
    }
    mac.core.update_settings(SettingsPatch { say_not_shared: Some(false), ..Default::default() }).await;
    assert!(waits(shot("Desktop", 41)).await);
    assert_eq!(news(&mut mac), []);
    mac.core.update_settings(SettingsPatch { say_not_shared: Some(true), ..Default::default() }).await;
    let plan = home.path().join("Desktop/plan.pdf");
    std::fs::write(&plan, "%PDF").unwrap();
    assert!(waits(plan).await && news(&mut mac).is_empty());
    assert!(waits(shot("Desktop", 41)).await);
    let _ = news(&mut mac);
    // "Send it now" is Send clipboard: it sends the picture and opens the place
    assert!(mac.core.send_clipboard(None).await.unwrap().files.is_empty());
    comes(41).await;
    for (version, n, goes) in [("0.6.0-beta.6", 42, true), ("0.6.0-beta.6", 43, true), ("0.6.0-beta.7", 44, false)] {
        mac = opened_as(mac, version, on_mac).await;
        mac.wait_for("connected", common::paired_online).await;
        tokio::time::sleep(Duration::from_millis(800)).await;
        assert_eq!(waits(shot("Desktop", n)).await, !goes, "{version}, picture {n}");
    }
    // Something arrives in Downloads: Ithmo has put it there itself, and the folder can be read
    assert!(waits(shot("Downloads", 45)).await);
    let plan = pc.dir.path().join("plan.pdf");
    std::fs::write(&plan, "%PDF").unwrap();
    pc.core.send(&mac.id().await, vec![plan]).await.unwrap();
    mac.wait_for("the offer", |s| s.transfer().is_some_and(|t| t.phase == TransferPhase::Offered)).await;
    mac.accept(false).await;
    mac.wait_for("saved", |s| s.transfer().is_some_and(|t| t.phase == TransferPhase::Done)).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(!waits(shot("Downloads", 46)).await);
    comes(46).await;
    assert!(waits(shot("Desktop", 47)).await, "and no other place with it");
}

/// An app writes one thing after the other, and on a Mac nothing says that there's more to come: a look in between
/// found the first of two files, and sent it as a picture. A password's mark can be the last of them.
#[tokio::test]
async fn a_copy_thats_still_being_written_is_read_once_its_all_there() {
    let dir = tempfile::tempdir().unwrap();
    let files = ["one.png", "two.png"].map(|name| dir.path().join(name));
    files.iter().for_each(|f| std::fs::write(f, png_of(40)).unwrap());
    for clip in [MemoryClipboard::that_tells(), MemoryClipboard::default()] {
        let mac_clip = Arc::new(clip);
        let (mine, pc_clip) = (mac_clip.clone(), Arc::new(MemoryClipboard::default()));
        let theirs = pc_clip.clone();
        let mut mac = start("MacBook Pro", move |c| c.clipboard = mine).await;
        let mut pc = start("Desk PC", move |c| c.clipboard = theirs).await;
        pair(&mut mac, &mut pc).await;
        let idp = pc.id().await;
        send_mine(&mut mac, &idp, true).await;
        tokio::time::sleep(Duration::from_millis(800)).await;
        pc_clip.copy(text("what the PC has now"));
        let mark = Read::Private { marker: "org.nspasteboard.ConcealedType".into(), source: None };
        for (what, whole) in [("two files", Read::Files(files.to_vec())), ("a password", mark)] {
            // (wherever between two looks it falls)
            for nth in 0..12 {
                match &whole {
                    Read::Files(all) => mac_clip.copy_files(all[..1].to_vec()),
                    _ => mac_clip.copy_from_page(text(&format!("hunter {nth}")), None),
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
                mac_clip.goes_on(whole.clone());
                tokio::time::sleep(Duration::from_millis(995)).await;
                let there = pc_clip.current();
                assert!(holds(&text("what the PC has now"))(&there), "{what}, time {nth}: {there:?}: {mac_clip:?}");
            }
        }
        mac_clip.copy(text("and what's whole goes as ever"));
        arrives(&pc_clip, holds(&text("and what's whole goes as ever"))).await;
    }
}

/// "Put on Shelf", for what's on the clipboard: text only, and one marked private stays locked.
#[tokio::test]
async fn what_is_on_the_clipboard_can_wait_on_the_shelf() {
    let (mut mac, mac_clip, _pc, _pc_clip) = pair_up().await;
    mac_clip.copy(text("the address"));
    assert!(mac.core.can_go_on_shelf().await);
    mac.core.clip_to_shelf(None).await.unwrap();
    mac_clip.copy_private_text("hunter2");
    let count = mac.core.send_clipboard(None).await.unwrap().private.unwrap().count;
    mac.core.clip_to_shelf(Some(count)).await.unwrap();
    let s = mac.wait_for("both are there", |s| s.shelf.len() == 2).await;
    let private: Vec<bool> = s.shelf.iter().map(|i| i.private).collect();
    assert_eq!(private.iter().filter(|p| **p).count(), 1, "{:?}", s.shelf);
    assert_eq!(mac.core.clip_to_shelf(Some(count - 1)).await.unwrap_err(), "Something else has been copied since.");
    mac_clip.copy_files(vec!["/tmp/plan.pdf".into()]);
    assert!(!mac.core.can_go_on_shelf().await);
    assert_eq!(mac.core.clip_to_shelf(None).await.unwrap_err(), "Only text goes on the Shelf.");
}

fn png_of(n: u32) -> Vec<u8> {
    let mut out = Vec::new();
    let mut e = png::Encoder::new(&mut out, n, n);
    e.set_color(png::ColorType::Rgba);
    let mut w = e.write_header().unwrap();
    w.write_image_data(&vec![200; (n * n * 4) as usize]).unwrap();
    drop(w);
    out
}

/// A picture that can't be squeezed any smaller, `mb` megabytes of it.
fn picture(mb: usize) -> Contents {
    let mut x = 7u32;
    let png = std::iter::repeat_with(|| {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        x as u8
    });
    Contents { png: Some(png.take(mb * 1024 * 1024).collect()), ..Default::default() }
}

/// The Mac and the PC with a network of `rate` bytes a second between them: every connection goes
/// through it (each is known to the other only by the relay's address).
async fn through(rate: u64) -> (TestNode, Arc<MemoryClipboard>, TestNode, Arc<MemoryClipboard>, Relay) {
    let (mac_clip, pc_clip) = (Arc::new(MemoryClipboard::default()), Arc::new(MemoryClipboard::default()));
    let (a, b) = (mac_clip.clone(), pc_clip.clone());
    let mut mac = start("MacBook Pro", move |c| c.clipboard = a).await;
    let relay = Relay::start(mac.addr().parse().unwrap(), Shape { rate, ..Default::default() }).await;
    let deaf = |c: &mut portal_core::Config| {
        c.port = common::free_tcp_port();
        c.fault_listen_after = Some(Duration::from_secs(3600));
    };
    let mut pc = start("Desk PC", |c| c.clipboard = b.clone()).await;
    pair_via(&mut mac, &mut pc, &relay.addr.to_string()).await;
    pc.core.shutdown().await;
    common::set_known_addrs(pc.dir.path(), &[relay.addr.to_string()]);
    let mut pc = common::start_in("Desk PC", pc.dir, |c| {
        deaf(c);
        c.clipboard = b;
    })
    .await;
    pc.wait_for("back through the relay", common::paired_online).await;
    mac.wait_for("the PC", common::paired_online).await;
    (mac, mac_clip, pc, pc_clip, relay)
}

/// Mission 12, item 18: "Send clipboard" is there while something is being sent, too. The copy doesn't wait
/// for the transfer: from the computer that sends it, and from the one that gets it.
#[tokio::test(flavor = "multi_thread")]
async fn send_clipboard_arrives_while_a_large_transfer_goes_on() {
    let (mut mac, mac_clip, mut pc, pc_clip, _relay) = through(4_000_000).await;
    let (to_pc, to_mac) = (pc.id().await, mac.id().await);
    pc.core.set_incoming(&to_mac, portal_core::model::Incoming::Always).await;
    let file = mac.dir.path().join("a lot.bin");
    std::fs::write(&file, vec![7u8; 60 * 1024 * 1024]).unwrap();
    mac.core.send(&to_pc, vec![file]).await.unwrap();
    let under_way = |s: &portal_core::events::Snapshot| {
        s.transfer().is_some_and(|t| t.phase == TransferPhase::Running && t.bytes > 0)
    };
    mac.wait_for("it's being sent", under_way).await;
    pc.wait_for("it's coming in", under_way).await;
    let (began, one) = (std::time::Instant::now(), mac.core.link_stats().await.since);
    let there = bytes(&pc).await;

    mac_clip.copy(text("from the one that sends"));
    mac.core.send_clipboard(Some(vec![to_pc])).await.unwrap();
    arrives(&pc_clip, holds(&text("from the one that sends"))).await;
    pc_clip.copy(text("from the one that gets it"));
    pc.core.send_clipboard(Some(vec![to_mac])).await.unwrap();
    arrives(&mac_clip, holds(&text("from the one that gets it"))).await;
    for node in [&mac, &pc] {
        assert!(under_way(&node.core.snapshot().await.unwrap()), "both arrived while it goes on");
    }
    // …on the connection that's there, and the transfer goes as fast as before: also under a picture,
    // which takes its share for a moment
    let shot = picture(2);
    mac_clip.copy(shot.clone());
    mac.core.send_clipboard(Some(vec![pc.id().await])).await.unwrap();
    for _ in 0..200 {
        if matches!(pc_clip.current(), Read::Contents { contents, .. } if contents.png == shot.png) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(holds(&shot)(&pc_clip.current()), "the picture arrived, too");
    let (moved, took) = (bytes(&pc).await - there, began.elapsed().as_secs_f64());
    let rate = (moved + 2 * 1024 * 1024) as f64 / took / 1e6;
    assert!(rate > 2.4, "of 4 MB/s together only {rate:.1}: {moved} bytes in {took:.1} s");
    assert_eq!(mac.core.link_stats().await.since, one, "another connection");
}

/// So much of its transfer has arrived there.
async fn bytes(node: &TestNode) -> u64 {
    node.core.snapshot().await.unwrap().transfer().map_or(0, |t| t.bytes)
}

/// Review of Mission 11 §12.5: whoever got a large copy never spoke, so the one that sent it took
/// the connection for dead after ten quiet seconds, and the rest of the picture was dropped. "Sent",
/// it said.
#[tokio::test(flavor = "multi_thread")]
async fn a_large_picture_on_a_slow_network_arrives_on_the_connection_it_set_out_on() {
    let (mac, mac_clip, pc, pc_clip, _relay) = through(2_000_000).await;
    let before = mac.core.link_stats().await.since;
    tokio::time::sleep(Duration::from_secs(8)).await; // (nobody has said anything for a while)
    let shot = picture(16);
    mac_clip.copy(shot.clone());
    mac.core.send_clipboard(Some(vec![pc.id().await])).await.unwrap();
    let until = std::time::Instant::now() + Duration::from_secs(40);
    while !matches!(pc_clip.current(), Read::Contents { contents, .. } if contents.png == shot.png) {
        assert!(std::time::Instant::now() < until, "it never came");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(before, mac.core.link_stats().await.since, "the connection was fine");
}

/// …and when the connection really goes under a copy, it goes again on the next one.
#[tokio::test(flavor = "multi_thread")]
async fn a_copy_whose_connection_breaks_goes_again() {
    let (mut mac, mac_clip, pc, pc_clip, _relay) = through(2_000_000).await;
    // (that the PC wanted to pair can still be waiting to be heard: once in six runs on a busy Mac)
    let _ = mac.drain_logs_keeping(|_| true);
    let shot = picture(6);
    mac_clip.copy(shot.clone());
    mac.core.send_clipboard(Some(vec![pc.id().await])).await.unwrap();
    tokio::time::sleep(Duration::from_millis(900)).await;
    pc.core.fault_drop_links().await;
    let until = std::time::Instant::now() + Duration::from_secs(25);
    while !matches!(pc_clip.current(), Read::Contents { contents, .. } if contents.png == shot.png) {
        assert!(std::time::Instant::now() < until, "it never came: {:#?}", mac.drain_logs());
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let news = said(mac.drain_logs_keeping(|e| matches!(e, Event::News(_))).1);
    assert!(news.is_empty(), "nothing to say: {news:?}");
}
