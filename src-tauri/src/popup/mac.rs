//! macOS: the pop-up's window. It's a panel that never makes Ithmo the active
//! app: a click on an ordinary window does, and brings the main window forward
//! with it. The framework only makes ordinary windows, and the panel's style
//! has to be there when it's made (set afterwards, the window server doesn't
//! hear of it). So the page is built in a window that's never shown, and moved
//! into the panel.
//!
//! Main thread only, like everything about windows.

use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSBackingStoreType, NSColor, NSEvent, NSPanel, NSScreen, NSStatusWindowLevel, NSWindow, NSWindowAnimationBehavior,
    NSWindowCollectionBehavior, NSWindowStyleMask,
};
use objc2_foundation::{NSPoint, NSRect, NSSize};

use super::{WINDOW_H, WINDOW_W};

pub struct Window {
    panel: Retained<NSPanel>,
    /// The one it was built in: hidden for good, but the page is still its page.
    _page: tauri::WebviewWindow,
}

/// The pointer and the screen it's on, in points, counted up from the bottom left.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub pointer: (f64, f64),
    screen: NSRect,
    /// What the Dock takes at the bottom of it, when it's always out.
    dock: f64,
}

pub fn look() -> Option<Look> {
    let mtm = MainThreadMarker::new()?;
    let p = NSEvent::mouseLocation();
    let screens = NSScreen::screens(mtm);
    let first = screens.firstObject()?;
    let of = |s: &NSScreen| {
        let (all, usable) = (s.frame(), s.visibleFrame());
        let dock = (usable.origin.y - all.origin.y).max(0.0);
        Look { pointer: (p.x, p.y), screen: all, dock }
    };
    let on = screens.iter().map(|s| of(&s)).find(|l| l.has(l.pointer));
    Some(on.unwrap_or_else(|| of(&first)))
}

impl Look {
    /// How far the pointer is above the bottom of its screen.
    pub fn up(&self) -> f64 {
        self.pointer.1 - self.screen.origin.y
    }

    /// Is this pointer on this screen?
    pub fn has(&self, (x, y): (f64, f64)) -> bool {
        let (o, s) = (self.screen.origin, self.screen.size);
        x >= o.x && x <= o.x + s.width && y >= o.y - 1.0 && y <= o.y + s.height + 1.0
    }

    /// Where the pointer is now, from the middle of this screen's bottom edge: right, up.
    pub fn offset_of(&self, now: Look) -> (f64, f64) {
        let (x, y) = self.middle();
        (now.pointer.0 - x, now.pointer.1 - y)
    }

    /// What a Dock that's always out takes. (One that hides leaves a few points.)
    pub fn dock(&self) -> f64 {
        if self.dock > 6.0 { self.dock } else { 0.0 }
    }

    /// The middle of the screen's bottom edge.
    fn middle(&self) -> (f64, f64) {
        ((self.screen.origin.x + self.screen.size.width / 2.0).round(), self.screen.origin.y)
    }
}

impl Window {
    pub fn new(page: tauri::WebviewWindow) -> tauri::Result<Self> {
        let mtm = MainThreadMarker::new().ok_or(tauri::Error::WindowNotFound)?;
        let ptr = page.ns_window()?;
        // SAFETY: Tauri's ns_window is the window's live NSWindow, used on the main thread.
        let built_in: &NSWindow = unsafe { &*(ptr as *const NSWindow) };
        let content = built_in.contentView().ok_or(tauri::Error::WindowNotFound)?;
        let rect = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(WINDOW_W, WINDOW_H));
        let style = NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel;
        let panel = NSPanel::initWithContentRect_styleMask_backing_defer(
            NSPanel::alloc(mtm),
            rect,
            style,
            NSBackingStoreType::Buffered,
            false,
        );
        // SAFETY: it's kept by us for as long as Ithmo runs, so AppKit mustn't release it.
        unsafe { panel.setReleasedWhenClosed(false) };
        panel.setOpaque(false);
        panel.setBackgroundColor(Some(&NSColor::clearColor()));
        // (its shadow is drawn in the page, around what's visible)
        panel.setHasShadow(false);
        panel.setHidesOnDeactivate(false);
        panel.setBecomesKeyOnlyIfNeeded(true);
        panel.setAnimationBehavior(NSWindowAnimationBehavior::None);
        // Over other windows and the Dock, on every desktop, over a full-screen app too; not in the
        // window list, not in Mission Control
        panel.setLevel(NSStatusWindowLevel);
        panel.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::Stationary
                | NSWindowCollectionBehavior::IgnoresCycle,
        );
        panel.setIgnoresMouseEvents(true);
        built_in.setContentView(None);
        panel.setContentView(Some(&content));
        Ok(Self { panel, _page: page })
    }

    /// In the middle of this screen, its lower edge so far above the screen's.
    pub fn put(&self, home: Look, up: f64) {
        let (x, y) = home.middle();
        self.panel.setFrameOrigin(NSPoint::new(x - WINDOW_W / 2.0, y + up));
    }

    pub fn show(&self) {
        // (in front, whatever app is active, and without making this one active)
        self.panel.orderFrontRegardless();
    }

    pub fn hide(&self) {
        self.panel.orderOut(None);
    }

    pub fn catch_clicks(&self, on: bool) {
        self.panel.setIgnoresMouseEvents(!on);
    }

    /// Is it on screen, does it have the keyboard, and where is it: from the left, from the top, wide, high (points).
    /// For the end-to-end test: the window the page was built in says nothing about the panel.
    #[cfg(feature = "e2e-remote")]
    pub fn stands(&self) -> Option<(bool, bool, [f64; 4])> {
        let first = NSScreen::screens(MainThreadMarker::new()?).firstObject()?.frame();
        let NSRect { origin, size } = self.panel.frame();
        let top = first.origin.y + first.size.height - origin.y - size.height;
        Some((self.panel.isVisible(), self.panel.isKeyWindow(), [origin.x, top, size.width, size.height]))
    }
}
