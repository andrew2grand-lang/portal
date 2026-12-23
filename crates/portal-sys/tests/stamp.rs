//! `fs::stamp` tells whether anybody touched a file (Mission 11 §2.6).

use portal_sys::fs::{stamp, stamp_of};
use std::io::Write;
use std::time::Duration;

fn a_moment() {
    // (file systems keep times in steps)
    std::thread::sleep(Duration::from_millis(30));
}

#[test]
fn a_file_nobody_touched_keeps_its_stamp() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.bin");
    std::fs::write(&path, b"hello").unwrap();
    let before = stamp(&path).unwrap();
    a_moment();
    let read = std::fs::read(&path).unwrap();
    assert_eq!((read.as_slice(), stamp(&path).unwrap()), (&b"hello"[..], before), "reading it changes nothing");
    assert_eq!(stamp_of(&std::fs::File::open(&path).unwrap()).unwrap(), before, "the same through an open file");
}

#[test]
fn a_change_shows_even_with_the_size_and_the_date_put_back() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.bin");
    std::fs::write(&path, b"hello").unwrap();
    let (before, date) = (stamp(&path).unwrap(), std::fs::metadata(&path).unwrap().modified().unwrap());
    a_moment();
    let mut f = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
    f.write_all(b"jello").unwrap();
    f.set_times(std::fs::FileTimes::new().set_modified(date)).unwrap();
    drop(f);
    let meta = std::fs::metadata(&path).unwrap();
    assert_eq!((meta.len(), meta.modified().unwrap()), (5, date), "looks the same");
    assert_ne!(stamp(&path).unwrap(), before);
}
