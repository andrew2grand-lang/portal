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
use portal_core::events::{Place, PutAwayView, Snapshot, TransferPhase, TransferView};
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
    let mut two = in_two_parts(40).await;
    two.pc.accept(false).await;
    let got = two.both_parts().await;
    let offered = got.put_away.expect("sixty in all");
    two.choose(got.id, Place::Together).await;
    assert_eq!(two.there(), [offered.folder.clone()]);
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
    let mut two = in_two_parts(55).await;
    two.pc.decline().await;
    let first = |s: &Snapshot| s.transfer().is_some_and(|t| t.phase == TransferPhase::Done && t.put_away.is_some());
    let got = view(&two.pc.wait_for_within(LONG, "the first part has its question", first).await);
    let kept = two.choose(got.id, Place::Together).await;
    assert_eq!(names(&two.pc.received().join(kept.put_away.unwrap().folder)).len(), 55);
}

/// So many files are there, and twenty more ask to come in after them.
async fn in_two_parts(first: usize) -> Two {
    let slow = |c: &mut Config| c.fault_rate = Some(4 * 1024 * 1024);
    let mut two = Two::with(slow, |_| {}).await;
    let (mac, pc) = (two.mac.id().await, two.pc.id().await);
    let mut files = two.files(0..first - 1);
    let film = two.mac.dir.path().join("out/film.mov");
    std::fs::write(&film, vec![7; 6 * 1024 * 1024]).unwrap();
    files.push(film);
    two.start(files).await;
    two.pc.wait_for("moving", |s| s.transfer().is_some_and(|t| t.bytes > 1024 * 1024)).await;
    two.pc.core.set_incoming(&mac, Incoming::Ask).await;
    two.mac.wait_for("knows", |s| s.peers.iter().any(|p| p.id == pc && p.accepts == Some(Incoming::Ask))).await;
    let more = two.files(100..120);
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
    assert_eq!(kept.put_away.unwrap().note.as_deref(), Some("1 file stayed in Received."), "the other one is gone");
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

/// Ithmo went down in the middle: the next start does the rest, and History knows.
#[tokio::test]
async fn ended_in_the_middle_the_next_start_does_the_rest() {
    let mut two = Two::new().await;
    let files = two.files(0..51);
    let got = two.send(files).await;
    let (dir, data) = (two.pc.received(), two.pc.dir.path().to_owned());
    let folder = dir.join(got.put_away.unwrap().folder);
    two.pc.wait_for("in History", |s| s.history_count == 1).await;
    let TestNode { core, dir: root, name, port, .. } = two.pc;
    core.shutdown().await;
    // As it is half-way: the note, the folder, twenty of them in it
    std::fs::create_dir(&folder).unwrap();
    let of = |n: usize| format!("IMG_{n:04}.jpg");
    let moves: Vec<_> = (0..51).map(|n| (dir.join(of(n)), folder.join(of(n)))).collect();
    for (from, to) in &moves[..20] {
        std::fs::rename(from, to).unwrap();
    }
    let note = serde_json::json!({ "made": [folder], "moves": moves });
    std::fs::write(data.join("transfers").join(format!("{}.moving", got.id)), note.to_string()).unwrap();

    let mut pc = start_in(&name, root, |c| c.port = port).await;
    let there = |s: &Snapshot| s.history[0].reveal.as_deref().is_some_and(|r| Path::new(r).starts_with(&folder));
    pc.wait_for("the rest is there too", there).await;
    assert_eq!(
        (names(&folder).len(), names(&dir)),
        (51, vec![folder.file_name().unwrap().to_string_lossy().into_owned()])
    );
    // The note goes when History is on the disk
    let left = || names(&data.join("transfers")).into_iter().filter(|n| n.ends_with(".moving")).count();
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
    assert_eq!((first.many, first.chosen), (false, Place::Loose), "as it is already");
    assert_eq!(got.result.clone().unwrap().open.as_deref(), Some(dir.join("IMG_0000.jpg").to_str().unwrap()));

    // A new folder each time: this one too, and the picture on Received still opens it
    let moved = two.choose(got.id, Place::Numbered).await;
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

/// Done without choosing: everything stays as it is, and it was asked.
#[tokio::test]
async fn done_without_choosing_keeps_downloads() {
    let mut two = Two::at_first().await;
    let one = two.files(0..1);
    let got = two.send(one).await;
    assert!(got.put_away.is_some());
    // Not answered and not left: the next one asks
    let one = two.files(1..2);
    let got = two.send(one).await;
    assert!(got.put_away.is_some());
    two.pc.core.dismiss(got.id).await;
    let one = two.files(2..3);
    assert_eq!(two.send(one).await.put_away, None);
    assert_eq!(two.mode().await, ReceiveMode::Loose);
    assert_eq!(two.there().iter().filter(|n| n.ends_with(".jpg")).count(), 3);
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
