//! A program that types by way of the clipboard (dictation, Mission 11 §7.3):
//! it puts its text there, marked private, and half a second to a second later
//! what was there before. Neither is a copy that a person made: nothing is
//! sent, and nothing is said. Plays what the owner's PC logged.

mod common;

use std::sync::Arc;
use std::time::Duration;

use common::{TestNode, Transfers, pair, paired_online, start, start_in};
use portal_core::clip::{Contents, MemoryClipboard, Read};
use portal_core::events::{Event, Snapshot, TransferPhase};
use portal_core::news::News;
use portal_core::transfer::journal::Stopped;

const MARK: &str = "ExcludeClipboardContentFromMonitorProcessing";

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

fn text(s: &str) -> Contents {
    Contents { text: Some(s.into()), ..Default::default() }
}

fn screenshot() -> Contents {
    let png = portal_sys::clipboard::convert::png_from_rgba(64, 64, &vec![200; 64 * 64 * 4]).unwrap();
    Contents { png: Some(png), ..Default::default() }
}

fn holds(clip: &MemoryClipboard, c: &Contents) -> bool {
    matches!(clip.current(), Read::Contents { contents, .. } if contents == *c)
}

/// A Mac and a PC; the PC's copies go to the Mac by themselves.
struct Two {
    mac: TestNode,
    on_mac: Arc<MemoryClipboard>,
    pc: TestNode,
    on_pc: Arc<MemoryClipboard>,
}

async fn two() -> Two {
    two_with(MemoryClipboard::default()).await
}

/// `on_pc`: a clipboard that tells of its changes, as Windows' does, or one that's asked.
async fn two_with(on_pc: MemoryClipboard) -> Two {
    let (on_mac, on_pc) = (Arc::new(MemoryClipboard::default()), Arc::new(on_pc));
    let (a, b) = (on_mac.clone(), on_pc.clone());
    let mut mac = start("MacBook Pro", move |c| c.clipboard = a).await;
    let mut pc = start("Desk PC", move |c| c.clipboard = b).await;
    pair(&mut mac, &mut pc).await;
    let mut two = Two { mac, on_mac, pc, on_pc };
    let mac_id = two.mac.id().await;
    two.pc.core.set_clip_sync(&mac_id, true).await;
    two.pc.wait_for("it shares its copies", |s| s.peers.iter().any(|p| p.clip.as_ref().is_some_and(|c| c.mine))).await;
    tokio::time::sleep(ms(600)).await;
    two
}

/// Closed and opened again, with what was on its clipboard still there.
async fn reopen(node: TestNode, clip: &Arc<MemoryClipboard>) -> TestNode {
    node.core.shutdown_for(Stopped::Quit).await;
    let TestNode { dir, name, port, .. } = node;
    let clip = clip.clone();
    start_in(&name, dir, |c| {
        c.port = port;
        c.clipboard = clip;
    })
    .await
}

impl Two {
    async fn mac_gets(&self, c: &Contents) {
        for _ in 0..100 {
            if holds(&self.on_mac, c) {
                return;
            }
            tokio::time::sleep(ms(50)).await;
        }
        panic!("it never came to the Mac: {:?}", self.on_mac.current());
    }

    async fn connected(&mut self) {
        self.mac.wait_for("connected", paired_online).await;
        self.pc.wait_for("connected", paired_online).await;
        tokio::time::sleep(ms(700)).await; // the first look at the clipboard
    }

    /// Dictates a sentence on the PC; what was there comes back after this long.
    async fn dictate(&self, was_there: &Contents, back_after: Duration) {
        self.on_pc.copy_private_from(MARK, None);
        tokio::time::sleep(back_after).await;
        self.on_pc.copy(was_there.clone());
    }

    /// One sentence, and what was there comes back after this long: the Mac keeps what it had.
    async fn dictating_once_changes_nothing(&mut self, was_there: &Contents, back_after: Duration) {
        let on_the_mac = text("what the Mac has now");
        self.on_mac.copy(on_the_mac.clone());
        tokio::time::sleep(ms(600)).await;
        self.dictate(was_there, back_after).await;
        tokio::time::sleep(ms(2000)).await;
        assert!(holds(&self.on_mac, &on_the_mac), "after {back_after:?}: {:?}", self.pc.drain_logs());
    }

    /// Twice, as fast and as slow as in the log. The Mac keeps what it had,
    /// the PC's Recent stays as it is, and nobody is told anything.
    async fn dictating_changes_nothing(&mut self, was_there: &Contents) {
        let on_the_mac = text("what the Mac has now");
        self.on_mac.copy(on_the_mac.clone());
        tokio::time::sleep(ms(600)).await;
        // (a Mac looks twice a second: on a busy one that's later than the 0.6 s)
        let seen = |s: &Snapshot| s.clips.first().is_some_and(|c| c.preview.contains("what the Mac has now"));
        self.mac.wait_for("its own copy in Recent", seen).await;
        let recent = |s: Snapshot| s.clips.iter().map(|c| (c.id, c.at_ms)).collect::<Vec<_>>();
        let before = (recent(self.mac.core.snapshot().await.unwrap()), recent(self.pc.core.snapshot().await.unwrap()));
        self.pc.drain_logs_keeping(|_| false);
        for back_after in [ms(500), ms(1000)] {
            self.dictate(was_there, back_after).await;
            tokio::time::sleep(ms(2500)).await;
        }
        assert!(holds(&self.on_mac, &on_the_mac), "the Mac's clipboard was replaced: {:?}", self.on_mac.current());
        let s = self.pc.core.snapshot().await.unwrap();
        assert_eq!((recent(self.mac.core.snapshot().await.unwrap()), recent(s)), before, "Recent");
        let (lines, notices) = self.pc.drain_logs_keeping(|e| matches!(e, Event::News(_)));
        assert!(notices.is_empty(), "{notices:?}");
        assert!(!lines.iter().any(|l| l.starts_with("clipboard")), "a line for each sentence dictated: {lines:#?}");
    }
}

/// The PC's log: a screenshot from eleven minutes before went to the Mac once
/// more, 50 s after Ithmo had been opened again, because somebody dictated.
#[tokio::test]
async fn a_picture_from_before_ithmo_was_opened_isnt_sent_by_dictating() {
    let mut t = two().await;
    t.on_pc.copy(screenshot());
    t.mac_gets(&screenshot()).await;
    t.pc = reopen(t.pc, &t.on_pc).await;
    t.connected().await;
    t.dictating_changes_nothing(&screenshot()).await;
}

/// The same with something copied while the other computer was away.
#[tokio::test]
async fn what_was_copied_while_the_other_was_away_isnt_sent_by_dictating() {
    let mut t = two().await;
    t.mac.core.shutdown_for(Stopped::Quit).await;
    t.pc.wait_for("the Mac is away", |s| !paired_online(s)).await;
    t.on_pc.copy(screenshot());
    t.pc.wait_for("it's in Recent", |s| !s.clips.is_empty()).await;
    t.mac = reopen(t.mac, &t.on_mac).await;
    t.connected().await;
    t.dictating_changes_nothing(&screenshot()).await;
}

/// …and with something copied while sharing was switched off.
#[tokio::test]
async fn what_was_copied_while_sharing_was_off_isnt_sent_by_dictating() {
    let mut t = two().await;
    t.pc.core.pause_clip_sync(None).await;
    t.pc.wait_for("off", |s| s.me.clipboard_paused.is_some()).await;
    t.on_pc.copy(text("not for the Mac"));
    tokio::time::sleep(ms(700)).await;
    t.pc.core.resume_clip_sync().await;
    t.pc.wait_for("on", |s| s.me.clipboard_paused.is_none()).await;
    tokio::time::sleep(ms(700)).await;
    t.dictating_changes_nothing(&text("not for the Mac")).await;
}

/// What was on the clipboard before Ithmo was opened isn't a new copy either,
/// however soon the other computer is there.
#[tokio::test]
async fn what_was_there_when_ithmo_was_opened_isnt_sent() {
    let mut t = two().await;
    t.pc.core.shutdown_for(Stopped::Quit).await;
    t.on_pc.copy(text("copied while Ithmo was closed"));
    // (another program holds the clipboard, until the two are connected)
    t.on_pc.busy_for(4);
    t.pc = reopen(t.pc, &t.on_pc).await;
    t.connected().await;
    tokio::time::sleep(ms(2500)).await;
    assert_eq!(t.on_mac.current(), Read::Empty);
    // The next one is
    t.on_pc.copy(text("copied now"));
    t.mac_gets(&text("copied now")).await;
}

/// "Not shared" is for a person who copied something private: it waits until
/// the copy has stayed for a second and a half.
#[tokio::test]
async fn a_private_copy_that_stays_is_said_after_a_second_and_a_half() {
    let mut t = two().await;
    let said = |t: &mut Two| {
        let (_, events) = t.pc.drain_logs_keeping(|e| matches!(e, Event::News(_)));
        events.into_iter().filter_map(|e| if let Event::News(n) = e { Some(*n) } else { None }).collect::<Vec<News>>()
    };
    t.on_pc.copy_private_from(MARK, Some("keepassxc.exe"));
    tokio::time::sleep(ms(1300)).await;
    assert!(said(&mut t).is_empty(), "too soon to tell");
    tokio::time::sleep(ms(1500)).await;
    let news = said(&mut t);
    assert!(matches!(&news[..], [News::NotShared { app: Some(app), .. }] if app == "KeePassXC"), "{news:?}");

    // Somebody dictates over the password, which then comes back, private as
    // it was and without its app's name (nine times in the log). So quickly,
    // sometimes, that no look falls in between.
    for back_after in [ms(20), ms(500), ms(1000)] {
        t.on_pc.copy_private_from(MARK, Some("dictation.exe"));
        tokio::time::sleep(back_after).await;
        t.on_pc.copy_private_from(MARK, None);
        tokio::time::sleep(ms(2500)).await;
        assert!(said(&mut t).is_empty(), "nobody copied anything");
    }
    assert_eq!(t.on_mac.current(), Read::Empty);
}

/// Mission 12, item 3: five times in the PC's logs of 25 and 26 December an old copy went
/// over again by itself, always when nothing had been copied for two minutes. Ithmo looked
/// once a second by then, and the dictated words are there for half a second: it never saw
/// them, and what came back looked like a new copy.
#[tokio::test]
async fn an_old_copy_never_goes_again_because_somebody_dictates_after_three_quiet_minutes() {
    for clip in [MemoryClipboard::that_tells(), MemoryClipboard::default()] {
        let mut t = two_with(clip).await;
        for old in [text("copied three minutes ago"), screenshot()] {
            t.on_pc.copy(old.clone());
            t.mac_gets(&old).await;
            t.pc.wait_for("in Recent", |s| !s.clips.is_empty()).await;
            t.on_mac.copy(text("what the Mac has now"));
            tokio::time::sleep(ms(1100)).await;
            t.pc.drain_logs_keeping(|_| false);
            // (wherever between two looks it falls)
            for nth in 0..6 {
                t.pc.core.fault_quiet_clipboard(Duration::from_secs(180)).await;
                tokio::time::sleep(ms(1050 + 170 * nth)).await;
                t.dictate(&old, ms(400)).await;
            }
            tokio::time::sleep(ms(2000)).await;
            assert!(holds(&t.on_mac, &text("what the Mac has now")), "{:?}: {:?}", t.on_pc, t.pc.drain_logs());
            let (_, news) = t.pc.drain_logs_keeping(|e| matches!(e, Event::News(_)));
            assert!(news.is_empty(), "nobody copied anything: {news:?}");
        }
        // The same thing copied once more, by a person: that's a new copy
        t.pc.core.fault_quiet_clipboard(Duration::from_secs(180)).await;
        t.on_pc.copy(screenshot());
        t.mac_gets(&screenshot()).await;
    }
}

/// The second way it happened (26 December, 08:34, 08:38 and 08:40): Copy on Received puts
/// the file there and its picture; the dictation app puts back the picture alone. It went
/// back to the Mac it had come from. What Ithmo put there is never a copy of a person's,
/// whole or in part.
#[tokio::test]
async fn a_picture_that_arrived_and_was_copied_never_goes_back_by_dictating() {
    for clip in [MemoryClipboard::that_tells(), MemoryClipboard::default()] {
        let mut t = two_with(clip).await;
        let shot = t.mac.dir.path().join("Screenshot 1.png");
        std::fs::write(&shot, screenshot().png.unwrap()).unwrap();
        t.mac.core.send(&t.pc.id().await, vec![shot]).await.unwrap();
        t.pc.wait_for("the offer", |s| s.transfer().is_some_and(|t| t.phase == TransferPhase::Offered)).await;
        t.pc.accept(false).await;
        let s = t.pc.wait_for("saved", |s| s.transfer().is_some_and(|t| t.phase == TransferPhase::Done)).await;
        t.pc.core.copy_received(s.transfer().unwrap().id).await.unwrap();
        assert!(matches!(t.on_pc.current(), Read::Files(_)) && t.on_pc.picture().is_some());
        // One picture file goes across by itself (item 19), but not one that Ithmo put there
        tokio::time::sleep(ms(1500)).await;
        assert_eq!(t.on_mac.current(), Read::Empty, "it went back to where it came from");
        // Soon after, and once more; and by one that takes longer than any we've seen
        for back_after in [ms(500), ms(400), ms(3600)] {
            t.dictating_once_changes_nothing(&screenshot(), back_after).await;
        }
    }
}

/// Review of item 19: Ithmo looks at the clipboard in the moment between Copy on Received putting the file
/// there and saying so. It's one picture file then, and nobody's own copy.
#[tokio::test]
async fn copy_on_a_delivery_never_sends_it_back_however_long_the_clipboard_takes() {
    for clip in [MemoryClipboard::that_tells(), MemoryClipboard::default()] {
        let mut t = two_with(clip).await;
        let shot = t.mac.dir.path().join("Screenshot 1.png");
        std::fs::write(&shot, screenshot().png.unwrap()).unwrap();
        t.mac.core.send(&t.pc.id().await, vec![shot]).await.unwrap();
        t.pc.wait_for("the offer", |s| s.transfer().is_some_and(|t| t.phase == TransferPhase::Offered)).await;
        t.pc.accept(false).await;
        let s = t.pc.wait_for("saved", |s| s.transfer().is_some_and(|t| t.phase == TransferPhase::Done)).await;
        t.on_pc.slow_to_write(1500);
        t.pc.core.copy_received(s.transfer().unwrap().id).await.unwrap();
        tokio::time::sleep(ms(1500)).await;
        assert_eq!(t.on_mac.current(), Read::Empty, "it went back to where it came from");
    }
}

/// Review of item 3: an app that changes the clipboard twice for one copy, a few milliseconds apart. Somebody
/// copies the same words in it once more, since the other computer has something else by now. (On a Mac nothing
/// tells that from a dictation between two looks: see the next one. There it isn't sent once more.)
#[tokio::test]
async fn copied_once_more_in_an_app_that_changes_the_clipboard_twice_goes_again() {
    let t = two_with(MemoryClipboard::that_tells()).await;
    for n in 1..=3 {
        t.on_mac.copy(text("what the Mac has now"));
        tokio::time::sleep(ms(1700)).await;
        t.on_pc.copy(text("the same words"));
        tokio::time::sleep(ms(5)).await;
        t.on_pc.copy(text("the same words"));
        tokio::time::sleep(ms(1700)).await;
        assert!(holds(&t.on_mac, &text("the same words")), "time {n}: {:?}", t.on_pc);
    }
}

/// Second look at item 3: the copy that's there took two changes, and so does a dictation that nobody saw. It
/// counted as the same app copying once more, and the old copy went again by itself.
#[tokio::test]
async fn a_copy_that_took_two_changes_never_goes_again_because_somebody_dictates() {
    for clip in [MemoryClipboard::that_tells(), MemoryClipboard::default()] {
        let t = two_with(clip).await;
        let old = text("copied a while ago");
        t.on_pc.copy(old.clone());
        tokio::time::sleep(ms(5)).await;
        t.on_pc.copy(old.clone());
        t.mac_gets(&old).await;
        t.on_mac.copy(text("what the Mac has now"));
        tokio::time::sleep(ms(1100)).await;
        // (wherever between two looks it falls)
        for nth in 0..12 {
            t.dictate(&old, ms(250 + 50 * (nth % 4))).await;
            tokio::time::sleep(ms(1050 + 170 * nth)).await;
            assert!(holds(&t.on_mac, &text("what the Mac has now")), "dictation {nth}: {:?}", t.on_pc);
        }
    }
}

/// Dictated words that are there for longer than most, 1.3 s: nobody copied them, whenever Ithmo happens to look.
#[tokio::test]
async fn dictated_words_that_stay_a_little_longer_arent_said_either() {
    for clip in [MemoryClipboard::that_tells(), MemoryClipboard::default()] {
        let mut t = two_with(clip).await;
        t.on_pc.copy(text("what was there"));
        t.mac_gets(&text("what was there")).await;
        let _ = t.pc.drain_logs_keeping(|_| true);
        for n in 0..6 {
            tokio::time::sleep(ms(700 + 90 * n)).await;
            t.on_pc.copy_private_from(MARK, None);
            tokio::time::sleep(ms(1300)).await;
            t.on_pc.copy(text("what was there"));
        }
        tokio::time::sleep(ms(2000)).await;
        let (_, said) = t.pc.drain_logs_keeping(|e| matches!(e, Event::News(_)));
        assert!(said.is_empty(), "{:?}: {said:?}", t.on_pc);
    }
}

/// Mission 12, items 19 and 3 together: a picture file that was copied goes across once, and not again when a
/// dictation puts the file back.
#[tokio::test]
async fn a_picture_file_goes_across_once_however_often_somebody_dictates() {
    for clip in [MemoryClipboard::that_tells(), MemoryClipboard::default()] {
        let t = two_with(clip).await;
        let shot = t.pc.dir.path().join("Screenshot 2.png");
        std::fs::write(&shot, screenshot().png.unwrap()).unwrap();
        t.on_pc.copy_files(vec![shot.clone()]);
        t.mac_gets(&screenshot()).await;
        t.on_mac.copy(text("what the Mac has now"));
        tokio::time::sleep(ms(700)).await;
        for back_after in [ms(400), ms(1000)] {
            t.on_pc.copy_private_from(MARK, None);
            tokio::time::sleep(back_after).await;
            t.on_pc.copy_files(vec![shot.clone()]);
            tokio::time::sleep(ms(1800)).await;
            assert!(holds(&t.on_mac, &text("what the Mac has now")), "after {back_after:?}");
        }
    }
}

/// Mission 12, items 24 and 3 together: a password from a browser carries no mark.
/// Dictated over, it comes back from the dictation app: without the page, without
/// the browser, as a plain text like any other. It stays here all the same.
#[tokio::test]
async fn a_password_from_a_browser_that_dictating_puts_back_still_stays() {
    let mut t = two().await;
    for back_after in [ms(20), ms(500), ms(1000)] {
        t.on_pc.set_front(Some("chrome.exe"), Some("Chrome"));
        t.on_pc.copy_from_page(text("hunter22"), None);
        tokio::time::sleep(ms(2500)).await;
        t.pc.drain_logs_keeping(|_| false);
        t.on_pc.set_front(None, None);
        t.dictate(&text("hunter22"), back_after).await;
        tokio::time::sleep(ms(2500)).await;
        assert_eq!(t.on_mac.current(), Read::Empty, "it went across, {back_after:?} after the dictated words");
        let (_, news) = t.pc.drain_logs_keeping(|e| matches!(e, Event::News(_)));
        assert!(news.is_empty(), "nobody copied anything: {news:?}");
        assert!(t.pc.core.snapshot().await.unwrap().clips.is_empty(), "in Recent");
        // and Send clipboard still knows what it is
        let refused = t.pc.core.send_clipboard(None).await.unwrap();
        assert!(refused.private.is_some() && refused.to.is_empty(), "{refused:?}");
    }
    // The next copy is one like any other
    t.on_pc.copy(text("a shopping list"));
    t.mac_gets(&text("a shopping list")).await;
}

/// …and dictating into a browser says nothing of a password: what comes back is what was
/// there before, though it carries no page and the browser is in front.
#[tokio::test]
async fn dictating_into_a_browser_is_no_password_from_it() {
    let mut t = two().await;
    t.on_pc.copy(text("an ordinary copy"));
    t.mac_gets(&text("an ordinary copy")).await;
    t.on_pc.set_front(Some("com.google.Chrome"), Some("Chrome"));
    t.dictating_changes_nothing(&text("an ordinary copy")).await;
}

/// What arrives is on the clipboard a moment before it's marked as arrived:
/// a look in that moment took it for a copy made here (the Mac's log, 18:59).
#[tokio::test]
async fn what_arrives_isnt_taken_for_a_copy_made_here_before_its_marked() {
    let mut t = two().await;
    let pc_id = t.pc.id().await;
    t.mac.core.set_clip_sync(&pc_id, true).await;
    t.mac.wait_for("both share", |s| s.peers.iter().any(|p| p.clip.as_ref().is_some_and(|c| c.mine))).await;
    t.on_pc.mark_late(ms(1200));
    t.on_mac.copy(screenshot());
    let s = t.pc.wait_for("it's here", |s| !s.clips.is_empty()).await;
    let mac_id = t.mac.id().await;
    tokio::time::sleep(ms(1500)).await;
    assert_eq!(s.clips.iter().map(|c| c.from_id.clone()).collect::<Vec<_>>(), [Some(mac_id.clone())], "from the Mac");
    let s = t.pc.core.snapshot().await.unwrap();
    assert_eq!(s.clips.iter().map(|c| c.from_id.clone()).collect::<Vec<_>>(), [Some(mac_id.clone())], "and once");
    let back: Vec<_> = t.mac.core.snapshot().await.unwrap().clips;
    assert!(back.iter().all(|c| c.from_id.as_ref() == Some(&mac_id)), "it came back to the Mac: {back:#?}");
}
