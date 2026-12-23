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
pub fn rename_noreplace(from: &Path, to: &Path, patience: Duration) -> io::Result<()> {
    patiently(patience, || imp::rename_noreplace(from, to))
}

/// Tries again, less and less often, while the answer is that something else
/// has it open. (Elsewhere than on Windows that's no reason to refuse a move.)
fn patiently<T>(patience: Duration, mut what: impl FnMut() -> io::Result<T>) -> io::Result<T> {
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
fn held(e: &io::Error) -> bool {
    cfg!(windows) && matches!(e.raw_os_error(), Some(5 | 32 | 33 | 303))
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
/// covers everything written before it), so the batch is just as safe.
/// Elsewhere it is `sync_data`.
pub fn flush_data(file: &std::fs::File) -> io::Result<()> {
    #[cfg(target_vendor = "apple")]
    {
        use std::os::fd::AsRawFd;
        // SAFETY: the descriptor belongs to `file`, open for the whole call.
        let rc = unsafe { libc::fsync(file.as_raw_fd()) };
        if rc == 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
    }
    #[cfg(not(target_vendor = "apple"))]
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
    use std::path::Path;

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

    pub fn rename_noreplace(from: &Path, to: &Path) -> io::Result<()> {
        // canonicalize() returns std's own verbatim (\\?\) form, so long paths
        // work without building the prefix by hand. The target doesn't exist
        // yet, so resolve its parent and re-attach the name.
        let from = std::fs::canonicalize(from)?;
        let parent = to.parent().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "target has no parent"))?;
        let name = to.file_name().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "target has no name"))?;
        let to = std::fs::canonicalize(parent)?.join(name);
        let (wf, wt) = (wide(&from), wide(&to));
        // No MOVEFILE_REPLACE_EXISTING: an existing target fails with ERROR_ALREADY_EXISTS.
        // SAFETY: both buffers are NUL-terminated UTF-16 and outlive the call.
        unsafe { MoveFileExW(PCWSTR(wf.as_ptr()), PCWSTR(wt.as_ptr()), MOVE_FILE_FLAGS(0)) }
            .map_err(crate::windows::to_io_error)
    }
}
