//! Previews on the send list (the owner's Send review): an image file shows a
//! small picture of itself, the right way up; anything else keeps its icon.
//! On macOS ImageIO makes them, elsewhere the core's own decoders: the same
//! tests on every system.

use std::path::Path;

use base64::Engine;
use portal_core::preview::{PREVIEW_PX, image_preview, is_image_name};

/// The preview's width and height, read back from its `data:` URL
fn size_of(url: &str) -> (u32, u32) {
    let b64 = url.strip_prefix("data:image/png;base64,").expect("a PNG data URL");
    let png = base64::engine::general_purpose::STANDARD.decode(b64).unwrap();
    let reader = png::Decoder::new(std::io::Cursor::new(png)).read_info().unwrap();
    let info = reader.info();
    (info.width, info.height)
}

/// A wide JPEG, as a phone held upright saves it: the pixels landscape, an
/// EXIF orientation of 6 ("turn 90° clockwise to show")
fn upright_phone_photo(path: &Path) {
    let img = image::RgbImage::from_fn(80, 40, |x, _| image::Rgb([(x * 3) as u8, 120, 200]));
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 85).encode_image(&img).unwrap();
    // APP1 Exif, big-endian TIFF, one IFD entry: Orientation (0x0112) = 6
    let mut exif = b"Exif\0\0MM\0\x2a\0\0\0\x08".to_vec();
    exif.extend_from_slice(&[0, 1, 0x01, 0x12, 0, 3, 0, 0, 0, 1, 0, 6, 0, 0, 0, 0, 0, 0]);
    let mut app1 = vec![0xff, 0xe1];
    app1.extend_from_slice(&((exif.len() + 2) as u16).to_be_bytes());
    app1.extend_from_slice(&exif);
    let mut out = jpeg[..2].to_vec(); // SOI
    out.extend_from_slice(&app1);
    out.extend_from_slice(&jpeg[2..]);
    std::fs::write(path, out).unwrap();
}

#[test]
fn a_phone_photo_previews_the_right_way_up() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("IMG_2041.jpg");
    upright_phone_photo(&path);
    let url = image_preview(&path).expect("a preview of a JPEG");
    let (w, h) = size_of(&url);
    assert!(h > w, "turned upright: {w}×{h}");
}

#[test]
fn a_big_image_previews_small() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Screenshot.png");
    image::RgbaImage::from_pixel(1200, 600, image::Rgba([30, 60, 90, 255])).save(&path).unwrap();
    let (w, h) = size_of(&image_preview(&path).expect("a preview of a PNG"));
    assert_eq!(w.max(h), PREVIEW_PX);
    assert_eq!((w, h), (PREVIEW_PX, PREVIEW_PX / 2));
}

#[test]
fn what_isnt_an_image_has_no_preview() {
    let dir = tempfile::tempdir().unwrap();
    let text = dir.path().join("notes.txt");
    std::fs::write(&text, "hello").unwrap();
    assert!(image_preview(&text).is_none());
    // Named like a photo, but not one
    let fake = dir.path().join("holiday.jpg");
    std::fs::write(&fake, b"not a jpeg at all").unwrap();
    assert!(image_preview(&fake).is_none());
    // Gone
    assert!(image_preview(&dir.path().join("missing.png")).is_none());
}

#[test]
fn a_name_says_whether_to_ask() {
    for yes in ["a.jpg", "B.JPEG", "c.png", "IMG_1.HEIC", "d.webp", "e.gif", "f.tiff"] {
        assert!(is_image_name(yes), "{yes}");
    }
    for no in ["a.pdf", "b.docx", "photos", "jpg", ".png.txt"] {
        assert!(!is_image_name(no), "{no}");
    }
}
