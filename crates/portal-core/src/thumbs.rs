//! Thumbnails for the Ready to send grid (Mission 10 §10): a photo's tile shows
//! the photo, but never the photo itself. Each thumbnail is at most
//! [`THUMB_PX`] on its longest side, made by the system's own decoder (macOS:
//! ImageIO, which also reads HEIC and RAW; elsewhere the `image` crate's JPEG,
//! PNG, GIF, WebP and BMP decoders), and kept in a small cache so that a grid of
//! hundreds of photos can be scrolled up and down without decoding them again.
//!
//! The format follows the file: a photo (JPEG, HEIC, BMP) is saved as a JPEG, a
//! tenth the size of a PNG; a picture that may have see-through parts (PNG, GIF,
//! WebP, AVIF, TIFF) as a PNG. Anything this can't make a thumbnail of
//! (unreadable, not really an image, over [`MAX_FILE_BYTES`], too many pixels
//! to decode safely) is `None`, and the grid shows that file's type icon.
//!
//! Nothing here runs on the UI thread: the app's command calls it from a
//! blocking task, a few at a time (`src-tauri/src/bridge.rs`).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::UNIX_EPOCH;

use base64::Engine;

use crate::preview::is_image_name;

/// The longest side of a thumbnail: a tile is about 124 × 96 points, so this is
/// sharp at 2× with room to crop to the tile.
pub const THUMB_PX: u32 = 256;

/// The longest side of the one picture that stands large on Ready to send, in a
/// wide window (Mission 12, item 6): at most 560 × 392 points. One that's
/// smaller comes as large as it is, and the window sees whether that's enough.
pub const PICTURE_PX: u32 = 1600;

/// …so much of it is enough for that place at 2×. One that's far higher than
/// wide (a screenshot of a whole page), or the other way round, is larger than
/// [`PICTURE_PX`] so that its short side has it, up to this.
const PICTURE_COVERS: (u32, u32) = (1120, 784);
const PICTURE_MOST: u32 = 6000;

/// JPEG quality: a photo's thumbnail at 256 px stays around 10 to 25 KB
const JPEG_QUALITY: u8 = 78;

/// Bigger files keep their icon: reading them isn't worth a thumbnail
pub const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;

/// What the cache keeps, as the text of the `data:` URLs (the webview holds the
/// same again while they're in view). About 2,000 photos' thumbnails.
pub const CACHE_BYTES: usize = 32 * 1024 * 1024;

/// Files remembered as "no thumbnail" (they cost nothing but are counted)
const MAX_ENTRIES: usize = 8192;

/// Decoding a picture needs its pixels in memory: more than this and the file
/// is a giant (a panorama, a scan) that keeps its icon. `image` crate only;
/// ImageIO scales while it reads.
#[cfg(any(not(target_os = "macos"), test))]
pub(crate) const MAX_DECODE_BYTES: u64 = 192 * 1024 * 1024;

/// How a thumbnail is saved
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Jpeg,
    Png,
}

/// Pictures that can have transparent parts stay PNG; the rest become JPEG
pub fn format_for(name: &str) -> Format {
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "png" | "gif" | "webp" | "avif" | "tif" | "tiff" => Format::Png,
        _ => Format::Jpeg,
    }
}

/// The thumbnail of the image file at `path` as a `data:image/…;base64,…` URL,
/// made now (no cache). None if it isn't an image this computer can read.
pub fn make(path: &Path) -> Option<String> {
    made(path, THUMB_PX).map(url)
}

/// The same, large: for one picture alone.
pub fn picture(path: &Path) -> Option<String> {
    let first = made(path, PICTURE_PX)?;
    let (w, h) = sides(&first.1).unwrap_or_default();
    // (one that's smaller than that is as large as it is)
    if w.max(h) < PICTURE_PX || w >= PICTURE_COVERS.0 && h >= PICTURE_COVERS.1 {
        return Some(url(first));
    }
    let more = (f64::from(PICTURE_COVERS.0) / f64::from(w)).max(f64::from(PICTURE_COVERS.1) / f64::from(h));
    let px = (f64::from(PICTURE_PX) * more).ceil().min(f64::from(PICTURE_MOST)) as u32;
    made(path, px).or(Some(first)).map(url)
}

fn made(path: &Path, px: u32) -> Option<(Format, Vec<u8>)> {
    let name = path.file_name()?.to_string_lossy().into_owned();
    if !is_image_name(&name) {
        return None;
    }
    let meta = std::fs::metadata(path).ok()?;
    // (a picture that's only in the cloud isn't fetched for that: its plain icon shows)
    if !meta.is_file() || meta.len() > MAX_FILE_BYTES || portal_sys::fs::only_in_cloud(path) {
        return None;
    }
    let format = format_for(&name);
    Some((format, render(path, format, px)?))
}

fn url((format, bytes): (Format, Vec<u8>)) -> String {
    let mime = match format {
        Format::Jpeg => "image/jpeg",
        Format::Png => "image/png",
    };
    format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes))
}

/// How wide and high it is, by the head of a PNG or a JPEG that was made here.
/// (A Mac's build has no `image` crate to ask: ImageIO makes them there.)
fn sides(b: &[u8]) -> Option<(u32, u32)> {
    let long = |at: usize| Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?));
    let short = |at: usize| Some(u16::from_be_bytes(b.get(at..at + 2)?.try_into().ok()?));
    if b.starts_with(b"\x89PNG") {
        return Some((long(16)?, long(20)?));
    }
    // A JPEG: from one part to the next, up to the one with the frame
    let mut at = 2;
    while b.get(at)? == &0xff {
        if matches!(b.get(at + 1)?, 0xc0..=0xc2) {
            return Some((short(at + 7)?.into(), short(at + 5)?.into()));
        }
        at += 2 + usize::from(short(at + 2)?);
    }
    None
}

#[cfg(target_os = "macos")]
fn render(path: &Path, format: Format, px: u32) -> Option<Vec<u8>> {
    match format {
        Format::Jpeg => portal_sys::image::preview_jpeg(path, px, JPEG_QUALITY),
        Format::Png => portal_sys::image::preview_png(path, px),
    }
}

#[cfg(not(target_os = "macos"))]
fn render(path: &Path, format: Format, px: u32) -> Option<Vec<u8>> {
    render_with_image_crate(path, format, px, MAX_DECODE_BYTES)
}

/// The decoders of the `image` crate (Windows and Linux; on a Mac only the tests
/// run it, so that the same code is tried on both systems)
#[cfg(any(not(target_os = "macos"), test))]
fn render_with_image_crate(path: &Path, format: Format, px: u32, max_decode_bytes: u64) -> Option<Vec<u8>> {
    let img = decode(path, max_decode_bytes)?;
    let small = if img.width().max(img.height()) > px { img.thumbnail(px, px) } else { img };
    let mut out = Vec::new();
    match format {
        Format::Jpeg => {
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, JPEG_QUALITY)
                .encode_image(&small.to_rgb8())
                .ok()?;
        }
        Format::Png => small.to_rgba8().write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).ok()?,
    }
    Some(out)
}

/// The picture at `path`, the right way up. None if it isn't one, or needs
/// more memory than `max_decode_bytes`.
#[cfg(any(not(target_os = "macos"), test))]
pub(crate) fn decode(path: &Path, max_decode_bytes: u64) -> Option<image::DynamicImage> {
    use image::ImageDecoder;
    let mut reader = image::ImageReader::open(path).ok()?.with_guessed_format().ok()?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(max_decode_bytes);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().ok()?;
    // `Limits` only guards what a decoder allocates inside itself, not the
    // picture it hands back: ask for the size first
    if decoder.total_bytes() > max_decode_bytes {
        return None;
    }
    let orientation = decoder.orientation().ok();
    let mut img = image::DynamicImage::from_decoder(decoder).ok()?;
    if let Some(o) = orientation {
        img.apply_orientation(o);
    }
    Some(img)
}

/// What a cache entry is for: the same file, unchanged
#[derive(Hash, PartialEq, Eq, Clone)]
struct Key {
    path: PathBuf,
    modified_ns: u128,
    len: u64,
}

struct Entry {
    /// None: made, and there was nothing to show (the icon stays)
    url: Option<Arc<str>>,
    used: u64,
}

#[derive(Default)]
struct Inner {
    map: HashMap<Key, Entry>,
    bytes: usize,
    tick: u64,
    hits: u64,
    misses: u64,
}

/// What the cache holds now, for tests and the log
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CacheStats {
    pub entries: usize,
    pub bytes: usize,
    pub hits: u64,
    pub misses: u64,
}

/// Thumbnails made so far, least recently used out first once over its size. A
/// file that changes (its time or size) is made again.
pub struct ThumbCache {
    cap_bytes: usize,
    inner: Mutex<Inner>,
}

impl ThumbCache {
    pub fn new(cap_bytes: usize) -> Self {
        Self { cap_bytes, inner: Mutex::new(Inner::default()) }
    }

    /// The thumbnail of `path` (from the cache when the file hasn't changed),
    /// made on the calling thread: call it from a blocking task.
    pub fn thumbnail(&self, path: &Path) -> Option<Arc<str>> {
        let meta = std::fs::metadata(path).ok()?;
        let modified_ns =
            meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
        let key = Key { path: path.to_path_buf(), modified_ns, len: meta.len() };
        {
            let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            g.tick += 1;
            let tick = g.tick;
            if let Some(e) = g.map.get_mut(&key) {
                e.used = tick;
                let url = e.url.clone();
                g.hits += 1;
                return url;
            }
            g.misses += 1;
        }
        // Made without the lock: a slow photo never holds the others up
        let url: Option<Arc<str>> = make(path).map(Arc::from);
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.tick += 1;
        let tick = g.tick;
        let size = url.as_ref().map_or(0, |u| u.len());
        if let Some(old) = g.map.insert(key, Entry { url: url.clone(), used: tick }) {
            g.bytes -= old.url.as_ref().map_or(0, |u| u.len());
        }
        g.bytes += size;
        while g.bytes > self.cap_bytes || g.map.len() > MAX_ENTRIES {
            let Some(oldest) = g.map.iter().min_by_key(|(_, e)| e.used).map(|(k, _)| k.clone()) else { break };
            if let Some(e) = g.map.remove(&oldest) {
                g.bytes -= e.url.as_ref().map_or(0, |u| u.len());
            }
        }
        url
    }

    pub fn stats(&self) -> CacheStats {
        let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        CacheStats { entries: g.map.len(), bytes: g.bytes, hits: g.hits, misses: g.misses }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A photo-like picture: smooth colour with a little texture, so that it
    /// compresses like a real one (a flat colour would be a few hundred bytes)
    fn photo(w: u32, h: u32, seed: u32) -> image::RgbImage {
        image::RgbImage::from_fn(w, h, |x, y| {
            let n = (x.wrapping_mul(73856093) ^ y.wrapping_mul(19349663) ^ seed.wrapping_mul(83492791)) % 29;
            image::Rgb([
                ((x * 255 / w) as u8).wrapping_add(n as u8),
                ((y * 255 / h) as u8).wrapping_add(seed as u8),
                (n * 8) as u8,
            ])
        })
    }

    fn write_jpeg(path: &Path, img: &image::RgbImage) {
        let mut out = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 85).encode_image(img).unwrap();
        std::fs::write(path, out).unwrap();
    }

    /// A wide JPEG, as a phone held upright saves it: the pixels landscape, an
    /// EXIF orientation of 6 ("turn 90° clockwise to show")
    pub(crate) fn upright_phone_photo(path: &Path) {
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 85).encode_image(&photo(80, 40, 1)).unwrap();
        let mut exif = b"Exif\0\0MM\0\x2a\0\0\0\x08".to_vec();
        exif.extend_from_slice(&[0, 1, 0x01, 0x12, 0, 3, 0, 0, 0, 1, 0, 6, 0, 0, 0, 0, 0, 0]);
        let mut app1 = vec![0xff, 0xe1];
        app1.extend_from_slice(&((exif.len() + 2) as u16).to_be_bytes());
        app1.extend_from_slice(&exif);
        let mut out = jpeg[..2].to_vec();
        out.extend_from_slice(&app1);
        out.extend_from_slice(&jpeg[2..]);
        std::fs::write(path, out).unwrap();
    }

    /// The thumbnail's bytes and size, read back from its `data:` URL
    fn decode(url: &str) -> (&'static str, image::DynamicImage, usize) {
        let (mime, b64) = if let Some(b) = url.strip_prefix("data:image/jpeg;base64,") {
            ("jpeg", b)
        } else {
            ("png", url.strip_prefix("data:image/png;base64,").expect("a JPEG or PNG data URL"))
        };
        let bytes = base64::engine::general_purpose::STANDARD.decode(b64).unwrap();
        let len = bytes.len();
        (mime, image::load_from_memory(&bytes).unwrap(), len)
    }

    #[test]
    fn photos_become_jpegs_and_pictures_with_see_through_parts_stay_png() {
        for name in ["a.jpg", "B.JPEG", "IMG_1.HEIC", "c.heif", "d.bmp"] {
            assert_eq!(format_for(name), Format::Jpeg, "{name}");
        }
        for name in ["a.png", "B.PNG", "c.gif", "d.webp", "e.avif", "f.tif", "g.tiff"] {
            assert_eq!(format_for(name), Format::Png, "{name}");
        }
    }

    #[test]
    fn a_big_photo_gets_a_small_jpeg_thumbnail() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Harbour at dusk.jpg");
        write_jpeg(&path, &photo(2000, 1000, 3));
        let (kind, img, len) = decode(&make(&path).expect("a thumbnail of a JPEG"));
        assert_eq!(kind, "jpeg");
        assert_eq!((img.width(), img.height()), (THUMB_PX, THUMB_PX / 2));
        assert!(len < 60 * 1024, "a thumbnail is small: {len} bytes");
    }

    #[test]
    fn a_png_keeps_its_see_through_parts() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Logo.png");
        image::RgbaImage::from_fn(600, 300, |x, _| image::Rgba([20, 90, 200, if x < 300 { 0 } else { 255 }]))
            .save(&path)
            .unwrap();
        let (kind, img, _) = decode(&make(&path).expect("a thumbnail of a PNG"));
        assert_eq!(kind, "png");
        assert_eq!(img.width().max(img.height()), THUMB_PX);
        let px = img.to_rgba8();
        assert_eq!(px.get_pixel(10, 10)[3], 0, "the left half is still see-through");
        assert_eq!(px.get_pixel(px.width() - 10, 10)[3], 255);
    }

    #[test]
    fn a_phone_photo_is_the_right_way_up() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("IMG_2041.jpg");
        upright_phone_photo(&path);
        let (_, img, _) = decode(&make(&path).expect("a thumbnail"));
        assert!(img.height() > img.width(), "turned upright: {}×{}", img.width(), img.height());
    }

    #[test]
    fn the_image_crates_own_decoders_make_the_same_thumbnail() {
        // On Windows and Linux this is the only path; on a Mac the tests run it too
        let dir = tempfile::tempdir().unwrap();
        let big = dir.path().join("big.jpg");
        write_jpeg(&big, &photo(1600, 1200, 5));
        let jpeg = render_with_image_crate(&big, Format::Jpeg, THUMB_PX, MAX_DECODE_BYTES).expect("a JPEG thumbnail");
        let img = image::load_from_memory(&jpeg).unwrap();
        assert_eq!((img.width(), img.height()), (THUMB_PX, THUMB_PX * 3 / 4));
        let phone = dir.path().join("phone.jpg");
        upright_phone_photo(&phone);
        let img = image::load_from_memory(
            &render_with_image_crate(&phone, Format::Jpeg, THUMB_PX, MAX_DECODE_BYTES).unwrap(),
        )
        .unwrap();
        assert!(img.height() > img.width());
        let png = dir.path().join("shot.png");
        image::RgbaImage::from_pixel(800, 400, image::Rgba([30, 60, 90, 255])).save(&png).unwrap();
        let img =
            image::load_from_memory(&render_with_image_crate(&png, Format::Png, THUMB_PX, MAX_DECODE_BYTES).unwrap())
                .unwrap();
        assert_eq!((img.width(), img.height()), (THUMB_PX, THUMB_PX / 2));
    }

    /// Mission 12, item 6: one picture alone stands up to 560 × 392 large
    #[test]
    fn the_one_large_picture_is_sharp_and_never_made_larger_than_it_is() {
        let dir = tempfile::tempdir().unwrap();
        let path = |name: &str| dir.path().join(name);
        write_jpeg(&path("large.jpg"), &photo(3200, 2000, 3));
        write_jpeg(&path("small.jpg"), &photo(300, 200, 3));
        upright_phone_photo(&path("phone.jpg"));
        std::fs::write(path("notes.txt"), "hello").unwrap();
        let sides = |name: &str| picture(&path(name)).map(|url| decode(&url).1).map(|i| (i.width(), i.height()));
        assert_eq!(sides("large.jpg"), Some((PICTURE_PX, PICTURE_PX * 5 / 8)));
        assert_eq!(sides("small.jpg"), Some((300, 200)), "it isn't blown up");
        assert_eq!(sides("phone.jpg"), Some((40, 80)), "the right way up");
        assert_eq!(sides("notes.txt"), None);
        // A screenshot of a whole page: its short side counts, not that its long one was made 1600
        write_jpeg(&path("page.jpg"), &photo(1200, 4200, 3));
        let (w, h) = sides("page.jpg").unwrap();
        assert!((1120..=1200).contains(&w) && h >= 784, "{w} x {h}: the original is large enough");
        write_jpeg(&path("wide.jpg"), &photo(3000, 500, 3));
        assert_eq!(sides("wide.jpg").map(|s| s.1), Some(500), "never larger than it is");
        for (format, name) in [(Format::Jpeg, "large.jpg"), (Format::Png, "phone.jpg")] {
            let bytes = render(&path(name), format, PICTURE_PX).unwrap();
            let read = image::load_from_memory(&bytes).unwrap();
            assert_eq!(super::sides(&bytes), Some((read.width(), read.height())), "{name} by its head");
        }
        assert_eq!(super::sides(b"nothing of the kind"), None);
        // (the same on Windows, where the `image` crate makes it)
        let jpeg = render_with_image_crate(&path("large.jpg"), Format::Jpeg, PICTURE_PX, MAX_DECODE_BYTES).unwrap();
        assert_eq!(image::load_from_memory(&jpeg).unwrap().width(), PICTURE_PX);
    }

    #[test]
    fn a_giant_picture_keeps_its_icon() {
        // Too many pixels to decode safely: decoding stops before it starts
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Panorama.png");
        image::RgbaImage::from_pixel(1000, 1000, image::Rgba([1, 2, 3, 255])).save(&path).unwrap();
        assert!(
            render_with_image_crate(&path, Format::Png, THUMB_PX, 1024 * 1024).is_none(),
            "4 MB of pixels over a 1 MB limit"
        );
        assert!(render_with_image_crate(&path, Format::Png, THUMB_PX, 8 * 1024 * 1024).is_some());
    }

    #[test]
    fn what_cant_be_shown_has_no_thumbnail() {
        let dir = tempfile::tempdir().unwrap();
        let text = dir.path().join("notes.txt");
        std::fs::write(&text, "hello").unwrap();
        assert!(make(&text).is_none(), "not an image");
        let fake = dir.path().join("holiday.jpg");
        std::fs::write(&fake, b"not a jpeg at all").unwrap();
        assert!(make(&fake).is_none(), "named like a photo, not one");
        assert!(make(&dir.path().join("missing.png")).is_none(), "gone");
        let folder = dir.path().join("Photos.jpg");
        std::fs::create_dir(&folder).unwrap();
        assert!(make(&folder).is_none(), "a folder named like a photo");
        // Over the size limit: not even read (a sparse file costs no disk)
        let huge = dir.path().join("Scan.tif");
        std::fs::File::create(&huge).unwrap().set_len(MAX_FILE_BYTES + 1).unwrap();
        assert!(make(&huge).is_none(), "too big to read for a thumbnail");
    }

    #[test]
    fn the_cache_serves_an_unchanged_file_again_and_makes_a_changed_one_again() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.jpg");
        write_jpeg(&path, &photo(400, 300, 1));
        let cache = ThumbCache::new(CACHE_BYTES);
        let first = cache.thumbnail(&path).expect("a thumbnail");
        let again = cache.thumbnail(&path).expect("the same, cached");
        assert!(Arc::ptr_eq(&first, &again), "the very same text, not made again");
        assert_eq!(cache.stats(), CacheStats { entries: 1, bytes: first.len(), hits: 1, misses: 1 });
        // The photo is edited: another size, so another thumbnail
        write_jpeg(&path, &photo(800, 300, 2));
        let changed = cache.thumbnail(&path).expect("a new thumbnail");
        assert_ne!(*first, *changed);
        assert_eq!(cache.stats().misses, 2);
    }

    #[test]
    fn the_cache_remembers_what_had_no_thumbnail_too() {
        let dir = tempfile::tempdir().unwrap();
        let fake = dir.path().join("broken.jpg");
        std::fs::write(&fake, b"not a jpeg").unwrap();
        let cache = ThumbCache::new(CACHE_BYTES);
        assert!(cache.thumbnail(&fake).is_none());
        assert!(cache.thumbnail(&fake).is_none());
        let st = cache.stats();
        assert_eq!((st.misses, st.hits, st.bytes), (1, 1, 0), "a bad file is tried once, and costs no memory");
    }

    #[test]
    fn the_cache_never_grows_past_its_size_and_drops_the_oldest_first() {
        let dir = tempfile::tempdir().unwrap();
        let paths: Vec<_> = (0..12)
            .map(|i| {
                let p = dir.path().join(format!("{i}.jpg"));
                write_jpeg(&p, &photo(300, 200, i));
                p
            })
            .collect();
        let one = make(&paths[0]).unwrap().len();
        // Room for about four
        let cache = ThumbCache::new(one * 4 + one / 2);
        for p in &paths {
            cache.thumbnail(p);
            assert!(cache.stats().bytes <= one * 4 + one / 2 + one, "stays near its size");
        }
        let st = cache.stats();
        assert!(st.entries >= 3 && st.entries <= 5, "about four kept: {}", st.entries);
        let misses = st.misses;
        cache.thumbnail(&paths[11]);
        assert_eq!(cache.stats().misses, misses, "the newest is still there");
        cache.thumbnail(&paths[0]);
        assert_eq!(cache.stats().misses, misses + 1, "the oldest was dropped");
    }

    /// The process's peak memory so far, in bytes
    #[cfg(unix)]
    fn peak_rss() -> u64 {
        // SAFETY: getrusage fills the struct we pass; a zeroed rusage is valid for it
        let mut usage: libc::rusage = unsafe { std::mem::zeroed() };
        let rc = unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut usage) };
        assert_eq!(rc, 0);
        // macOS counts bytes; Linux, kilobytes
        let n = u64::try_from(usage.ru_maxrss).unwrap_or(0);
        if cfg!(target_os = "macos") { n } else { n * 1024 }
    }

    /// Mission 10 §10: 500 photos in the grid: no stall, memory stays reasonable.
    /// The app asks for a few at a time; this does the same from three threads.
    #[test]
    fn five_hundred_photos_are_thumbnailed_within_bounded_time_and_memory() {
        let dir = tempfile::tempdir().unwrap();
        let paths: Vec<_> = (0..500u32)
            .map(|i| {
                let p = dir.path().join(format!("IMG_{i:04}.jpg"));
                // 12 megapixel phone photos would be too slow to make here: 3 MP, with the same work to do
                write_jpeg(&p, &photo(1024 + (i % 5) * 64, 768, i));
                p
            })
            .collect();
        let cache = Arc::new(ThumbCache::new(CACHE_BYTES));
        #[cfg(unix)]
        let before = peak_rss();
        let started = std::time::Instant::now();
        let next = std::sync::atomic::AtomicUsize::new(0);
        let total_len = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|s| {
            for _ in 0..3 {
                s.spawn(|| {
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(p) = paths.get(i) else { break };
                        let url = cache.thumbnail(p).unwrap_or_else(|| panic!("a thumbnail of {}", p.display()));
                        total_len.fetch_add(url.len(), std::sync::atomic::Ordering::Relaxed);
                    }
                });
            }
        });
        let took = started.elapsed();
        let st = cache.stats();
        let avg = total_len.load(std::sync::atomic::Ordering::Relaxed) / 500;
        eprintln!(
            "500 photos: {took:?} on 3 threads, {} entries, {} KB cached, {avg} bytes each",
            st.entries,
            st.bytes / 1024
        );
        assert_eq!(st.entries, 500);
        assert!(st.bytes <= CACHE_BYTES);
        assert!(avg < 40 * 1024, "each thumbnail is small: {avg} bytes");
        assert!(took < std::time::Duration::from_secs(120), "no stall: {took:?}");
        #[cfg(unix)]
        {
            let grew = peak_rss().saturating_sub(before);
            eprintln!("peak memory grew by {} MB", grew / (1024 * 1024));
            assert!(grew < 300 * 1024 * 1024, "memory stays reasonable: grew {} MB", grew / (1024 * 1024));
        }
        // Scrolling back is instant: every one comes from the cache
        let again = std::time::Instant::now();
        for p in &paths {
            assert!(cache.thumbnail(p).is_some());
        }
        assert_eq!(cache.stats().hits, 500);
        assert!(again.elapsed() < std::time::Duration::from_secs(2), "500 cached thumbnails: {:?}", again.elapsed());
    }
}
