//! Windows: the pop-up's window (`portal_sys::quiet_window` has the calls).
//! Its page gets no input of its own, so a click comes here and goes to the
//! page as "pressed there".

use portal_sys::desktop::Area;
use portal_sys::quiet_window as quiet;
use tauri::Manager;

use super::{WINDOW_H, WINDOW_W};

pub struct Window {
    hwnd: isize,
}

/// The pointer and the screen it's on, in pixels, counted down from the top left.
#[derive(Clone, Copy, Debug)]
pub struct Look(quiet::Look);

pub fn look() -> Option<Look> {
    quiet::look().map(Look)
}

impl Look {
    /// So many of the screen's pixels are one of the page's.
    pub fn scale(&self) -> f64 {
        self.0.scale
    }

    /// Where the pointer is now, from the middle of this screen's bottom edge, in the page's
    /// pixels: right, up.
    pub fn offset_of(&self, now: Look) -> (f64, f64) {
        let (s, (x, y)) = (self.0.screen, now.0.pointer);
        ((x - s.x - s.w / 2.0) / self.0.scale, (s.bottom() - y) / self.0.scale)
    }

    pub fn area(&self) -> Area {
        self.0.screen
    }
}

impl Window {
    pub fn new(page: tauri::WebviewWindow) -> tauri::Result<Self> {
        let hwnd = page.hwnd()?.0 as isize;
        let (app, to) = (page.app_handle().clone(), page.clone());
        quiet::make_quiet(hwnd, move |x, y| {
            let scale = to.scale_factor().unwrap_or(1.0);
            super::pressed_at(&app, f64::from(x) / scale, f64::from(y) / scale);
        });
        Ok(Self { hwnd })
    }

    /// In the middle of this screen, its lower edge so far above the screen's.
    pub fn put(&self, home: Look, up: f64) {
        let (s, scale) = (home.0.screen, home.0.scale);
        let (w, h) = (WINDOW_W * scale, WINDOW_H * scale);
        quiet::put(self.hwnd, Area { x: s.x + (s.w - w) / 2.0, y: s.bottom() - up * scale - h, w, h });
    }

    pub fn show(&self) {
        quiet::show(self.hwnd);
    }

    pub fn hide(&self) {
        quiet::hide(self.hwnd);
    }

    pub fn catch_clicks(&self, on: bool) {
        quiet::catch_clicks(self.hwnd, on);
    }
}
