use std::fs;
use std::io::ErrorKind;
use std::sync::{Arc, Barrier};
use std::time::{Duration, Instant};

use portal_sys::fs::rename_noreplace;

#[test]
fn moves_a_file_when_the_target_is_free() {
    let dir = tempfile::tempdir().unwrap();
    let from = dir.path().join("a.txt");
    let to = dir.path().join("b.txt");
    fs::write(&from, b"hello").unwrap();

    rename_noreplace(&from, &to, Duration::ZERO).unwrap();

    assert!(!from.exists());
    assert_eq!(fs::read(&to).unwrap(), b"hello");
}

#[test]
fn refuses_to_replace_an_existing_file_and_leaves_both_untouched() {
    let dir = tempfile::tempdir().unwrap();
    let from = dir.path().join("new.txt");
    let to = dir.path().join("old.txt");
    fs::write(&from, b"new").unwrap();
    fs::write(&to, b"old").unwrap();

    let err = rename_noreplace(&from, &to, Duration::ZERO).unwrap_err();

    assert_eq!(err.kind(), ErrorKind::AlreadyExists);
    assert_eq!(fs::read(&from).unwrap(), b"new");
    assert_eq!(fs::read(&to).unwrap(), b"old");
}

#[test]
fn moves_a_directory_with_its_contents() {
    let dir = tempfile::tempdir().unwrap();
    let from = dir.path().join("folder");
    fs::create_dir_all(from.join("inner")).unwrap();
    fs::write(from.join("inner/f.txt"), b"x").unwrap();
    let to = dir.path().join("moved");

    rename_noreplace(&from, &to, Duration::ZERO).unwrap();

    assert_eq!(fs::read(to.join("inner/f.txt")).unwrap(), b"x");
}

#[test]
fn refuses_to_replace_an_existing_directory() {
    let dir = tempfile::tempdir().unwrap();
    let from = dir.path().join("a");
    let to = dir.path().join("b");
    fs::create_dir(&from).unwrap();
    fs::create_dir(&to).unwrap();

    let err = rename_noreplace(&from, &to, Duration::ZERO).unwrap_err();

    assert_eq!(err.kind(), ErrorKind::AlreadyExists);
    assert!(from.exists());
}

#[test]
fn exactly_one_of_many_racing_renames_wins() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("target.bin");
    let racers = 16;
    let barrier = Arc::new(Barrier::new(racers));
    let mut handles = Vec::new();
    for i in 0..racers {
        let src = dir.path().join(format!("src-{i}"));
        fs::write(&src, format!("{i}")).unwrap();
        let (barrier, target) = (barrier.clone(), target.clone());
        handles.push(std::thread::spawn(move || {
            barrier.wait();
            rename_noreplace(&src, &target, Duration::ZERO).map(|_| i)
        }));
    }
    let results: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();

    let winners: Vec<usize> = results.iter().filter_map(|r| r.as_ref().ok().copied()).collect();
    assert_eq!(winners.len(), 1, "exactly one rename may succeed: {results:?}");
    for r in results.iter().filter(|r| r.is_err()) {
        assert_eq!(r.as_ref().unwrap_err().kind(), ErrorKind::AlreadyExists);
    }
    assert_eq!(fs::read_to_string(&target).unwrap(), winners[0].to_string());
}

/// 23 Dec, on GitHub's Windows: the first of three things that had arrived was refused its place
/// ("access denied") because something looked at it for a moment, and the whole delivery was
/// taken back and deleted. A virus scanner or an open Explorer window does that to anybody.
#[cfg(windows)]
#[test]
fn a_file_or_folder_thats_open_elsewhere_for_a_moment_is_waited_for() {
    use std::os::windows::fs::OpenOptionsExt;
    let dir = tempfile::tempdir().unwrap();
    // (as a scanner opens it: others may read and write it, but not move it)
    let open = |path: &std::path::Path| std::fs::OpenOptions::new().read(true).share_mode(1 | 2).open(path).unwrap();
    for folder in [false, true] {
        let from = dir.path().join(format!("from-{folder}"));
        let to = dir.path().join(format!("to-{folder}"));
        let inside = if folder { from.join("a.jpg") } else { from.clone() };
        std::fs::create_dir_all(inside.parent().unwrap()).unwrap();
        std::fs::write(&inside, "photo").unwrap();

        let looks = open(&inside);
        assert!(rename_noreplace(&from, &to, Duration::ZERO).is_err(), "folder {folder}: nothing holds it");
        // Open for good: an error, but not before its time is over
        let began = Instant::now();
        assert!(rename_noreplace(&from, &to, Duration::from_millis(600)).is_err());
        assert!(began.elapsed() >= Duration::from_millis(600) && began.elapsed() < Duration::from_secs(3));
        // Open for a moment: it gets there
        let scanner = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(700));
            drop(looks);
        });
        rename_noreplace(&from, &to, Duration::from_secs(10)).unwrap();
        assert!(to.exists() && !from.exists(), "folder {folder}");
        scanner.join().unwrap();
    }
}

/// A name that's taken isn't something to wait for.
#[test]
fn a_name_thats_taken_is_said_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let (from, to) = (dir.path().join("a"), dir.path().join("b"));
    std::fs::write(&from, "new").unwrap();
    std::fs::write(&to, "old").unwrap();
    let began = Instant::now();
    let err = rename_noreplace(&from, &to, Duration::from_secs(10)).unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::AlreadyExists);
    assert!(began.elapsed() < Duration::from_secs(1));
}
