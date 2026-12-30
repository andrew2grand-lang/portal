//! File-system operations std doesn't offer.

use std::io;
use std::path::Path;
use std::time::{Duration, Instant};

/// Moves `from` to `to`, failing with [`io::ErrorKind::AlreadyExists`] instead of
/// replacing anything already at `to`. Works for files and directories on the
/// same volume.
///
/// `std::fs::rename` silently replaces existing files on both macOS and
/// Windows, so received files must never be moved into place with it.
///
/// For up to `patience` it waits for something that has the file, or one in the
/// folder, open: on Windows that refuses a move, and a virus scanner, the
/// search index or an open Explorer window looks at a new file for a moment.
///
/// Some drives can't do it in one step (exFAT, FAT, a few network drives): there
/// it's `rename_if_free`.
pub fn rename_noreplace(from: &Path, to: &Path, patience: Duration) -> io::Result<()> {
    patiently(patience, || match imp::rename_noreplace(from, to) {
        #[cfg(unix)]
        Err(e) if unsupported(&e) => rename_if_free(from, to),
        done => done,
    })
}

/// Tries again, less and less often, while the answer is that something else
/// has it open. (Elsewhere than on Windows that's no reason to refuse.)
pub fn patiently<T>(patience: Duration, mut what: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    let (began, mut wait) = (Instant::now(), Duration::from_millis(10));
    loop {
        match what() {
            Err(e) if held(&e) && began.elapsed() < patience => {
                std::thread::sleep(wait);
                wait = (wait * 2).min(Duration::from_millis(250));
            }
            done => return done,
        }
    }
}

/// 5: access denied (also for a folder with something open in it), 32: in use
/// by another program, 33: a part of it is, 303: it's just being deleted.
pub fn held(e: &io::Error) -> bool {
    cfg!(windows) && matches!(e.raw_os_error(), Some(5 | 32 | 33 | 303))
}

/// What a drive answers that can't do what it's asked. (Which of these differs.)
pub fn unsupported(e: &io::Error) -> bool {
    #[cfg(unix)]
    let codes = [libc::ENOTSUP, libc::EOPNOTSUPP, libc::EINVAL, libc::ENOSYS];
    #[cfg(windows)]
    let codes = [1, 50]; // (no such function, not supported)
    #[cfg(not(any(unix, windows)))]
    let codes = [];
    e.raw_os_error().is_some_and(|code| codes.contains(&code))
}

/// Looks whether the name is free, and then renames. In between there's a moment
/// in which another program could put something there under the very same name,
/// and that would be replaced. It's as small as it can be: Ithmo asks for names it
/// has just chosen because they were free, and nobody else knows them. Ithmo itself
/// can: two deliveries that end together may both have a "film.mov". So one after
/// the other.
#[cfg(unix)]
fn rename_if_free(from: &Path, to: &Path) -> io::Result<()> {
    static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    match std::fs::symlink_metadata(to) {
        Ok(_) => Err(io::ErrorKind::AlreadyExists.into()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => std::fs::rename(from, to),
        Err(e) => Err(e),
    }
}

/// Can the drive this folder is on hold links? exFAT and FAT can't. (It makes one
/// there, and takes it away again.)
pub fn keeps_links(dir: &Path) -> bool {
    #[cfg(unix)]
    {
        let link = dir.join(format!(".a-link-{}", std::process::id()));
        let made = std::os::unix::fs::symlink("nowhere", &link);
        let _ = std::fs::remove_file(&link);
        // (a full or a missing drive says so when it's written to)
        !made.is_err_and(|e| unsupported(&e) || e.raw_os_error() == Some(libc::EPERM))
    }
    #[cfg(not(unix))]
    {
        let _ = dir;
        false
    }
}

/// Every extended attribute of `path` (name, value), not following a link
/// (Mission 08 §1.5: bundles keep them). Empty if there are none or they
/// can't be read.
#[cfg(target_vendor = "apple")]
pub fn xattrs(path: &Path) -> Vec<(String, Vec<u8>)> {
    use std::ffi::{CStr, CString};
    use std::os::unix::ffi::OsStrExt;
    let Ok(c) = CString::new(path.as_os_str().as_bytes()) else { return Vec::new() };
    // SAFETY: `c` is NUL-terminated; each buffer is sized by the call before it.
    unsafe {
        let len = libc::listxattr(c.as_ptr(), std::ptr::null_mut(), 0, libc::XATTR_NOFOLLOW);
        if len <= 0 {
            return Vec::new();
        }
        let mut names = vec![0u8; len as usize];
        let len = libc::listxattr(c.as_ptr(), names.as_mut_ptr().cast(), names.len(), libc::XATTR_NOFOLLOW);
        if len <= 0 {
            return Vec::new();
        }
        names.truncate(len as usize);
        let mut out = Vec::new();
        for name in names.split(|b| *b == 0).filter(|n| !n.is_empty()) {
            let Ok(cname) = CString::new(name) else { continue };
            let size = libc::getxattr(c.as_ptr(), cname.as_ptr(), std::ptr::null_mut(), 0, 0, libc::XATTR_NOFOLLOW);
            if size < 0 {
                continue;
            }
            let mut value = vec![0u8; size as usize];
            let got = libc::getxattr(
                c.as_ptr(),
                cname.as_ptr(),
                value.as_mut_ptr().cast(),
                value.len(),
                0,
                libc::XATTR_NOFOLLOW,
            );
            if got < 0 {
                continue;
            }
            value.truncate(got as usize);
            out.push((CStr::from_ptr(cname.as_ptr()).to_string_lossy().into_owned(), value));
        }
        out
    }
}

/// Hands a file's data to the drive (Mission 08 §1.6). On macOS a plain
/// `fsync`: std's `sync_data` is `F_FULLFSYNC` there, which empties the
/// drive's whole cache and takes milliseconds to seconds, once per file. The
/// caller follows a batch of these with one full flush (any `F_FULLFSYNC`
/// covers everything written before it), so the batch is just as safe. The
/// same on Windows, where `sync_data` is `FlushFileBuffers`. Elsewhere it is
/// `sync_data`.
pub fn flush_data(file: &std::fs::File) -> io::Result<()> {
    #[cfg(target_vendor = "apple")]
    {
        use std::os::fd::AsRawFd;
        // SAFETY: the descriptor belongs to `file`, open for the whole call.
        let rc = unsafe { libc::fsync(file.as_raw_fd()) };
        if rc == 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
    }
    #[cfg(windows)]
    return imp::hand_over(file).or_else(|_| file.sync_data());
    #[cfg(not(any(target_vendor = "apple", windows)))]
    file.sync_data()
}

/// Writes `bytes` to `path` through a temporary file in the same folder, then
/// renames it over `path` (replacing it on purpose). On Unix the file is
/// created with mode 0600 before any byte is written.
pub fn write_private_file(path: &Path, bytes: &[u8]) -> io::Result<()> {
    use std::io::Write;

    let dir = path.parent().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "path has no parent"))?;
    let name = path.file_name().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "path has no file name"))?;
    let mut tmp_name = std::ffi::OsString::from(".");
    tmp_name.push(name);
    tmp_name.push(format!(".tmp-{}", std::process::id()));
    let tmp = dir.join(tmp_name);

    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let result = (|| {
        let mut file = options.open(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        put_in_place(&tmp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

/// Renames `tmp` over `path`. Windows refuses that while another program (a
/// virus scanner, a backup) has the old file open, usually for a moment.
fn put_in_place(tmp: &Path, path: &Path) -> io::Result<()> {
    patiently(Duration::from_millis(300), || std::fs::rename(tmp, path))
}

/// What a file looks like from outside. Two equal stamps: nobody has touched
/// it in between (Mission 11 §2.6). The change time is the system's own; a
/// program that puts the modified time back can't put that back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stamp {
    pub len: u64,
    modified: i128,
    changed: i128,
}

impl Stamp {
    /// As long, and written at the same time: only what's said about it (a tag,
    /// its rights) may be another, or somebody has put its date back.
    pub fn reads_the_same(&self, other: &Stamp) -> bool {
        (self.len, self.modified) == (other.len, other.modified)
    }
}

pub fn stamp(path: &Path) -> io::Result<Stamp> {
    #[cfg(unix)]
    return Ok(stamp_from(&std::fs::metadata(path)?));
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // (FILE_READ_ATTRIBUTES: works on a file that others keep open)
        stamp_of(&std::fs::OpenOptions::new().access_mode(0x80).open(path)?)
    }
}

/// The same, of a file that's open here.
pub fn stamp_of(file: &std::fs::File) -> io::Result<Stamp> {
    #[cfg(unix)]
    return Ok(stamp_from(&file.metadata()?));
    #[cfg(windows)]
    imp::stamp_of(file)
}

#[cfg(unix)]
fn stamp_from(m: &std::fs::Metadata) -> Stamp {
    use std::os::unix::fs::MetadataExt;
    let ns = |s: i64, ns: i64| i128::from(s) * 1_000_000_000 + i128::from(ns);
    Stamp { len: m.len(), modified: ns(m.mtime(), m.mtime_nsec()), changed: ns(m.ctime(), m.ctime_nsec()) }
}

/// Opens a file to write in that's this app's own: on Windows nobody else can
/// write to it meanwhile (a Mac has no such thing: `Stamp`s tell afterwards).
pub fn own(options: &mut std::fs::OpenOptions) -> &mut std::fs::OpenOptions {
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_SHARE_READ | FILE_SHARE_DELETE
        options.share_mode(0x1 | 0x4);
    }
    options
}

/// Is this file only in the cloud, whoever's it is? What's in it has to be
/// fetched before it can be read, and reading it waits for that. By what the
/// system says about the file alone: asking doesn't fetch it.
pub fn only_in_cloud(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| {
        #[cfg(target_os = "macos")]
        let flags = std::os::macos::fs::MetadataExt::st_flags(&m);
        #[cfg(windows)]
        let flags = std::os::windows::fs::MetadataExt::file_attributes(&m);
        #[cfg(not(any(target_os = "macos", windows)))]
        let flags = 0;
        m.is_file() && says_cloud(flags)
    })
}

/// May this app read this file or folder, as far as the system says so without asking anybody? On a Mac
/// somebody may have to allow it first (Desktop, Downloads), and trying would bring up that question.
pub fn may_read(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        let Ok(path) = std::ffi::CString::new(path.as_os_str().as_bytes()) else { return false };
        // SAFETY: a path that ends in a zero, and it's only read.
        unsafe { libc::access(path.as_ptr(), libc::R_OK) == 0 }
    }
    #[cfg(not(unix))]
    path.exists()
}

/// How much the system can still put on the drive this folder is on, for something a person has asked for.
/// (macOS: with what it would make room from by itself, such as files that are in iCloud too. That a drive has
/// little free space says nothing there.) None: it doesn't say.
pub fn room_for_more(dir: &Path) -> Option<u64> {
    #[cfg(target_os = "macos")]
    {
        use objc2_foundation::{NSArray, NSNumber, NSString, NSURL, NSURLVolumeAvailableCapacityForImportantUsageKey};
        let url = NSURL::fileURLWithPath(&NSString::from_str(&dir.display().to_string()));
        // SAFETY: a constant string of the system's.
        let key = unsafe { NSURLVolumeAvailableCapacityForImportantUsageKey };
        let values = url.resourceValuesForKeys_error(&NSArray::from_slice(&[key])).ok()?;
        let room = values.objectForKey(key)?.downcast::<NSNumber>().ok()?.as_i64();
        // (0: a drive that doesn't know)
        u64::try_from(room).ok().filter(|r| *r > 0)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = dir;
        None
    }
}

fn says_cloud(flags: u32) -> bool {
    // A Mac: SF_DATALESS. Windows: what's in it is fetched when it's read, or
    // when it's opened, or it's offline (what older providers say).
    let cloud = match () {
        _ if cfg!(target_os = "macos") => 0x4000_0000,
        _ if cfg!(windows) => 0x0040_0000 | 0x0004_0000 | 0x0000_1000,
        _ => 0,
    };
    flags & cloud != 0
}

/// Hides a folder in Explorer (Windows). Dot-names are already hidden on macOS.
pub fn hide(path: &Path) {
    #[cfg(windows)]
    imp::hide(path);
    #[cfg(not(windows))]
    let _ = path;
}

#[cfg(target_vendor = "apple")]
mod imp {
    use std::ffi::CString;
    use std::io;
    use std::os::unix::ffi::OsStrExt;
    use std::path::Path;

    pub fn rename_noreplace(from: &Path, to: &Path) -> io::Result<()> {
        let from = CString::new(from.as_os_str().as_bytes())?;
        let to = CString::new(to.as_os_str().as_bytes())?;
        // SAFETY: both pointers are valid NUL-terminated strings for the call.
        let rc = unsafe { libc::renamex_np(from.as_ptr(), to.as_ptr(), libc::RENAME_EXCL) };
        if rc == 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
    }
}

#[cfg(any(target_os = "linux", target_os = "android"))]
mod imp {
    use std::ffi::CString;
    use std::io;
    use std::os::unix::ffi::OsStrExt;
    use std::path::Path;

    pub fn rename_noreplace(from: &Path, to: &Path) -> io::Result<()> {
        let from = CString::new(from.as_os_str().as_bytes())?;
        let to = CString::new(to.as_os_str().as_bytes())?;
        // SAFETY: both pointers are valid NUL-terminated strings for the call.
        // (The flags are a c_uint on Linux and Android; the constant's type differs.)
        let rc = unsafe {
            libc::renameat2(libc::AT_FDCWD, from.as_ptr(), libc::AT_FDCWD, to.as_ptr(), libc::RENAME_NOREPLACE as _)
        };
        if rc == 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
    }
}

#[cfg(windows)]
mod imp {
    use std::io;
    use std::os::windows::ffi::OsStrExt;
    use std::path::{Path, PathBuf};

    use windows::Win32::Storage::FileSystem::{MOVE_FILE_FLAGS, MoveFileExW};
    use windows::core::PCWSTR;

    fn wide(p: &Path) -> Vec<u16> {
        p.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
    }

    pub fn stamp_of(file: &std::fs::File) -> io::Result<super::Stamp> {
        use std::os::windows::io::AsRawHandle;
        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::Storage::FileSystem::{FILE_BASIC_INFO, FileBasicInfo, GetFileInformationByHandleEx};
        let mut info = FILE_BASIC_INFO::default();
        // SAFETY: the handle belongs to `file`, open for the whole call, and
        // `info` is as large as the call is told.
        unsafe {
            GetFileInformationByHandleEx(
                HANDLE(file.as_raw_handle()),
                FileBasicInfo,
                (&raw mut info).cast(),
                size_of::<FILE_BASIC_INFO>() as u32,
            )
        }
        .map_err(crate::windows::to_io_error)?;
        Ok(super::Stamp {
            len: file.metadata()?.len(),
            modified: info.LastWriteTime.into(),
            changed: info.ChangeTime.into(),
        })
    }

    /// Everything of this file goes from memory to the drive, without the wait
    /// for the drive to empty its own cache (FLUSH_FLAGS_NO_SYNC, since Windows 8).
    pub fn hand_over(file: &std::fs::File) -> io::Result<()> {
        use std::ffi::c_void;
        use std::os::windows::io::AsRawHandle;
        #[repr(C)]
        struct Status {
            status: isize,
            information: usize,
        }
        #[link(name = "ntdll", kind = "raw-dylib")]
        unsafe extern "system" {
            fn NtFlushBuffersFileEx(
                file: *mut c_void,
                flags: u32,
                parameters: *const c_void,
                size: u32,
                status: *mut Status,
            ) -> i32;
        }
        const NO_SYNC: u32 = 2;
        let mut status = Status { status: 0, information: 0 };
        // SAFETY: the handle belongs to `file`, open for the whole call; there are
        // no parameters, and `status` is what the call writes its result to.
        let rc =
            unsafe { NtFlushBuffersFileEx(file.as_raw_handle().cast(), NO_SYNC, std::ptr::null(), 0, &raw mut status) };
        if rc >= 0 { Ok(()) } else { Err(io::Error::other(format!("NTSTATUS {rc:#x}"))) }
    }

    #[test]
    fn a_file_is_handed_to_the_drive() {
        let dir = tempfile::tempdir().unwrap();
        let mut file = std::fs::File::create(dir.path().join("a.txt")).unwrap();
        std::io::Write::write_all(&mut file, b"a").unwrap();
        hand_over(&file).unwrap();
    }

    pub fn hide(path: &Path) {
        use windows::Win32::Storage::FileSystem::{
            FILE_ATTRIBUTE_HIDDEN, FILE_FLAGS_AND_ATTRIBUTES, GetFileAttributesW, SetFileAttributesW,
        };
        let w = wide(path);
        // SAFETY: w is NUL-terminated and outlives both calls.
        unsafe {
            let current = GetFileAttributesW(PCWSTR(w.as_ptr()));
            if current != u32::MAX {
                let _ = SetFileAttributesW(
                    PCWSTR(w.as_ptr()),
                    FILE_FLAGS_AND_ATTRIBUTES(current | FILE_ATTRIBUTE_HIDDEN.0),
                );
            }
        }
    }

    /// In the form that may be as long as it likes (`\\?\`). canonicalize() makes
    /// that, but it asks the drive for it, and some can't say (drives that a
    /// program makes: in memory, encrypted, over a network). There it's built
    /// from the path as it's written.
    fn whole(path: &Path) -> io::Result<PathBuf> {
        match std::fs::canonicalize(path) {
            Err(_) if std::fs::symlink_metadata(path).is_ok() => std::path::absolute(path).map(|p| verbatim(&p)),
            done => done,
        }
    }

    /// `C:\a` as `\\?\C:\a`, `\\server\share\a` as `\\?\UNC\server\share\a`.
    fn verbatim(path: &Path) -> PathBuf {
        use std::os::windows::ffi::OsStringExt;
        use std::path::{Component, Prefix};
        let Some(Component::Prefix(prefix)) = path.components().next() else { return path.to_owned() };
        let (start, skip) = match prefix.kind() {
            Prefix::Disk(_) => (r"\\?\", 0),
            Prefix::UNC(..) => (r"\\?\UNC\", 2),
            _ => return path.to_owned(), // (it is already)
        };
        let rest: Vec<u16> = path.as_os_str().encode_wide().skip(skip).collect();
        let mut whole = std::ffi::OsString::from(start);
        whole.push(std::ffi::OsString::from_wide(&rest));
        whole.into()
    }

    #[test]
    fn a_path_in_the_form_without_a_limit() {
        for (path, want) in [
            (r"C:\a\b.txt", r"\\?\C:\a\b.txt"),
            (r"\\server\share\b.txt", r"\\?\UNC\server\share\b.txt"),
            (r"\\?\C:\a", r"\\?\C:\a"),
        ] {
            assert_eq!(verbatim(Path::new(path)), Path::new(want));
        }
        let dir = tempfile::tempdir().unwrap();
        let (from, to) = (dir.path().join("a.txt"), dir.path().join("b.txt"));
        std::fs::write(&from, "a").unwrap();
        std::fs::rename(verbatim(&from), verbatim(&to)).unwrap();
        assert_eq!(std::fs::read(&to).unwrap(), b"a");
    }

    pub fn rename_noreplace(from: &Path, to: &Path) -> io::Result<()> {
        // The target doesn't exist yet: its parent does, and the name comes after it.
        let from = whole(from)?;
        let parent = to.parent().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "target has no parent"))?;
        let name = to.file_name().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "target has no name"))?;
        let to = whole(parent)?.join(name);
        let (wf, wt) = (wide(&from), wide(&to));
        // No MOVEFILE_REPLACE_EXISTING: an existing target fails with ERROR_ALREADY_EXISTS.
        // SAFETY: both buffers are NUL-terminated UTF-16 and outlive the call.
        unsafe { MoveFileExW(PCWSTR(wf.as_ptr()), PCWSTR(wt.as_ptr()), MOVE_FILE_FLAGS(0)) }
            .map_err(crate::windows::to_io_error)
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    /// What it does where the drive can't do it in one step.
    #[test]
    fn a_plain_rename_only_goes_to_a_name_thats_free() {
        let dir = tempfile::tempdir().unwrap();
        let at = |name: &str| dir.path().join(name);
        std::fs::write(at("new"), "new").unwrap();
        std::fs::write(at("taken"), "somebody else's").unwrap();
        std::fs::create_dir(at("folder")).unwrap(); // (an empty one would be replaced)
        std::fs::create_dir(at("new folder")).unwrap();
        for (from, to) in [("new", "taken"), ("new folder", "folder")] {
            assert_eq!(rename_if_free(&at(from), &at(to)).unwrap_err().kind(), io::ErrorKind::AlreadyExists);
        }
        assert_eq!(std::fs::read(at("taken")).unwrap(), b"somebody else's");
        rename_if_free(&at("new"), &at("free")).unwrap();
        rename_if_free(&at("new folder"), &at("free folder")).unwrap();
        assert!(!at("new").exists() && at("free").is_file() && at("free folder").is_dir());
        assert_eq!(rename_if_free(&at("new"), &at("x")).unwrap_err().kind(), io::ErrorKind::NotFound);
    }

    #[test]
    fn of_two_at_once_only_one_gets_the_name() {
        let dir = tempfile::tempdir().unwrap();
        for round in 0..300 {
            let at = |name: &str| dir.path().join(format!("{round} {name}"));
            let both = [at("one"), at("two")];
            both.iter().for_each(|p| std::fs::write(p, p.to_str().unwrap()).unwrap());
            let (start, to) = (std::sync::Barrier::new(2), at("film.mov"));
            let got = std::thread::scope(|s| {
                let go = |from| {
                    start.wait();
                    rename_if_free(from, &to).is_ok()
                };
                let ends = both.each_ref().map(|from| s.spawn(move || go(from)));
                ends.map(|t| t.join().unwrap())
            });
            assert_ne!(got[0], got[1], "round {round}");
            assert_ne!(both[0].exists(), both[1].exists(), "round {round}: the other one still has its own");
        }
    }

    #[test]
    fn this_drive_keeps_links() {
        let dir = tempfile::tempdir().unwrap();
        assert!(keeps_links(dir.path()));
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0, "nothing of it is left");
    }
}

#[cfg(test)]
mod cloud {
    use super::*;

    #[test]
    fn a_file_thats_only_in_the_cloud_is_known_by_its_flags() {
        assert!(!says_cloud(0));
        if cfg!(target_os = "macos") {
            assert!(says_cloud(0x4000_0000 | 0x20)); // (compressed, too)
            assert!(!says_cloud(0x20 | 0x8000)); // compressed, hidden
        }
        if cfg!(windows) {
            for one in [0x0040_0000, 0x0004_0000, 0x1000] {
                assert!(says_cloud(one | 0x20), "{one:#x}");
            }
            assert!(!says_cloud(0x20 | 0x2 | 0x0008_0000)); // an archive, hidden, always kept here
        }
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.txt");
        std::fs::write(&file, "a").unwrap();
        assert!(!only_in_cloud(&file) && !only_in_cloud(dir.path()) && !only_in_cloud(&dir.path().join("none")));
        // (this one can be set by hand)
        #[cfg(windows)]
        {
            let set = std::process::Command::new("attrib").arg("+O").arg(&file).status().unwrap();
            assert!(set.success() && only_in_cloud(&file));
        }
    }
}
