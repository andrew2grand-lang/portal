//! "Quit": beside the clock, and on a Mac in Ithmo's own menu (⌘Q) and in the
//! Dock. All of them come here (the owner, 24 Dec; DECISIONS 707).
//!
//! A private note that's typed on the Shelf and not kept yet is only in the
//! window's memory: quitting would lose it. (What isn't private is there again
//! after any end: Mission 12, item 27.) So the window asks first, as it does
//! before a restart for an update. It has told that there is something, never
//! what (`updates`).
//!
//! A window that doesn't answer any more can't ask, and Ithmo must be possible
//! to quit even then: when nothing came back from it, the next Quit quits.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter};

use crate::{shell, updates, window};

/// The window is to ask (src/window/QuitAsk.tsx).
pub const EVENT: &str = "portal:quit";

/// A window that's all right has answered long before this.
const ANSWERS_WITHIN: Duration = Duration::from_secs(2);

/// Since when the window has been asked to ask, and hasn't said that it does.
static ASKED: Mutex<Option<Instant>> = Mutex::new(None);

/// Quit was pressed: does the window ask first? `unkept`: something typed would
/// be lost; `asked`: how long ago it was asked, without a sign from it.
fn asks(unkept: bool, asked: Option<Duration>) -> bool {
    unkept && asked.is_none_or(|since| since < ANSWERS_WITHIN)
}

/// Quit was pressed. Main thread only, like the window's own doings.
pub fn pressed(app: &AppHandle) {
    let ask = {
        let mut asked = ASKED.lock().unwrap_or_else(|e| e.into_inner());
        let ask = asks(updates::unkept(app), asked.map(|at| at.elapsed()));
        if ask {
            asked.get_or_insert_with(Instant::now);
        }
        ask
    };
    if !ask {
        return shell::quit(app);
    }
    #[cfg(target_os = "macos")]
    crate::macos::activate_app();
    window::show(app, "Quit with a note that isn’t kept");
    if let Err(e) = app.emit(EVENT, ()) {
        tracing::warn!("couldn't ask before quitting: {e}");
        shell::quit(app)
    }
}

/// The window lives: it has said something about what's typed there.
pub fn heard() {
    *ASKED.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// A Mac app's own menu ends with the system's Quit, and that one ends the app
/// at once. Ithmo's stands in its place: the same words and the same ⌘Q, and
/// `tray` hears it (every menu's presses arrive there).
#[cfg(target_os = "macos")]
pub fn in_the_menu(app: &AppHandle) -> tauri::Result<()> {
    use tauri::menu::{MenuItem, MenuItemKind};

    let Some(menu) = app.menu() else { return Ok(()) };
    let lines = menu.items()?;
    let Some(own) = lines.first().and_then(MenuItemKind::as_submenu) else { return Ok(()) };
    let mut systems = None;
    for (at, line) in own.items()?.iter().enumerate() {
        if let Some(line) = line.as_predefined_menuitem()
            && line.text()?.contains("Quit")
        {
            systems = Some(at);
        }
    }
    let Some(at) = systems else { return Ok(()) };
    let ours = MenuItem::with_id(app, "quit", format!("Quit {}", portal_core::consts::APP_NAME), true, Some("Cmd+Q"))?;
    own.remove_at(at)?;
    own.insert(&ours, at)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_that_isnt_kept_is_asked_about() {
        assert!(!asks(false, None), "nothing would be lost: it quits");
        assert!(asks(true, None));
        // (⌘Q held down, or pressed twice)
        assert!(asks(true, Some(Duration::from_millis(400))), "the window hasn't had the time to answer");
    }

    #[test]
    fn a_window_that_doesnt_answer_doesnt_keep_ithmo_open() {
        assert!(!asks(true, Some(ANSWERS_WITHIN)));
        assert!(!asks(true, Some(Duration::from_secs(60))));
    }
}
