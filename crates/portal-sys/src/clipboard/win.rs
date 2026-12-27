//! The Win32 clipboard. Reading opens it with no owner; writing needs an
//! owner window (EmptyClipboard with none makes SetClipboardData fail), so a
//! message-only window is made for each write and destroyed after.

use std::time::Duration;

use windows::Win32::Foundation::{CloseHandle, GlobalFree, HANDLE, HGLOBAL, HWND};
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows::Win32::System::DataExchange::{
    AddClipboardFormatListener, CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData,
    GetClipboardFormatNameW, GetClipboardOwner, GetClipboardSequenceNumber, IsClipboardFormatAvailable, OpenClipboard,
    RegisterClipboardFormatW, RemoveClipboardFormatListener, SetClipboardData,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Ole::{CF_DIB, CF_DIBV5, CF_HDROP, CF_UNICODETEXT};
use windows::Win32::System::Threading::{
    GetCurrentThreadId, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, GetForegroundWindow, GetMessageW, GetWindowThreadProcessId, HWND_MESSAGE, MSG,
    PostThreadMessageW, WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLIPBOARDUPDATE, WM_QUIT,
};
use windows::core::{HSTRING, PWSTR, w};

use super::browser;
use super::convert;
use super::{Contents, Read, WINDOWS_OPT_OUT_FORMATS, WINDOWS_OURS, WINDOWS_PRIVATE_FORMATS};

fn format(name: &str) -> u32 {
    // SAFETY: a valid, NUL-terminated wide string.
    unsafe { RegisterClipboardFormatW(&HSTRING::from(name)) }
}

pub fn change_count() -> u64 {
    // SAFETY: no arguments, no state.
    u64::from(unsafe { GetClipboardSequenceNumber() })
}

/// Holds the clipboard open; closes it when dropped.
struct Open;

impl Open {
    /// Another app may hold it for a moment: try for about half a second.
    fn new(owner: Option<HWND>) -> std::io::Result<Open> {
        for _ in 0..25 {
            // SAFETY: `owner` is null or a window this thread created.
            if unsafe { OpenClipboard(owner) }.is_ok() {
                return Ok(Open);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        Err(std::io::Error::other("another app is holding the clipboard"))
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        // SAFETY: we opened it.
        let _ = unsafe { CloseClipboard() };
    }
}

fn has(fmt: u32) -> bool {
    // SAFETY: the clipboard is open.
    unsafe { IsClipboardFormatAvailable(fmt) }.is_ok()
}

/// The bytes of one format (the clipboard must be open).
fn bytes(fmt: u32) -> Option<Vec<u8>> {
    // SAFETY: the clipboard is open; the handle is the clipboard's, locked
    // only while copied and never freed by us.
    unsafe {
        let handle = GetClipboardData(fmt).ok()?;
        let global = HGLOBAL(handle.0);
        let ptr = GlobalLock(global) as *const u8;
        if ptr.is_null() {
            return None;
        }
        let out = std::slice::from_raw_parts(ptr, GlobalSize(global)).to_vec();
        let _ = GlobalUnlock(global);
        Some(out)
    }
}

/// Text up to its terminating NUL.
fn cut_at_nul(mut b: Vec<u8>) -> Vec<u8> {
    if let Some(i) = b.iter().position(|&c| c == 0) {
        b.truncate(i);
    }
    b
}

/// The .exe name of the app that put what's on the clipboard, if Windows
/// says (its window may be gone). Never the content.
/// The clipboard's owner (Mission 08 §1.1).
pub fn source_app() -> Option<String> {
    owner_app()
}

fn owner_app() -> Option<String> {
    let path = program_of(owner()?)?;
    path.rsplit('\\').next().filter(|n| !n.is_empty()).map(str::to_owned)
}

fn owner() -> Option<HWND> {
    // SAFETY: a query without arguments.
    unsafe { GetClipboardOwner() }.ok()
}

/// What the program says it is: many a browser's file is called firefox.exe or
/// chrome.exe. The clipboard's owner, else the window in front.
pub fn app_called(_: Option<&str>) -> Option<String> {
    // SAFETY: a query without arguments (null when no window is in front).
    let front = || Some(unsafe { GetForegroundWindow() }).filter(|w| !w.is_invalid());
    let path = program_of(owner().or_else(front)?)?;
    description(&path).or_else(|| Some(std::path::Path::new(&path).file_stem()?.to_string_lossy().into_owned()))
}

/// "File description" in a program's properties.
fn description(path: &str) -> Option<String> {
    let file = HSTRING::from(path);
    // SAFETY: `data` has the size that was asked for, and lives as long as what points into it.
    unsafe {
        let size = GetFileVersionInfoSizeW(&file, None);
        let mut data = vec![0u8; size as usize];
        GetFileVersionInfoW(&file, None, size, data.as_mut_ptr().cast()).ok()?;
        let find = |what: &HSTRING| {
            let (mut at, mut len) = (std::ptr::null_mut(), 0u32);
            let found = VerQueryValueW(data.as_ptr().cast(), what, &mut at, &mut len).as_bool() && len > 0;
            found.then_some((at.cast::<u16>(), len as usize))
        };
        let (language, _) = find(&HSTRING::from("\\VarFileInfo\\Translation")).filter(|(_, bytes)| *bytes >= 4)?;
        let (lang, page) = (language.read_unaligned(), language.add(1).read_unaligned());
        let (text, letters) = find(&HSTRING::from(format!("\\StringFileInfo\\{lang:04x}{page:04x}\\FileDescription")))?;
        let units: Vec<u16> = (0..letters).map(|i| text.add(i).read_unaligned()).take_while(|&u| u != 0).collect();
        Some(String::from_utf16_lossy(&units))
    }
}

/// The path of the program a window belongs to.
fn program_of(hwnd: HWND) -> Option<String> {
    // SAFETY: plain Win32 queries; the process handle is closed before returning.
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return None;
        }
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let named = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
        let _ = CloseHandle(process);
        named.ok()?;
        Some(String::from_utf16_lossy(&buf[..len as usize]))
    }
}

/// Every format's name (standard ones by their CF_ name), never the data;
/// the two "Can…" DWORDs; the owner app.
pub fn formats() -> super::Formats {
    let Ok(_open) = Open::new(None) else { return super::Formats::default() };
    let mut out = super::Formats { source: owner_app(), page: page(), ..Default::default() };
    let mut fmt = 0u32;
    loop {
        // SAFETY: the clipboard is open; 0 starts the enumeration.
        fmt = unsafe { EnumClipboardFormats(fmt) };
        if fmt == 0 {
            break;
        }
        let mut buf = [0u16; 256];
        // SAFETY: buf is valid for its length.
        let len = unsafe { GetClipboardFormatNameW(fmt, &mut buf) };
        let name = if len > 0 { String::from_utf16_lossy(&buf[..len as usize]) } else { standard_name(fmt) };
        let dword = || bytes(fmt).filter(|b| b.len() >= 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
        match name.as_str() {
            "CanIncludeInClipboardHistory" => out.can_include_in_history = dword(),
            "CanUploadToCloudClipboard" => out.can_upload_to_cloud = dword(),
            _ => {}
        }
        out.names.push(name);
    }
    out
}

/// The kind of page a browser says the copy is from, while the clipboard is open here (`browser`).
fn page() -> Option<String> {
    let fmt = browser::WINDOWS_PAGE_FORMATS.iter().map(|f| format(f)).find(|f| has(*f))?;
    browser::page_kind_of(&bytes(fmt)?)
}

fn standard_name(fmt: u32) -> String {
    match fmt {
        1 => "CF_TEXT".into(),
        2 => "CF_BITMAP".into(),
        7 => "CF_OEMTEXT".into(),
        8 => "CF_DIB".into(),
        13 => "CF_UNICODETEXT".into(),
        15 => "CF_HDROP".into(),
        16 => "CF_LOCALE".into(),
        17 => "CF_DIBV5".into(),
        n => format!("format {n}"),
    }
}

/// `marked`: also what an app marked private.
/// The format an app marked its copy private with, while the clipboard is open here.
fn mark() -> Option<String> {
    let named = WINDOWS_PRIVATE_FORMATS.iter().find(|f| has(format(f))).map(|f| (*f).to_owned());
    // A DWORD 0 in either means "don't keep or sync this".
    let opted_out = || {
        WINDOWS_OPT_OUT_FORMATS.iter().find(|f| {
            let fmt = format(f);
            has(fmt) && bytes(fmt).is_some_and(|b| b.len() >= 4 && b[..4] == [0, 0, 0, 0])
        })
    };
    named.or_else(|| opted_out().map(|f| format!("{f} = 0")))
}

pub fn is_marked() -> bool {
    Open::new(None).is_ok_and(|_open| mark().is_some())
}

pub fn read(marked: bool) -> Read {
    // Copy what's needed while the clipboard is open, and convert after
    // closing it: other apps can't use the clipboard while it's open here.
    let (text, rtf, html, png, dib, ours, page) = {
        // Another app holds it past the half second: say busy, not empty, so
        // the caller tries again (Mission 05 §1.9).
        let Ok(_open) = Open::new(None) else { return Read::Busy };
        if let Some(marker) = mark().filter(|_| !marked) {
            return Read::Private { marker, source: owner_app() };
        }
        if has(u32::from(CF_HDROP.0)) {
            return Read::Files(bytes(u32::from(CF_HDROP.0)).map(|b| convert::dropfiles_paths(&b)).unwrap_or_default());
        }
        let png = bytes(format("PNG"));
        let dib =
            if png.is_some() { None } else { bytes(u32::from(CF_DIBV5.0)).or_else(|| bytes(u32::from(CF_DIB.0))) };
        (
            bytes(u32::from(CF_UNICODETEXT.0)),
            bytes(format("Rich Text Format")),
            bytes(format("HTML Format")),
            png,
            dib,
            has(format(WINDOWS_OURS)),
            page(),
        )
    };
    let text = text.map(|b| {
        let units: Vec<u16> =
            b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).take_while(|&u| u != 0).collect();
        String::from_utf16_lossy(&units)
    });
    let rtf = rtf.map(cut_at_nul).filter(|b| !b.is_empty());
    let html = html.and_then(|b| convert::cf_html_fragment(&b));
    let png = png.or_else(|| dib.and_then(|d| convert::dib_to_png(&d)));
    let contents = Contents { text, rtf, html, png };
    // (whose it is needs no guessing here: Windows says who put it there)
    let beside = browser::Beside { page, native: false };
    if contents.is_empty() { Read::Empty } else { Read::Contents { contents, ours, beside } }
}

pub fn picture() -> Option<Vec<u8>> {
    let (png, dib) = {
        let _open = Open::new(None).ok()?;
        let png = bytes(format("PNG"));
        let dib =
            if png.is_some() { None } else { bytes(u32::from(CF_DIBV5.0)).or_else(|| bytes(u32::from(CF_DIB.0))) };
        (png, dib)
    };
    png.or_else(|| dib.and_then(|d| convert::dib_to_png(&d)))
}

/// Hears of every change of the clipboard (`listen`): a thread with a window nobody sees,
/// which Windows posts a message to. It sleeps until there's one.
pub struct Listener {
    thread: u32,
    done: Option<std::thread::JoinHandle<()>>,
}

impl Listener {
    pub fn start(heard: Box<dyn Fn() + Send + Sync>) -> std::io::Result<Listener> {
        let (ready, is_ready) = std::sync::mpsc::channel();
        let done = std::thread::Builder::new().name("clipboard changes".into()).spawn(move || {
            // SAFETY: a message-only STATIC window of this thread's own, taken off the list and
            // destroyed on it, below.
            let window = unsafe {
                CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    w!("STATIC"),
                    w!(""),
                    WINDOW_STYLE(0),
                    0,
                    0,
                    0,
                    0,
                    Some(HWND_MESSAGE),
                    None,
                    None,
                    None,
                )
                .and_then(|window| AddClipboardFormatListener(window).map(|()| window))
            };
            let window = match window {
                Ok(window) => window,
                Err(e) => {
                    let _ = ready.send(Err(std::io::Error::other(e)));
                    return;
                }
            };
            // SAFETY: a query without arguments.
            let _ = ready.send(Ok(unsafe { GetCurrentThreadId() }));
            let mut message = MSG::default();
            // SAFETY: fills the structure; ends with WM_QUIT, or if it fails.
            while unsafe { GetMessageW(&mut message, None, 0, 0) }.0 > 0 {
                if message.message == WM_CLIPBOARDUPDATE {
                    heard();
                }
            }
            // SAFETY: the window this thread made.
            unsafe {
                let _ = RemoveClipboardFormatListener(window);
                let _ = DestroyWindow(window);
            }
        })?;
        let thread = is_ready.recv().map_err(|_| std::io::Error::other("its thread ended"))??;
        Ok(Listener { thread, done: Some(done) })
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        // SAFETY: a thread that has a queue (it has a window), and only we end it.
        let _ = unsafe { PostThreadMessageW(self.thread, WM_QUIT, Default::default(), Default::default()) };
        if let Some(done) = self.done.take() {
            let _ = done.join();
        }
    }
}

/// Puts `data` on the open clipboard as `fmt` (the clipboard owns it after).
fn put(fmt: u32, data: &[u8]) -> std::io::Result<()> {
    // SAFETY: the clipboard is open with an owner window; the memory is
    // moveable, filled while locked, and handed over on success.
    unsafe {
        let global = GlobalAlloc(GMEM_MOVEABLE, data.len().max(1)).map_err(std::io::Error::other)?;
        let ptr = GlobalLock(global) as *mut u8;
        if ptr.is_null() {
            let _ = GlobalFree(Some(global));
            return Err(std::io::Error::other("couldn't lock clipboard memory"));
        }
        std::ptr::copy_nonoverlapping(data.as_ptr(), ptr, data.len());
        let _ = GlobalUnlock(global);
        if let Err(e) = SetClipboardData(fmt, Some(HANDLE(global.0))) {
            let _ = GlobalFree(Some(global));
            return Err(std::io::Error::other(e));
        }
    }
    Ok(())
}

pub fn write(c: &Contents, private: bool) -> std::io::Result<u64> {
    // SAFETY: a message-only STATIC window, destroyed below on this thread.
    let owner = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("STATIC"),
            w!(""),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            None,
            None,
        )
    }
    .map_err(std::io::Error::other)?;
    // Converted before opening the clipboard, so it's open only briefly.
    let dib = c.png.as_deref().and_then(convert::png_to_dib);
    let result = (|| {
        let _open = Open::new(Some(owner))?;
        // SAFETY: open, with an owner.
        unsafe { EmptyClipboard() }.map_err(std::io::Error::other)?;
        if let Some(text) = &c.text {
            let wide: Vec<u8> = text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
            put(u32::from(CF_UNICODETEXT.0), &wide)?;
        }
        if let Some(rtf) = &c.rtf {
            put(format("Rich Text Format"), &[rtf.as_slice(), &[0]].concat())?;
        }
        if let Some(html) = &c.html {
            put(format("HTML Format"), &[convert::cf_html_wrap(html).as_slice(), &[0]].concat())?;
        }
        if let Some(png) = &c.png {
            put(format("PNG"), png)?;
        }
        if let Some(dib) = &dib {
            put(u32::from(CF_DIB.0), dib)?;
        }
        put(format(WINDOWS_OURS), &[1])?;
        if private {
            put(format("ExcludeClipboardContentFromMonitorProcessing"), &[0])?;
            for f in WINDOWS_OPT_OUT_FORMATS {
                put(format(f), &0u32.to_le_bytes())?;
            }
        }
        Ok(change_count())
    })();
    // SAFETY: the window this thread made above.
    let _ = unsafe { DestroyWindow(owner) };
    // Closing the clipboard (dropping `_open`) bumps the counter once more on
    // some systems: report the count as it is now.
    result.map(|_| change_count())
}

/// Puts files on the clipboard as files (`CF_HDROP`), marked as ours, so they
/// paste into File Explorer and apps (Mission 08 §6.1); a picture beside them
/// for the apps that take no files (Mission 11 §4.2).
pub fn write_files(paths: &[std::path::PathBuf], picture: Option<&super::Picture>) -> std::io::Result<u64> {
    let files = convert::dropfiles_of(paths);
    // SAFETY: a message-only STATIC window, destroyed below on this thread.
    let owner = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("STATIC"),
            w!(""),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            None,
            None,
        )
    }
    .map_err(std::io::Error::other)?;
    let result = (|| {
        let _open = Open::new(Some(owner))?;
        // SAFETY: open, with an owner.
        unsafe { EmptyClipboard() }.map_err(std::io::Error::other)?;
        put(u32::from(CF_HDROP.0), &files)?;
        for (name, data) in picture.iter().flat_map(|p| &p.formats) {
            // The files are what matters: they're there already
            let _ = put(if name == "CF_DIB" { u32::from(CF_DIB.0) } else { format(name) }, data);
        }
        put(format(WINDOWS_OURS), &[1])?;
        Ok(())
    })();
    // SAFETY: the window this thread made above.
    let _ = unsafe { DestroyWindow(owner) };
    result.map(|_| change_count())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writes `formats` as another app would (with its own owner window).
    fn put_as_another_app(formats: &[(u32, Vec<u8>)]) {
        let owner = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                w!(""),
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                None,
                None,
            )
        }
        .unwrap();
        {
            let _open = Open::new(Some(owner)).unwrap();
            unsafe { EmptyClipboard() }.unwrap();
            for (fmt, data) in formats {
                put(*fmt, data).unwrap();
            }
        }
        let _ = unsafe { DestroyWindow(owner) };
    }

    fn wide(s: &str) -> Vec<u8> {
        s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
    }

    /// Mission 05 §1.9: another app holding the clipboard open (a browser's
    /// copy button, for a moment) reads as busy, not empty, so automatic sync
    /// tries again instead of dropping the copy. Before the fix: `Empty`.
    #[test]
    #[ignore = "uses the real clipboard"]
    fn real_clipboard_held_by_another_app_reads_as_busy() {
        put_as_another_app(&[(13, wide("copied in a browser"))]);
        match super::super::read() {
            Read::Contents { contents, .. } => {
                assert_eq!(contents.text.as_deref(), Some("copied in a browser"), "it landed")
            }
            other => panic!("the copy didn't land: {other:?}"),
        }
        let (held, release) = (std::sync::mpsc::channel::<()>(), std::sync::mpsc::channel::<()>());
        // The holder opens it through a window of its own, as another app
        // does: opened with no window, Windows lets anyone in this process
        // in too (seen on the real runner), so it wouldn't be held at all.
        let holder = std::thread::spawn(move || {
            let window = unsafe {
                CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    w!("STATIC"),
                    w!(""),
                    WINDOW_STYLE(0),
                    0,
                    0,
                    0,
                    0,
                    Some(HWND_MESSAGE),
                    None,
                    None,
                    None,
                )
            }
            .unwrap();
            {
                let _open = Open::new(Some(window)).unwrap();
                held.0.send(()).unwrap();
                let _ = release.1.recv_timeout(Duration::from_secs(3));
            }
            let _ = unsafe { DestroyWindow(window) };
        });
        held.1.recv().unwrap();
        assert_eq!(super::super::read(), Read::Busy, "held open by another thread past the half-second retry");
        release.0.send(()).unwrap();
        holder.join().unwrap();
        match super::super::read() {
            Read::Contents { contents, .. } => assert_eq!(contents.text.as_deref(), Some("copied in a browser")),
            other => panic!("once free it reads: {other:?}"),
        }
    }

    /// Mission 11 §4.2: one picture pastes into a folder as the file, and into
    /// a chat or a document as the picture. Uses the real clipboard (see below).
    #[test]
    #[ignore = "uses the real clipboard"]
    fn real_clipboard_a_file_and_its_picture() {
        use windows::Win32::System::DataExchange::IsClipboardFormatAvailable;
        use windows::Win32::System::Ole::CF_BITMAP;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Café (2).png");
        let png = convert::png_from_rgba(2, 1, &[1, 2, 3, 255, 4, 5, 6, 255]).unwrap();
        std::fs::write(&path, &png).unwrap();
        let formats = vec![("PNG".to_owned(), png.clone()), ("CF_DIB".to_owned(), convert::png_to_dib(&png).unwrap())];
        super::super::write_files(std::slice::from_ref(&path), Some(&super::super::Picture { formats })).unwrap();

        assert_eq!(super::super::read(), Read::Files(vec![path.clone()]), "read back, it's a file");
        let names = super::super::formats().names;
        for f in ["CF_HDROP", "PNG", "CF_DIB", WINDOWS_OURS] {
            assert!(names.iter().any(|n| n == f), "{f} in {names:?}");
        }
        // SAFETY: only asks. (Windows makes this one of the bitmap: what Paint takes)
        assert!(unsafe { IsClipboardFormatAvailable(u32::from(CF_BITMAP.0)) }.is_ok());
        {
            let _open = Open::new(None).unwrap();
            assert_eq!(bytes(format("PNG")), Some(png.clone()));
            let dib = bytes(u32::from(CF_DIB.0)).unwrap();
            assert_eq!(convert::rgba_of(&convert::dib_to_png(&dib).unwrap()), convert::rgba_of(&png));
        }

        // A 12-megapixel photo: Copy says "Copied" once this is done
        let dib = convert::rgba_to_dib(4032, 3024, &vec![90; 4032 * 3024 * 4]).unwrap();
        let picture = super::super::Picture { formats: vec![("CF_DIB".to_owned(), dib)] };
        let from = std::time::Instant::now();
        super::super::write_files(std::slice::from_ref(&path), Some(&picture)).unwrap();
        eprintln!("a 12 MP picture beside its file: on the clipboard in {:?}", from.elapsed());

        super::super::write_files(std::slice::from_ref(&path), None).unwrap();
        let names = super::super::formats().names;
        assert!(!names.iter().any(|n| n == "CF_DIB"), "the last one's picture is gone: {names:?}");
    }

    /// Mission 12, item 3: Windows says it itself, once for a copy, however often its own
    /// number goes up for that; and nothing once nobody listens.
    #[test]
    #[ignore = "uses the real clipboard"]
    fn real_clipboard_tells_of_every_copy() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
        let told = Arc::new(AtomicU32::new(0));
        let hears = told.clone();
        let listener = Listener::start(Box::new(move || {
            hears.fetch_add(1, SeqCst);
        }))
        .unwrap();
        std::thread::sleep(Duration::from_millis(300));
        told.store(0, SeqCst);
        let text = u32::from(CF_UNICODETEXT.0);
        for n in 1..=5 {
            let before = change_count();
            // (several formats, as every app has them)
            put_as_another_app(&[(text, wide("words")), (format("HTML Format"), b"<b>words</b>\0".to_vec())]);
            std::thread::sleep(Duration::from_millis(300));
            eprintln!("copy {n}: told {} times, the number went up by {}", told.load(SeqCst), change_count() - before);
            assert_eq!(told.load(SeqCst), n, "once for each");
        }
        // The dictated words are there for less than half a second, and what was there comes back
        let secret = format("ExcludeClipboardContentFromMonitorProcessing");
        put_as_another_app(&[(text, wide("dictated")), (secret, vec![0])]);
        std::thread::sleep(Duration::from_millis(400));
        put_as_another_app(&[(text, wide("words"))]);
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(told.load(SeqCst), 7);
        drop(listener);
        put_as_another_app(&[(text, wide("nobody listens"))]);
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(told.load(SeqCst), 7);
    }

    /// What Copy on Received puts there, and what a dictation app makes of it: every format but
    /// the file, byte for byte (the PC's log of 26 December). It reads as the picture Ithmo
    /// knows it put there.
    #[test]
    #[ignore = "uses the real clipboard"]
    fn real_clipboard_a_picture_put_back_without_its_file_is_the_same_one() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Screenshot.png");
        let png = convert::png_from_rgba(3, 2, &[9, 8, 7, 255].repeat(6)).unwrap();
        std::fs::write(&path, &png).unwrap();
        let dib = ("CF_DIB".to_owned(), convert::png_to_dib(&png).unwrap());
        // (a PNG as it is, and a photo, of which there's only the bitmap)
        for formats in [vec![("PNG".to_owned(), png.clone()), dib.clone()], vec![dib]] {
            super::super::write_files(std::slice::from_ref(&path), Some(&super::super::Picture { formats })).unwrap();
            let ours = super::super::picture().expect("the picture beside the file");
            let there: Vec<(u32, Vec<u8>)> = {
                let _open = Open::new(None).unwrap();
                let all = [format("PNG"), u32::from(CF_DIB.0), u32::from(CF_DIBV5.0)];
                all.iter().filter(|f| has(**f)).filter_map(|f| Some((*f, bytes(*f)?))).collect()
            };
            put_as_another_app(&there);
            let Read::Contents { contents, ours: marked, .. } = super::super::read() else { panic!("a picture") };
            assert!(!marked);
            assert_eq!(contents.png, Some(ours));
        }
    }

    /// Uses the real clipboard: `cargo test -p portal-sys -- --ignored real_clipboard`.
    #[test]
    #[ignore = "uses the real clipboard"]
    fn real_clipboard() {
        let png = convert::png_from_rgba(2, 1, &[1, 2, 3, 255, 4, 5, 6, 255]).unwrap();
        let c = Contents {
            text: Some("meeting notes".into()),
            rtf: Some(b"{\\rtf1 meeting notes}".to_vec()),
            html: Some("<b>meeting</b> notes".into()),
            png: Some(png.clone()),
        };
        super::super::write(&c).unwrap();
        match super::super::read() {
            Read::Contents { contents, ours, .. } => {
                assert!(ours, "marked as ours");
                assert_eq!(contents.text.as_deref(), Some("meeting notes"));
                assert_eq!(contents.html.as_deref(), Some("<b>meeting</b> notes"));
                assert_eq!(contents.rtf.as_deref(), Some(&b"{\\rtf1 meeting notes}"[..]));
                assert_eq!(convert::rgba_of(&contents.png.unwrap()), convert::rgba_of(&png));
            }
            other => panic!("{other:?}"),
        }

        let text = u32::from(CF_UNICODETEXT.0);
        put_as_another_app(&[(text, wide("from another app"))]);
        assert!(matches!(super::super::read(), Read::Contents { ours: false, .. }));

        // Review 04 (privacy): text sent as private carries the formats that
        // keep it out of clipboard history and the cloud clipboard
        super::super::write_private(&Contents { text: Some("hunter2".into()), ..Default::default() }).unwrap();
        let f = super::super::formats();
        assert!(f.names.iter().any(|n| n == "ExcludeClipboardContentFromMonitorProcessing"), "{:?}", f.names);
        assert_eq!((f.can_include_in_history, f.can_upload_to_cloud), (Some(0), Some(0)));
        assert!(matches!(super::super::read(), Read::Private { .. }) && super::super::is_marked());

        // What password managers set: never read.
        put_as_another_app(&[
            (text, wide("hunter2")),
            (format("ExcludeClipboardContentFromMonitorProcessing"), vec![0]),
        ]);
        let marker = |r: Read| match r {
            Read::Private { marker, .. } => marker,
            other => panic!("{other:?}"),
        };
        assert_eq!(marker(super::super::read()), "ExcludeClipboardContentFromMonitorProcessing");
        put_as_another_app(&[(text, wide("hunter2")), (format("CanUploadToCloudClipboard"), vec![0, 0, 0, 0])]);
        assert_eq!(marker(super::super::read()), "CanUploadToCloudClipboard = 0");
        put_as_another_app(&[(text, wide("hunter2")), (format("CanIncludeInClipboardHistory"), vec![0, 0, 0, 0])]);
        assert_eq!(marker(super::super::read()), "CanIncludeInClipboardHistory = 0");
        put_as_another_app(&[(text, wide("hunter2")), (format("Clipboard Viewer Ignore"), vec![0])]);
        assert_eq!(marker(super::super::read()), "Clipboard Viewer Ignore");
        // Explicitly allowed stays readable.
        put_as_another_app(&[(text, wide("fine")), (format("CanUploadToCloudClipboard"), vec![1, 0, 0, 0])]);
        assert!(matches!(super::super::read(), Read::Contents { .. }));

        // Mission 12, item 24: which page a browser says it's from, in the bytes that Chrome and
        // Edge have for it, and in Firefox's. Only the kind is read.
        let one = |address: &str| [address.as_bytes(), &[0]].concat();
        for (put, page) in [
            (vec![], None),
            (vec![(format("Chromium internal source URL"), one("edge://settings/passwords"))], Some("edge:")),
            (vec![(format("Chromium internal source URL"), one("https://example.com/a?b=c"))], Some("https:")),
            (vec![(format("text/x-moz-url-priv"), wide("https://example.com/a?b=c"))], Some("https:")),
        ] {
            put_as_another_app(&[vec![(text, wide("hunter22"))], put].concat());
            match super::super::read() {
                Read::Contents { contents, beside, .. } => {
                    assert_eq!((contents.text.as_deref(), beside.page.as_deref()), (Some("hunter22"), page))
                }
                other => panic!("{other:?}"),
            }
        }

        // An image only as a bitmap (no PNG), as many apps put it.
        put_as_another_app(&[(u32::from(CF_DIB.0), convert::png_to_dib(&png).unwrap())]);
        match super::super::read() {
            Read::Contents { contents, .. } => {
                assert_eq!(convert::rgba_of(&contents.png.unwrap()), convert::rgba_of(&png))
            }
            other => panic!("{other:?}"),
        }
        put_as_another_app(&[]);
    }
}
