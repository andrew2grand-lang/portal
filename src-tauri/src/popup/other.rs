//! Linux, where Ithmo only runs in the end-to-end test on GitHub's computers:
//! the page is there and answers, but nobody ever sees its window.

use portal_sys::desktop::Area;

pub struct Window {
    _page: tauri::WebviewWindow,
}

#[derive(Clone, Copy, Debug)]
pub struct Look;

pub fn look() -> Option<Look> {
    None
}

impl Look {
    pub fn offset_of(&self, _now: Look) -> (f64, f64) {
        (0.0, 0.0)
    }

    pub fn area(&self) -> Area {
        Area::default()
    }
}

impl Window {
    pub fn new(page: tauri::WebviewWindow) -> tauri::Result<Self> {
        Ok(Self { _page: page })
    }

    pub fn put(&self, _home: Look, _up: f64) {}
    pub fn show(&self) {}
    pub fn hide(&self) {}
    pub fn catch_clicks(&self, _on: bool) {}
}
