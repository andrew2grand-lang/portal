//! A small preview of an image file, made by the system (the owner's Send
//! review: what's on the send list, at a glance).
//!
//! On macOS ImageIO reads every format the Mac can show (JPEG, PNG, HEIC from
//! an iPhone, TIFF, RAW, …), the right way up, without decoding the whole
//! image when it doesn't have to. Elsewhere the core decodes the common
//! formats itself, so this returns None.

use std::path::Path;

/// The image at `path` as a PNG at most `max_px` on its longest side, turned
/// the way the photo's orientation says. None if the system can't read it.
#[cfg(target_os = "macos")]
pub fn preview_png(path: &Path, max_px: u32) -> Option<Vec<u8>> {
    mac::preview(path, max_px, mac::Format::Png)
}

#[cfg(not(target_os = "macos"))]
pub fn preview_png(_path: &Path, _max_px: u32) -> Option<Vec<u8>> {
    None
}

/// The same for a picture in memory (what's on the clipboard).
#[cfg(target_os = "macos")]
pub fn preview_png_of(picture: &[u8], max_px: u32) -> Option<Vec<u8>> {
    mac::preview_of(mac::open_bytes(picture)?, max_px, mac::Format::Png)
}

/// The same as a JPEG at `quality` (0 to 100): a photo's thumbnail is a tenth of
/// the size it is as a PNG. For images without transparency only. None if the
/// system can't read it.
#[cfg(target_os = "macos")]
pub fn preview_jpeg(path: &Path, max_px: u32, quality: u8) -> Option<Vec<u8>> {
    mac::preview(path, max_px, mac::Format::Jpeg(quality))
}

#[cfg(not(target_os = "macos"))]
pub fn preview_jpeg(_path: &Path, _max_px: u32, _quality: u8) -> Option<Vec<u8>> {
    None
}

/// What the picture at `path` is, by its contents ("public.jpeg"). None if
/// the system can't read it as a picture.
#[cfg(target_os = "macos")]
pub fn kind(path: &Path) -> Option<String> {
    mac::kind(path)
}

#[cfg(target_os = "macos")]
mod mac {
    use std::ffi::{c_char, c_void};
    use std::os::unix::ffi::OsStrExt;
    use std::path::Path;

    type CFTypeRef = *const c_void;
    type CFIndex = isize;

    #[repr(C)]
    struct CFDictionaryKeyCallBacks {
        version: CFIndex,
        retain: *const c_void,
        release: *const c_void,
        copy_description: *const c_void,
        equal: *const c_void,
        hash: *const c_void,
    }
    #[repr(C)]
    struct CFDictionaryValueCallBacks {
        version: CFIndex,
        retain: *const c_void,
        release: *const c_void,
        copy_description: *const c_void,
        equal: *const c_void,
    }

    const K_CF_NUMBER_SINT32: CFIndex = 3;
    const K_CF_NUMBER_FLOAT32: CFIndex = 5;
    const K_CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        static kCFBooleanTrue: CFTypeRef;
        static kCFTypeDictionaryKeyCallBacks: CFDictionaryKeyCallBacks;
        static kCFTypeDictionaryValueCallBacks: CFDictionaryValueCallBacks;
        fn CFURLCreateFromFileSystemRepresentation(
            alloc: CFTypeRef,
            buffer: *const u8,
            len: CFIndex,
            is_dir: u8,
        ) -> CFTypeRef;
        fn CFNumberCreate(alloc: CFTypeRef, the_type: CFIndex, value: *const c_void) -> CFTypeRef;
        fn CFDictionaryCreate(
            alloc: CFTypeRef,
            keys: *const CFTypeRef,
            values: *const CFTypeRef,
            count: CFIndex,
            key_callbacks: *const CFDictionaryKeyCallBacks,
            value_callbacks: *const CFDictionaryValueCallBacks,
        ) -> CFTypeRef;
        fn CFDataCreate(alloc: CFTypeRef, bytes: *const u8, length: CFIndex) -> CFTypeRef;
        fn CFDataCreateMutable(alloc: CFTypeRef, capacity: CFIndex) -> CFTypeRef;
        fn CFDataGetLength(data: CFTypeRef) -> CFIndex;
        fn CFDataGetBytePtr(data: CFTypeRef) -> *const u8;
        fn CFStringCreateWithCString(alloc: CFTypeRef, s: *const c_char, encoding: u32) -> CFTypeRef;
        fn CFStringGetCString(s: CFTypeRef, buffer: *mut c_char, size: CFIndex, encoding: u32) -> u8;
        fn CFRelease(cf: CFTypeRef);
    }

    #[link(name = "ImageIO", kind = "framework")]
    unsafe extern "C" {
        static kCGImageSourceCreateThumbnailFromImageAlways: CFTypeRef;
        static kCGImageSourceCreateThumbnailWithTransform: CFTypeRef;
        static kCGImageSourceThumbnailMaxPixelSize: CFTypeRef;
        static kCGImageDestinationLossyCompressionQuality: CFTypeRef;
        fn CGImageSourceCreateWithURL(url: CFTypeRef, options: CFTypeRef) -> CFTypeRef;
        fn CGImageSourceCreateWithData(data: CFTypeRef, options: CFTypeRef) -> CFTypeRef;
        fn CGImageSourceGetCount(source: CFTypeRef) -> usize;
        fn CGImageSourceGetType(source: CFTypeRef) -> CFTypeRef;
        fn CGImageSourceCreateThumbnailAtIndex(source: CFTypeRef, index: usize, options: CFTypeRef) -> CFTypeRef;
        fn CGImageDestinationCreateWithData(
            data: CFTypeRef,
            kind: CFTypeRef,
            count: usize,
            options: CFTypeRef,
        ) -> CFTypeRef;
        fn CGImageDestinationAddImage(dest: CFTypeRef, image: CFTypeRef, properties: CFTypeRef);
        fn CGImageDestinationFinalize(dest: CFTypeRef) -> bool;
    }

    /// A Core Foundation object this code created (the Create rule): released once
    pub(super) struct Owned(CFTypeRef);
    impl Owned {
        fn new(cf: CFTypeRef) -> Option<Self> {
            (!cf.is_null()).then_some(Self(cf))
        }
    }
    impl Drop for Owned {
        fn drop(&mut self) {
            // SAFETY: a non-null object from a Create or Copy function, released once
            unsafe { CFRelease(self.0) }
        }
    }

    /// What the thumbnail is saved as
    #[derive(Clone, Copy)]
    pub(super) enum Format {
        Png,
        /// Quality 0 to 100
        Jpeg(u8),
    }

    /// The picture at `path`, not decoded yet. None if it isn't one.
    fn open(path: &Path) -> Option<Owned> {
        let bytes = path.as_os_str().as_bytes();
        // SAFETY: the bytes outlive the call, the allocator and the options may
        // be null, and the created objects are released by `Owned`.
        unsafe {
            let url = Owned::new(CFURLCreateFromFileSystemRepresentation(
                std::ptr::null(),
                bytes.as_ptr(),
                bytes.len() as CFIndex,
                0,
            ))?;
            Owned::new(CGImageSourceCreateWithURL(url.0, std::ptr::null())).filter(|s| CGImageSourceGetCount(s.0) > 0)
        }
    }

    /// …the one in these bytes, of which it keeps a copy.
    pub(super) fn open_bytes(bytes: &[u8]) -> Option<Owned> {
        // SAFETY: as in `open`; CFDataCreate copies the bytes, and the source keeps that copy.
        unsafe {
            let data =
                Owned::new(CFDataCreate(std::ptr::null(), bytes.as_ptr(), CFIndex::try_from(bytes.len()).ok()?))?;
            Owned::new(CGImageSourceCreateWithData(data.0, std::ptr::null())).filter(|s| CGImageSourceGetCount(s.0) > 0)
        }
    }

    pub(super) fn kind(path: &Path) -> Option<String> {
        let source = open(path)?;
        let mut name = [0u8; 128];
        // SAFETY: the type is the source's own (Get rule: not released here)
        // and is read before the source goes; the buffer is as long as said.
        let ok = unsafe {
            let kind = CGImageSourceGetType(source.0);
            !kind.is_null()
                && CFStringGetCString(kind, name.as_mut_ptr().cast(), name.len() as CFIndex, K_CF_STRING_ENCODING_UTF8)
                    != 0
        };
        ok.then(|| std::ffi::CStr::from_bytes_until_nul(&name).ok()?.to_str().ok().map(str::to_owned)).flatten()
    }

    pub(super) fn preview(path: &Path, max_px: u32, format: Format) -> Option<Vec<u8>> {
        preview_of(open(path)?, max_px, format)
    }

    pub(super) fn preview_of(source: Owned, max_px: u32, format: Format) -> Option<Vec<u8>> {
        let max = i32::try_from(max_px).ok()?;
        // SAFETY: every pointer passed is either null (the default allocator,
        // no options) or an object created above and still alive; the statics
        // are the frameworks' own constants. Created objects are released by
        // `Owned`; the PNG bytes are copied out before the data is released.
        unsafe {
            let size = Owned::new(CFNumberCreate(std::ptr::null(), K_CF_NUMBER_SINT32, (&max as *const i32).cast()))?;
            let keys = [
                kCGImageSourceCreateThumbnailFromImageAlways,
                kCGImageSourceCreateThumbnailWithTransform,
                kCGImageSourceThumbnailMaxPixelSize,
            ];
            let values = [kCFBooleanTrue, kCFBooleanTrue, size.0];
            let options = Owned::new(CFDictionaryCreate(
                std::ptr::null(),
                keys.as_ptr(),
                values.as_ptr(),
                keys.len() as CFIndex,
                &kCFTypeDictionaryKeyCallBacks,
                &kCFTypeDictionaryValueCallBacks,
            ))?;
            let image = Owned::new(CGImageSourceCreateThumbnailAtIndex(source.0, 0, options.0))?;
            let data = Owned::new(CFDataCreateMutable(std::ptr::null(), 0))?;
            let kind = Owned::new(CFStringCreateWithCString(
                std::ptr::null(),
                match format {
                    Format::Png => c"public.png",
                    Format::Jpeg(_) => c"public.jpeg",
                }
                .as_ptr(),
                K_CF_STRING_ENCODING_UTF8,
            ))?;
            let dest = Owned::new(CGImageDestinationCreateWithData(data.0, kind.0, 1, std::ptr::null()))?;
            // JPEG: the quality, as a 0 to 1 float, in the image's properties
            let properties = match format {
                Format::Png => None,
                Format::Jpeg(q) => {
                    let quality = f32::from(q.min(100)) / 100.0;
                    let value = Owned::new(CFNumberCreate(
                        std::ptr::null(),
                        K_CF_NUMBER_FLOAT32,
                        (&quality as *const f32).cast(),
                    ))?;
                    let key = [kCGImageDestinationLossyCompressionQuality];
                    let val = [value.0];
                    Some(Owned::new(CFDictionaryCreate(
                        std::ptr::null(),
                        key.as_ptr(),
                        val.as_ptr(),
                        1,
                        &kCFTypeDictionaryKeyCallBacks,
                        &kCFTypeDictionaryValueCallBacks,
                    ))?)
                }
            };
            CGImageDestinationAddImage(dest.0, image.0, properties.as_ref().map_or(std::ptr::null(), |p| p.0));
            if !CGImageDestinationFinalize(dest.0) {
                return None;
            }
            drop(dest);
            let len = usize::try_from(CFDataGetLength(data.0)).ok()?;
            let ptr = CFDataGetBytePtr(data.0);
            if ptr.is_null() || len == 0 {
                return None;
            }
            Some(std::slice::from_raw_parts(ptr, len).to_vec())
        }
    }
}
