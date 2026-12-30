//! What Received asks about where a delivery is (Mission 11 §4.5, §8.2): more
//! than fifty things at once are in one folder by themselves, never loose first,
//! and can be put back again (Mission 12 §15), or the other way round with
//! "Loose" in Settings; and the first delivery ever asks where files go from now
//! on. They move at once, and everything that speaks of the delivery follows: "saved in
//! …", Show, Copy, Recent and History.

mod common;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::{TestNode, Transfers, pair_ours, start, start_in};
use portal_core::clip::{MemoryClipboard, Read};
use portal_core::events::{Place, PutAwayView, Snapshot, TakenName, TransferPhase, TransferView};
use portal_core::ids::TransferId;
use portal_core::model::Incoming;
use portal_core::net::networks::{NetId, Place as NetworkPlace};
use portal_core::node::{Config, FaultPlace, SettingsPatch};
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
        // (the first delivery's question has its own tests; and most of these begin with many that are loose)
        let settings = SettingsPatch { place_asked: Some(true), many: Some(Many::Loose), ..Default::default() };
        pc.core.update_settings(settings).await;
        Self { mac, pc, clip, last: None }
    }

    /// Nothing has ever arrived, and nobody has been in Settings.
    async fn at_first() -> Self {
        let two = Self::new().await;
        two.setting(SettingsPatch { place_asked: Some(false), ..Default::default() }).await;
        two
    }

    /// As it comes: nobody has chosen anything for many at once.
    async fn as_it_comes() -> Self {
        Self::folder(|_| {}).await
    }

    async fn folder(on_pc: impl FnOnce(&mut Config)) -> Self {
        let two = Self::with(|_| {}, on_pc).await;
        two.setting(SettingsPatch { many: Some(Many::default()), ..Default::default() }).await;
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

    /// Presses the key in the line about so many at once, with the first question.
    async fn these(&mut self, id: TransferId, place: Place) -> PutAwayView {
        self.pc.core.put_away(id, place).await.unwrap();
        let there = |s: &Snapshot| asked(s).is_some_and(|p| p.together == Some(place == Place::Together) && !p.moving);
        view(&self.pc.wait_for_within(LONG, "moved", there).await).put_away.unwrap()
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

/// What everybody gets (Mission 12 §15): fifty stay loose, fifty-one are in one folder, folders among them too,
/// and a folder with 500 files is one thing. While they come it's said that they'll be together.
#[tokio::test]
async fn as_it_comes_more_than_fifty_are_in_one_folder() {
    let mut two = Two::as_it_comes().await;
    let files = two.files(0..50);
    assert_eq!(two.send(files).await.put_away, None, "fifty aren't more than fifty");
    assert_eq!(two.there().len(), 50);

    let mut mixed = two.files(100..148);
    for n in 0..3 {
        let folder = two.mac.dir.path().join(format!("out/Trip {n}"));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("notes.txt"), "x").unwrap();
        mixed.push(folder);
    }
    let got = two.send(mixed).await;
    let offered = got.put_away.clone().expect("the way back is offered");
    assert_eq!((offered.many, offered.chosen, offered.answered), (true, Place::Together, false));
    let folder = two.pc.received().join(&offered.folder);
    assert!(is_the_folder(&offered.folder) && names(&folder).len() == 51, "{offered:?}");
    assert_eq!(two.there().len(), 51, "fifty from before, and the folder");
    assert_eq!(got.result.unwrap().saved_to.as_deref(), folder.to_str());

    let folder = two.mac.dir.path().join("out/Photos");
    std::fs::create_dir_all(&folder).unwrap();
    for n in 0..500 {
        std::fs::write(folder.join(format!("{n}.jpg")), "x").unwrap();
    }
    assert_eq!(two.send(vec![folder]).await.put_away, None);
    assert_eq!(names(&two.pc.received().join("Photos")).len(), 500, "it's a folder already: it gets no second one");
}

/// "Leave them loose", and back again: names and dates are what they were.
#[tokio::test]
async fn leave_them_loose_and_back_changes_no_name_and_no_date() {
    let mut two = Two::as_it_comes().await;
    let files = two.files(0..51);
    let day = |n: usize| filetime::FileTime::from_unix_time(1_600_000_000 + 86_400 * n as i64, 0);
    for (n, f) in files.iter().enumerate() {
        filetime::set_file_mtime(f, day(n)).unwrap();
    }
    let got = two.send(files).await;
    let (dir, folder) = (two.pc.received(), two.pc.received().join(got.put_away.unwrap().folder));
    let as_sent = |dir: &Path| {
        for n in 0..51 {
            let f = dir.join(format!("IMG_{n:04}.jpg"));
            assert_eq!(std::fs::read_to_string(&f).unwrap(), format!("picture {n}"));
            let is = filetime::FileTime::from_last_modification_time(&std::fs::metadata(&f).unwrap());
            assert_eq!(is.unix_seconds(), day(n).unix_seconds(), "{}", f.display());
        }
    };
    as_sent(&folder);
    let loose = two.choose(got.id, Place::Loose).await;
    assert_eq!(loose.put_away.unwrap().note, None);
    as_sent(&dir);
    assert!(!folder.exists() && two.there().len() == 51);
    two.choose(got.id, Place::Together).await;
    as_sent(&folder);
    assert_eq!(two.there().len(), 1);
    // This was about these: the next ones are as Settings says
    assert_eq!(two.pc.core.snapshot().await.unwrap().me.many, Many::Folder);
}

/// Eight presses in four seconds, and nothing happened: all 548 had been moved by hand (his log, 26 Dec). It's said
/// once, and there's nothing left to choose.
#[tokio::test]
async fn with_nothing_left_of_it_its_said_once_and_the_choice_goes() {
    // (their folder as a whole, or what's in it)
    for (many, whole) in [(Many::Folder, true), (Many::Folder, false), (Many::Loose, false)] {
        let mut two = Two::as_it_comes().await;
        two.setting(SettingsPatch { many: Some(many), ..Default::default() }).await;
        let files = two.files(0..51);
        let got = two.send(files).await;
        let saved_to = PathBuf::from(got.result.unwrap().saved_to.unwrap());
        if whole {
            std::fs::rename(&saved_to, two.pc.dir.path().join("moved by hand")).unwrap();
        } else {
            for name in names(&saved_to).iter().filter(|n| n.ends_with(".jpg")) {
                std::fs::remove_file(saved_to.join(name)).unwrap();
            }
        }
        let other = if many == Many::Folder { Place::Loose } else { Place::Together };
        two.pc.core.put_away(got.id, other).await.unwrap();
        let gone = |s: &Snapshot| s.transfer().is_some_and(|t| t.put_away.is_none());
        let now = view(&two.pc.wait_for("the choice goes", gone).await);
        let said = format!(
            "They aren’t in {} any more. They may have been moved or deleted.",
            saved_to.file_name().unwrap().to_string_lossy()
        );
        assert_eq!(now.result.unwrap().notes, [said], "{many:?}, as a whole: {whole}");
        assert!(two.pc.core.put_away(got.id, other).await.is_err(), "there's nothing to choose");
    }
}

/// While they come both know: the receiver says so, and the sender may, before it sends; but only when Settings
/// there says it, and as soon as it does.
#[tokio::test]
async fn both_know_before_that_they_will_be_together() {
    let slow = |c: &mut Config| c.fault_rate = Some(4 * 1024 * 1024);
    let mut two = Two::with(slow, |_| {}).await;
    let (mac, pc) = (two.mac.id().await, two.pc.id().await);
    let told = |is: bool| {
        let pc = pc.clone();
        move |s: &Snapshot| s.peers.iter().any(|p| p.id == pc && p.one_folder == is)
    };
    two.mac.wait_for("Loose", told(false)).await;
    two.setting(SettingsPatch { many: Some(Many::Folder), ..Default::default() }).await;
    two.mac.wait_for("One folder", told(true)).await;
    two.setting(SettingsPatch { receive_mode: Some(ReceiveMode::AppFolder), ..Default::default() }).await;
    two.mac.wait_for("in the Ithmo folder, with everything else", told(false)).await;
    two.setting(SettingsPatch { receive_mode: Some(ReceiveMode::Loose), ..Default::default() }).await;
    two.mac.wait_for("One folder again", told(true)).await;
    assert!(two.pc.core.snapshot().await.unwrap().peers.iter().any(|p| p.id == mac));

    for (n, is) in [(50, true), (49, false)] {
        let mut files = two.files(n * 100..n * 100 + n);
        let film = two.mac.dir.path().join(format!("out/film {n}.mov"));
        std::fs::write(&film, vec![7; 8 * 1024 * 1024]).unwrap();
        files.push(film);
        two.start(files).await;
        let moving = |s: &Snapshot| s.transfer().is_some_and(|t| t.bytes > 1024 * 1024 && t.result.is_none());
        let s = two.pc.wait_for_within(LONG, "moving", moving).await;
        assert_eq!(view(&s).one_folder, is, "{} things", n + 1);
        assert!(two.there().iter().all(|n| !n.starts_with(&format!("IMG_{n}"))), "nothing is loose while they come");
        let done = |s: &Snapshot| s.transfer().is_some_and(|t| t.phase == TransferPhase::Done);
        assert!(!view(&two.pc.wait_for_within(LONG, "saved", done).await).one_folder);
        for node in [&mut two.mac, &mut two.pc] {
            node.wait_for_within(LONG, "over", done).await;
            node.dismiss().await;
        }
    }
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
    let offered = two.send(files).await.put_away.expect("loose, as the person has said, and the other way is offered");
    assert_eq!((offered.many, offered.chosen), (true, Place::Loose));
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
    assert!(got.put_away.is_some_and(|p| p.chosen == Place::Together), "and the way back");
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
    let mut two = in_two_parts(40, Rest::Short, Many::Loose).await;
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
    let mut two = in_two_parts(55, Rest::Short, Many::Loose).await;
    two.pc.decline().await;
    let first = |s: &Snapshot| s.transfer().is_some_and(|t| t.phase == TransferPhase::Done && t.put_away.is_some());
    let got = view(&two.pc.wait_for_within(LONG, "the first part has its question", first).await);
    let kept = two.choose(got.id, Place::Together).await;
    assert_eq!(names(&two.pc.received().join(kept.put_away.unwrap().folder)).len(), 55);
}

/// The rest is cancelled: what had arrived before says so after all, with its question.
#[tokio::test]
async fn a_cancel_of_the_second_part_leaves_the_question_about_the_first() {
    let mut two = in_two_parts(55, Rest::Long, Many::Loose).await;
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
        assert!(got.put_away.is_some_and(|p| p.many && p.chosen == Place::Together), "{first}");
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
    assert_eq!(names(&two.pc.received().join("Ithmo")).len(), 51, "in the folder that's for it");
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

/// A folder of one's own, picked on the first question (Mission 12 §16): what has just arrived goes there, too, in
/// each of the three ways, and so does what comes after. What the bar says is where the file is.
#[tokio::test]
async fn a_folder_picked_on_received_takes_this_delivery_along() {
    for (place, inside) in
        [(Place::Loose, ""), (Place::AppFolder, "Ithmo"), (Place::Numbered, "Ithmo 001 – from MacBook Pro")]
    {
        let mut two = Two::at_first().await;
        let one = two.files(0..1);
        let got = two.send(one).await;
        if place != Place::Loose {
            two.choose(got.id, place).await;
        }
        let own = two.pc.dir.path().join("Desktop/New arrivals");
        std::fs::create_dir_all(&own).unwrap();
        two.pc.core.receive_into(own.clone(), Some(got.id)).await.unwrap();
        let there = own.join(inside).join("IMG_0000.jpg");
        let arrived = |s: &Snapshot| {
            let p = asked(s).is_some_and(|p| p.answered && !p.moving && p.chosen == place);
            p && s.transfer().and_then(|t| t.result.as_ref()).is_some_and(|r| r.open.as_deref() == there.to_str())
        };
        let s = two.pc.wait_for_within(LONG, "it went along", arrived).await;
        assert!(there.is_file(), "{place:?}");
        let says = if place == Place::AppFolder { own.join("Ithmo") } else { own.clone() };
        assert_eq!((Path::new(&s.me.receive_dir), s.me.receive_chosen), (&*says, true), "{place:?}");
        assert_eq!(view(&s).result.unwrap().saved_to.as_deref(), there.parent().unwrap().to_str());
        assert_eq!(two.there(), Vec::<String>::new(), "{place:?}: nothing is left behind, no empty folder either");
        // Another picture now is another way in the same folder
        two.choose(got.id, Place::Loose).await;
        assert_eq!(names(&own), ["IMG_0000.jpg"], "{place:?}");
        two.choose(got.id, place).await;
        two.pc.core.dismiss(got.id).await;
        let next = two.files(1..2);
        let next = two.send(next).await;
        assert_eq!(next.put_away, None, "it's answered");
        assert!(Path::new(&next.result.unwrap().first.unwrap()).starts_with(&own), "{place:?}");
    }
}

/// "Picking an option and then pressing Show in Finder must keep the choice" (Mission 12 §8). It's saved with the
/// press itself: whatever comes next, or if Ithmo is closed in the same moment, the next delivery goes there.
#[tokio::test]
async fn a_choice_counts_whatever_comes_right_after_it() {
    for (place, mode, inside) in [
        (Place::AppFolder, ReceiveMode::AppFolder, "Ithmo"),
        (Place::Numbered, ReceiveMode::Numbered, "Ithmo 002 – from MacBook Pro"),
        (Place::Loose, ReceiveMode::Loose, ""),
    ] {
        let mut two = Two::at_first().await;
        if place == Place::Loose {
            two.setting(SettingsPatch {
                receive_mode: Some(ReceiveMode::Numbered),
                place_asked: Some(false),
                ..Default::default()
            })
            .await;
        }
        let one = two.files(0..1);
        let got = two.send(one).await;
        assert!(got.put_away.is_some_and(|p| !p.many), "it asks");
        // (Show and Copy are asked for in the same breath, and the screen is left)
        two.pc.core.put_away(got.id, place).await.unwrap();
        let _ = two.pc.core.copy_received(got.id).await;
        two.pc.core.dismiss(got.id).await;
        assert_eq!(two.mode().await, mode);
        let next = two.files(1..2);
        assert_eq!(two.send(next).await.put_away, None, "{place:?}: it asks again");
        assert!(two.pc.received().join(inside).join("IMG_0001.jpg").is_file(), "{place:?}: {:?}", two.there());
    }
}

/// One that nothing can be saved in: it's said, and the old one stays, for this delivery and for the next.
#[tokio::test]
async fn a_folder_that_cant_be_written_to_changes_nothing() {
    let mut two = Two::at_first().await;
    let one = two.files(0..1);
    let got = two.send(one).await;
    let before = two.pc.core.snapshot().await.unwrap().me.receive_dir;
    let gone = two.pc.dir.path().join("Backups");
    let said = two.pc.core.receive_into(gone, Some(got.id)).await.unwrap_err();
    assert_eq!(said, "“Backups” isn’t there any more.");
    let s = two.pc.core.snapshot().await.unwrap();
    assert_eq!(s.me.receive_dir, before);
    assert!(asked(&s).is_some_and(|p| !p.answered && p.chosen == Place::Loose), "it still asks");
    assert_eq!(two.there(), ["IMG_0000.jpg"]);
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
    two.choose(got.id, Place::Loose).await;
    assert_eq!(many(&two).await, Many::Folder, "it wasn't ticked for this one");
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
    assert_eq!(many(&two).await, Many::Loose, "not without being asked to");
    two.setting(SettingsPatch { many: Some(Many::Folder), ..Default::default() }).await;
    two.choose(got.id, Place::Loose).await;
    assert_eq!(many(&two).await, Many::Loose);
    two.choose(got.id, Place::Together).await;
    assert_eq!(many(&two).await, Many::Folder);
    two.pc.core.dismiss(got.id).await;
    // The next ones go into a folder of their own
    let files = two.files(100..151);
    assert!(two.send(files).await.put_away.is_some_and(|p| p.chosen == Place::Together));
    assert_eq!(two.there().iter().filter(|n| is_the_folder(n) || n.starts_with("From MacBook Pro")).count(), 2);
}

/// "Let's just not make it every time the network changes": it asks somebody new once, wherever the computer is
/// by then (Mission 12 §7).
#[tokio::test]
async fn another_network_between_two_deliveries_asks_nothing() {
    let at = |network: &str| NetworkPlace::On(vec![(0, NetId::named(network))]);
    let place: FaultPlace = Arc::new(Mutex::new(at("home")));
    let on_pc = place.clone();
    let mut two = Two::with(|_| {}, |c| c.fault_place = Some(on_pc)).await;
    two.setting(SettingsPatch { place_asked: Some(false), ..Default::default() }).await;
    let one = two.files(0..1);
    let first = two.send(one).await;
    assert!(first.put_away.is_some_and(|p| !p.many), "somebody new is asked");
    // (Done without choosing is an answer, too: the window says so)
    two.setting(SettingsPatch { place_asked: Some(true), ..Default::default() }).await;
    two.pc.core.dismiss(first.id).await;
    for network in ["hotspot", "work"] {
        *place.lock().unwrap() = at(network);
        let until = Instant::now() + LONG;
        while !two.pc.drain_logs().iter().any(|l| l.contains("The network changed")) {
            assert!(Instant::now() < until, "it doesn't notice {network}");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        let n = two.there().len();
        let next = two.files(n..n + 1);
        assert_eq!(two.send(next).await.put_away, None, "{network}");
    }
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

/// A new computer's first delivery has more than fifty loose files (Mission 12 §5): they're in one folder, and the first
/// question comes with it (Mission 11 §8.2 had put it off to the next one). What's said about the folder has its way
/// back; that's about these, and answers nothing.
#[tokio::test]
async fn a_big_first_delivery_is_in_one_folder_and_brings_the_first_question() {
    let mut two = Two::as_it_comes().await;
    two.setting(SettingsPatch { place_asked: Some(false), ..Default::default() }).await;
    let many = two.files(0..51);
    let got = two.send(many).await;
    let p = got.put_away.clone().expect("asked");
    assert_eq!((p.many, p.chosen, p.together, p.answered), (false, Place::Loose, Some(true), false));
    assert!(is_the_folder(&p.folder), "{p:?}");
    assert_eq!(names(&two.pc.received().join(&p.folder)).len(), 51, "never loose");

    let loose = two.these(got.id, Place::Apart).await;
    assert_eq!((loose.together, loose.answered, two.there().len()), (Some(false), false, 51));
    let back = two.these(got.id, Place::Together).await;
    assert_eq!((back.together, back.answered, two.there()), (Some(true), false, vec![back.folder.clone()]));

    // One of the pictures: from now on. These stay as they are, and the key is still about them, in the folder it names
    two.pc.core.put_away(got.id, Place::AppFolder).await.unwrap();
    let p = two.settled().await.put_away.unwrap();
    assert_eq!((p.chosen, p.together, p.answered), (Place::AppFolder, Some(true), true));
    assert_eq!((two.mode().await, two.there()), (ReceiveMode::AppFolder, vec![p.folder.clone()]));
    let loose = two.these(got.id, Place::Apart).await;
    assert_eq!((loose.chosen, two.there().len(), two.mode().await), (Place::AppFolder, 51, ReceiveMode::AppFolder));
    two.pc.core.put_away(got.id, Place::Numbered).await.unwrap();
    let p = two.settled().await.put_away.unwrap();
    assert_eq!((p.chosen, p.together, two.there().len()), (Place::Numbered, Some(false), 51));
    two.pc.core.dismiss(got.id).await;
    let one = two.files(60..61);
    assert_eq!(two.send(one).await.put_away, None, "it's answered");
}

/// …and none of the pictures ever moves so many out of their folder, not the one that's ticked already either: a
/// picture is the answer to where files go from now on, and nothing else.
#[tokio::test]
async fn a_picture_never_moves_so_many_out_of_their_folder() {
    let mut two = Two::as_it_comes().await;
    two.setting(SettingsPatch { place_asked: Some(false), ..Default::default() }).await;
    let many = two.files(0..51);
    let got = two.send(many).await;
    let folder = got.put_away.clone().expect("asked").folder;
    for (place, mode) in [
        (Place::Loose, ReceiveMode::Loose),
        (Place::AppFolder, ReceiveMode::AppFolder),
        (Place::Numbered, ReceiveMode::Numbered),
        (Place::Loose, ReceiveMode::Loose),
    ] {
        two.pc.core.put_away(got.id, place).await.unwrap();
        let p = two.settled().await.put_away.unwrap();
        assert_eq!(
            (two.there(), names(&two.pc.received().join(&folder)).len()),
            (vec![folder.clone()], 51),
            "{place:?}"
        );
        assert_eq!((p.chosen, p.together, p.answered), (place, Some(true), true), "{place:?}");
        assert_eq!(two.mode().await, mode);
    }
    two.pc.core.dismiss(got.id).await;
    let one = two.files(60..61);
    assert_eq!(two.send(one).await.put_away, None, "it's answered");
}

/// More than fifty were to come, and fewer did (Mission 12 §37): they're in their folder, and the way back is there.
#[cfg(unix)]
#[tokio::test]
async fn when_fewer_than_fifty_come_of_more_the_way_back_is_there() {
    use std::os::unix::fs::PermissionsExt;
    let mut two = Two::as_it_comes().await;
    let files = two.files(0..51);
    files[..10].iter().for_each(|f| std::fs::set_permissions(f, PermissionsExt::from_mode(0o000)).unwrap());
    let got = two.send(files).await;
    let p = got.put_away.clone().expect("the way back is offered");
    assert_eq!((p.many, p.chosen, names(&two.pc.received().join(&p.folder)).len()), (true, Place::Together, 41));
    two.choose(got.id, Place::Loose).await;
    assert_eq!(two.there().len(), 41);
    two.choose(got.id, Place::Together).await;
    assert_eq!(names(&two.pc.received().join(&p.folder)).len(), 41);
}

/// A folder of one's own that's called Ithmo: it's that one with each of the three, never the one it's in; also after
/// a restart, and Received in another way.
#[tokio::test]
async fn a_chosen_folder_called_ithmo_is_the_one() {
    let two = Two::at_first().await;
    let own = two.pc.dir.path().join("Desktop/Ithmo");
    std::fs::create_dir_all(&own).unwrap();
    let now = async |two: &Two| {
        let me = two.pc.core.snapshot().await.unwrap().me;
        (PathBuf::from(me.receive_dir), me.receive_mode, me.receive_chosen)
    };
    two.pc.core.receive_into(own.clone(), None).await.unwrap();
    for mode in
        [ReceiveMode::Loose, ReceiveMode::AppFolder, ReceiveMode::Numbered, ReceiveMode::AppFolder, ReceiveMode::Loose]
    {
        two.setting(SettingsPatch { receive_mode: Some(mode), ..Default::default() }).await;
        assert_eq!(now(&two).await, (own.clone(), mode, true));
    }
}
