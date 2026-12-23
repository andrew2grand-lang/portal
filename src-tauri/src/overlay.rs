//! Ithmo's own small notice in a corner of the screen, for when the window is
//! closed (Mission 10 §3.2): "Not shared" when a private app's copy stayed here.
//! Never a standard Mac or Windows notification: the owner asked for something
//! "like how Wispr Flow does it", a little overlay of Ithmo's own.
//!
//! It is an ordinary window that exists only while it shows, so nothing starts
//! automatically. It never takes focus or the keyboard (not focusable), never
//! shows in the taskbar or Dock, lets mouse clicks through, appears on the screen
//! the pointer is on (bottom-right on Windows, top-right below the menu bar on the
//! Mac), follows light and dark (the page does) and is gone after about 3 s.
//! `src/window/Overlay.tsx` is its page.

use std::time::Duration;

use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

pub const LABEL: &str = "overlay";
/// The window is exactly the card (logical px)
const W: f64 = 300.0;
const H: f64 = 64.0;
/// From the screen's edge
const MARGIN: f64 = 16.0;
/// How long it stays once its page is up (the page fades it from 2.6 s)
const SHOWN: Duration = Duration::from_millis(3200);

/// A string in an address: everything but unreserved characters as %XX
fn encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// The page's address: `app` is the app that marked the copy private, when we
/// know its name; `dark` the appearance the window is in (None: the page asks the
/// computer).
pub fn url(app: Option<&str>, dark: Option<bool>) -> String {
    let mut url = "index.html?view=overlay".to_owned();
    if let Some(app) = app {
        url.push_str(&format!("&app={}", encode(app)));
    }
    if let Some(dark) = dark {
        url.push_str(if dark { "&theme=dark" } else { "&theme=light" });
    }
    url
}

/// Where the window goes, in PHYSICAL px (so a screen with its own scale is right), inside a
/// screen's usable area (`work`: x, y, width, height in physical px, which on the Mac leaves out
/// the menu bar and Dock): the bottom-right corner on Windows, the top-right below the menu bar on
/// the Mac. `scale` turns the logical card size and margin into physical px.
pub fn place(work: (i32, i32, u32, u32), scale: f64, mac: bool) -> (i32, i32) {
    let (x, y, w, h) = (f64::from(work.0), f64::from(work.1), f64::from(work.2), f64::from(work.3));
    let left = x + w - (W + MARGIN) * scale;
    let top = if mac { y + MARGIN / 2.0 * scale } else { y + h - (H + MARGIN) * scale };
    (left.round() as i32, top.round() as i32)
}

/// The overlay showing now, so a newer notice takes its place: each has its own window label (a
/// window's label is only free again when its destruction is done, which is after the call)
static CURRENT: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
static COUNT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Shows "Not shared" with the app's name when it is known, unless the main
/// window is showing. Safe from any thread; the newest notice replaces one still showing.
pub fn show_private(app: &AppHandle, who: Option<String>) {
    let handle = app.clone();
    let queued = app.run_on_main_thread(move || {
        // With the window showing, the window says it (a small pop-up): nothing here. Asked on the
        // window thread: a getter called from another thread waits on it (Mission 10 §10b).
        if crate::shell::main_visible(&handle) {
            return;
        }
        // the newest replaces one still showing
        let label = format!("{LABEL}-{}", COUNT.fetch_add(1, std::sync::atomic::Ordering::SeqCst));
        let previous = CURRENT.lock().unwrap_or_else(|e| e.into_inner()).replace(label.clone());
        if let Some(old) = previous.and_then(|l| handle.get_webview_window(&l)) {
            let _ = old.destroy();
        }
        let dark = crate::shell::effective_dark(&handle);
        // the screen the pointer is on, else the main one
        let monitor = handle
            .cursor_position()
            .ok()
            .and_then(|p| handle.monitor_from_point(p.x, p.y).ok().flatten())
            .or_else(|| handle.primary_monitor().ok().flatten());
        let closer = handle.clone();
        let own = label.clone();
        let window = WebviewWindowBuilder::new(&handle, &label, WebviewUrl::App(url(who.as_deref(), dark).into()));
        let built = crate::driveable(window)
            .title("Ithmo")
            .inner_size(W, H)
            .decorations(false)
            .resizable(false)
            .minimizable(false)
            .maximizable(false)
            .always_on_top(true)
            .visible_on_all_workspaces(true)
            .skip_taskbar(true)
            .focused(false)
            .focusable(false)
            .shadow(true)
            .visible(false)
            // Shown once its page is up, so there is no white flash and the 3 s
            // start when the person can see it
            .on_page_load(move |window, payload| {
                if payload.event() != PageLoadEvent::Finished {
                    return;
                }
                let _ = window.set_ignore_cursor_events(true);
                let _ = window.show();
                let closer = closer.clone();
                let own = own.clone();
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(SHOWN).await;
                    let c = closer.clone();
                    // only its own window: a newer notice has its own label
                    let _ = closer.run_on_main_thread(move || {
                        if let Some(w) = c.get_webview_window(&own) {
                            let _ = w.destroy();
                        }
                        let mut current = CURRENT.lock().unwrap_or_else(|e| e.into_inner());
                        if current.as_deref() == Some(own.as_str()) {
                            *current = None;
                        }
                    });
                });
            })
            .build();
        match built {
            Ok(window) => {
                // placed in physical px on the screen it belongs to, while it is still hidden
                if let Some(m) = &monitor {
                    let r = m.work_area();
                    let (x, y) = place((r.position.x, r.position.y, r.size.width, r.size.height), m.scale_factor(), cfg!(target_os = "macos"));
                    let _ = window.set_position(tauri::PhysicalPosition::new(x, y));
                }
            }
            Err(e) => tracing::warn!("couldn't show the Not shared overlay: {e}"),
        }
    });
    if let Err(e) = queued {
        tracing::warn!("couldn't queue the Not shared overlay: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_address_carries_the_app_and_the_appearance() {
        assert_eq!(url(None, None), "index.html?view=overlay");
        assert_eq!(url(Some("Tor Browser"), Some(true)), "index.html?view=overlay&app=Tor%20Browser&theme=dark");
        assert_eq!(url(Some("a&b=c"), Some(false)), "index.html?view=overlay&app=a%26b%3Dc&theme=light");
        assert_eq!(url(Some("Ünï"), None), "index.html?view=overlay&app=%C3%9Cn%C3%AF");
    }

    #[test]
    fn windows_puts_it_bottom_right_above_the_taskbar_and_the_mac_top_right_below_the_menu_bar() {
        // 1920 × 1080 at 150 %: the work area stops above a 60 px taskbar
        let work = (0, 0, 1920, 1020);
        let (x, y) = place(work, 1.5, false);
        assert_eq!((x, y), (1920 - ((W + MARGIN) * 1.5) as i32, 1020 - ((H + MARGIN) * 1.5) as i32));
        // a Mac at 2×: 1512 × 982 points; the work area starts below a 38 px menu bar
        let (x, y) = place((0, 76, 3024, 1888), 2.0, true);
        assert_eq!((x, y), (3024 - ((W + MARGIN) * 2.0) as i32, 76 + (MARGIN / 2.0 * 2.0) as i32));
    }

    #[test]
    fn a_second_screen_to_the_left_keeps_its_own_origin() {
        // a screen at x = -1920 (physical): the window lands inside it, not on the main one
        let (x, _) = place((-1920, 0, 1920, 1080), 1.0, false);
        assert!(x < 0 && x > -1920);
        // and a screen at a different scale from the main one is placed with its own
        let (a, _) = place((0, 0, 2000, 1000), 1.0, false);
        let (b, _) = place((0, 0, 4000, 2000), 2.0, false);
        assert_eq!(a, 2000 - (W + MARGIN) as i32);
        assert_eq!(b, 4000 - ((W + MARGIN) * 2.0) as i32);
    }
}
