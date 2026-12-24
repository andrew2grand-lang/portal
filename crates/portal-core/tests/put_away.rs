//! What Received asks about where a delivery is (Mission 11 §4.5, §8.2): more
//! than fifty things at once in Downloads can be kept together and put back
//! again, and the first delivery ever asks where files go from now on. They
//! move at once, and everything that speaks of the delivery follows: "saved in
//! …", Show, Copy, Recent and History.

mod common;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use common::{TestNode, Transfers, pair_ours, start, start_in};
use portal_core::clip::{MemoryClipboard, Read};
use portal_core::events::{Place, PutAwayView, Snapshot, TakenName, TransferPhase, TransferView};
use portal_core::ids::TransferId;
use portal_core::model::Incoming;
use portal_core::node::{Config, SettingsPatch};
use portal_core::store::{Many, ReceiveMode};

const LONG: Duration = Duration::from_secs(40);

struct Two {
    mac: TestNode,
    pc: TestNode,
    clip: Arc<MemoryClipboard>,
    last: Option<TransferId>,
}

impl Two {
    async fn new() -> Self {
        Self::with(|_| {}, |_| {}).await
    }

    async fn with(on_mac: impl FnOnce(&mut Config), on_pc: impl FnOnce(&mut Config)) -> Self {
        let clip = Arc::new(MemoryClipboard::default());
        let c = clip.clone();
        let mut mac = start("MacBook Pro", on_mac).await;
        let mut pc = start("Desk PC", move |cfg| {
            cfg.clipboard = c;
            on_pc(cfg);
        })
        .await;
        let addr = mac.addr().parse().unwrap();
        pair_ours(&mut mac, &mut pc, addr).await;
        // (the first delivery's question has its own tests)
        pc.core.update_settings(SettingsPatch { place_asked: Some(true), ..Default::default() }).await;
        Self { mac, pc, clip, last: None }
    }

    /// Nothing has ever arrived, and nobody has been in Settings.
    async fn at_first() -> Self {
        let two = Self::new().await;
        two.setting(SettingsPatch { place_asked: Some(false), ..Default::default() }).await;
        two
    }

    async fn mode(&self) -> ReceiveMode {
        self.pc.core.snapshot().await.unwrap().me.receive_mode
    }

    async fn setting(&self, patch: SettingsPatch) {
        self.pc.core.update_settings(patch).await;
    }

    /// So many small files, by these numbers.
    fn files(&self, numbers: std::ops::Range<usize>) -> Vec<PathBuf> {
        let out = self.mac.dir.path().join("out");
        std::fs::create_dir_all(&out).unwrap();
        numbers
            .map(|n| {
                let path = out.join(format!("IMG_{n:04}.jpg"));
                std::fs::write(&path, format!("picture {n}")).unwrap();
                path
            })
            .collect()
    }

    /// As from the window: what's added to a send, or comes right after one, goes with it.
    async fn start(&self, paths: Vec<PathBuf>) {
        let r = self.mac.core.send_many(vec![self.pc.id().await], paths).await;
        r[0].1.clone().unwrap();
    }

    /// … until it's all there, and both know.
    async fn send(&mut self, paths: Vec<PathBuf>) -> TransferView {
        let last = self.last.take();
        self.start(paths).await;
        let done = |s: &Snapshot| s.transfer().is_some_and(|t| t.phase == TransferPhase::Done && Some(t.id) != last);
        self.mac.wait_for_within(LONG, "sent", done).await;
        let got = view(&self.pc.wait_for_within(LONG, "saved", done).await);
        self.last = Some(got.id);
        got
    }

    /// Presses one of the two pictures, and waits until it's done.
    async fn choose(&mut self, id: TransferId, place: Place) -> TransferView {
        self.pc.core.put_away(id, place).await.unwrap();
        let there = |s: &Snapshot| asked(s).is_some_and(|p| p.chosen == place && !p.moving);
        view(&self.pc.wait_for_within(LONG, "moved", there).await)
    }

    /// …when nothing more is moving, wherever that is.
    async fn settled(&mut self) -> TransferView {
        view(&self.pc.wait_for_within(LONG, "settled", |s| asked(s).is_some_and(|p| !p.moving)).await)
    }

    async fn both_parts(&mut self) -> TransferView {
        let all = |s: &Snapshot| s.transfer().is_some_and(|t| t.phase == TransferPhase::Done && t.earlier.is_some());
        view(&self.pc.wait_for_within(LONG, "both parts", all).await)
    }

    fn there(&self) -> Vec<String> {
        names(&self.pc.received())
    }
}

fn asked(s: &Snapshot) -> Option<&PutAwayView> {
    s.transfer()?.put_away.as_ref()
}

fn view(s: &Snapshot) -> TransferView {
    s.transfer().cloned().expect("a transfer")
}

fn names(dir: &Path) -> Vec<String> {
    let there = std::fs::read_dir(dir).into_iter().flatten().flatten();
    let mut names: Vec<_> = there.map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

/// "From MacBook Pro, 23 Dec", whatever day it is
fn is_the_folder(name: &str) -> bool {
    name.starts_with("From MacBook Pro, ") && name.split(' ').count() == 5
}

#[tokio::test]
async fn more_than_fifty_can_be_kept_together_and_put_back() {
    let mut two = Two::new().await;
    std::fs::create_dir_all(two.pc.received()).unwrap();
    std::fs::write(two.pc.received().join("mine.txt"), "mine").unwrap();
    let files = two.files(0..51);
    let got = two.send(files).await;
    let offered = got.put_away.clone().expect("it's offered");
    assert!(is_the_folder(&offered.folder), "{offered:?}");
    assert_eq!(
        (offered.many, offered.chosen, offered.moving),
        (true, Place::Loose, false),
        "loose, as the setting says"
    );
    assert_eq!(two.there().len(), 52);

    let dir = two.pc.received();
    let kept = two.choose(got.id, Place::Together).await;
    let folder = dir.join(&offered.folder);
    assert_eq!(two.there(), [offered.folder.clone(), "mine.txt".into()], "nothing of somebody else's moved");
    assert_eq!(names(&folder).len(), 51);
    let result = kept.result.unwrap();
    assert_eq!(result.saved_to.as_deref(), Some(folder.to_str().unwrap()), "saved in …");
    assert_eq!(result.reveal.as_deref(), Some(folder.to_str().unwrap()), "Show shows the folder");
    assert_eq!(
        result.first.as_deref(),
        Some(folder.join("IMG_0000.jpg").to_str().unwrap()),
        "and the picture is still there"
    );
    assert_eq!(two.pc.core.copy_received(got.id).await, Ok(None));
    assert_eq!(two.clip.current(), Read::Files(vec![folder.clone()]), "Copy copies the folder");
    let history = two.pc.core.history().await;
    assert_eq!(history[0].reveal.as_deref(), Some(folder.join("IMG_0000.jpg").to_str().unwrap()));
    assert!(history[0].available);

    let loose = two.choose(got.id, Place::Loose).await;
    assert_eq!(two.there().len(), 52);
    assert!(!folder.exists());
    let result = loose.result.unwrap();
    assert_eq!(result.saved_to.as_deref(), Some(dir.to_str().unwrap()));
    assert_eq!(result.reveal.as_deref(), Some(dir.join("IMG_0000.jpg").to_str().unwrap()));
    assert_eq!(two.pc.core.copy_received(got.id).await, Ok(None));
    assert_eq!(two.clip.current(), Read::Files((0..51).map(|n| dir.join(format!("IMG_{n:04}.jpg"))).collect()));
    assert_eq!(two.pc.core.history().await[0].reveal.as_deref(), Some(dir.join("IMG_0000.jpg").to_str().unwrap()));
}

#[tokio::test]
async fn its_offered_only_for_many_loose_things() {
    let mut two = Two::new().await;
    let files = two.files(0..50);
    assert_eq!(two.send(files).await.put_away, None, "fifty aren't more than fifty");
    // One folder with sixty files in it is one thing
    let folder = two.mac.dir.path().join("out/Photos");
    std::fs::create_dir_all(&folder).unwrap();
    for n in 0..60 {
        std::fs::write(folder.join(format!("{n}.jpg")), "x").unwrap();
    }
    assert_eq!(two.send(vec![folder]).await.put_away, None);
    // In the Ithmo folder, or with a folder of their own each time, they have a place already
    for mode in [ReceiveMode::AppFolder, ReceiveMode::Numbered] {
        two.setting(SettingsPatch { receive_mode: Some(mode), ..Default::default() }).await;
        let files = two.files(100..151);
        assert_eq!(two.send(files).await.put_away, None, "{mode:?}");
    }
    two.setting(SettingsPatch {
        receive_mode: Some(ReceiveMode::Loose),
        many: Some(Many::Loose),
        ..Default::default()
    })
    .await;
    let files = two.files(200..251);
    assert_eq!(two.send(files).await.put_away, None, "the person has said: loose, always");
}

/// "One folder": it's made with the move out of the hidden folder.
#[tokio::test]
async fn with_one_folder_nothing_is_ever_loose() {
    let mut two = Two::with(|_| {}, |c| c.fault_move_delay = Some(Duration::from_millis(10))).await;
    two.setting(SettingsPatch { many: Some(Many::Folder), ..Default::default() }).await;
    let received = two.pc.received();
    let watching = tokio::spawn(async move {
        let mut seen = std::collections::BTreeSet::new();
        loop {
            for n in std::fs::read_dir(&received).into_iter().flatten().flatten() {
                seen.insert(n.file_name().to_string_lossy().into_owned());
            }
            if seen.iter().any(|n| n == "stop.txt") {
                return seen;
            }
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
    });
    let files = two.files(0..60);
    let got = two.send(files).await;
    assert_eq!(got.put_away, None, "nothing to ask");
    let there: Vec<_> = two.there().into_iter().filter(|n| !n.starts_with('.')).collect();
    assert!(there.len() == 1 && is_the_folder(&there[0]), "{there:?}");
    assert_eq!(names(&two.pc.received().join(&there[0])).len(), 60);
    assert_eq!(got.result.unwrap().saved_to.as_deref(), Some(two.pc.received().join(&there[0]).to_str().unwrap()));
    std::fs::write(two.pc.received().join("stop.txt"), "").unwrap();
    let seen: Vec<_> = watching.await.unwrap().into_iter().filter(|n| !n.starts_with('.') && n != "stop.txt").collect();
    assert_eq!(seen, there, "never loose, not for a moment");
    // A few are no reason for a folder
    let few = two.files(100..103);
    two.send(few).await;
    assert!(two.there().contains(&"IMG_0100.jpg".into()));
}

/// With "One folder" a delivery that's cancelled while it goes into place leaves no folder.
#[tokio::test]
async fn a_cancel_leaves_no_folder() {
    let mut two = Two::with(|_| {}, |c| c.fault_move_delay = Some(Duration::from_millis(40))).await;
    two.setting(SettingsPatch { many: Some(Many::Folder), ..Default::default() }).await;
    let files = two.files(0..60);
    two.start(files).await;
    let received = two.pc.received();
    for _ in 0..500 {
        if names(&received).iter().any(|n| is_the_folder(n) && !names(&received.join(n)).is_empty()) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    two.pc.cancel().await;
    let over = |s: &Snapshot| s.transfer().is_some_and(|t| t.phase == TransferPhase::Cancelled);
    two.pc.wait_for_within(LONG, "cancelled", over).await;
    common::assert_tidied_up(&received).await;
    assert_eq!(two.there().iter().filter(|n| is_the_folder(n)).count(), 0, "{:?}", two.there());
}

/// Forty, and twenty more while they went. Here the PC asks each time, so they come as a
/// transfer of their own; it's one send all the same, of sixty.
#[tokio::test]
async fn several_parts_of_one_send_are_counted_and_moved_together() {
    let mut two = in_two_parts(40, Rest::Short, Many::Ask).await;
    two.pc.accept(false).await;
    let got = two.both_parts().await;
    let offered = got.put_away.expect("sixty in all");
    two.choose(got.id, Place::Together).await;
    assert_eq!(two.there(), std::slice::from_ref(&offered.folder));
    assert_eq!(names(&two.pc.received().join(&offered.folder)).len(), 60);
    // Both have a line in History, and both follow
    let history = two.pc.core.history().await;
    assert!(history.len() == 2 && history.iter().all(|h| h.available), "{history:?}");
    two.choose(got.id, Place::Loose).await;
    assert_eq!(two.there().len(), 60);
}

/// The person says no to what was added: the first part was a lot by itself, and is asked about.
#[tokio::test]
async fn a_no_to_the_second_part_leaves_the_question_about_the_first() {
    let mut two = in_two_parts(55, Rest::Short, Many::Ask).await;
    two.pc.decline().await;
    let first = |s: &Snapshot| s.transfer().is_some_and(|t| t.phase == TransferPhase::Done && t.put_away.is_some());
    let got = view(&two.pc.wait_for_within(LONG, "the first part has its question", first).await);
    let kept = two.choose(got.id, Place::Together).await;
    assert_eq!(names(&two.pc.received().join(kept.put_away.unwrap().folder)).len(), 55);
}

/// The rest is cancelled: what had arrived before says so after all, with its question.
#[tokio::test]
async fn a_cancel_of_the_second_part_leaves_the_question_about_the_first() {
    let mut two = in_two_parts(55, Rest::Long, Many::Ask).await;
    two.pc.accept(false).await;
    let over = |s: &Snapshot| s.transfer().is_some_and(|t| t.phase == TransferPhase::Cancelled);
    two.pc.wait_for_within(LONG, "under way", |s| s.transfer().is_some_and(|t| t.bytes > 1024 * 1024)).await;
    two.pc.cancel().await;
    let cancelled = view(&two.pc.wait_for_within(LONG, "cancelled", over).await);
    two.pc.core.dismiss(cancelled.id).await;
    let first = |s: &Snapshot| s.transfer().is_some_and(|t| t.phase == TransferPhase::Done && t.put_away.is_some());
    let got = view(&two.pc.wait_for_within(LONG, "the first part has its say", first).await);
    let kept = two.choose(got.id, Place::Together).await;
    assert_eq!(names(&two.pc.received().join(kept.put_away.unwrap().folder)).len(), 55);
}

/// "One folder", and it's many only with the second part, or already with the first: all of
/// them are in one folder at the end, and nothing is asked. What follows a big first part goes
/// straight into its folder.
#[tokio::test]
async fn with_one_folder_all_the_parts_are_in_it() {
    for first in [40, 55] {
        let mut two = in_two_parts(first, Rest::Short, Many::Folder).await;
        let ever_loose = watch(&two, first + 20);
        two.pc.accept(false).await;
        let got = two.both_parts().await;
        assert_eq!(got.put_away, None, "{first}");
        let folder = |two: &Two| two.there().into_iter().find(|n| is_the_folder(n));
        let there = |two: &Two| folder(two).map_or(0, |f| names(&two.pc.received().join(f)).len());
        let until = Instant::now() + LONG;
        while there(&two) < first + 20 && Instant::now() < until {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert_eq!((there(&two), two.there()), (first + 20, vec![folder(&two).unwrap()]), "{first}");
        // (after forty they lie loose until all sixty are there: that can be over within a millisecond, unseen)
        let ever_loose = ever_loose.await.unwrap();
        assert!(first == 40 || !ever_loose, "what followed a big first part was loose");
        let dir = two.pc.received().join(folder(&two).unwrap());
        let said = |s: &Snapshot| s.transfer().and_then(|t| t.result.as_ref()).and_then(|r| r.saved_to.clone());
        two.pc.wait_for("saved in the folder", |s| said(s).as_deref() == dir.to_str()).await;
        let history = two.pc.core.history().await;
        assert!(history.len() == 2 && history.iter().all(|h| h.available), "{history:?}");
        // Copy: that folder
        assert_eq!(two.pc.core.copy_received(got.id).await, Ok(None));
        assert_eq!(two.clip.current(), Read::Files(vec![dir]));
    }
}

/// With "One folder", in the Ithmo folder: it has a place already.
#[tokio::test]
async fn one_folder_is_only_for_what_would_lie_loose() {
    let mut two = Two::new().await;
    let mode = Some(ReceiveMode::AppFolder);
    two.setting(SettingsPatch { many: Some(Many::Folder), receive_mode: mode, ..Default::default() }).await;
    let files = two.files(0..51);
    assert_eq!(two.send(files).await.put_away, None);
    assert_eq!(two.there().iter().filter(|n| n.ends_with(".jpg")).count(), 51, "in the folder that was chosen for it");
}

/// Was one of the second part's files ever loose, until all of them are in the folder?
fn watch(two: &Two, all: usize) -> tokio::task::JoinHandle<bool> {
    let received = two.pc.received();
    tokio::spawn(async move {
        let mut loose = false;
        loop {
            let there = names(&received);
            loose |= there.iter().any(|n| n.starts_with("IMG_01"));
            if there.iter().any(|n| is_the_folder(n) && names(&received.join(n)).len() == all) {
                return loose;
            }
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    })
}

/// Twenty small files, or a film as well that takes a few seconds.
#[derive(PartialEq)]
enum Rest {
    Short,
    Long,
}

/// So many files are there, and twenty more ask to come in after them.
async fn in_two_parts(first: usize, rest: Rest, many: Many) -> Two {
    let slow = |c: &mut Config| c.fault_rate = Some(4 * 1024 * 1024);
    let mut two = Two::with(slow, |_| {}).await;
    two.setting(SettingsPatch { many: Some(many), ..Default::default() }).await;
    let (mac, pc) = (two.mac.id().await, two.pc.id().await);
    let mut files = two.files(0..first - 1);
    let film = two.mac.dir.path().join("out/film.mov");
    std::fs::write(&film, vec![7; 10 * 1024 * 1024]).unwrap();
    files.push(film);
    two.start(files).await;
    two.pc.wait_for("moving", |s| s.transfer().is_some_and(|t| t.bytes > 1024 * 1024)).await;
    two.pc.core.set_incoming(&mac, Incoming::Ask).await;
    two.mac.wait_for("knows", |s| s.peers.iter().any(|p| p.id == pc && p.accepts == Some(Incoming::Ask))).await;
    let mut more = two.files(100..120);
    if rest == Rest::Long {
        more.push(two.mac.dir.path().join("out/another film.mov"));
        std::fs::write(&more[20], vec![7; 24 * 1024 * 1024]).unwrap();
    }
    two.start(more).await;
    let asked = |s: &Snapshot| s.transfers.iter().any(|t| t.phase == TransferPhase::Offered);
    two.pc.wait_for_within(LONG, "asked about the rest", asked).await;
    two
}

#[tokio::test]
async fn what_was_worked_on_meanwhile_stays_and_is_counted() {
    let mut two = Two::new().await;
    let files = two.files(0..55);
    let got = two.send(files).await;
    let dir = two.pc.received();
    std::fs::write(dir.join("IMG_0003.jpg"), "a better picture").unwrap();
    std::fs::remove_file(dir.join("IMG_0004.jpg")).unwrap();
    let kept = two.choose(got.id, Place::Together).await;
    assert_eq!(
        kept.put_away.unwrap().note.as_deref(),
        Some("1 file stayed in Received. 1 file wasn’t there any more.")
    );
    assert_eq!(two.there().iter().filter(|n| n.ends_with(".jpg")).collect::<Vec<_>>(), ["IMG_0003.jpg"]);
    // Copy: the folder, and the one that stayed beside it
    let said = two.pc.core.copy_received(got.id).await.unwrap();
    assert!(said.is_some_and(|s| s.contains('1')), "one of them is gone, and it says so");
    let Read::Files(copied) = two.clip.current() else { panic!("files") };
    assert_eq!(copied.len(), 2);
    assert_eq!(two.choose(got.id, Place::Loose).await.put_away.unwrap().note, None, "all that was in it is out again");
}

/// Done, or leaving the screen, keeps what's chosen; what's on its way arrives.
#[tokio::test]
async fn dismissed_in_the_middle_it_still_gets_there() {
    let mut two = Two::with(|_| {}, |c| c.fault_put_away_delay = Some(Duration::from_millis(5))).await;
    let files = two.files(0..60);
    let got = two.send(files).await;
    let folder = two.pc.received().join(got.put_away.unwrap().folder);
    two.pc.core.put_away(got.id, Place::Together).await.unwrap();
    two.pc.core.dismiss(got.id).await;
    let inside = |s: &Snapshot| {
        s.transfer().is_none() && s.history[0].reveal.as_deref().is_some_and(|r| Path::new(r).starts_with(&folder))
    };
    two.pc.wait_for_within(LONG, "History knows where they are", inside).await;
    assert_eq!(names(&folder).len(), 60);
}

/// Pressed again before it's there: it ends where the last press says.
#[tokio::test]
async fn pressed_twice_in_a_row_the_last_one_counts() {
    let mut two = Two::with(|_| {}, |c| c.fault_put_away_delay = Some(Duration::from_millis(5))).await;
    let files = two.files(0..60);
    let got = two.send(files).await;
    two.pc.core.put_away(got.id, Place::Together).await.unwrap();
    two.pc.wait_for("on its way", |s| asked(s).is_some_and(|p| p.moving)).await;
    let back = two.choose(got.id, Place::Loose).await;
    assert_eq!(back.put_away.unwrap().note, None);
    assert_eq!(two.there().iter().filter(|n| n.ends_with(".jpg")).count(), 60);
}

/// …also when the screen is left at once, or the next delivery takes its place.
#[tokio::test]
async fn the_last_press_counts_when_the_screen_is_gone_too() {
    for leave in [true, false] {
        let mut two = Two::with(|_| {}, |c| c.fault_put_away_delay = Some(Duration::from_millis(5))).await;
        let files = two.files(0..60);
        let got = two.send(files).await;
        let folder = two.pc.received().join(got.put_away.unwrap().folder);
        two.pc.core.put_away(got.id, Place::Together).await.unwrap();
        two.pc.wait_for("on its way", |s| asked(s).is_some_and(|p| p.moving)).await;
        two.pc.core.put_away(got.id, Place::Loose).await.unwrap();
        if leave {
            two.pc.core.dismiss(got.id).await;
        } else {
            let one = two.files(100..101);
            two.send(one).await;
        }
        let first = two.pc.received().join("IMG_0000.jpg");
        let until = Instant::now() + LONG;
        let line = async |two: &Two| two.pc.core.history().await.last().cloned().unwrap();
        // (it was in the folder first: then it's loose again, and the folder is gone, for good: right at the start
        // the folder isn't there yet either)
        let mut so = 0;
        while so < 25 && Instant::now() < until {
            let there = !folder.exists() && line(&two).await.reveal.as_deref() == first.to_str();
            so = if there { so + 1 } else { 0 };
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert_eq!(line(&two).await.reveal.as_deref(), first.to_str(), "left: {leave}");
        assert!(!folder.exists(), "left: {leave}");
        assert_eq!(two.there().iter().filter(|n| n.ends_with(".jpg")).count(), if leave { 60 } else { 61 });
    }
}

/// While a drive takes its time over History, the next move's note isn't taken for the last one's.
#[tokio::test]
async fn the_second_move_has_its_note_on_a_slow_drive_too() {
    let slow = |c: &mut Config| {
        c.fault_put_away_delay = Some(Duration::from_millis(20));
        c.fault_slow_saves = Some(Duration::from_millis(300));
    };
    let mut two = Two::with(|_| {}, slow).await;
    let files = two.files(0..51);
    let got = two.send(files).await;
    let note = two.pc.dir.path().join("transfers").join(format!("{}.moving", got.id));
    let (loose, folder) = (two.pc.received().join("IMG_0050.jpg"), got.put_away.unwrap().folder);
    let there = two.pc.received().join(folder).join("IMG_0050.jpg");
    two.pc.core.put_away(got.id, Place::Together).await.unwrap();
    two.pc.wait_for("on its way", |s| asked(s).is_some_and(|p| p.moving)).await;
    two.pc.core.put_away(got.id, Place::Loose).await.unwrap();
    let until = Instant::now() + LONG;
    while !there.exists() && Instant::now() < until {
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    // The way back has begun when the first one is loose again: until the last one is, there's a note
    let first = two.pc.received().join("IMG_0000.jpg");
    while !first.exists() && Instant::now() < until {
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    let mut looks = 0;
    while !loose.exists() && Instant::now() < until {
        assert!(note.exists() || loose.exists(), "a crash now would leave it half-way");
        looks += 1;
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert!(looks > 20 && loose.exists(), "{looks} looks");
}

/// Copy while they move: what's copied is where they end.
#[tokio::test]
async fn copy_waits_until_they_are_there() {
    let mut two = Two::with(|_| {}, |c| c.fault_put_away_delay = Some(Duration::from_millis(5))).await;
    let files = two.files(0..60);
    let got = two.send(files).await;
    let folder = two.pc.received().join(got.put_away.unwrap().folder);
    two.pc.core.put_away(got.id, Place::Together).await.unwrap();
    assert_eq!(two.pc.core.copy_received(got.id).await, Ok(None), "all of them");
    assert_eq!(two.clip.current(), Read::Files(vec![folder.clone()]));
    assert_eq!(names(&folder).len(), 60);
    // …also when it's closed right after
    two.pc.core.put_away(got.id, Place::Loose).await.unwrap();
    let (core, id) = (two.pc.core.clone(), got.id);
    let copying = tokio::spawn(async move { core.copy_received(id).await });
    tokio::time::sleep(Duration::from_millis(50)).await;
    two.pc.core.dismiss(got.id).await;
    assert_eq!(copying.await.unwrap(), Ok(None));
    let Read::Files(copied) = two.clip.current() else { panic!("files") };
    assert_eq!((copied.len(), copied[0].parent()), (60, folder.parent()));
}

/// Copied first and moved then: a paste afterwards still finds them. What
/// somebody has copied since stays.
#[tokio::test]
async fn whats_on_the_clipboard_follows() {
    let mut two = Two::new().await;
    let files = two.files(0..51);
    let got = two.send(files).await;
    let folder = two.pc.received().join(got.put_away.unwrap().folder);
    assert_eq!(two.pc.core.copy_received(got.id).await, Ok(None));
    let copied = async |two: &Two, what: &[PathBuf]| {
        let until = Instant::now() + LONG;
        while two.clip.current() != Read::Files(what.to_vec()) && Instant::now() < until {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert_eq!(two.clip.current(), Read::Files(what.to_vec()));
    };
    two.choose(got.id, Place::Together).await;
    copied(&two, std::slice::from_ref(&folder)).await;
    let loose: Vec<_> = (0..51).map(|n| two.pc.received().join(format!("IMG_{n:04}.jpg"))).collect();
    two.choose(got.id, Place::Loose).await;
    copied(&two, &loose).await;

    let text = portal_core::clip::Contents { text: Some("theirs".into()), ..Default::default() };
    portal_core::clip::ClipboardIo::write(&*two.clip, &text).unwrap();
    let theirs = two.clip.current();
    two.choose(got.id, Place::Together).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(two.clip.current(), theirs);
}

/// An older delivery whose file had the same path (it was thrown away since) isn't where this one goes.
#[tokio::test]
async fn only_its_own_line_in_history_follows() {
    let mut two = Two::new().await;
    let one = two.files(0..1);
    two.send(one).await;
    std::fs::remove_file(two.pc.received().join("IMG_0000.jpg")).unwrap();
    let files = two.files(0..51);
    let got = two.send(files).await;
    let folder = two.pc.received().join(got.put_away.unwrap().folder);
    two.choose(got.id, Place::Together).await;
    let history = two.pc.core.history().await;
    assert_eq!(history[0].reveal.as_deref(), folder.join("IMG_0000.jpg").to_str());
    assert!(!history[1].available, "it was thrown away: {:?}", history[1]);
}

/// In the other place one of the names is taken: it gets a number, and Received says so. Back
/// again it has its own name, and there's nothing to say.
#[tokio::test]
async fn a_name_thats_taken_there_is_said() {
    let mut two = Two::at_first().await;
    let ithmo = two.pc.received().join("Ithmo");
    std::fs::create_dir_all(&ithmo).unwrap();
    std::fs::write(ithmo.join("IMG_0000.jpg"), "an older one").unwrap();
    let one = two.files(0..1);
    let got = two.send(one).await;
    let there = two.choose(got.id, Place::AppFolder).await.result.unwrap();
    assert_eq!(there.first.as_deref(), ithmo.join("IMG_0000 (2).jpg").to_str());
    let taken = TakenName { name: "IMG_0000.jpg".into(), saved_as: "IMG_0000 (2).jpg".into() };
    assert_eq!((there.taken, there.taken_names), (1, vec![taken]));
    let back = two.choose(got.id, Place::Loose).await.result.unwrap();
    assert_eq!((back.taken, back.taken_names), (0, vec![]));
    assert_eq!(names(&ithmo), ["IMG_0000.jpg"], "somebody else's stays, and so does the folder");
}

/// In a folder of one's own the Ithmo folder is one inside it, and gone again when it isn't
/// wanted after all.
#[tokio::test]
async fn the_ithmo_folder_is_made_in_the_folder_somebody_chose() {
    let mut two = Two::at_first().await;
    let dir = two.pc.received(); // (chosen for the test: not Downloads)
    let receives = async |two: &Two| PathBuf::from(two.pc.core.snapshot().await.unwrap().me.receive_dir);
    let one = two.files(0..1);
    let got = two.send(one).await;
    two.choose(got.id, Place::AppFolder).await;
    assert_eq!((receives(&two).await, two.there()), (dir.join("Ithmo"), vec!["Ithmo".to_owned()]));
    assert_eq!(names(&dir.join("Ithmo")), ["IMG_0000.jpg"]);
    two.choose(got.id, Place::Numbered).await;
    assert_eq!((receives(&two).await, two.there()), (dir.clone(), vec!["Ithmo 001 – from MacBook Pro".to_owned()]));
    two.choose(got.id, Place::Loose).await;
    assert_eq!((receives(&two).await, two.there()), (dir, vec!["IMG_0000.jpg".to_owned()]));
}

/// It's chosen in Settings while Received asks, another way or another folder: then it
/// doesn't ask any more, and what's there stays.
#[tokio::test]
async fn an_answer_in_settings_takes_the_question_away() {
    let mut two = Two::at_first().await;
    let numbered = SettingsPatch { receive_mode: Some(ReceiveMode::Numbered), ..Default::default() };
    let elsewhere =
        SettingsPatch { receive_dir: Some(two.pc.received().with_file_name("Elsewhere")), ..Default::default() };
    for (n, chosen) in [elsewhere, numbered].into_iter().enumerate() {
        let one = two.files(n..n + 1);
        let got = two.send(one).await;
        assert!(got.put_away.is_some_and(|p| !p.many), "{n}");
        two.setting(chosen).await;
        let quiet = |s: &Snapshot| s.transfer().is_some_and(|t| t.phase == TransferPhase::Done && t.put_away.is_none());
        two.pc.wait_for("no question", quiet).await;
        assert!(Path::new(&got.result.unwrap().first.unwrap()).exists(), "{n}");
    }
}

/// "Every time" is ticked on one of two big deliveries: the other keeps its question, and what's
/// pressed there is about that one only.
#[tokio::test]
async fn every_time_on_one_leaves_the_other_its_question() {
    let mut two = Two::new().await;
    let files = two.files(0..51);
    let got = two.send(files).await;
    // (as the other one's box does it: this one is loose)
    two.setting(SettingsPatch { many: Some(Many::Folder), ..Default::default() }).await;
    let many = async |two: &Two| two.pc.core.snapshot().await.unwrap().me.many;
    two.pc.wait_for("still asks", |s| asked(s).is_some_and(|p| p.many) && s.me.many == Many::Folder).await;
    two.choose(got.id, Place::Together).await;
    assert_eq!(many(&two).await, Many::Folder);
    // Now it's what's chosen here too: it goes along from here on
    two.choose(got.id, Place::Loose).await;
    assert_eq!(many(&two).await, Many::Loose);
}

/// Ithmo went down in the middle: the next start does the rest, and History knows.
#[tokio::test]
async fn ended_in_the_middle_the_next_start_does_the_rest() {
    let mut two = Two::with(|_| {}, |c| c.fault_put_away_delay = Some(Duration::from_millis(5))).await;
    let files = two.files(0..51);
    let got = two.send(files).await;
    let (dir, data) = (two.pc.received(), two.pc.dir.path().to_owned());
    let folder = dir.join(got.put_away.unwrap().folder);
    two.pc.wait_for("in History", |s| s.history_count == 1).await;
    // As it is half-way: the note of a real move, and twenty of them in the folder
    let notes = data.join("transfers");
    let note = notes.join(format!("{}.moving", got.id));
    two.pc.core.put_away(got.id, Place::Together).await.unwrap();
    let written = {
        let until = Instant::now() + LONG;
        loop {
            match std::fs::read(&note) {
                Ok(b) if serde_json::from_slice::<serde_json::Value>(&b).is_ok() => break b,
                _ => assert!(Instant::now() < until, "no note"),
            }
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    };
    two.settled().await;
    let gone = Instant::now() + LONG;
    while note.exists() && Instant::now() < gone {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let TestNode { core, dir: root, name, port, .. } = two.pc;
    core.shutdown().await;
    let of = |n: usize| format!("IMG_{n:04}.jpg");
    (20..51).for_each(|n| std::fs::rename(folder.join(of(n)), dir.join(of(n))).unwrap());
    std::fs::write(&note, written).unwrap();
    let history = data.join("history.json");
    let before = std::fs::read_to_string(&history).unwrap();
    let sep = if cfg!(windows) { "\\\\" } else { "/" };
    let name_in = |n: &str| format!("{}{sep}", serde_json::to_string(n).unwrap().trim_matches('"'));
    let folder_name = folder.file_name().unwrap().to_string_lossy().into_owned();
    std::fs::write(&history, before.replace(&name_in(&folder_name), "")).unwrap();

    let mut pc = start_in(&name, root, |c| c.port = port).await;
    let there = |s: &Snapshot| s.history[0].reveal.as_deref().is_some_and(|r| Path::new(r).starts_with(&folder));
    pc.wait_for("the rest is there too", there).await;
    assert_eq!(
        (names(&folder).len(), names(&dir)),
        (51, vec![folder.file_name().unwrap().to_string_lossy().into_owned()])
    );
    // The note goes when History is on the disk
    let left = || names(&notes).into_iter().filter(|n| n.ends_with(".moving")).count();
    let until = Instant::now() + LONG;
    while left() > 0 && Instant::now() < until {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(left(), 0, "nothing is left to finish");
}

/// "Do this whenever more than 50 arrive": the setting goes along with what's pressed after that.
#[tokio::test]
async fn every_time_from_now_on_follows_the_last_press() {
    let mut two = Two::new().await;
    let files = two.files(0..51);
    let got = two.send(files).await;
    let many = async |two: &Two| two.pc.core.snapshot().await.unwrap().me.many;
    two.choose(got.id, Place::Together).await;
    assert_eq!(many(&two).await, Many::Ask, "not without being asked to");
    two.setting(SettingsPatch { many: Some(Many::Folder), ..Default::default() }).await;
    two.choose(got.id, Place::Loose).await;
    assert_eq!(many(&two).await, Many::Loose);
    two.choose(got.id, Place::Together).await;
    assert_eq!(many(&two).await, Many::Folder);
    two.pc.core.dismiss(got.id).await;
    // The next ones aren't asked about, and go into a folder of their own
    let files = two.files(100..151);
    assert_eq!(two.send(files).await.put_away, None);
    assert_eq!(two.there().iter().filter(|n| is_the_folder(n) || n.starts_with("From MacBook Pro")).count(), 2);
}

/// The first delivery ever: where files go from now on. What's pressed is the
/// setting, and this delivery goes along.
#[tokio::test]
async fn the_first_delivery_asks_where_files_go_from_now_on() {
    let mut two = Two::at_first().await;
    let dir = two.pc.received();
    let letter = two.files(0..1);
    let got = two.send(letter).await;
    let first = got.put_away.clone().expect("it asks");
    assert_eq!((first.many, first.chosen, first.answered), (false, Place::Loose, false), "as it is already");
    assert_eq!(got.result.clone().unwrap().open.as_deref(), Some(dir.join("IMG_0000.jpg").to_str().unwrap()));

    // A new folder each time: this one too, and the picture on Received still opens it
    let moved = two.choose(got.id, Place::Numbered).await;
    assert!(moved.put_away.is_some_and(|p| p.answered));
    let folder = dir.join("Ithmo 001 – from MacBook Pro");
    let result = moved.result.unwrap();
    assert_eq!(result.saved_to.as_deref(), Some(folder.to_str().unwrap()));
    for path in [result.open, result.reveal, result.first] {
        assert_eq!(path.as_deref(), Some(folder.join("IMG_0000.jpg").to_str().unwrap()));
    }
    assert_eq!(two.mode().await, ReceiveMode::Numbered);
    // Back to how it was, with nothing left behind
    two.choose(got.id, Place::Loose).await;
    assert_eq!(two.there(), ["IMG_0000.jpg"]);
    assert_eq!(two.mode().await, ReceiveMode::Loose);

    // Asked once
    two.pc.core.dismiss(got.id).await;
    let more = two.files(1..2);
    assert_eq!(two.send(more).await.put_away, None);
    // Help → Show tips again brings it back
    two.setting(SettingsPatch { place_asked: Some(false), ..Default::default() }).await;
    let more = two.files(2..3);
    assert!(two.send(more).await.put_away.is_some());
}

/// Not answered: the next one asks. Whether Received was left with Done, the window
/// says: a × in the list of several, where nothing was asked, isn't an answer.
#[tokio::test]
async fn its_asked_until_the_window_says_it_was() {
    let mut two = Two::at_first().await;
    for n in 0..3 {
        let one = two.files(n..n + 1);
        let got = two.send(one).await;
        assert!(got.put_away.is_some_and(|p| !p.many && !p.answered), "{n}");
        // (once it's replaced by the next one, then taken off the list)
        if n == 1 {
            two.pc.core.dismiss(got.id).await;
        }
    }
    two.setting(SettingsPatch { place_asked: Some(true), ..Default::default() }).await;
    let one = two.files(3..4);
    assert_eq!(two.send(one).await.put_away, None);
    assert_eq!(two.mode().await, ReceiveMode::Loose);
    assert_eq!(two.there().iter().filter(|n| n.ends_with(".jpg")).count(), 4);
}

/// Whoever has chosen in Settings knows where it is.
#[tokio::test]
async fn chosen_in_settings_its_never_asked() {
    let mut two = Two::at_first().await;
    two.setting(SettingsPatch { receive_mode: Some(ReceiveMode::Numbered), ..Default::default() }).await;
    let one = two.files(0..1);
    assert_eq!(two.send(one).await.put_away, None);
}

/// A first delivery that's also a big one: that comes first, and the other with the next.
#[tokio::test]
async fn never_both_questions_at_once() {
    let mut two = Two::at_first().await;
    let many = two.files(0..51);
    let got = two.send(many).await;
    assert!(got.put_away.expect("asked").many);
    two.pc.core.put_away(got.id, Place::Numbered).await.expect_err("that isn't one of these two");
    two.pc.core.dismiss(got.id).await;
    let one = two.files(60..61);
    assert!(!two.send(one).await.put_away.expect("asked now").many);
}
