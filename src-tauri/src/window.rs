//! The main window: the one place that shows it, brings it forward and hides
//! it (Mission 11 §12.4).
//!
//! On Windows the framework keeps a note of its own of whether the window is
//! showing (tao's `window_state.rs`), and its buttons act on that note, not on
//! the window. Up to beta.4 an arrival showed the window with a direct Windows
//! call, which the note never heard of. After that, × did nothing (the window
//! was "hidden already"), and − and □ made it vanish from the screen and the
//! taskbar. So whatever shows or hides this window goes through the framework;
//! what it has no call for (in front, but without the keyboard) is done
//! directly only to a window it knows is showing, and it's told afterwards.
//!
//! Every change is in the log, with what caused it.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

use crate::shell::MAIN;

fn main_window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(MAIN)
}

// ---- What it does ------------------------------------------------------------

/// On screen, in front, with the keyboard: somebody asked for it. `why` is for
/// the log. Main thread only, like everything here.
pub fn show(app: &AppHandle, why: &'static str) {
    if crate::shell::QUITTING.load(Ordering::SeqCst) {
        return;
    }
    // Windows: there's none, or nobody draws it. It's made anew, and comes like that
    #[cfg(windows)]
    if crate::webviews::somebody_opens(app, true) {
        return tracing::info!(target: "window", "there’s no window to show, so one is made: {why}");
    }
    let Some(w) = main_window(app) else { return };
    because(why);
    // Windows: shown first. A window that was closed while it was minimised would otherwise
    // appear, vanish and appear again: restoring shows it, whatever the framework's note says.
    #[cfg(windows)]
    {
        let _ = w.show();
        let _ = w.unminimize();
    }
    #[cfg(not(windows))]
    {
        let _ = w.unminimize();
        let _ = w.show();
    }
    let _ = w.set_focus();
    changed(app);
}

/// Mission 08 §2.4: something arrived, or somebody asks. In front of the other
/// windows, but whatever the person is typing in keeps the keyboard; the Dock
/// icon bounces once (the taskbar button flashes on Windows) for when the
/// system keeps the window behind.
pub fn bring_forward(app: &AppHandle, why: &'static str) {
    if crate::shell::QUITTING.load(Ordering::SeqCst) {
        return;
    }
    #[cfg(windows)]
    if crate::webviews::somebody_opens(app, false) {
        return tracing::info!(target: "window", "there’s no window to show, so one is made: {why}");
    }
    let Some(w) = main_window(app) else { return };
    because(why);
    #[cfg(target_os = "macos")]
    {
        let in_the_dock = w.is_minimized().unwrap_or(false);
        let _ = w.unminimize();
        crate::macos::order_front_without_focus(&w);
        if in_the_dock {
            once_out_of_the_dock(app);
        }
    }
    #[cfg(windows)]
    {
        if !w.is_visible().unwrap_or(true) {
            // The framework shows a window with the keyboard. One that can't take the keyboard
            // doesn't, and a moment later it can again.
            let _ = w.set_focusable(false);
            let _ = w.show();
            let _ = w.set_focusable(true);
        }
        if let Ok(h) = w.hwnd() {
            portal_sys::windows::raise_without_focus(h.0 as isize);
        }
        // (It's restored by now, if it was minimised: this only tells the framework)
        let _ = w.unminimize();
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        let _ = w.unminimize();
        let _ = w.show();
    }
    changed(app);
    if !focused(app) {
        let _ = w.request_user_attention(Some(tauri::UserAttentionType::Informational));
    }
}

/// A minimised window takes a moment to come out of the Dock, and lands behind
/// the program that's in front, whatever was asked of it on the way.
#[cfg(target_os = "macos")]
fn once_out_of_the_dock(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        for wait in [350, 450] {
            tokio::time::sleep(Duration::from_millis(wait)).await;
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || {
                // (closed or minimised again meanwhile: that was the person)
                let Some(w) = main_window(&handle) else { return };
                if w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(true) {
                    crate::macos::order_front_without_focus(&w);
                }
            });
        }
    });
}

/// Off the screen; Ithmo goes on in the menu bar or beside the clock.
pub fn hide(app: &AppHandle, why: &'static str) {
    let Some(w) = main_window(app) else { return };
    because(why);
    let _ = w.hide();
    changed(app);
}

/// Windows: nothing draws the window any more (`webviews`). It goes, and what comes back is how it was;
/// `put_back` makes another one, once the framework has forgotten this one.
#[cfg(windows)]
pub fn take_down(app: &AppHandle) -> Option<Look> {
    let w = main_window(app)?;
    let was = Look::of(&w);
    crate::window_place::save();
    if let Err(e) = w.destroy() {
        tracing::warn!(target: "window", "the window that nobody draws any more didn’t go: {e}");
    }
    Some(was)
}

/// …where that one was, as large, and on screen only if that one was; or if somebody has opened it meanwhile
/// (`wanted`: true, with the keyboard).
#[cfg(windows)]
pub fn put_back(app: &AppHandle, was: Option<Look>, wanted: Option<bool>) -> tauri::Result<()> {
    crate::main_window(app, crate::shell::appearance(), &app.path().app_data_dir()?)?;
    let Some(w) = main_window(app) else { return Ok(()) };
    let look = as_wanted(was, wanted);
    because("it was made anew");
    if look.shown && look.large {
        let _ = w.maximize();
    }
    if look.shown && look.front {
        w.show()?;
        let _ = w.set_focus();
    } else if look.shown {
        // (whatever the person is typing in keeps the keyboard: see `bring_forward`)
        let _ = w.set_focusable(false);
        w.show()?;
        let _ = w.set_focusable(true);
        // (only one that's shown can be minimised: a hidden one has no key on the taskbar)
        if look.minimised {
            w.minimize()?;
        }
    }
    changed(app);
    Ok(())
}

/// How a window that's made anew comes.
#[cfg_attr(not(windows), allow(dead_code, reason = "only Windows has to; tried on every system"))]
fn as_wanted(was: Option<Look>, wanted: Option<bool>) -> Look {
    let was = was.unwrap_or(Look { shown: false, minimised: false, large: false, front: false });
    match wanted {
        Some(front) => Look { shown: true, minimised: false, front: front || (was.front && was.seen()), ..was },
        None => Look { minimised: was.minimised && was.shown, front: was.front && was.seen(), ..was },
    }
}

pub fn visible(app: &AppHandle) -> bool {
    main_window(app).and_then(|w| w.is_visible().ok()).unwrap_or(false)
}

/// Can it be seen, as far as Ithmo knows: open, and not minimised? (Not whether another window
/// lies over it: nobody asks the system about those.)
pub fn on_screen(app: &AppHandle) -> bool {
    visible(app) && !main_window(app).and_then(|w| w.is_minimized().ok()).unwrap_or(false)
}

pub fn focused(app: &AppHandle) -> bool {
    main_window(app).is_some_and(|w| is_front(&w))
}

/// Somebody is working in Ithmo's window right now: what there is to say stands
/// in it, and nowhere else (`popup`).
pub fn in_front(app: &AppHandle) -> bool {
    visible(app) && focused(app)
}

/// Windows is asked itself: the framework thinks its window has lost the focus
/// as soon as the keyboard is in the page, which is where it always is.
fn is_front(w: &WebviewWindow) -> bool {
    #[cfg(windows)]
    return w.hwnd().is_ok_and(|h| portal_sys::desktop::in_front(h.0 as isize));
    #[cfg(not(windows))]
    w.is_focused().unwrap_or(false)
}

/// The window's page goes to this place ("send", "clipboard", "shelf", "devices").
pub fn open_at(app: &AppHandle, place: &'static str) {
    if let Err(e) = app.emit_to(MAIN, "portal:open", place) {
        tracing::warn!("the window didn't hear where to go: {e}");
    }
}

// ---- What the log says about it ----------------------------------------------

/// What the window is like, as the system says it
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    pub shown: bool,
    pub minimised: bool,
    pub large: bool,
    pub front: bool,
}

impl Look {
    fn of(w: &WebviewWindow) -> Self {
        Self {
            shown: w.is_visible().unwrap_or(true),
            minimised: w.is_minimized().unwrap_or(false),
            large: w.is_maximized().unwrap_or(false) || w.is_fullscreen().unwrap_or(false),
            front: is_front(w),
        }
    }

    /// Can anybody see it?
    fn seen(self) -> bool {
        self.shown && !self.minimised
    }

    fn word(self) -> &'static str {
        match self {
            // (On a Mac a minimised window counts as not shown)
            Self { minimised: true, .. } => "minimised",
            Self { shown: false, .. } => "hidden",
            Self { front: true, large: true, .. } => "in front, full size",
            Self { front: true, .. } => "in front",
            Self { large: true, .. } => "on screen without the keyboard, full size",
            Self { .. } => "on screen without the keyboard",
        }
    }
}

/// The log's line for a change; none when nothing a person could see changed.
/// `why`: what Ithmo itself did just now, if anything. A change with no reason
/// is the person's, or the system's.
fn line(before: Option<Look>, now: Look, why: Option<&'static str>) -> Option<String> {
    if before.is_some_and(|b| b.word() == now.word()) {
        return None;
    }
    Some(match why {
        Some(why) => format!("the window is {}: {why}", now.word()),
        None => format!("the window is {}", now.word()),
    })
}

/// How long after a call the changes seen are its doing
const ITS_DOING: Duration = Duration::from_millis(700);

struct Told {
    look: Option<Look>,
    because: Option<(&'static str, Instant)>,
}

static TOLD: Mutex<Told> = Mutex::new(Told { look: None, because: None });

/// Ithmo is about to change the window, for this reason
pub fn because(why: &'static str) {
    TOLD.lock().unwrap_or_else(|e| e.into_inner()).because = Some((why, Instant::now()));
}

/// Something may have changed: after a call above, and at every event of the
/// window. Writes the log's line, and tells the core whether anybody can see
/// the window: while nobody can, a computer that's away is looked for far less
/// often (`portal-core`'s `effort`).
pub fn changed(app: &AppHandle) {
    let Some(w) = main_window(app) else { return };
    let now = Look::of(&w);
    let said = {
        let mut told = TOLD.lock().unwrap_or_else(|e| e.into_inner());
        let why = told.because.filter(|(_, at)| at.elapsed() < ITS_DOING).map(|(why, _)| why);
        let said = line(told.look, now, why);
        told.look = Some(now);
        said
    };
    if let Some(said) = said {
        tracing::info!(target: "window", "{said}");
    }
    tell_the_core(app, now.seen());
}

/// The window's own events: the keyboard came or went, its size changed (on
/// Windows minimising and restoring are changes of size).
pub fn event(app: &AppHandle, lost_the_keyboard: bool) {
    changed(app);
    // A Mac says that the keyboard has left the window before it says that it's minimised, and
    // nothing after that: so one more look when it has arrived in the Dock
    if cfg!(target_os = "macos") && lost_the_keyboard {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_secs(1)).await;
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || changed(&handle));
        });
    }
}

/// Could the main window be seen when the core was last told?
static SHOWING: AtomicBool = AtomicBool::new(true);

/// Can somebody see it right now, as far as is known? From any thread.
pub fn can_be_seen() -> bool {
    SHOWING.load(Ordering::SeqCst)
}

fn tell_the_core(app: &AppHandle, on: bool) {
    if SHOWING.swap(on, Ordering::SeqCst) == on {
        return;
    }
    // The page too: what's revealed there is hidden again. (On Windows a web view hears nothing of it when
    // its window is closed or minimised; hiding the view itself would open the window white.)
    let _ = app.emit_to(MAIN, "portal:showing", on);
    if let Some(bridge) = app.try_state::<crate::bridge::Bridge>() {
        let core = bridge.core.clone();
        // (Whatever is true when it gets there: two of these may overtake each other)
        tauri::async_runtime::spawn(async move { core.set_showing(SHOWING.load(Ordering::SeqCst)).await });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const IN_FRONT: Look = Look { shown: true, minimised: false, large: false, front: true };
    const BEHIND: Look = Look { front: false, ..IN_FRONT };
    const HIDDEN: Look = Look { shown: false, front: false, ..IN_FRONT };
    const MINIMISED: Look = Look { minimised: true, front: false, ..IN_FRONT };

    #[test]
    fn a_window_that_is_made_anew_comes_as_the_one_before_or_as_somebody_opened_it_meanwhile() {
        for was in [IN_FRONT, BEHIND, HIDDEN, MINIMISED] {
            assert_eq!(as_wanted(Some(was), None), was, "as it was");
            assert_eq!(as_wanted(Some(was), Some(true)), IN_FRONT, "somebody has opened it");
        }
        assert_eq!(as_wanted(Some(MINIMISED), Some(false)), BEHIND, "something arrived: it doesn't take the keyboard");
        assert_eq!(as_wanted(Some(IN_FRONT), Some(false)), IN_FRONT);
        assert_eq!(as_wanted(None, None), HIDDEN, "there was none");
        assert_eq!(as_wanted(None, Some(true)), IN_FRONT, "nor could one be made, and now somebody opens it");
        let closed_while_minimised = Look { minimised: true, ..HIDDEN };
        assert_eq!(as_wanted(Some(closed_while_minimised), None), HIDDEN);
        let large = Look { large: true, ..HIDDEN };
        assert_eq!(as_wanted(Some(large), Some(true)), Look { large: true, ..IN_FRONT }, "and as large as it was");
    }

    #[test]
    fn each_change_is_one_line_with_what_caused_it() {
        assert_eq!(line(None, HIDDEN, None).unwrap(), "the window is hidden");
        assert_eq!(
            line(Some(HIDDEN), IN_FRONT, Some("Ithmo started")).unwrap(),
            "the window is in front: Ithmo started"
        );
        assert_eq!(
            line(Some(HIDDEN), BEHIND, Some("something arrived")).unwrap(),
            "the window is on screen without the keyboard: something arrived"
        );
        assert_eq!(line(Some(IN_FRONT), HIDDEN, Some("closed")).unwrap(), "the window is hidden: closed");
        // the taskbar did it, or the person: nobody here
        assert_eq!(line(Some(IN_FRONT), MINIMISED, None).unwrap(), "the window is minimised");
    }

    #[test]
    fn nothing_new_is_no_line() {
        assert_eq!(line(Some(IN_FRONT), IN_FRONT, Some("started again")), None);
        // moved about, or a second event for the same change
        assert_eq!(line(Some(MINIMISED), Look { large: true, ..MINIMISED }, None), None);
        // on a Mac a minimised window isn't "visible" either
        assert_eq!(line(Some(MINIMISED), Look { shown: false, ..MINIMISED }, None), None);
    }

    #[test]
    fn a_minimised_or_hidden_window_can_not_be_seen() {
        assert!(IN_FRONT.seen() && BEHIND.seen());
        assert!(!HIDDEN.seen() && !MINIMISED.seen());
    }

    /// The rule of this file, kept by a test: nobody else shows, hides or
    /// focuses the main window, and nobody does it behind the framework's back.
    #[test]
    fn nobody_else_shows_or_hides_the_main_window() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let calls = [
            ".show()",
            ".hide()",
            ".set_focus()",
            ".unminimize()",
            ".minimize()",
            ".close()",
            "ShowWindow",
            "raise_without_focus",
            "order_front_without_focus",
        ];
        // A window of its own: the small accept window. (The pop-up has a folder of its own.)
        let others = ["shell.rs"];
        let mut found = Vec::new();
        for entry in std::fs::read_dir(src).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            if !name.ends_with(".rs") || name == "window.rs" {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            for (n, l) in text.lines().enumerate() {
                let code = l.split("//").next().unwrap_or("");
                let definition = code.trim_start().starts_with("pub fn ");
                if !definition && calls.iter().any(|c| code.contains(c)) && !others.contains(&name.as_str()) {
                    found.push(format!("{name}:{}: {}", n + 1, l.trim()));
                }
            }
        }
        assert!(found.is_empty(), "these show or hide a window themselves; window.rs does that:\n{}", found.join("\n"));
    }
}
