//! Windows of the app: the main window (hides on close) and the compact
//! accept window that notifications and the tray open.

use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

pub const MAIN: &str = "main";
pub const ACCEPT: &str = "accept";

/// Set by "Quit": the only way the app really exits.
pub static QUITTING: AtomicBool = AtomicBool::new(false);
/// An incoming offer is waiting for an answer (kept current by the bridge).
pub static OFFER_PENDING: AtomicBool = AtomicBool::new(false);

/// Something arrived while the window was hidden or behind (its notification
/// was shown): the next activation shows the window, on the done screen.
pub static DELIVERY_PENDING: AtomicBool = AtomicBool::new(false);

/// Settings → Appearance, as last applied to the windows
static APPEARANCE: std::sync::Mutex<Option<portal_core::model::Appearance>> = std::sync::Mutex::new(None);

/// What a window shows before its page paints, per theme: tokens.css's
/// `--window-first-paint` in each theme (windowConfig.test.ts keeps them in
/// step), so opening never flashes (Mission 09 §8.3).
pub const FIRST_PAINT_LIGHT: (u8, u8, u8) = (0xf7, 0xf6, 0xfa);
pub const FIRST_PAINT_DARK: (u8, u8, u8) = (0x13, 0x15, 0x19);

/// The OS draws every window (title bar, and what the page's
/// `prefers-color-scheme` says) in the chosen appearance: System follows the
/// OS, Light and Dark are fixed (Mission 04 §1.7). The native background
/// follows too.
pub fn apply_appearance(app: &AppHandle, appearance: portal_core::model::Appearance) {
    let mut last = APPEARANCE.lock().unwrap_or_else(|e| e.into_inner());
    if *last == Some(appearance) {
        return;
    }
    *last = Some(appearance);
    for w in app.webview_windows().values() {
        let _ = w.set_theme(theme_of(appearance));
        let theme = theme_of(appearance).or_else(|| w.theme().ok()).unwrap_or(tauri::Theme::Light);
        paint(w.as_ref().window(), theme);
    }
}

/// The OS switched between light and dark: with System, the native
/// background follows (the page follows by itself)
pub fn system_theme_changed(window: &tauri::Window, theme: tauri::Theme) {
    let last = *APPEARANCE.lock().unwrap_or_else(|e| e.into_inner());
    if matches!(last, None | Some(portal_core::model::Appearance::System)) {
        paint(window.clone(), theme);
    }
}

fn paint(window: tauri::Window, theme: tauri::Theme) {
    let (r, g, b) = if theme == tauri::Theme::Dark { FIRST_PAINT_DARK } else { FIRST_PAINT_LIGHT };
    let _ = window.set_background_color(Some(tauri::window::Color(r, g, b, 255)));
}

fn theme_of(appearance: portal_core::model::Appearance) -> Option<tauri::Theme> {
    use portal_core::model::Appearance;
    match appearance {
        Appearance::System => None,
        Appearance::Light => Some(tauri::Theme::Light),
        Appearance::Dark => Some(tauri::Theme::Dark),
    }
}

pub fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(MAIN) {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// "Bring Ithmo forward when something arrives" (Settings → General, kept
/// current by the bridge from the snapshot).
pub static BRING_FORWARD: AtomicBool = AtomicBool::new(true);

/// Mission 08 §2.4: an offer that needs an answer, or a delivery that just
/// finished, brings the main window in front of the others, without taking
/// the keyboard from the app being typed in; the Dock icon bounces once (the
/// taskbar button flashes on Windows) for when the system keeps it behind.
/// Main thread only.
pub fn bring_forward(app: &AppHandle) {
    let Some(w) = app.get_webview_window(MAIN) else { return };
    let _ = w.unminimize();
    #[cfg(target_os = "macos")]
    crate::macos::order_front_without_focus(&w);
    #[cfg(windows)]
    match w.hwnd() {
        Ok(h) => portal_sys::windows::show_without_focus(h.0 as isize),
        Err(_) => {
            let _ = w.show();
        }
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    let _ = w.show();
    if !main_focused(app) {
        let _ = w.request_user_attention(Some(tauri::UserAttentionType::Informational));
    }
}

pub fn main_visible(app: &AppHandle) -> bool {
    app.get_webview_window(MAIN).and_then(|w| w.is_visible().ok()).unwrap_or(false)
}

pub fn main_focused(app: &AppHandle) -> bool {
    app.get_webview_window(MAIN).and_then(|w| w.is_focused().ok()).unwrap_or(false)
}

/// The compact accept / decline window (created on demand, one at a time).
pub fn open_accept(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(ACCEPT) {
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    let title = app.package_info().name.clone();
    let built = WebviewWindowBuilder::new(app, ACCEPT, WebviewUrl::App("index.html?view=accept".into()))
        .title(title)
        .inner_size(440.0, 560.0)
        .resizable(false)
        .minimizable(false)
        .maximizable(false)
        .always_on_top(true)
        .center()
        .focused(true)
        .theme(APPEARANCE.lock().unwrap_or_else(|e| e.into_inner()).and_then(theme_of))
        .build();
    if let Err(e) = built {
        tracing::warn!("couldn't open the accept window: {e}");
        show_main(app);
    }
}

/// Opens what the person most likely wants: the offer if one waits, else the app.
pub fn open_for_attention(app: &AppHandle) {
    if OFFER_PENDING.load(Ordering::SeqCst) && !main_visible(app) {
        open_accept(app);
    } else {
        show_main(app);
    }
}

pub fn quit(app: &AppHandle) {
    QUITTING.store(true, Ordering::SeqCst);
    // A transfer that's running pauses and saves where it got to, so it
    // continues after the next start (bounded: quitting never hangs).
    if let Some(bridge) = app.try_state::<crate::bridge::Bridge>() {
        let core = bridge.core.clone();
        tauri::async_runtime::block_on(async {
            let _ = tokio::time::timeout(std::time::Duration::from_secs(4), core.shutdown()).await;
        });
    }
    app.exit(0);
}
