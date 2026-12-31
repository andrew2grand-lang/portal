//! The shared clipboard (Mission 03 §4): what can travel, the limits, how it
//! travels (in parts on the control channel of the paired, encrypted link),
//! and what's said about it. The log and Details only ever say the kind and
//! size ("text, 1.2 KB"); a notice shows a short first line.

use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;

use portal_sys::clipboard::browser::{self, Beside};
pub use portal_sys::clipboard::{Contents, Picture, Read};

use crate::proto::Msg;

/// Images up to this size (as PNG) go on the clipboard; bigger ones are sent
/// as a file instead.
pub const IMAGE_LIMIT: usize = 25 * 1024 * 1024;
/// Text, RTF and HTML together, the same way.
pub const TEXT_LIMIT: usize = 8 * 1024 * 1024;
/// Raw bytes per part (base64 makes it 1 MiB on the wire).
pub const PART: usize = 768 * 1024;
/// Parts an incoming clipboard may have (both limits, plus a little).
pub const MAX_PARTS: u32 = ((IMAGE_LIMIT + TEXT_LIMIT) / PART + 2) as u32;
/// Clipboard's Recent (the owner's round): what was copied here or arrived,
/// the last 7, each for a day; in memory only, never written to disk, and
/// never a private copy.
pub const HISTORY: usize = 7;
/// How long an item stays in Recent (ms): a day.
pub const HISTORY_MS: u64 = 24 * 60 * 60 * 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TooBig {
    Image(u64),
    Text(u64),
}

pub fn text_bytes(c: &Contents) -> usize {
    c.text.as_ref().map_or(0, String::len) + c.rtf.as_ref().map_or(0, Vec::len) + c.html.as_ref().map_or(0, String::len)
}

/// Within the limits for a clipboard (else: send it as a file).
pub fn check(c: &Contents) -> Result<(), TooBig> {
    if let Some(png) = c.png.as_ref().filter(|p| p.len() > IMAGE_LIMIT) {
        return Err(TooBig::Image(png.len() as u64));
    }
    let t = text_bytes(c);
    if t > TEXT_LIMIT { Err(TooBig::Text(t as u64)) } else { Ok(()) }
}

/// "12 bytes", "1.3 KB", "4.1 MB"
pub fn size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["bytes", "KB", "MB", "GB"];
    let mut v = bytes as f64;
    let mut u = 0;
    while v >= 1000.0 && u < UNITS.len() - 1 {
        v /= 1000.0;
        u += 1;
    }
    if u == 0 { format!("{bytes} bytes") } else { format!("{v:.1} {}", UNITS[u]) }
}

/// The picture in the file at `path`, for the clipboard beside the file itself
/// (Mission 11 §4.2): as a file it pastes into a folder, as a picture into a
/// chat or a document. None if it isn't a picture this system can read.
///
/// On a Mac that's the file's own bytes under their own type, and the system
/// makes the rest when an app asks for it.
#[cfg(target_os = "macos")]
pub fn picture_of(path: &std::path::Path) -> Option<Picture> {
    if !worth_a_picture(path) {
        return None;
    }
    let kind = portal_sys::image::kind(path)?;
    Some(Picture { formats: vec![(kind, std::fs::read(path).ok()?)] })
}

/// Windows makes nothing by itself: the bitmap every app there knows, and a
/// PNG as it is, which keeps what's see-through.
#[cfg(not(target_os = "macos"))]
pub fn picture_of(path: &std::path::Path) -> Option<Picture> {
    if !worth_a_picture(path) {
        return None;
    }
    let dib = dib_of(path, PICTURE_PX)?;
    let png = std::fs::read(path).ok().filter(|b| portal_sys::clipboard::convert::png_size(b).is_some());
    let own = png.map(|b| ("PNG".to_owned(), b));
    Some(Picture { formats: own.into_iter().chain([("CF_DIB".into(), dib)]).collect() })
}

/// One picture file that was copied in Finder or Explorer, as the picture itself
/// (Mission 12, item 19): a PNG as it is, any other as one, the right way up. None:
/// it's no picture this system can read, or too big for a clipboard. Then it's a
/// file like any other, for Send clipboard.
pub fn picture_file(path: &std::path::Path) -> Option<Contents> {
    if !worth_a_picture(path) {
        return None;
    }
    let own = std::fs::read(path).ok().filter(|b| portal_sys::clipboard::convert::png_size(b).is_some());
    let fits = |png: &Vec<u8>| png.len() <= IMAGE_LIMIT;
    let png = match own {
        Some(png) => Some(png).filter(fits),
        // (a photo is several times as large as a PNG: then a little smaller)
        None => [PICTURE_PX, PICTURE_PX * 5 / 8].into_iter().find_map(|px| as_png(path, px).filter(fits)),
    };
    Some(Contents { png: Some(png?), ..Default::default() })
}

#[cfg(target_os = "macos")]
fn as_png(path: &std::path::Path, max_px: u32) -> Option<Vec<u8>> {
    portal_sys::image::preview_png(path, max_px)
}

#[cfg(not(target_os = "macos"))]
fn as_png(path: &std::path::Path, max_px: u32) -> Option<Vec<u8>> {
    let img = crate::thumbs::decode(path, crate::thumbs::MAX_DECODE_BYTES)?;
    let img = if img.width().max(img.height()) > max_px { img.thumbnail(max_px, max_px) } else { img };
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(out.into_inner())
}

/// Where a Mac asks somebody whether Ithmo may read their files, the first time it does: the
/// Desktop, Documents, Downloads, iCloud Drive, other clouds, other drives. That question must
/// never come up because somebody copied a file in Finder. So a picture there is a file like any
/// other until the place is open: Send clipboard was pressed on one there and it could be read, or
/// something has arrived there and the folder may be read. It stays open for this version of Ithmo,
/// also after a restart; an update can take macOS's answer back.
#[derive(Debug, Default)]
pub struct Places {
    /// Whose home it is. None: no such questions here (Windows).
    home: Option<std::path::PathBuf>,
    open: std::sync::Mutex<std::collections::BTreeSet<std::path::PathBuf>>,
    /// Where that's kept, and for which version. None: nowhere.
    kept: Option<(std::path::PathBuf, String)>,
}

/// What's in that file.
#[derive(serde::Serialize, serde::Deserialize)]
struct Opened {
    version: String,
    open: std::collections::BTreeSet<std::path::PathBuf>,
}

/// The home in which this system asks before an app reads somebody's files. None: it doesn't.
pub fn guarded_home() -> Option<std::path::PathBuf> {
    std::env::var_os("HOME").filter(|_| cfg!(target_os = "macos")).map(Into::into)
}

impl Places {
    pub fn new(home: Option<std::path::PathBuf>) -> Self {
        Self { home, ..Default::default() }
    }

    /// The same, with those that this `version` had open already (`file`: where that's noted).
    pub fn kept(home: Option<std::path::PathBuf>, file: std::path::PathBuf, version: &str) -> Self {
        let noted = std::fs::read(&file).ok().filter(|_| home.is_some());
        let noted = noted.and_then(|bytes| serde_json::from_slice::<Opened>(&bytes).ok());
        let open = noted.filter(|noted| noted.version == version).map(|noted| noted.open).unwrap_or_default();
        Self { home, open: open.into(), kept: Some((file, version.to_owned())) }
    }

    fn is_open(&self, place: &std::path::Path) -> bool {
        self.open.lock().unwrap_or_else(|e| e.into_inner()).contains(place)
    }

    fn opens(&self, place: std::path::PathBuf) {
        let mut open = self.open.lock().unwrap_or_else(|e| e.into_inner());
        if open.insert(place)
            && let Some((file, version)) = &self.kept
            && let Ok(bytes) = serde_json::to_vec(&Opened { version: version.clone(), open: open.clone() })
        {
            // (not written: then Send clipboard opens it once more after the next start)
            let _ = portal_sys::fs::write_private_file(file, &bytes);
        }
    }

    /// Ithmo has saved something in this folder, which it always may, and may always read again: that
    /// alone says nothing of what others put there. So the system is asked whether the folder may be
    /// read, which never brings up its question (Apple: "without triggering consent prompts").
    pub fn saved_in(&self, folder: &std::path::Path) {
        if let Some(place) = self.of(folder).filter(|p| !self.is_open(p) && portal_sys::fs::may_read(p)) {
            self.opens(place);
        }
    }

    fn of(&self, path: &std::path::Path) -> Option<std::path::PathBuf> {
        let home = self.home.as_deref()?;
        let named = ["Desktop", "Documents", "Downloads", "Library/Mobile Documents", "Library/CloudStorage"];
        let named = named.iter().map(|n| home.join(n)).find(|place| path.starts_with(place));
        named.or_else(|| {
            let drive = path.strip_prefix("/Volumes").ok()?.components().next()?;
            Some(std::path::Path::new("/Volumes").join(drive))
        })
    }

    /// Why this picture isn't sent by itself: it's where macOS asks before Ithmo may read it, and nobody has
    /// pressed Send clipboard on one there yet. By its name alone: nothing of the file is asked for.
    pub fn waits(&self, path: &std::path::Path) -> Option<String> {
        let place = self.of(path).filter(|p| !self.is_open(p))?;
        path.file_name().filter(|name| crate::preview::is_image_name(&name.to_string_lossy()))?;
        let within = place.strip_prefix(self.home.as_deref()?).ok().and_then(|p| p.to_str());
        let at = match within {
            Some("Desktop") => "on the Desktop",
            Some("Documents") => "in Documents",
            Some("Downloads") => "in Downloads",
            Some("Library/Mobile Documents") => "in iCloud Drive",
            Some(_) => "in a cloud folder",
            None => "on another drive",
        };
        Some(format!("It’s {at}, where macOS asks first"))
    }

    /// `picture_file`, unless reading it could bring up that question by itself.
    pub fn picture_file(&self, path: &std::path::Path, by_hand: bool) -> Option<Contents> {
        let place = self.of(path);
        if !by_hand && place.as_ref().is_some_and(|p| !self.is_open(p)) {
            return None;
        }
        let picture = picture_file(path)?;
        if by_hand && let Some(place) = place {
            self.opens(place);
        }
        Some(picture)
    }
}

fn worth_a_picture(path: &std::path::Path) -> bool {
    path.file_name().is_some_and(|n| crate::preview::is_image_name(&n.to_string_lossy()))
        && std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() <= crate::thumbs::MAX_FILE_BYTES)
        && !portal_sys::fs::only_in_cloud(path)
}

/// The longest side of such a bitmap: a 12-megapixel photo stays as it is, and
/// a bigger one doesn't take hundreds of megabytes. The file is there in full.
const PICTURE_PX: u32 = 4096;

/// (On a Mac only the tests run it, so that the same code is tried on both.)
#[cfg(any(not(target_os = "macos"), test))]
fn dib_of(path: &std::path::Path, max_px: u32) -> Option<Vec<u8>> {
    let img = crate::thumbs::decode(path, crate::thumbs::MAX_DECODE_BYTES)?;
    let img = if img.width().max(img.height()) > max_px { img.thumbnail(max_px, max_px) } else { img };
    let pixels = img.into_rgba8();
    portal_sys::clipboard::convert::rgba_to_dib(pixels.width(), pixels.height(), pixels.as_raw())
}

/// "text", "rich text" or "image": what it is, for people.
pub fn kind(c: &Contents) -> &'static str {
    if c.png.is_some() {
        "image"
    } else if c.rtf.is_some() || c.html.is_some() {
        "rich text"
    } else {
        "text"
    }
}

/// For the log and Details: "text, 1.2 KB". Never the contents.
pub fn summary(c: &Contents) -> String {
    let bytes = if c.png.is_some() { c.png.as_ref().map_or(0, Vec::len) } else { text_bytes(c) };
    format!("{}, {}", kind(c), size(bytes as u64))
}

/// For the notice: “meeting notes…” (first line, about 30 characters), or
/// "An image, 1200 × 800".
pub fn preview(c: &Contents) -> String {
    if let Some(line) = c.text.as_deref().and_then(|t| t.lines().map(str::trim).find(|l| !l.is_empty())) {
        const MAX: usize = 30;
        let short: String = line.chars().take(MAX).collect();
        let more = line.chars().count() > MAX;
        return format!("“{}{}”", short.trim_end(), if more { "…" } else { "" });
    }
    match c.png.as_deref().and_then(portal_sys::clipboard::convert::png_size) {
        Some((w, h)) => format!("An image, {w} × {h}"),
        None if c.png.is_some() => "An image".into(),
        None => "Rich text".into(),
    }
}

const TEXT: u8 = b'T';
const RTF: u8 = b'R';
const HTML: u8 = b'H';
const PNG: u8 = b'P';

/// One byte string: for each representation, a tag, an 8-byte length, the bytes.
pub fn encode(c: &Contents) -> Vec<u8> {
    let mut out = Vec::new();
    let mut put = |tag: u8, bytes: &[u8]| {
        out.push(tag);
        out.extend_from_slice(&(bytes.len() as u64).to_be_bytes());
        out.extend_from_slice(bytes);
    };
    if let Some(t) = &c.text {
        put(TEXT, t.as_bytes());
    }
    if let Some(r) = &c.rtf {
        put(RTF, r);
    }
    if let Some(h) = &c.html {
        put(HTML, h.as_bytes());
    }
    if let Some(p) = &c.png {
        put(PNG, p);
    }
    out
}

pub fn decode(mut b: &[u8]) -> Result<Contents, String> {
    let mut c = Contents::default();
    while !b.is_empty() {
        let (&tag, rest) = b.split_first().ok_or("empty")?;
        let len: [u8; 8] = rest.get(..8).ok_or("cut short")?.try_into().map_err(|_| "cut short")?;
        let len = usize::try_from(u64::from_be_bytes(len)).map_err(|_| "too long")?;
        let bytes = rest.get(8..8usize.checked_add(len).ok_or("too long")?).ok_or("cut short")?;
        let text = || String::from_utf8(bytes.to_vec()).map_err(|_| "not UTF-8".to_owned());
        match tag {
            TEXT => c.text = Some(text()?),
            RTF => c.rtf = Some(bytes.to_vec()),
            HTML => c.html = Some(text()?),
            PNG => c.png = Some(bytes.to_vec()),
            other => return Err(format!("unknown part {other}")),
        }
        b = &rest[8 + len..];
    }
    Ok(c)
}

/// The messages that carry `c` (id: chosen by the sender, unique per link).
pub fn parts(id: u64, c: &Contents, auto: bool) -> Vec<Msg> {
    let bytes = encode(c);
    let chunks: Vec<&[u8]> = if bytes.is_empty() { vec![&[][..]] } else { bytes.chunks(PART).collect() };
    let of = chunks.len() as u32;
    chunks
        .into_iter()
        .enumerate()
        .map(|(n, chunk)| Msg::Clip { id, n: n as u32, of, auto, data: B64.encode(chunk), private: false })
        .collect()
}

/// Puts an incoming clipboard back together, part by part, in order.
#[derive(Debug)]
pub struct Assembly {
    pub id: u64,
    pub auto: bool,
    of: u32,
    next: u32,
    bytes: Vec<u8>,
}

impl Assembly {
    pub fn new(id: u64, of: u32, auto: bool) -> Result<Self, String> {
        if of == 0 || of > MAX_PARTS {
            return Err(format!("{of} parts"));
        }
        Ok(Self { id, auto, of, next: 0, bytes: Vec::new() })
    }

    /// Adds part `n`. Returns the contents once the last part is in.
    pub fn push(&mut self, id: u64, n: u32, data: &str) -> Result<Option<Contents>, String> {
        if id != self.id || n != self.next {
            return Err("part out of order".into());
        }
        let chunk = B64.decode(data).map_err(|_| "bad part")?;
        if chunk.len() > PART {
            return Err("part too big".into());
        }
        self.bytes.extend_from_slice(&chunk);
        self.next += 1;
        if self.next < self.of {
            return Ok(None);
        }
        let c = decode(&self.bytes)?;
        // The sender keeps to the limits; so does what we accept.
        if c.png.as_ref().is_some_and(|p| p.len() > IMAGE_LIMIT) || text_bytes(&c) > TEXT_LIMIT {
            return Err("over the limit".into());
        }
        Ok(Some(c))
    }
}

/// Called for every change of the clipboard.
pub type Heard = Box<dyn Fn() + Send + Sync>;

/// The clipboard the node reads and writes: the system's, or one in memory
/// (tests, which must never touch the real one).
pub trait ClipboardIo: Send + Sync + std::fmt::Debug {
    fn change_count(&self) -> u64;
    /// `heard` is called for every change from now on, until what this hands back is
    /// dropped. None: this system doesn't tell, and has to be asked (a Mac).
    fn tell(&self, _heard: Heard) -> Option<std::io::Result<Box<dyn std::any::Any + Send>>> {
        None
    }
    /// The picture that's on it, also when it's beside a file (`write_files`): as `read`
    /// finds it once somebody has put back the picture alone.
    fn picture_there(&self) -> Option<Vec<u8>> {
        None
    }
    fn read(&self) -> Read;
    /// Replaces it with `c`, marked as ours; returns the change count after.
    fn write(&self, c: &Contents) -> std::io::Result<u64>;
    /// The same, marked private as password managers mark theirs.
    fn write_private(&self, c: &Contents) -> std::io::Result<u64>;
    /// The contents even if they're marked private, with the change count they
    /// were read at: only for a key the person pressed about a private copy, Put
    /// on Shelf (Mission 05 §3.1) or Send anyway (Mission 11 §7.2).
    fn read_marked(&self) -> Option<(Read, u64)>;
    /// Is it marked private? Without reading what it is, where the system can say that.
    fn is_marked(&self) -> bool {
        matches!(self.read(), Read::Private { .. })
    }
    /// The app the copy most likely came from (Mission 08 §1.1): on macOS the
    /// frontmost app when it's read, on Windows the clipboard's owner. An id
    /// ("com.apple.Passwords", "keepass.exe"), never anything copied.
    fn source_app(&self) -> Option<String> {
        None
    }
    /// Those that were in front since then, newest first, as far as the system tells of it (a Mac).
    fn fronts_since(&self, _then: std::time::Instant) -> Vec<String> {
        Vec::new()
    }
    /// Is that the app that made it, however long ago? (Not on a Mac.)
    fn knows_whose(&self) -> bool {
        !cfg!(target_os = "macos")
    }
    /// What people call the app a copy came from ("Tor Browser"): the one with
    /// this id, else the one in front. Asked right after the copy.
    fn app_called(&self, _id: Option<&str>) -> Option<String> {
        None
    }
    /// Every type or format on it, by name only (for the technical log).
    fn type_names(&self) -> Vec<String> {
        Vec::new()
    }
    /// Files, as files (Copy on a delivery, Mission 08 §6.1), and the one
    /// picture as a picture too (Mission 11 §4.2); the change count after.
    fn write_files(&self, paths: &[std::path::PathBuf], picture: Option<&Picture>) -> std::io::Result<u64>;
}

#[derive(Debug, Default)]
pub struct SystemClipboard;

impl ClipboardIo for SystemClipboard {
    fn change_count(&self) -> u64 {
        portal_sys::clipboard::change_count()
    }
    fn tell(&self, heard: Heard) -> Option<std::io::Result<Box<dyn std::any::Any + Send>>> {
        portal_sys::clipboard::listen(heard).map(|l| l.map(|l| Box::new(l) as Box<dyn std::any::Any + Send>))
    }
    fn picture_there(&self) -> Option<Vec<u8>> {
        portal_sys::clipboard::picture()
    }
    fn read(&self) -> Read {
        portal_sys::clipboard::read()
    }
    fn write(&self, c: &Contents) -> std::io::Result<u64> {
        portal_sys::clipboard::write(c)
    }
    fn write_private(&self, c: &Contents) -> std::io::Result<u64> {
        portal_sys::clipboard::write_private(c)
    }
    fn read_marked(&self) -> Option<(Read, u64)> {
        portal_sys::clipboard::read_marked()
    }
    fn is_marked(&self) -> bool {
        portal_sys::clipboard::is_marked()
    }
    fn source_app(&self) -> Option<String> {
        portal_sys::clipboard::source_app()
    }
    fn fronts_since(&self, then: std::time::Instant) -> Vec<String> {
        portal_sys::clipboard::fronts_since(then)
    }
    fn app_called(&self, id: Option<&str>) -> Option<String> {
        portal_sys::clipboard::app_called(id)
    }
    fn type_names(&self) -> Vec<String> {
        portal_sys::clipboard::formats().names
    }
    fn write_files(&self, paths: &[std::path::PathBuf], picture: Option<&Picture>) -> std::io::Result<u64> {
        portal_sys::clipboard::write_files(paths, picture)
    }
}

/// A clipboard in memory, with the ways other apps fill it.
#[derive(Debug)]
pub struct MemoryClipboard(
    std::sync::Mutex<(u64, Read)>,
    std::sync::atomic::AtomicU32,
    /// What's behind the last private copy (`copy_private_text`), and its count.
    std::sync::Mutex<Option<(Contents, u64)>>,
    /// The app in front (`set_source_app`), and what people call it.
    std::sync::Mutex<(Option<String>, Option<String>)>,
    /// The picture beside the files (`write_files`), and its count.
    std::sync::Mutex<Option<(Picture, u64)>>,
    /// `mark_late`, in milliseconds.
    std::sync::atomic::AtomicU64,
    /// `copy_at_next_read`.
    std::sync::Mutex<Option<Contents>>,
    /// `that_tells`.
    std::sync::Mutex<Teller>,
    /// `slow_to_write`.
    std::sync::atomic::AtomicU64,
    /// `set_front`, one after the other.
    std::sync::Mutex<portal_sys::clipboard::fronts::Fronts>,
);

/// Who hears of every change, on a clipboard that tells of them.
#[derive(Default)]
struct Teller {
    tells: bool,
    heard: Option<Heard>,
}

impl std::fmt::Debug for Teller {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Teller({})", self.tells)
    }
}

impl Default for MemoryClipboard {
    fn default() -> Self {
        Self(
            std::sync::Mutex::new((0, Read::Empty)),
            std::sync::atomic::AtomicU32::new(0),
            std::sync::Mutex::new(None),
            std::sync::Mutex::new((None, None)),
            std::sync::Mutex::new(None),
            std::sync::atomic::AtomicU64::new(0),
            std::sync::Mutex::new(None),
            std::sync::Mutex::default(),
            std::sync::atomic::AtomicU64::new(0),
            std::sync::Mutex::default(),
        )
    }
}

impl MemoryClipboard {
    /// One that tells of every change by itself, as Windows' does. (The others are
    /// asked for their change number, as a Mac's.)
    pub fn that_tells() -> Self {
        let clip = Self::default();
        clip.7.lock().unwrap_or_else(|e| e.into_inner()).tells = true;
        clip
    }
    fn set(&self, r: Read) -> u64 {
        let count = {
            let mut g = self.0.lock().unwrap_or_else(|e| e.into_inner());
            g.0 += 1;
            g.1 = r;
            g.0
        };
        if let Some(heard) = &self.7.lock().unwrap_or_else(|e| e.into_inner()).heard {
            heard();
        }
        count
    }
    /// Whoever puts files on it hears for this long only that they're there, not that it's done.
    pub fn slow_to_write(&self, for_ms: u64) {
        self.8.store(for_ms, std::sync::atomic::Ordering::SeqCst);
    }
    /// Another app copied `c`, as a Mac's own apps write it.
    pub fn copy(&self, c: Contents) {
        self.set(Read::Contents { contents: c, ours: false, beside: Beside { page: None, native: true } });
    }
    /// The same in a browser, which says what kind of page it's from ("https:"),
    /// or in its own window, where it says nothing.
    pub fn copy_from_page(&self, c: Contents, page: Option<&str>) {
        let beside = Beside { page: page.map(Into::into), native: false };
        self.set(Read::Contents { contents: c, ours: false, beside });
    }
    /// The app that has begun to copy something writes on: this is there now, and it's the same copy. (A Mac's
    /// number goes up once, when an app begins; Windows' goes up again, and it tells of it.)
    pub fn goes_on(&self, r: Read) {
        if self.knows_whose() {
            self.set(r);
        } else {
            self.0.lock().unwrap_or_else(|e| e.into_inner()).1 = r;
        }
    }
    /// Another app copies `c` just before it's read here the next time: after
    /// the look that said there's something to read.
    pub fn copy_at_next_read(&self, c: Contents) {
        *self.6.lock().unwrap_or_else(|e| e.into_inner()) = Some(c);
    }
    /// A password manager copied something (macOS's concealed type).
    pub fn copy_private(&self) {
        self.copy_private_from("org.nspasteboard.ConcealedType", None);
    }
    /// Something marked private by `marker`, copied in `source` (if known).
    pub fn copy_private_from(&self, marker: &str, source: Option<&str>) {
        self.set(Read::Private { marker: marker.into(), source: source.map(Into::into) });
    }
    /// A password manager copied `text` (marked private).
    pub fn copy_private_text(&self, text: &str) {
        self.copy_private_contents(Contents { text: Some(text.into()), ..Default::default() }, None);
    }
    /// The same, whatever it is, copied in `source` (if the mark says).
    pub fn copy_private_contents(&self, c: Contents, source: Option<&str>) {
        let source = source.map(Into::into);
        let n = self.set(Read::Private { marker: "org.nspasteboard.ConcealedType".into(), source });
        *self.2.lock().unwrap_or_else(|e| e.into_inner()) = Some((c, n));
    }
    /// Files were copied in Finder or Explorer.
    pub fn copy_files(&self, paths: Vec<std::path::PathBuf>) {
        self.set(Read::Files(paths));
    }
    /// The app the next copies are made in (None: unknown).
    pub fn set_source_app(&self, app: Option<&str>) {
        self.set_front(app, None);
    }
    /// …and what people call it.
    pub fn set_front(&self, app: Option<&str>, called: Option<&str>) {
        self.9.lock().unwrap_or_else(|e| e.into_inner()).came(app.map(Into::into), std::time::Instant::now());
        *self.3.lock().unwrap_or_else(|e| e.into_inner()) = (app.map(Into::into), called.map(Into::into));
    }
    pub fn current(&self) -> Read {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).1.clone()
    }
    /// The picture that's on it beside its file.
    pub fn picture(&self) -> Option<Picture> {
        let now = self.0.lock().unwrap_or_else(|e| e.into_inner()).0;
        self.4.lock().unwrap_or_else(|e| e.into_inner()).clone().filter(|(_, n)| *n == now).map(|(p, _)| p)
    }
    /// Another app holds the clipboard for the next `reads` reads (a browser's
    /// copy button, say): until then a read finds it busy, as on Windows.
    pub fn busy_for(&self, reads: u32) {
        self.1.store(reads, std::sync::atomic::Ordering::SeqCst);
    }
    /// What's written here is there this long before it's marked as Ithmo's
    /// own: the real clipboards take their contents and marks one by one.
    pub fn mark_late(&self, by: std::time::Duration) {
        self.5.store(by.as_millis() as u64, std::sync::atomic::Ordering::SeqCst);
    }
}

/// Contents that say nothing about where they were made.
fn plain(contents: Contents, ours: bool) -> Read {
    Read::Contents { contents, ours, beside: Beside::default() }
}

impl ClipboardIo for MemoryClipboard {
    fn change_count(&self) -> u64 {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).0
    }
    fn tell(&self, heard: Heard) -> Option<std::io::Result<Box<dyn std::any::Any + Send>>> {
        let mut teller = self.7.lock().unwrap_or_else(|e| e.into_inner());
        teller.tells.then(|| {
            teller.heard = Some(heard);
            Ok(Box::new(()) as Box<dyn std::any::Any + Send>)
        })
    }
    /// (what's beside a file here is the file's own bytes, or a PNG of it)
    fn picture_there(&self) -> Option<Vec<u8>> {
        let formats = self.picture()?.formats;
        formats.into_iter().map(|(_, data)| data).find(|d| portal_sys::clipboard::convert::png_size(d).is_some())
    }
    fn read(&self) -> Read {
        use std::sync::atomic::Ordering::SeqCst;
        let mut n = self.1.load(SeqCst);
        while n > 0 {
            match self.1.compare_exchange(n, n - 1, SeqCst, SeqCst) {
                Ok(_) => return Read::Busy,
                Err(now) => n = now,
            }
        }
        if let Some(c) = self.6.lock().unwrap_or_else(|e| e.into_inner()).take() {
            self.copy(c);
        }
        self.current()
    }
    fn write(&self, c: &Contents) -> std::io::Result<u64> {
        let late = self.5.load(std::sync::atomic::Ordering::SeqCst);
        if late > 0 {
            self.set(plain(c.clone(), false));
            std::thread::sleep(std::time::Duration::from_millis(late));
        }
        Ok(self.set(plain(c.clone(), true)))
    }
    /// Reads back as private, as the real clipboards do
    fn write_private(&self, c: &Contents) -> std::io::Result<u64> {
        let n = self.set(Read::Private { marker: "org.nspasteboard.ConcealedType".into(), source: None });
        *self.2.lock().unwrap_or_else(|e| e.into_inner()) = Some((c.clone(), n));
        Ok(n)
    }
    fn read_marked(&self) -> Option<(Read, u64)> {
        let (count, there) = self.0.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let marked = self.2.lock().unwrap_or_else(|e| e.into_inner()).clone().filter(|(_, n)| *n == count);
        Some((marked.map_or(there, |(contents, _)| plain(contents, false)), count))
    }
    fn knows_whose(&self) -> bool {
        self.7.lock().unwrap_or_else(|e| e.into_inner()).tells
    }
    fn fronts_since(&self, then: std::time::Instant) -> Vec<String> {
        self.9.lock().unwrap_or_else(|e| e.into_inner()).since(then)
    }
    fn source_app(&self) -> Option<String> {
        self.3.lock().unwrap_or_else(|e| e.into_inner()).0.clone()
    }
    fn app_called(&self, id: Option<&str>) -> Option<String> {
        let (app, called) = self.3.lock().unwrap_or_else(|e| e.into_inner()).clone();
        called.filter(|_| id.is_none() || id == app.as_deref())
    }
    /// Reads back as files, picture or not, as the real clipboards do
    fn write_files(&self, paths: &[std::path::PathBuf], picture: Option<&Picture>) -> std::io::Result<u64> {
        let n = self.set(Read::Files(paths.to_vec()));
        *self.4.lock().unwrap_or_else(|e| e.into_inner()) = picture.cloned().map(|p| (p, n));
        std::thread::sleep(std::time::Duration::from_millis(self.8.load(std::sync::atomic::Ordering::SeqCst)));
        Ok(n)
    }
}

/// All of an item in Recent, to look at (Mission 12, item 28): its text, or its
/// picture as a `data:` URL, no larger than it's shown.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct Whole {
    pub text: Option<String>,
    pub picture: Option<String>,
    /// The text goes on: this is only its beginning.
    pub more: bool,
}

/// So much of a text is shown (8 MB in one piece would stop the window). About twenty pages.
const SHOWN_TEXT: usize = 64 * 1024;

/// An open row's picture: as wide as the card and 300 px high, twice that for sharp screens.
const SHOWN: (u32, u32) = (1440, 600);

impl Whole {
    pub fn of(c: &Contents) -> Self {
        let words = c.text.clone().or_else(|| c.html.as_deref().map(strip_html));
        let words = words.or_else(|| c.rtf.as_deref().map(strip_rtf)).filter(|t| !t.trim().is_empty());
        match (&c.png, words) {
            (Some(png), None) => Self { picture: shown(png), ..Default::default() },
            (_, None) => Self::default(),
            (_, Some(mut text)) => {
                let more = text.len() > SHOWN_TEXT;
                text.truncate(text.floor_char_boundary(SHOWN_TEXT));
                Self { text: Some(text), picture: None, more }
            }
        }
    }
}

fn shown(png: &[u8]) -> Option<String> {
    let (w, h) = portal_sys::clipboard::convert::png_size(png)?;
    let fits = f64::min(f64::from(SHOWN.0) / f64::from(w), f64::from(SHOWN.1) / f64::from(h));
    let small = if fits < 1.0 { Some(smaller(png, (f64::from(w.max(h)) * fits) as u32)?) } else { None };
    Some(format!("data:image/png;base64,{}", B64.encode(small.as_deref().unwrap_or(png))))
}

/// The picture, `max_px` on its longest side.
#[cfg(target_os = "macos")]
fn smaller(png: &[u8], max_px: u32) -> Option<Vec<u8>> {
    portal_sys::image::preview_png_of(png, max_px)
}

#[cfg(not(target_os = "macos"))]
fn smaller(png: &[u8], max_px: u32) -> Option<Vec<u8>> {
    let mut reader = image::ImageReader::with_format(std::io::Cursor::new(png), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(crate::thumbs::MAX_DECODE_BYTES);
    reader.limits(limits);
    let mut out = std::io::Cursor::new(Vec::new());
    reader.decode().ok()?.thumbnail(max_px, max_px).write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(out.into_inner())
}

/// What Send clipboard did.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipSent {
    /// A sentence to show ("Sent to Desk PC. Paste it there with ⌘V.")
    pub said: String,
    /// The computers it went to, by name…
    pub to: Vec<String>,
    /// …too big for a clipboard, as a file.
    pub as_file: bool,
    /// Files were on the clipboard: nothing was sent, and these can go as a
    /// transfer (Mission 04 §4.2).
    pub files: Vec<std::path::PathBuf>,
    /// It's marked private: nothing was sent (Mission 11 §7.2).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub private: Option<PrivateCopy>,
}

/// A copy an app marked private, for the keys that are about it.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrivateCopy {
    /// "Tor Browser", where that's known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub app: Option<String>,
    /// The clipboard's change count: a key means this copy and no other.
    pub count: u64,
    /// No app said so: Ithmo holds it back, and this is why.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub guessed: Option<Guess>,
}

/// Why Ithmo holds back a copy that no app marked: it's from a browser, and not from a web page
/// (Mission 12, item 24).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Guess {
    /// It may be a password.
    Password,
    /// …from a browser that doesn't say of everything where it was copied (Firefox).
    Unsaid,
    /// A picture from a page of the browser's own: no password, and still nobody else's business.
    Picture,
}

impl Guess {
    /// From what the log says of it (`browser::held_back`). None: an app marked it.
    pub fn of(marker: &str) -> Option<Self> {
        browser::guessed(marker).then(|| match () {
            _ if browser::of_a_picture(marker) => Self::Picture,
            _ if browser::unsaid(marker) => Self::Unsaid,
            _ => Self::Password,
        })
    }
}

/// On screen when a copy was marked private (Mission 04 §4.3). It doesn't say
/// "we detected": the app said so.
pub const PRIVATE_SAID: &str = "The app you copied this from marked it as private, so it wasn’t sent. To send it anyway, paste it into the Shelf’s text box.";

/// The same for one from a browser that no app marked (`browser::held_back`).
pub const MAYBE_SAID: &str =
    "This may be a password, so it wasn’t sent. To send it anyway, paste it into the Shelf’s text box.";
pub const PICTURE_SAID: &str = "This picture isn’t from a web page and may be private, so it wasn’t sent.";

/// What a pop-up says about a private copy: who marks it, or that Ithmo holds it back.
pub fn private_line(app: Option<&str>, guessed: Option<Guess>) -> String {
    match (app, guessed) {
        (app, Some(Guess::Picture)) => {
            format!("A picture from {} that may be private", app.unwrap_or("the browser"))
        }
        (Some(app), Some(_)) => format!("It may be a password from {app}"),
        (None, Some(_)) => "It may be a password".into(),
        (Some(app), None) => format!("“{app}” marks copies as private"),
        (None, None) => "That app marks copies as private".into(),
    }
}

/// Details' plain words for a private copy: who marked it, where known
/// (Mission 08 §1.9: one general sentence; a copy from a browser's password
/// manager isn't a private window). `marker` goes in the line's technical part.
pub fn private_words(app: Option<&str>) -> String {
    match app {
        Some(name) => format!("“{name}” marked this copy as private (for example a password), so it wasn’t sent"),
        None => "The app you copied this from marked it as private (for example a password), so it wasn’t sent".into(),
    }
}

/// The same for one that no app marked (`browser::held_back`).
pub fn maybe_words(app: Option<&str>, guess: Guess) -> String {
    match (guess, app) {
        (Guess::Picture, Some(name)) => format!("This picture from {name} may be private, so it wasn’t sent"),
        (Guess::Picture, None) => "This picture may be private, so it wasn’t sent".into(),
        (_, Some(name)) => format!("This copy from {name} may be a password, so it wasn’t sent"),
        (_, None) => "This copy may be a password, so it wasn’t sent".into(),
    }
}

/// The app's friendly name for the "Not shared" note, when we know it.
pub fn app_label(source: Option<&str>) -> Option<String> {
    source.and_then(app_name).map(str::to_owned)
}

/// Apps that mark nearly every copy private in the background, seen in the
/// owner's Windows log: a dictation app's helper and Windows' own clipboard
/// history (`svchost.exe`). Lower case, without `.exe`; a trailing `*` is a prefix.
pub const BACKGROUND_APPS: &[&str] = &["wispr flow*", "svchost"];

/// Did no person make this copy? Then nothing is said about it. About every other
/// private copy that stayed here "Not shared" is said, each time, a password
/// manager's too: without it there's no Send anyway (Mission 12, item 23; it was
/// once a minute for each app, and once ever for a password manager). `app`: its
/// id, else what people call it.
pub fn in_the_background(app: Option<&str>) -> bool {
    let key = app.unwrap_or_default().to_ascii_lowercase();
    let key = key.trim_end_matches(".exe");
    BACKGROUND_APPS.iter().any(|a| a.strip_suffix('*').map_or(key == *a, |start| key.starts_with(start)))
}

/// Apps whose copies are private whether or not they mark them (Mission 08
/// §1.1: Apple's Passwords app doesn't mark every way of copying). Bundle ids
/// (macOS) and .exe names (Windows), lower case; a trailing `*` is a prefix.
pub const PRIVATE_APPS: &[&str] = &[
    "com.apple.passwords",
    "com.apple.passwords*",
    "com.apple.keychainaccess",
    "com.agilebits.onepassword*",
    "com.1password.*",
    "com.bitwarden.desktop",
    "org.keepassxc.keepassxc",
    "com.lastpass.lastpass*",
    "com.dashlane.*",
    "in.sinew.enpass-desktop",
    "me.proton.pass*",
    "keepass.exe",
    "keepassxc.exe",
    "1password.exe",
    "bitwarden.exe",
    "enpass.exe",
];

/// A copy made in this app is private.
pub fn private_app(source: &str) -> bool {
    let s = source.to_ascii_lowercase();
    PRIVATE_APPS.iter().any(|p| match p.strip_suffix('*') {
        Some(prefix) => s.starts_with(prefix),
        None => s == *p,
    })
}

/// The one privacy gate (Mission 08 §1.1): every read that could be sent
/// (automatic sync, its retry, Send clipboard) goes through here. A private
/// type on any item has already made the read `Private`; a copy made in a
/// password app becomes `Private` here too, whatever it carries, and so does
/// what may be a password from a browser (Mission 12, item 24).
pub fn gate(read: Read, made: browser::Made) -> Read {
    let Read::Contents { ours: false, contents, beside } = &read else { return read };
    let marker = match made.app() {
        Some(app) if private_app(app) => Some(format!("copied in {app}")),
        _ => {
            let words = contents.text.as_deref();
            let picture = contents.png.is_some() && words.is_none_or(|t| t.trim().is_empty());
            browser::held_back(made, beside, words, picture)
        }
    };
    match marker {
        Some(marker) => Read::Private { marker, source: made.app().map(Into::into) },
        None => read,
    }
}

/// A copy the clipboard reported more than once (Mission 10 §1.6).
///
/// On Windows some apps (password managers, browsers) change the clipboard in
/// steps, so its sequence number goes up twice for one copy, a watch tick
/// apart: each change was read and decided on separately, and a private copy
/// was noted in the log twice ("clipread private …", "marked it as private
/// …"). What counts as the same copy: the same signature (`signature`: the
/// same private marker and app, or the same content) and either the same
/// change count (a read repeated for a busy clipboard) or a read within
/// `SAME_COPY` of the first.
pub const SAME_COPY: std::time::Duration = std::time::Duration::from_millis(1500);

/// What a read found, by kind only (never the content), for telling one copy
/// from another. None for a read that decided nothing (empty, busy).
pub fn signature(read: &Read) -> Option<[u8; 16]> {
    let mut h = blake3::Hasher::new();
    match read {
        Read::Empty | Read::Busy => return None,
        Read::Files(paths) => {
            h.update(b"files\0");
            for p in paths {
                h.update(p.to_string_lossy().as_bytes());
                h.update(b"\0");
            }
        }
        Read::Private { marker, source } => {
            h.update(b"private\0");
            h.update(marker.as_bytes());
            h.update(b"\0");
            h.update(source.as_deref().unwrap_or_default().as_bytes());
        }
        Read::Contents { contents, ours, .. } => {
            h.update(if *ours { b"ours\0" } else { b"copy\0" });
            h.update(&fingerprint(contents)?);
        }
    }
    Some(h.finalize().as_bytes()[..16].try_into().expect("16 bytes"))
}

/// Remembers the copy last decided on, to tell it from one reported again.
#[derive(Debug, Default)]
pub struct RepeatGuard {
    last: Option<(u64, std::time::Instant, [u8; 16])>,
}

impl RepeatGuard {
    /// A read at change `count`, found as `sig`, at `now`: is it the copy
    /// already decided on? (A new one is remembered.)
    pub fn repeat(&mut self, count: u64, sig: Option<[u8; 16]>, now: std::time::Instant) -> bool {
        let Some(sig) = sig else { return false };
        match &mut self.last {
            Some((was, at, last))
                if *last == sig && (*was == count || now.saturating_duration_since(*at) < SAME_COPY) =>
            {
                // The window counts from the first read of this copy.
                *was = count;
                true
            }
            _ => {
                self.last = Some((count, now, sig));
                false
            }
        }
    }
}

/// Tells one copy from another, and says nothing of it.
pub type Print = [u8; 16];

/// What a copy says, as plain text with its spaces folded: the same words
/// copied as plain text, rich text or HTML compare equal (Mission 08 §1.1:
/// what arrived is never sent back out, in any form). Images by their bytes.
pub fn fingerprint(c: &Contents) -> Option<Print> {
    words_print(c).or_else(|| c.png.as_deref().map(picture_print))
}

/// Of its words alone…
pub fn words_print(c: &Contents) -> Option<Print> {
    let plain =
        c.text.clone().or_else(|| c.html.as_deref().map(strip_html)).or_else(|| c.rtf.as_deref().map(strip_rtf))?;
    let folded = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    let words = folded.trim_matches(|ch| ch == '\u{feff}' || ch == '\u{200b}');
    (!folded.is_empty()).then(|| print_of(b"text\0", words.as_bytes()))
}

/// …of a picture…
pub fn picture_print(png: &[u8]) -> Print {
    print_of(b"png\0", png)
}

/// …and of files, by where they are.
pub fn files_print(paths: &[std::path::PathBuf]) -> Print {
    let all: Vec<String> = paths.iter().map(|p| p.to_string_lossy().into_owned()).collect();
    print_of(b"files\0", all.join("\0").as_bytes())
}

fn print_of(kind: &[u8], bytes: &[u8]) -> Print {
    let mut h = blake3::Hasher::new();
    h.update(kind);
    h.update(bytes);
    h.finalize().as_bytes()[..16].try_into().expect("16 bytes")
}

fn strip_html(html: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for ch in html.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                out.push(' ');
            }
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.replace("&nbsp;", " ").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&amp;", "&")
}

/// Rough: the text outside RTF's groups of control words.
fn strip_rtf(rtf: &[u8]) -> String {
    let s = String::from_utf8_lossy(rtf);
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '{' | '}' => out.push(' '),
            '\\' => {
                while chars.peek().is_some_and(|c| c.is_ascii_alphanumeric() || *c == '-') {
                    chars.next();
                }
                if chars.peek() == Some(&' ') {
                    chars.next();
                }
            }
            _ => out.push(ch),
        }
    }
    out
}

/// A friendly name for the app that copied, from its .exe name (Windows) or
/// bundle id (macOS).
fn app_name(source: &str) -> Option<&'static str> {
    let s = source.to_ascii_lowercase();
    let s = s.trim_end_matches(".exe");
    Some(match s {
        "firefox" | "org.mozilla.firefox" | "org.mozilla.firefoxdeveloperedition" => "Firefox",
        "org.torproject.torbrowser" => "Tor Browser",
        "chrome" | "com.google.chrome" => "Chrome",
        "msedge" | "com.microsoft.edgemac" => "Edge",
        "brave" | "com.brave.browser" => "Brave",
        "com.apple.safari" => "Safari",
        "keepass" => "KeePass",
        "enpass" | "in.sinew.enpass-desktop" => "Enpass",
        "keepassxc" | "org.keepassxc.keepassxc" => "KeePassXC",
        "bitwarden" | "com.bitwarden.desktop" => "Bitwarden",
        "1password" => "1Password",
        _ if s.starts_with("com.agilebits.onepassword") || s.starts_with("com.1password") => "1Password",
        _ if s.starts_with("com.lastpass") => "LastPass",
        _ if s.starts_with("com.dashlane") => "Dashlane",
        _ if s.starts_with("me.proton.pass") => "Proton Pass",
        "com.apple.passwords" | "com.apple.passwords.menubarextra" => "Passwords",
        "com.apple.keychainaccess" => "Keychain Access",
        _ => return None,
    })
}

/// A small preview of a copied image for Recently received: at most 96 px on
/// its longest side, as a `data:` URL. None if the image can't be read.
pub fn thumbnail(png_bytes: &[u8]) -> Option<String> {
    use base64::Engine;
    let decoder = png::Decoder::new(std::io::Cursor::new(png_bytes));
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0u8; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    let (w, h) = (info.width as usize, info.height as usize);
    if w == 0 || h == 0 || w > 16_384 || h > 16_384 {
        return None;
    }
    let channels = match info.color_type {
        png::ColorType::Rgba => 4,
        png::ColorType::Rgb => 3,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Grayscale => 1,
        png::ColorType::Indexed => return None,
    };
    if info.bit_depth != png::BitDepth::Eight {
        return None;
    }
    let scale = (96.0 / w.max(h) as f64).min(1.0);
    let (tw, th) = (((w as f64 * scale).round() as usize).max(1), ((h as f64 * scale).round() as usize).max(1));
    let mut out = Vec::with_capacity(tw * th * 4);
    for y in 0..th {
        for x in 0..tw {
            let (sx, sy) = ((x * w / tw).min(w - 1), (y * h / th).min(h - 1));
            let i = (sy * w + sx) * channels;
            let px = &buf[i..i + channels];
            let rgba = match channels {
                4 => [px[0], px[1], px[2], px[3]],
                3 => [px[0], px[1], px[2], 255],
                2 => [px[0], px[0], px[0], px[1]],
                _ => [px[0], px[0], px[0], 255],
            };
            out.extend_from_slice(&rgba);
        }
    }
    let mut encoded = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut encoded, tw as u32, th as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut wr = enc.write_header().ok()?;
        wr.write_image_data(&out).ok()?;
    }
    Some(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(encoded)))
}

#[cfg(test)]
mod repeat_tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn private(marker: &str, source: Option<&str>) -> Option<[u8; 16]> {
        signature(&Read::Private { marker: marker.into(), source: source.map(Into::into) })
    }

    fn copy(text: &str) -> Option<[u8; 16]> {
        signature(&plain(Contents { text: Some(text.into()), ..Default::default() }, false))
    }

    #[test]
    fn a_private_copy_reported_twice_half_a_second_apart_is_one_copy() {
        let (mut guard, t0) = (RepeatGuard::default(), Instant::now());
        let sig = private("ExcludeClipboardContentFromMonitorProcessing", Some("keepass.exe"));
        assert!(!guard.repeat(41, sig, t0), "the first read decides");
        assert!(guard.repeat(42, sig, t0 + Duration::from_millis(500)), "the second bump is the same copy");
        assert!(guard.repeat(43, sig, t0 + Duration::from_millis(1000)), "…and a third");
    }

    #[test]
    fn the_same_change_read_again_is_never_a_new_decision() {
        // A busy clipboard is read again on the next ticks, however long later.
        let (mut guard, t0) = (RepeatGuard::default(), Instant::now());
        let sig = copy("hello");
        assert!(!guard.repeat(7, sig, t0));
        assert!(guard.repeat(7, sig, t0 + Duration::from_secs(30)));
    }

    #[test]
    fn a_different_copy_or_the_same_one_a_while_later_is_decided_afresh() {
        let (mut guard, t0) = (RepeatGuard::default(), Instant::now());
        assert!(!guard.repeat(1, copy("one"), t0));
        assert!(!guard.repeat(2, copy("two"), t0 + Duration::from_millis(500)), "other content");
        assert!(!guard.repeat(3, private("x", None), t0 + Duration::from_millis(600)), "private after plain");
        assert!(!guard.repeat(4, private("x", Some("keepass.exe")), t0 + Duration::from_millis(700)), "another app");
        let sig = private("x", Some("keepass.exe"));
        assert!(guard.repeat(5, sig, t0 + Duration::from_millis(1200)));
        // The window counts from the first read: a long run of bumps doesn't
        // keep a later copy of the same thing from being seen.
        assert!(!guard.repeat(6, sig, t0 + Duration::from_millis(700) + SAME_COPY), "a new copy of the same thing");
    }

    #[test]
    fn reads_that_decide_nothing_are_never_repeats() {
        let (mut guard, t0) = (RepeatGuard::default(), Instant::now());
        assert!(!guard.repeat(1, signature(&Read::Busy), t0));
        assert!(!guard.repeat(1, signature(&Read::Empty), t0));
        assert!(!guard.repeat(2, copy("a"), t0));
        assert!(!guard.repeat(2, signature(&Read::Busy), t0), "busy doesn't hide the copy behind it");
        assert!(guard.repeat(2, copy("a"), t0 + Duration::from_millis(500)));
    }

    #[test]
    fn what_arrived_and_what_was_copied_are_different_things() {
        let c = Contents { text: Some("same words".into()), ..Default::default() };
        assert_ne!(signature(&plain(c.clone(), true)), signature(&plain(c, false)));
    }
}

#[cfg(test)]
mod not_shared_tests {
    use super::*;

    #[test]
    fn only_apps_that_mark_copies_private_in_the_background_are_never_said() {
        // seen in the owner's Windows log: a dictation app and Windows' clipboard history
        for app in ["Wispr Flow Helper.exe", "wispr flow helper.exe", "svchost.exe", "SVCHOST.EXE"] {
            assert!(in_the_background(Some(app)), "{app}");
        }
        for app in [Some("com.bitwarden.desktop"), Some("KeePass.exe"), Some("firefox.exe"), Some("wispr"), None] {
            assert!(!in_the_background(app), "{app:?}");
        }
    }

    #[test]
    fn words_name_the_app_when_it_is_known() {
        assert_eq!(app_label(Some("org.torproject.torbrowser")).as_deref(), Some("Tor Browser"));
        assert_eq!(app_label(Some("keepassxc.exe")).as_deref(), Some("KeePassXC"));
        assert_eq!(app_label(Some("who-knows.exe")), None);
        assert_eq!(app_label(None), None);
    }
}

#[cfg(test)]
mod picture_tests {
    use super::*;

    fn size_of(dib: &[u8]) -> (i32, i32) {
        let at = |i: usize| i32::from_le_bytes(dib[i..i + 4].try_into().unwrap());
        (at(4), at(8))
    }

    /// Mission 11 §4.2: what other apps on Windows paste for a copied photo.
    #[test]
    fn a_photo_is_a_bitmap_the_right_way_up_and_not_too_big() {
        let dir = tempfile::tempdir().unwrap();
        let photo = dir.path().join("IMG 1.jpg");
        crate::thumbs::tests::upright_phone_photo(&photo);
        assert_eq!(size_of(&dib_of(&photo, PICTURE_PX).unwrap()), (40, 80), "taken 80 by 40, held upright");
        let small = dib_of(&photo, 20).unwrap();
        assert_eq!(size_of(&small), (10, 20));
        assert_eq!(small.len(), 40 + 10 * 20 * 4);
    }

    /// Copying a file in Finder never makes macOS ask whether Ithmo may read the Desktop.
    #[test]
    fn a_picture_where_a_mac_would_ask_first_isnt_read_by_itself() {
        let home = tempfile::tempdir().unwrap();
        let png = portal_sys::clipboard::convert::png_from_rgba(2, 1, &[1, 2, 3, 0, 4, 5, 6, 255]).unwrap();
        let at = |place: &str| {
            std::fs::create_dir_all(home.path().join(place)).unwrap();
            let path = home.path().join(place).join("Screenshot.png");
            std::fs::write(&path, &png).unwrap();
            path
        };
        let places = Places::new(Some(home.path().into()));
        let asks = ["Desktop", "Documents/Trip", "Downloads", "Library/Mobile Documents/com~apple~CloudDocs"];
        for place in asks {
            assert!(places.picture_file(&at(place), false).is_none(), "{place}");
        }
        assert!(
            places.picture_file(&at("Pictures"), false).is_some() && places.picture_file(&at("Work"), false).is_some()
        );
        assert_eq!(places.of(std::path::Path::new("/Volumes/USB/a/b.png")), Some("/Volumes/USB".into()));
        // …and why is said, of a picture only (the review of the whole: it stayed, and nobody knew why)
        let why = |path: &std::path::Path| places.waits(path);
        for (place, says) in [
            ("Desktop/Today", "It’s on the Desktop, where macOS asks first"),
            ("Documents/Trip", "It’s in Documents, where macOS asks first"),
            ("Downloads", "It’s in Downloads, where macOS asks first"),
            ("Library/Mobile Documents/com~apple~CloudDocs", "It’s in iCloud Drive, where macOS asks first"),
            ("Library/CloudStorage/OneDrive", "It’s in a cloud folder, where macOS asks first"),
        ] {
            assert_eq!(why(&at(place)).as_deref(), Some(says));
        }
        let drive = why(std::path::Path::new("/Volumes/USB/a/b.png"));
        assert_eq!(drive.as_deref(), Some("It’s on another drive, where macOS asks first"));
        assert_eq!([why(&at("Pictures")), why(&home.path().join("Desktop/plan.pdf"))], [None, None]);
        // Somebody presses Send clipboard on one there: from now on that place is open, and no other
        assert!(places.picture_file(&at("Desktop"), true).is_some());
        assert_eq!(why(&at("Desktop")), None);
        assert!(places.picture_file(&at("Desktop/Today"), false).is_some());
        assert!(places.picture_file(&at("Downloads"), false).is_none());
        // (it couldn't be read: the answer was no)
        assert!(places.picture_file(&home.path().join("Documents/gone.png"), true).is_none());
        assert!(places.picture_file(&at("Documents"), false).is_none());
        // Closed and opened again: that place is still open, and no other, but not to a new version, which
        // macOS may ask about anew. A file that says nothing opens nothing
        let file = home.path().join("places.json");
        let again = |version| Places::kept(Some(home.path().into()), file.clone(), version);
        assert!(again("beta.6").picture_file(&at("Desktop"), true).is_some());
        let same = again("beta.6");
        assert!(same.picture_file(&at("Desktop"), false).is_some());
        assert!(same.picture_file(&at("Downloads"), false).is_none());
        assert!(again("beta.7").picture_file(&at("Desktop"), false).is_none());
        assert!(again("beta.7").picture_file(&at("Downloads"), true).is_some());
        assert!(again("beta.7").picture_file(&at("Desktop"), false).is_none(), "of the version before");
        std::fs::write(&file, "{").unwrap();
        assert!(again("beta.7").picture_file(&at("Downloads"), false).is_none());
        // Something has arrived there: open, if the folder may be read. What Ithmo saved itself it may
        // always read, so that isn't asked
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let downloads = home.path().join("Downloads");
            let may = |mode| std::fs::set_permissions(&downloads, std::fs::Permissions::from_mode(mode)).unwrap();
            may(0o300);
            same.saved_in(&downloads);
            assert!(same.picture_file(&downloads.join("Screenshot.png"), false).is_none(), "nobody has allowed it");
            may(0o700);
        }
        same.saved_in(&home.path().join("Downloads/From Desk PC"));
        assert!(same.picture_file(&at("Downloads"), false).is_some());
        assert!(again("beta.6").picture_file(&at("Downloads"), false).is_some());
        assert!(same.picture_file(&at("Documents"), false).is_none());
        // Windows has no such questions
        let windows = Places::new(None);
        assert!(windows.picture_file(&at("Desktop"), false).is_some());
    }

    /// Mission 12, item 28: an open row's picture is no larger than it's shown, and all of it.
    #[test]
    fn an_open_rows_picture_fits_the_row() {
        for ((w, h), wanted) in [((3000, 100), (1440, 48)), ((40, 1200), (20, 600)), ((64, 48), (64, 48))] {
            let png = portal_sys::clipboard::convert::png_from_rgba(w, h, &vec![200; (w * h * 4) as usize]).unwrap();
            let whole = Whole::of(&Contents { png: Some(png), ..Default::default() });
            let data =
                whole.picture.as_deref().and_then(|p| p.strip_prefix("data:image/png;base64,")).expect("a picture");
            assert_eq!(
                portal_sys::clipboard::convert::png_size(&B64.decode(data).unwrap()),
                Some(wanted),
                "{w} by {h}"
            );
        }
        assert_eq!(Whole::of(&Contents { png: Some(b"no picture".to_vec()), ..Default::default() }), Whole::default());
    }

    /// Mission 12, item 19: what goes across for one picture file.
    #[test]
    fn a_picture_file_is_the_picture_up_to_the_limit() {
        let dir = tempfile::tempdir().unwrap();
        let size =
            |c: Option<Contents>| c.and_then(|c| c.png).and_then(|b| portal_sys::clipboard::convert::png_size(&b));
        let photo = dir.path().join("IMG 1.jpg");
        crate::thumbs::tests::upright_phone_photo(&photo);
        assert_eq!(size(picture_file(&photo)), Some((40, 80)), "taken 80 by 40, held upright");
        let png = portal_sys::clipboard::convert::png_from_rgba(2, 1, &[1, 2, 3, 0, 4, 5, 6, 255]).unwrap();
        let shot = dir.path().join("Screenshot.png");
        std::fs::write(&shot, &png).unwrap();
        assert_eq!(picture_file(&shot).unwrap().png, Some(png.clone()), "as it is");
        // One over the limit stays a file, and so does what only is called a picture
        let mut large = png;
        large.resize(IMAGE_LIMIT + 1, 0);
        std::fs::write(&shot, &large).unwrap();
        assert_eq!(picture_file(&shot), None);
        let not_one = dir.path().join("Called one.jpg");
        std::fs::write(&not_one, b"words").unwrap();
        assert_eq!(picture_file(&not_one), None);
        assert_eq!(picture_file(&dir.path().join("plan.pdf")), None);
        // An iPhone's: a Mac reads it, and it arrives as a PNG that every computer shows; elsewhere
        // it's a file like any other
        let heic = dir.path().join("IMG 2.heic");
        std::fs::write(&heic, B64.decode(HEIC.concat()).unwrap()).unwrap();
        assert_eq!(size(picture_file(&heic)), cfg!(target_os = "macos").then_some((24, 16)));
    }

    /// 24 by 16, made on a Mac.
    const HEIC: &[&str] = &[
        "AAAAJGZ0eXBoZWljAAAAAG1pZjFNaVBybWlhZk1pSEJoZWljAAABhW1ldGEAAAAAAAAAIWhkbHIAAAAAAAAAAHBpY3QAAAAAAAAA",
        "AAAAAAAAAAAAJGRpbmYAAAAcZHJlZgAAAAAAAAABAAAADHVybCAAAAABAAAADnBpdG0AAAAAAAEAAAAjaWluZgAAAAAAAQAAABVp",
        "bmZlAgAAAAABAABodmMxAAAAAOVpcHJwAAAAxGlwY28AAAATY29scm5jbHgAAgACAAaAAAAADGNsbGkAywBAAAAAFGlzcGUAAAAA",
        "AAAAGAAAABAAAAAJaXJvdAAAAAAQcGl4aQAAAAADCAgIAAAAcGh2Y0MBA3AAAACwAAAAAAAe8AD8/fj4AAALA6AAAQAXQAEMAf//",
        "A3AAAAMAsAAAAwAAAwAecCShAAEAI0IBAQNwAAADALAAAAMAAAMAHqAUIEHAiwziHuRZVNwICBgCogABAAhEAcBoshAUyQAAABlp",
        "cG1hAAAAAAAAAAEAAQaBAgMFhoQAAAAeaWxvYwAAAABEAAABAAEAAAABAAABuQAAAFEAAAABbWRhdAAAAAAAAABhAAAATSgBr6Nt",
        "54hjSUiuHjfGb/RMFhTUvwiLZBAVms95Jwtk0cuCc5hfi7V33JlI43ZTs6a6Z2WxH5sGt+36NJg7cP/10jtmYXoamkEAXmzg",
    ];

    #[test]
    fn only_a_picture_is_one() {
        let dir = tempfile::tempdir().unwrap();
        let at = |name: &str, bytes: &[u8]| {
            let p = dir.path().join(name);
            std::fs::write(&p, bytes).unwrap();
            p
        };
        assert_eq!(picture_of(&at("Notes.txt", b"not one")), None);
        assert_eq!(picture_of(&at("Called one.png", b"not one")), None);
        assert_eq!(picture_of(&at("Empty.jpg", b"")), None);
        assert_eq!(picture_of(&dir.path().join("Gone.png")), None);
        std::fs::create_dir(dir.path().join("Folder.png")).unwrap();
        assert_eq!(picture_of(&dir.path().join("Folder.png")), None);

        let png = portal_sys::clipboard::convert::png_from_rgba(2, 1, &[1, 2, 3, 0, 4, 5, 6, 255]).unwrap();
        let got = picture_of(&at("Logo.png", &png)).expect("a picture").formats;
        assert_eq!(got[0], (if cfg!(target_os = "macos") { "public.png" } else { "PNG" }.to_owned(), png), "as it is");
    }
}
