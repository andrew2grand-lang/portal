//! NSPasteboard (the general pasteboard). Safe to use off the main thread.

use std::sync::{Mutex, Once};
use std::time::Instant;

use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::NSObject;
use objc2::{AnyThread, define_class, msg_send, sel};
use objc2_app_kit::{
    NSBitmapImageFileType, NSBitmapImageRep, NSPasteboard, NSPasteboardTypeHTML, NSPasteboardTypePNG,
    NSPasteboardTypeRTF, NSPasteboardTypeString, NSPasteboardTypeTIFF, NSRunningApplication, NSWorkspace,
    NSWorkspaceApplicationKey, NSWorkspaceDidActivateApplicationNotification,
};
use objc2_foundation::{NSData, NSDictionary, NSNotification, NSString, NSURL};

use super::fronts::Fronts;
use super::{Contents, MAC_OURS, MAC_PRIVATE_TYPES, MAC_SOURCE_TYPE, Read, browser};

const FILE_URL: &str = "public.file-url";

pub fn change_count() -> u64 {
    autoreleasepool(|_| NSPasteboard::generalPasteboard().changeCount() as u64)
}

/// `marked`: also what an app marked private.
pub fn read(marked: bool) -> Read {
    // The types are checked before the data is read: if the pasteboard
    // changed in between (a password manager copying, say), what was read
    // might belong to an item whose private mark wasn't seen. Read again.
    for _ in 0..3 {
        let before = NSPasteboard::generalPasteboard().changeCount();
        let read = read_from(&NSPasteboard::generalPasteboard(), marked);
        if NSPasteboard::generalPasteboard().changeCount() == before {
            return read;
        }
    }
    Read::Empty
}

fn types(pb: &NSPasteboard) -> Vec<String> {
    pb.types().map(|a| a.iter().map(|t| t.to_string()).collect()).unwrap_or_default()
}

pub fn is_marked() -> bool {
    autoreleasepool(|_| {
        types(&NSPasteboard::generalPasteboard()).iter().any(|t| MAC_PRIVATE_TYPES.contains(&t.as_str()))
    })
}

fn read_from(pb: &NSPasteboard, marked: bool) -> Read {
    autoreleasepool(|_| {
        let types = types(pb);
        if let Some(marker) = types.iter().find(|t| !marked && MAC_PRIVATE_TYPES.contains(&t.as_str())) {
            // The source's bundle id is metadata, never the content
            let source = pb.stringForType(&NSString::from_str(MAC_SOURCE_TYPE)).map(|s| s.to_string());
            return Read::Private { marker: marker.clone(), source };
        }
        if types.iter().any(|t| t == FILE_URL) {
            return Read::Files(file_paths(pb));
        }
        let ours = types.iter().any(|t| t == MAC_OURS);
        let data = |ty: &NSString| pb.dataForType(ty).map(|d| d.to_vec());
        // SAFETY (all four): the AppKit type constants are always valid NSStrings.
        let contents = unsafe {
            Contents {
                text: pb.stringForType(NSPasteboardTypeString).map(|s| s.to_string()),
                rtf: data(NSPasteboardTypeRTF),
                html: data(NSPasteboardTypeHTML).map(|b| String::from_utf8_lossy(&b).into_owned()),
                png: png_of(pb),
            }
        };
        let native = types.iter().any(|t| MAC_TEXT.contains(&t.as_str()));
        let beside = browser::Beside { page: page(pb), native };
        if contents.is_empty() { Read::Empty } else { Read::Contents { contents, ours, beside } }
    })
}

/// What a Mac's own text fields and documents put beside plain text, and
/// browsers don't.
const MAC_TEXT: &[&str] = &["public.utf16-external-plain-text", "public.rtf"];

pub fn picture() -> Option<Vec<u8>> {
    autoreleasepool(|_| png_of(&NSPasteboard::generalPasteboard()))
}

fn png_of(pb: &NSPasteboard) -> Option<Vec<u8>> {
    let data = |ty: &NSString| pb.dataForType(ty).map(|d| d.to_vec());
    // SAFETY: as in `read_from`.
    unsafe { data(NSPasteboardTypePNG).or_else(|| data(NSPasteboardTypeTIFF).and_then(|t| tiff_to_png(&t))) }
}

/// The kind of page a browser says the copy is from (`browser`).
fn page(pb: &NSPasteboard) -> Option<String> {
    browser::page_kind(&pb.stringForType(&NSString::from_str(browser::MAC_PAGE_TYPE))?.to_string())
}

/// (`fronts`)
static FRONTS: Mutex<Option<Fronts>> = Mutex::new(None);

define_class!(
    // SAFETY: NSObject asks nothing of what's made of it, and this one has nothing to drop.
    #[unsafe(super(NSObject))]
    #[name = "IthmoFrontApp"]
    struct FrontApp;

    impl FrontApp {
        /// NSWorkspace: this app is in front now. (On the main thread, as the app's run loop comes round)
        #[unsafe(method(activated:))]
        fn activated(&self, note: &NSNotification) {
            // SAFETY: a constant string of the system's.
            let key = unsafe { NSWorkspaceApplicationKey };
            let app = note.userInfo().and_then(|info| info.objectForKey(key));
            let app = app.and_then(|app| app.downcast::<NSRunningApplication>().ok());
            let id = app.and_then(|app| app.bundleIdentifier()).map(|id| id.to_string());
            came(id);
        }
    }
);

fn came(app: Option<String>) {
    let mut fronts = FRONTS.lock().unwrap_or_else(|e| e.into_inner());
    fronts.get_or_insert_default().came(app, Instant::now());
}

/// Listens from the first call on, for as long as the app runs.
pub fn fronts_since(then: Instant) -> Vec<String> {
    static LISTENS: Once = Once::new();
    LISTENS.call_once(|| {
        came(source_app());
        autoreleasepool(|_| {
            // SAFETY: `init` is NSObject's own; the method takes one notification; and the observer
            // is never let go, which the center doesn't do for anybody.
            unsafe {
                let listener: Retained<FrontApp> = msg_send![super(FrontApp::alloc().set_ivars(())), init];
                NSWorkspace::sharedWorkspace().notificationCenter().addObserver_selector_name_object(
                    &listener,
                    sel!(activated:),
                    Some(NSWorkspaceDidActivateApplicationNotification),
                    None,
                );
                std::mem::forget(listener);
            }
        });
    });
    FRONTS.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|fronts| fronts.since(then)).unwrap_or_default()
}

/// The frontmost app's bundle id.
pub fn source_app() -> Option<String> {
    autoreleasepool(|_| {
        let app = NSWorkspace::sharedWorkspace().frontmostApplication()?;
        app.bundleIdentifier().map(|s| s.to_string())
    })
}

/// The app with this id, by the name the Dock has for it; else the frontmost one.
pub fn app_called(id: Option<&str>) -> Option<String> {
    autoreleasepool(|_| {
        let running = id.and_then(|id| {
            NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(id)).firstObject()
        });
        let app = match (running, id) {
            (Some(app), _) => app,
            (None, None) => NSWorkspace::sharedWorkspace().frontmostApplication()?,
            // (it isn't open any more: whoever is in front now didn't copy it)
            (None, Some(_)) => return None,
        };
        app.localizedName().map(|s| s.to_string())
    })
}

/// Every pasteboard type, never the data; the source app if it says.
pub fn formats() -> super::Formats {
    autoreleasepool(|_| {
        let pb = NSPasteboard::generalPasteboard();
        let names = pb.types().map(|a| a.iter().map(|t| t.to_string()).collect()).unwrap_or_default();
        let source = pb.stringForType(&NSString::from_str(MAC_SOURCE_TYPE)).map(|s| s.to_string());
        super::Formats { names, source, page: page(&pb), ..Default::default() }
    })
}

pub fn write(c: &Contents, private: bool) -> std::io::Result<u64> {
    autoreleasepool(|_| {
        let pb = NSPasteboard::generalPasteboard();
        pb.clearContents();
        let mut ok = true;
        // SAFETY: as above.
        unsafe {
            if let Some(text) = &c.text {
                ok &= pb.setString_forType(&NSString::from_str(text), NSPasteboardTypeString);
            }
            if let Some(rtf) = &c.rtf {
                ok &= pb.setData_forType(Some(&NSData::with_bytes(rtf)), NSPasteboardTypeRTF);
            }
            if let Some(html) = &c.html {
                ok &= pb.setData_forType(Some(&NSData::with_bytes(html.as_bytes())), NSPasteboardTypeHTML);
            }
            if let Some(png) = &c.png {
                ok &= pb.setData_forType(Some(&NSData::with_bytes(png)), NSPasteboardTypePNG);
                // Some apps only take TIFF.
                if let Some(tiff) = png_to_tiff(png) {
                    pb.setData_forType(Some(&NSData::with_bytes(&tiff)), NSPasteboardTypeTIFF);
                }
            }
        }
        pb.setData_forType(Some(&NSData::new()), &NSString::from_str(MAC_OURS));
        if private {
            for ty in ["org.nspasteboard.ConcealedType", "org.nspasteboard.TransientType"] {
                ok &= pb.setData_forType(Some(&NSData::new()), &NSString::from_str(ty));
            }
        }
        if ok { Ok(pb.changeCount() as u64) } else { Err(std::io::Error::other("the pasteboard refused the data")) }
    })
}

/// Puts files on the pasteboard as file URLs, marked as ours, so they paste
/// into Finder and apps (Mission 08 §6.1).
pub fn write_files(paths: &[std::path::PathBuf], picture: Option<&super::Picture>) -> std::io::Result<u64> {
    put_files(&NSPasteboard::generalPasteboard(), paths, picture)
}

fn put_files(
    pb: &NSPasteboard,
    paths: &[std::path::PathBuf],
    picture: Option<&super::Picture>,
) -> std::io::Result<u64> {
    use objc2::runtime::ProtocolObject;
    use objc2_app_kit::NSPasteboardWriting;
    use objc2_foundation::NSArray;
    autoreleasepool(|_| {
        pb.clearContents();
        let urls: Vec<objc2::rc::Retained<NSURL>> =
            paths.iter().map(|p| NSURL::fileURLWithPath(&NSString::from_str(&p.display().to_string()))).collect();
        let objects: Vec<&ProtocolObject<dyn NSPasteboardWriting>> =
            urls.iter().map(|u| ProtocolObject::from_ref(&**u)).collect();
        if !pb.writeObjects(&NSArray::from_slice(&objects)) {
            return Err(std::io::Error::other("the pasteboard refused the files"));
        }
        // Beside the file, for apps that take no files (Mission 11 §4.2). The
        // file's own bytes are enough: asked for a TIFF, macOS makes one then
        // (measured: a 12 MP photo as a PNG would take over a second here).
        for (kind, data) in picture.iter().flat_map(|p| &p.formats) {
            pb.setData_forType(Some(&NSData::with_bytes(data)), &NSString::from_str(kind));
        }
        pb.setData_forType(Some(&NSData::new()), &NSString::from_str(MAC_OURS));
        Ok(pb.changeCount() as u64)
    })
}

/// Every item's file URL as a path (Finder puts file reference URLs, which
/// NSURL resolves).
fn file_paths(pb: &NSPasteboard) -> Vec<std::path::PathBuf> {
    let Some(items) = pb.pasteboardItems() else { return Vec::new() };
    let file_url = NSString::from_str(FILE_URL);
    items
        .iter()
        .filter_map(|item| {
            let s = item.stringForType(&file_url)?;
            let url = NSURL::URLWithString(&s)?;
            let url = url.filePathURL().unwrap_or(url);
            url.path().map(|p| std::path::PathBuf::from(p.to_string()))
        })
        .collect()
}

fn tiff_to_png(tiff: &[u8]) -> Option<Vec<u8>> {
    let rep = NSBitmapImageRep::imageRepWithData(&NSData::with_bytes(tiff))?;
    // SAFETY: an empty properties dictionary is valid for PNG.
    let png = unsafe { rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()) }?;
    Some(png.to_vec())
}

fn png_to_tiff(png: &[u8]) -> Option<Vec<u8>> {
    let rep = NSBitmapImageRep::imageRepWithData(&NSData::with_bytes(png))?;
    Some(rep.TIFFRepresentation()?.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tiff_image_comes_out_as_the_same_png_pixels() {
        let rgba: Vec<u8> = (0..4 * 3 * 4).map(|i| (i * 7) as u8).collect();
        let png = super::super::convert::png_from_rgba(
            4,
            3,
            &rgba.iter().enumerate().map(|(i, v)| if i % 4 == 3 { 255 } else { *v }).collect::<Vec<_>>(),
        )
        .unwrap();
        let back = tiff_to_png(&png_to_tiff(&png).unwrap()).unwrap();
        assert_eq!(super::super::convert::png_size(&back), Some((4, 3)));
        assert_eq!(super::super::convert::rgba_of(&back), super::super::convert::rgba_of(&png));
    }

    /// A pasteboard of the test's own, not the one people copy and paste with.
    struct Own(objc2::rc::Retained<NSPasteboard>);
    impl Own {
        fn new() -> Own {
            Own(NSPasteboard::pasteboardWithUniqueName())
        }
        fn data(&self, kind: &NSString) -> Option<Vec<u8>> {
            self.0.dataForType(kind).map(|d| d.to_vec())
        }
    }
    impl Drop for Own {
        fn drop(&mut self) {
            // SAFETY: it's ours, and nothing uses it after this
            let () = unsafe { objc2::msg_send![&*self.0, releaseGlobally] };
        }
    }

    /// Mission 11 §4.2: one picture pastes into a folder as the file, and into
    /// a chat or a document as the picture.
    #[test]
    fn a_picture_goes_on_it_beside_its_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Café 🎈 (2).png");
        let rgba: Vec<u8> = (0..30 * 20 * 4).map(|i| if i % 4 == 3 { 255 } else { (i % 251) as u8 }).collect();
        let png = super::super::convert::png_from_rgba(30, 20, &rgba).unwrap();
        std::fs::write(&path, &png).unwrap();
        assert_eq!(crate::image::kind(&path).as_deref(), Some("public.png"));

        let own = Own::new();
        let picture = super::super::Picture { formats: vec![("public.png".into(), png.clone())] };
        put_files(&own.0, std::slice::from_ref(&path), Some(&picture)).unwrap();

        let Read::Files(back) = read_from(&own.0, false) else { panic!("read back, it's files") };
        assert_eq!(back.len(), 1);
        assert_eq!(back[0].canonicalize().unwrap(), path.canonicalize().unwrap());
        // SAFETY: the AppKit type constants are always valid NSStrings.
        let (as_png, as_tiff) = unsafe { (own.data(NSPasteboardTypePNG), own.data(NSPasteboardTypeTIFF)) };
        assert_eq!(as_png, Some(png));
        let tiff = tiff_to_png(&as_tiff.expect("made by the system when it's asked for")).unwrap();
        assert_eq!(super::super::convert::png_size(&tiff), Some((30, 20)));
        assert_eq!(own.0.pasteboardItems().unwrap().len(), 1, "one thing, twice: not two");
    }

    /// The system reads the picture's own bytes, whatever it's saved as.
    #[test]
    fn a_picture_of_any_kind_is_there_for_who_asks() {
        let dir = tempfile::tempdir().unwrap();
        let webp: &[u8] = b"RIFF\x22\x00\x00\x00WEBPVP8 \x16\x00\x00\x000\x01\x00\x9d\x01*\x01\x00\x01\x00\x0e\xc0\xfe%\xa4\x00\x03p\x00\x00\x00\x00";
        let gif: &[u8] = b"GIF89a\x01\x00\x01\x00\x80\x00\x00\x00\x00\x00\xff\xff\xff!\xf9\x04\x01\x00\x00\x00\x00,\x00\x00\x00\x00\x01\x00\x01\x00\x00\x02\x01D\x00;";
        for (name, bytes, is) in [("a.webp", webp, "org.webmproject.webp"), ("a.gif", gif, "com.compuserve.gif")] {
            let path = dir.path().join(name);
            std::fs::write(&path, bytes).unwrap();
            assert_eq!(crate::image::kind(&path).as_deref(), Some(is));
            let own = Own::new();
            let picture = super::super::Picture { formats: vec![(is.into(), bytes.to_vec())] };
            put_files(&own.0, &[path], Some(&picture)).unwrap();
            // SAFETY: as above.
            let tiff = unsafe { own.data(NSPasteboardTypeTIFF) }.unwrap_or_else(|| panic!("{name}: no TIFF"));
            assert_eq!(super::super::convert::png_size(&tiff_to_png(&tiff).unwrap()), Some((1, 1)), "{name}");
        }
    }

    /// Mission 12, item 24: what the Mac's log has of Chrome, on a pasteboard of the test's own.
    /// What says where a copy was made is read with it, and says it by the kind of page only.
    #[test]
    fn a_password_from_a_browser_is_told_by_what_is_beside_it() {
        const TEXT: &str = "public.utf8-plain-text";
        let own = Own::new();
        let read = |beside: &[(&str, &str)]| {
            own.0.clearContents();
            for (kind, words) in [&[(TEXT, "hunter22")], beside].concat() {
                own.0.setString_forType(&NSString::from_str(words), &NSString::from_str(kind));
            }
            let Read::Contents { contents, beside, .. } = read_from(&own.0, false) else { panic!("words") };
            let held = |app: &str| {
                let (made, picture) = (browser::Made::Near(Some(app)), contents.only_a_picture());
                browser::held_back(made, &beside, contents.text.as_deref(), picture).is_some()
            };
            (beside.page.clone(), held("com.google.Chrome"), held("com.apple.TextEdit"))
        };
        let page = |kind: &str| Some(kind.to_owned());
        assert_eq!(read(&[]), (None, true, false), "from Chrome's own window: five went across");
        let address = |of| [("org.chromium.source-url", of)];
        assert_eq!(read(&address("edge://settings/autofill/passwords")), (page("edge:"), true, true));
        assert_eq!(read(&address("https://example.com/orders?id=42")), (page("https:"), false, false));
        // TextEdit's own, a moment before somebody is in Chrome
        assert_eq!(read(&[("public.utf16-external-plain-text", "hunter22")]), (None, false, false));
    }

    #[test]
    fn several_files_are_as_many_items_and_no_picture() {
        let dir = tempfile::tempdir().unwrap();
        let paths = ["a.txt", "b c.txt", "Trip"].map(|n| dir.path().join(n)).to_vec();
        std::fs::write(&paths[0], "a").unwrap();
        std::fs::write(&paths[1], "b").unwrap();
        std::fs::create_dir(&paths[2]).unwrap();
        let own = Own::new();
        put_files(&own.0, &paths, None).unwrap();
        assert_eq!(read_from(&own.0, false), Read::Files(paths));
        assert_eq!(own.0.pasteboardItems().unwrap().len(), 3);
        // SAFETY: as above.
        assert_eq!(unsafe { own.data(NSPasteboardTypeTIFF) }, None);
    }

    /// Mission 08 §1.1: a private marker on any item of the copy, not only
    /// the first, makes the whole copy private. Uses the real pasteboard:
    /// `cargo test -p portal-sys -- --ignored a_marker_on_any_item`.
    #[test]
    #[ignore = "uses the real clipboard"]
    fn a_marker_on_any_item_makes_the_copy_private() {
        use objc2::runtime::ProtocolObject;
        use objc2_app_kit::{NSPasteboardItem, NSPasteboardWriting};
        use objc2_foundation::NSArray;
        let saved = autoreleasepool(|_| unsafe {
            NSPasteboard::generalPasteboard().stringForType(NSPasteboardTypeString).map(|s| s.to_string())
        });
        autoreleasepool(|_| unsafe {
            let pb = NSPasteboard::generalPasteboard();
            pb.clearContents();
            let first = NSPasteboardItem::new();
            first.setString_forType(&NSString::from_str("user name"), NSPasteboardTypeString);
            let second = NSPasteboardItem::new();
            second.setString_forType(&NSString::from_str("hunter2"), NSPasteboardTypeString);
            second.setData_forType(&NSData::new(), &NSString::from_str("org.nspasteboard.ConcealedType"));
            let items: [&ProtocolObject<dyn NSPasteboardWriting>; 2] =
                [ProtocolObject::from_ref(&*first), ProtocolObject::from_ref(&*second)];
            assert!(pb.writeObjects(&NSArray::from_slice(&items)));
        });
        let read = super::super::read();
        autoreleasepool(|_| unsafe {
            let pb = NSPasteboard::generalPasteboard();
            pb.clearContents();
            if let Some(text) = saved {
                pb.setString_forType(&NSString::from_str(&text), NSPasteboardTypeString);
            }
        });
        assert!(matches!(read, Read::Private { .. }), "{read:?}");
    }

    /// Uses the real pasteboard: `cargo test -p portal-sys -- --ignored real_pasteboard`.
    /// Puts back the text that was there.
    #[test]
    #[ignore = "uses the real clipboard"]
    fn real_pasteboard() {
        let saved = autoreleasepool(|_| unsafe {
            NSPasteboard::generalPasteboard().stringForType(NSPasteboardTypeString).map(|s| s.to_string())
        });

        // What we write comes back, marked as ours.
        let png = super::super::convert::png_from_rgba(1, 1, &[1, 2, 3, 255]).unwrap();
        let c = Contents {
            text: Some("meeting notes".into()),
            rtf: Some(b"{\\rtf1 meeting notes}".to_vec()),
            html: Some("<b>meeting</b> notes".into()),
            png: Some(png),
        };
        let count = super::super::write(&c).unwrap();
        assert_eq!(change_count(), count);
        match super::super::read() {
            Read::Contents { contents, ours, .. } => {
                assert!(ours);
                assert_eq!(contents.text.as_deref(), Some("meeting notes"));
                assert_eq!(contents.html.as_deref(), Some("<b>meeting</b> notes"));
                assert!(contents.rtf.is_some() && contents.png.is_some());
            }
            other => panic!("{other:?}"),
        }

        // Review 04 (privacy): text sent as private is marked as password
        // managers mark theirs, so clipboard managers (and Ithmo) leave it
        super::super::write_private(&Contents { text: Some("hunter2".into()), ..Default::default() }).unwrap();
        let names = super::super::formats().names;
        for ty in ["org.nspasteboard.ConcealedType", "org.nspasteboard.TransientType"] {
            assert!(names.iter().any(|n| n == ty), "{ty} in {names:?}");
        }
        assert!(matches!(super::super::read(), Read::Private { .. }) && super::super::is_marked());

        // A password manager's copy is never read.
        autoreleasepool(|_| unsafe {
            let pb = NSPasteboard::generalPasteboard();
            pb.clearContents();
            pb.setString_forType(&NSString::from_str("hunter2"), NSPasteboardTypeString);
            pb.setData_forType(Some(&NSData::new()), &NSString::from_str("org.nspasteboard.ConcealedType"));
            pb.setString_forType(
                &NSString::from_str("com.agilebits.onepassword7"),
                &NSString::from_str(MAC_SOURCE_TYPE),
            );
        });
        assert_eq!(
            super::super::read(),
            Read::Private {
                marker: "org.nspasteboard.ConcealedType".into(),
                source: Some("com.agilebits.onepassword7".into())
            }
        );

        // Files copied in Finder come back as their paths
        let dir = std::env::temp_dir().join("ithmo pasteboard test");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("Résumé Q3.pdf");
        std::fs::write(&file, b"x").unwrap();
        autoreleasepool(|_| {
            let pb = NSPasteboard::generalPasteboard();
            pb.clearContents();
            let url = NSURL::fileURLWithPath(&NSString::from_str(&file.display().to_string()));
            pb.setString_forType(&url.absoluteString().unwrap(), &NSString::from_str(FILE_URL));
        });
        // (The path may come back decomposed, as APFS keeps names: the same file.)
        let Read::Files(paths) = super::super::read() else { panic!("files") };
        use std::os::unix::fs::MetadataExt;
        assert_eq!(paths.len(), 1);
        assert_eq!(std::fs::metadata(&paths[0]).unwrap().ino(), std::fs::metadata(&file).unwrap().ino());
        let _ = std::fs::remove_dir_all(&dir);

        // Someone else's copy isn't ours.
        autoreleasepool(|_| unsafe {
            let pb = NSPasteboard::generalPasteboard();
            pb.clearContents();
            pb.setString_forType(&NSString::from_str("from another app"), NSPasteboardTypeString);
        });
        assert!(matches!(super::super::read(), Read::Contents { ours: false, .. }));

        autoreleasepool(|_| unsafe {
            let pb = NSPasteboard::generalPasteboard();
            pb.clearContents();
            if let Some(text) = saved {
                pb.setString_forType(&NSString::from_str(&text), NSPasteboardTypeString);
            }
        });
    }
}
