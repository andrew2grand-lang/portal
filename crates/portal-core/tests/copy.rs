//! Copy on a delivery that just arrived (Mission 11 §4.2). From the day it was
//! built it failed for every file: the window sends the transfer's id, and the
//! core looked for it among History's entries, which have ids of their own.

mod common;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use common::{TestNode, Transfers, pair, start};
use portal_core::clip::{Contents, MemoryClipboard, Read};
use portal_core::events::TransferPhase;
use portal_core::ids::TransferId;

async fn two() -> (TestNode, TestNode, Arc<MemoryClipboard>) {
    let clip = Arc::new(MemoryClipboard::default());
    let c = clip.clone();
    let mut mac = start("MacBook Pro", |_| {}).await;
    let mut pc = start("Desk PC", move |cfg| cfg.clipboard = c).await;
    pair(&mut mac, &mut pc).await;
    (mac, pc, clip)
}

/// Files of these names (a "/" at the end: a folder with one file in it), sent and saved.
async fn deliver(from: &mut TestNode, to: &mut TestNode, names: &[&str]) -> TransferId {
    let out = from.dir.path().join("out");
    let paths: Vec<PathBuf> = names.iter().map(|n| out.join(n.trim_end_matches('/'))).collect();
    for (name, path) in names.iter().zip(&paths) {
        if name.ends_with('/') {
            std::fs::create_dir_all(path).unwrap();
            std::fs::write(path.join("inside.txt"), name).unwrap();
        } else if !path.exists() {
            std::fs::create_dir_all(&out).unwrap();
            std::fs::write(path, name).unwrap();
        }
    }
    deliver_these(from, to, paths).await
}

async fn deliver_these(from: &mut TestNode, to: &mut TestNode, paths: Vec<PathBuf>) -> TransferId {
    from.core.send(&to.id().await, paths).await.unwrap();
    to.wait_for("the offer", |s| s.transfer().is_some_and(|t| t.phase == TransferPhase::Offered)).await;
    to.accept(false).await;
    let s = to.wait_for("saved", |s| s.transfer().is_some_and(|t| t.phase == TransferPhase::Done)).await;
    s.transfer().unwrap().id
}

#[tokio::test]
async fn it_works_with_history_cleared() {
    let (mut mac, mut pc, clip) = two().await;
    let id = deliver(&mut mac, &mut pc, &["plan.pdf"]).await;
    pc.core.clear_history().await;

    assert_eq!(pc.core.copy_received(id).await, Ok(None));
    assert_eq!(clip.current(), Read::Files(vec![pc.received().join("plan.pdf")]));
    assert_eq!(clip.picture(), None, "not a picture");
}

#[tokio::test]
async fn several_files_and_folders_are_copied_together() {
    let (mut mac, mut pc, clip) = two().await;
    let id = deliver(&mut mac, &mut pc, &["a.txt", "Trip/", "b.txt"]).await;

    assert_eq!(pc.core.copy_received(id).await, Ok(None));
    let Read::Files(mut got) = clip.current() else { panic!("{:?}", clip.current()) };
    got.sort();
    let dir = pc.received();
    assert_eq!(got, [dir.join("Trip"), dir.join("a.txt"), dir.join("b.txt")]);
}

/// The review of the whole: the pop-up still speaks of a delivery when the next one from the same computer has begun,
/// and has taken its place on the list. Its Copy and Show know where it is all the same.
#[tokio::test]
async fn one_whose_place_the_next_has_taken_can_still_be_copied_and_shown() {
    let (mut mac, mut pc, clip) = two().await;
    let first = deliver(&mut mac, &mut pc, &["plan.pdf"]).await;
    let second = deliver(&mut mac, &mut pc, &["Trip/"]).await;
    assert_ne!(first, second);
    let s = pc.core.snapshot().await.unwrap();
    assert!(s.transfers.iter().all(|t| t.id != first), "{:?}", s.transfers);

    assert_eq!(pc.core.copy_received(first).await, Ok(None));
    assert_eq!(clip.current(), Read::Files(vec![pc.received().join("plan.pdf")]));
    assert_eq!(pc.core.where_it_is(first).await, Some(pc.received().join("plan.pdf")));
    assert_eq!(pc.core.where_it_is(second).await, Some(pc.received().join("Trip")));
    assert_eq!(mac.core.where_it_is(first).await, None, "it was sent from there");
}

/// A name that was taken there: what was saved is what's copied.
#[tokio::test]
async fn a_file_saved_under_another_name_is_the_one_copied() {
    let (mut mac, mut pc, clip) = two().await;
    std::fs::create_dir_all(pc.received()).unwrap();
    std::fs::write(pc.received().join("plan.pdf"), "somebody else's").unwrap();
    let id = deliver(&mut mac, &mut pc, &["plan.pdf"]).await;

    assert_eq!(pc.core.copy_received(id).await, Ok(None));
    assert_eq!(clip.current(), Read::Files(vec![pc.received().join("plan (2).pdf")]));
}

#[tokio::test]
async fn whats_gone_is_said_and_the_rest_is_copied() {
    let (mut mac, mut pc, clip) = two().await;
    let dir = pc.received().file_name().unwrap().to_string_lossy().into_owned();
    let id = deliver(&mut mac, &mut pc, &["a.txt", "b.txt", "c.txt"]).await;
    let gone = |name: &str| std::fs::remove_file(pc.received().join(name)).unwrap();

    gone("b.txt");
    let said = pc.core.copy_received(id).await.unwrap();
    assert_eq!(said.as_deref(), Some(&*format!("1 of them isn’t in {dir} any more, so it wasn’t copied.")));
    let kept = vec![pc.received().join("a.txt"), pc.received().join("c.txt")];
    assert_eq!(clip.current(), Read::Files(kept));

    let before = clip.current();
    gone("a.txt");
    gone("c.txt");
    let said = pc.core.copy_received(id).await.unwrap_err();
    assert_eq!(said, format!("They aren’t in {dir} any more. They may have been moved or deleted."));
    assert_eq!(clip.current(), before, "what was copied before stays");

    let one = deliver(&mut mac, &mut pc, &["d.txt"]).await;
    std::fs::rename(pc.received().join("d.txt"), pc.dir.path().join("elsewhere.txt")).unwrap();
    let said = pc.core.copy_received(one).await.unwrap_err();
    assert_eq!(said, format!("It isn’t in {dir} any more. It may have been moved or deleted."));
}

/// A photo goes on it twice: as the file, for a folder, and as the picture,
/// for a chat or a document.
#[tokio::test]
async fn a_single_picture_is_copied_as_the_file_and_as_the_picture() {
    let (mut mac, mut pc, clip) = two().await;
    let photo = mac.dir.path().join("out/beach.jpg");
    std::fs::create_dir_all(photo.parent().unwrap()).unwrap();
    image::RgbImage::from_fn(64, 48, |x, y| image::Rgb([x as u8 * 3, y as u8 * 4, 90])).save(&photo).unwrap();
    let id = deliver_these(&mut mac, &mut pc, vec![photo.clone()]).await;

    assert_eq!(pc.core.copy_received(id).await, Ok(None));
    let saved = pc.received().join("beach.jpg");
    assert_eq!(clip.current(), Read::Files(vec![saved.clone()]), "read back, it's a file: never sent on as a copy");
    let picture = clip.picture().expect("the picture too");
    if cfg!(target_os = "macos") {
        // The file's own bytes: the system makes of them what an app asks for
        assert_eq!(picture.formats, [("public.jpeg".to_owned(), std::fs::read(&saved).unwrap())]);
    } else {
        assert_eq!(picture.formats.len(), 1);
        assert_eq!(picture.formats[0].0, "CF_DIB");
        assert_eq!(picture.formats[0].1.len(), 40 + 64 * 48 * 4);
    }

    // Two pictures: files only, or the first would stand for both
    let other = photo.with_file_name("hills.jpg");
    std::fs::copy(&photo, &other).unwrap();
    let id = deliver_these(&mut mac, &mut pc, vec![photo, other]).await;
    assert_eq!(pc.core.copy_received(id).await, Ok(None));
    assert_eq!(clip.picture(), None);

    // Called a picture, and isn't one
    let id = deliver(&mut mac, &mut pc, &["not really.png"]).await;
    assert_eq!(pc.core.copy_received(id).await, Ok(None));
    assert_eq!(clip.current(), Read::Files(vec![pc.received().join("not really.png")]));
    assert_eq!(clip.picture(), None);
}

/// Both computers share their clipboards: a delivery copied on one of them
/// stays there. It came from the other in the first place.
#[tokio::test]
async fn a_copied_delivery_isnt_sent_back() {
    let (mac_clip, pc_clip) = (Arc::new(MemoryClipboard::default()), Arc::new(MemoryClipboard::default()));
    let (a, b) = (mac_clip.clone(), pc_clip.clone());
    let mut mac = start("MacBook Pro", move |c| c.clipboard = a).await;
    let mut pc = start("Desk PC", move |c| c.clipboard = b).await;
    pair(&mut mac, &mut pc).await;
    let (mac_id, pc_id) = (mac.id().await, pc.id().await);
    mac.core.set_clip_sync(&pc_id, true).await;
    pc.core.set_clip_sync(&mac_id, true).await;
    pc.wait_for("shares its copies", |s| s.peers.iter().any(|p| p.clip.as_ref().is_some_and(|c| c.mine))).await;

    let photo = mac.dir.path().join("out/beach.png");
    std::fs::create_dir_all(photo.parent().unwrap()).unwrap();
    image::RgbImage::from_fn(20, 20, |x, y| image::Rgb([x as u8, y as u8, 9])).save(&photo).unwrap();
    let id = deliver_these(&mut mac, &mut pc, vec![photo]).await;
    pc.core.copy_received(id).await.unwrap();
    // Longer than two looks at the clipboard
    tokio::time::sleep(Duration::from_millis(1600)).await;
    assert_eq!(mac_clip.current(), Read::Empty);
    assert!(pc.core.snapshot().await.unwrap().clips.is_empty(), "nor is it in Recent");

    // (And a copy made after it goes as ever.)
    pc_clip.copy(Contents { text: Some("typed later".into()), ..Default::default() });
    mac.wait_for("the later copy", |s| !s.clips.is_empty()).await;
    let Read::Contents { contents, .. } = mac_clip.current() else { panic!("{:?}", mac_clip.current()) };
    assert_eq!(contents.text.as_deref(), Some("typed later"));
}

#[tokio::test]
async fn only_what_arrived_here_can_be_copied() {
    let (mut mac, mut pc, clip) = two().await;
    let id = deliver(&mut mac, &mut pc, &["plan.pdf"]).await;
    let no = Err("That isn’t here to copy any more.".to_owned());
    assert_eq!(pc.core.copy_received(TransferId::from_number(1)).await, no, "none with that id");
    assert_eq!(mac.core.copy_received(id).await, no, "it was sent from there");
    pc.core.dismiss(id).await;
    pc.wait_for("taken off the screen", |s| s.transfers.is_empty()).await;
    assert_eq!(pc.core.copy_received(id).await, no, "Done was pressed");
    assert_eq!(clip.current(), Read::Empty);
}
