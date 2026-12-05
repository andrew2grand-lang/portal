//! macOS glue: app activation (a notification was clicked), the early Local
//! Network privacy prompt, and the "Send with Ithmo" service.

use std::ptr::NonNull;

use block2::RcBlock;
use objc2_app_kit::NSApplicationDidBecomeActiveNotification;
use objc2_foundation::{NSNotification, NSNotificationCenter, NSOperationQueue};

/// Calls `f` on the main thread whenever the app becomes active.
pub fn on_activate(f: impl Fn() + 'static) {
    let block = RcBlock::new(move |_note: NonNull<NSNotification>| f());
    let center = NSNotificationCenter::defaultCenter();
    // SAFETY: the name is a valid AppKit notification name; the block is only
    // called on the main queue, which is where Tauri's UI work must happen.
    let observer = unsafe {
        center.addObserverForName_object_queue_usingBlock(
            Some(NSApplicationDidBecomeActiveNotification),
            None,
            Some(&NSOperationQueue::mainQueue()),
            &block,
        )
    };
    // Observe for the app's whole life.
    std::mem::forget(observer);
}

// ---- "Send with Ithmo" in Finder (Mission 07 §4.4.3) -----------------------

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{AnyThread, ClassType, MainThreadMarker, define_class, msg_send};
use objc2_app_kit::{NSApplication, NSPasteboard, NSUpdateDynamicServices};
use objc2_foundation::{NSArray, NSString, NSURL};

thread_local! {
    /// The app the service hands paths to (set once, on the main thread).
    static APP: std::cell::RefCell<Option<tauri::AppHandle>> = const { std::cell::RefCell::new(None) };
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements; no Drop.
    #[unsafe(super(NSObject))]
    #[name = "IthmoServices"]
    struct Services;

    impl Services {
        /// `NSMessage` `sendWithIthmo` in Info.plist's `NSServices`: Finder
        /// puts the selected files' URLs on the pasteboard.
        #[unsafe(method(sendWithIthmo:userData:error:))]
        fn send_with_ithmo(&self, pboard: &NSPasteboard, _data: Option<&NSString>, _error: *mut *mut NSString) {
            let paths = file_paths(pboard);
            APP.with(|app| {
                if let Some(app) = app.borrow().as_ref() {
                    crate::send_with::add(app, paths);
                }
            });
        }
    }
);

/// The file URLs on a pasteboard, as paths.
fn file_paths(pboard: &NSPasteboard) -> Vec<std::path::PathBuf> {
    let classes = NSArray::from_slice(&[NSURL::class()]);
    // SAFETY: the classes array holds NSURL's class; no options.
    let objects = unsafe { pboard.readObjectsForClasses_options(&classes, None) };
    let Some(objects) = objects else { return Vec::new() };
    objects
        .iter()
        .filter_map(|o| o.downcast::<NSURL>().ok())
        .filter(|u| u.isFileURL())
        .filter_map(|u| u.path().map(|p| std::path::PathBuf::from(p.to_string())))
        .collect()
}

/// Makes this app the provider of its Info.plist service and tells macOS to
/// read the services list again, so the menu item shows without a logout.
pub fn register_services(app: &tauri::AppHandle) {
    let Some(mtm) = MainThreadMarker::new() else { return };
    APP.with(|a| *a.borrow_mut() = Some(app.clone()));
    // SAFETY: plain init of our NSObject subclass.
    let provider: Retained<Services> = unsafe { msg_send![Services::alloc(), init] };
    let nsapp = NSApplication::sharedApplication(mtm);
    // SAFETY: the provider implements the method the plist names; it lives
    // for the app's whole life (leaked below, as AppKit keeps only a weak use).
    unsafe { nsapp.setServicesProvider(Some(&*(Retained::as_ptr(&provider) as *const AnyObject))) };
    std::mem::forget(provider);
    NSUpdateDynamicServices();
}

// ---- Files dropped on the menu-bar icon (Mission 07 §4.4.4, a should-have) --

use objc2::Message;
use objc2::runtime::{AnyClass, Bool, ClassBuilder, Sel};
use objc2::sel;
use objc2_app_kit::{NSPasteboardTypeFileURL, NSView};
use objc2_foundation::NSObjectProtocol;

/// What a drop on the menu-bar icon may do: copy (the files stay put).
const DRAG_COPY: usize = 1;

extern "C-unwind" fn tray_drag_entered(_this: &AnyObject, _cmd: Sel, _info: &AnyObject) -> usize {
    DRAG_COPY
}

extern "C-unwind" fn tray_drag_prepare(_this: &AnyObject, _cmd: Sel, _info: &AnyObject) -> Bool {
    Bool::YES
}

extern "C-unwind" fn tray_drag_perform(_this: &AnyObject, _cmd: Sel, info: &AnyObject) -> Bool {
    // SAFETY: `info` is the NSDraggingInfo AppKit passes; it has a pasteboard.
    let pboard: Option<Retained<NSPasteboard>> = unsafe { msg_send![info, draggingPasteboard] };
    let paths = pboard.map(|p| file_paths(&p)).unwrap_or_default();
    if paths.is_empty() {
        return Bool::NO;
    }
    APP.with(|app| {
        if let Some(app) = app.borrow().as_ref() {
            crate::send_with::add(app, paths);
        }
    });
    Bool::YES
}

/// The menu-bar icon takes dropped files and folders, and stages them like a
/// right-click (never sends straight away, even with one computer: one click
/// on Send, the same rule as everywhere). The tray crate keeps its status
/// item private; its click target is a view of class `TaoTrayTarget`
/// (tray-icon 0.25.1, pinned) over the item's button. A subclass of it adds
/// the drop methods and the view becomes one; if anything isn't where it's
/// expected (another tray-icon version), the icon simply doesn't take drops.
pub fn accept_tray_drops(app: &tauri::AppHandle) {
    let Some(mtm) = MainThreadMarker::new() else { return };
    APP.with(|a| *a.borrow_mut() = Some(app.clone()));
    let Some(base) = AnyClass::get(c"TaoTrayTarget") else {
        tracing::info!("menu-bar drops: the tray's view isn't there, so the icon won't take drops");
        return;
    };
    let class = AnyClass::get(c"IthmoTrayDrop").or_else(|| {
        let mut b = ClassBuilder::new(c"IthmoTrayDrop", base)?;
        // SAFETY: the signatures match NSDraggingDestination's methods.
        unsafe {
            b.add_method(sel!(draggingEntered:), tray_drag_entered as extern "C-unwind" fn(_, _, _) -> _);
            b.add_method(sel!(prepareForDragOperation:), tray_drag_prepare as extern "C-unwind" fn(_, _, _) -> _);
            b.add_method(sel!(performDragOperation:), tray_drag_perform as extern "C-unwind" fn(_, _, _) -> _);
        }
        Some(b.register())
    });
    let Some(class) = class else { return };
    fn find(view: &NSView, base: &AnyClass) -> Option<Retained<NSView>> {
        if view.isKindOfClass(base) {
            return Some(view.retain());
        }
        view.subviews().iter().find_map(|v| find(&v, base))
    }
    let nsapp = NSApplication::sharedApplication(mtm);
    let target = nsapp.windows().iter().find_map(|w| w.contentView().and_then(|v| find(&v, base)));
    let Some(target) = target else {
        tracing::info!("menu-bar drops: no tray view found, so the icon won't take drops");
        return;
    };
    // SAFETY: IthmoTrayDrop is a subclass of the view's own class that adds
    // methods only (no instance variables), so the object stays valid as one.
    unsafe { objc2::ffi::object_setClass(Retained::as_ptr(&target) as *mut AnyObject, class) };
    // SAFETY: a static AppKit constant.
    let types = NSArray::from_slice(&[unsafe { NSPasteboardTypeFileURL }]);
    target.registerForDraggedTypes(&types);
}

// ---- Something arrived (Mission 08 §2.4) -----------------------------------

/// Puts `w` in front of every other window without making Ithmo the active
/// app: whatever the person is typing in keeps the keyboard. The app is
/// unhidden first (if it was hidden) the same way. Main thread only.
pub fn order_front_without_focus(w: &tauri::WebviewWindow) {
    let Some(mtm) = MainThreadMarker::new() else { return };
    let Ok(ptr) = w.ns_window() else { return };
    let app = NSApplication::sharedApplication(mtm);
    if app.isHidden() {
        app.unhideWithoutActivation();
    }
    // SAFETY: Tauri's ns_window is the window's live NSWindow, used on the main thread.
    let window: &objc2_app_kit::NSWindow = unsafe { &*(ptr as *const objc2_app_kit::NSWindow) };
    window.orderFrontRegardless();
}

/// Makes Ithmo the active app (Send with Ithmo, Mission 08 §4.11: the person
/// asked for it, so the window comes to the front with the keyboard). Main
/// thread only.
#[allow(deprecated, reason = "activate() needs macOS 14; this works on every version")]
pub fn activate_app() {
    let Some(mtm) = MainThreadMarker::new() else { return };
    NSApplication::sharedApplication(mtm).activateIgnoringOtherApps(true);
}
