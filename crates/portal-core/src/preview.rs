//! Small previews of images on the send list (the owner's Send review): a
//! person sees what they're about to send. This computer's own files, shown in
//! its own window: nothing here leaves it.
//!
//! macOS: ImageIO (`portal_sys::image`), which reads everything the Mac can
//! show, HEIC included. Elsewhere: the `image` crate's JPEG, PNG, GIF, WebP and
//! BMP decoders, turned by the photo's EXIF orientation.

use std::path::Path;

use base64::Engine;

/// The longest side of a preview: the send list's tile is 36 px, so this is
/// sharp on a 2× screen with room to crop a wide photo to a square.
pub const PREVIEW_PX: u32 = 160;

/// Bigger files keep their icon: a preview isn't worth reading them
const MAX_BYTES: u64 = 100 * 1024 * 1024;

/// What's worth asking for a preview, by name
const IMAGE_EXTS: [&str; 11] = ["jpg", "jpeg", "png", "gif", "webp", "bmp", "heic", "heif", "tif", "tiff", "avif"];

/// Whether a file's name says it's an image worth previewing
pub fn is_image_name(name: &str) -> bool {
    match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => IMAGE_EXTS.iter().any(|e| e.eq_ignore_ascii_case(ext)),
        _ => false,
    }
}

/// A preview of the image file at `path`, at most [`PREVIEW_PX`] on its
/// longest side and the right way up, as a `data:image/png;base64,…` URL.
/// None for anything that isn't an image this computer can read, or is too big.
pub fn image_preview(path: &Path) -> Option<String> {
    let name = path.file_name()?.to_string_lossy();
    if !is_image_name(&name) {
        return None;
    }
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_BYTES || portal_sys::fs::only_in_cloud(path) {
        return None;
    }
    let png = render(path)?;
    Some(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png)))
}

/// How many pixels the longer side of this picture has, as far as it matters (`transfer::cover`): None if this
/// computer can't tell.
pub fn longer_side(path: &Path) -> Option<u32> {
    if portal_sys::fs::only_in_cloud(path) {
        return None;
    }
    #[cfg(target_os = "macos")]
    {
        // (ImageIO makes it smaller, never larger: what comes back is the size of a small one)
        let png = portal_sys::image::preview_png(path, crate::transfer::cover::LEAST_PX)?;
        let side = |at: usize| Some(u32::from_be_bytes(png.get(at..at + 4)?.try_into().ok()?));
        Some(side(16)?.max(side(20)?))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let reader = image::ImageReader::open(path).ok()?.with_guessed_format().ok()?;
        reader.into_dimensions().ok().map(|(w, h)| w.max(h))
    }
}

#[cfg(target_os = "macos")]
fn render(path: &Path) -> Option<Vec<u8>> {
    portal_sys::image::preview_png(path, PREVIEW_PX)
}

#[cfg(not(target_os = "macos"))]
fn render(path: &Path) -> Option<Vec<u8>> {
    use image::ImageDecoder;
    let reader = image::ImageReader::open(path).ok()?.with_guessed_format().ok()?;
    let mut decoder = reader.into_decoder().ok()?;
    let orientation = decoder.orientation().ok();
    let mut img = image::DynamicImage::from_decoder(decoder).ok()?;
    if let Some(o) = orientation {
        img.apply_orientation(o);
    }
    // Smaller than a preview already: as it is (ImageIO doesn't enlarge either)
    let small =
        if img.width().max(img.height()) > PREVIEW_PX { img.thumbnail(PREVIEW_PX, PREVIEW_PX) } else { img }.to_rgba8();
    let mut png = Vec::new();
    small.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).ok()?;
    Some(png)
}
