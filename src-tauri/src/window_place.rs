//! The main window opens where it was, as large as it was (Mission 11 §9). When
//! that screen is gone, or most of the window would be off it, it opens in the
//! middle; and never larger than there's room for: up to beta.4 it was 780 high
//! on a screen of 768 too, with its keys under the taskbar.
//!
//! What's kept is a size and a place, in a file of its own beside the settings
//! (`window.json`): written a moment after the last change, and when Ithmo quits.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{LogicalSize, WebviewWindow};

/// The first time, and the least it can be (`tauri.conf.json`), in logical pixels.
const FIRST: (f64, f64) = (552.0, 780.0);
const LEAST: (f64, f64) = (420.0, 560.0);
/// The window is moved by this part of it; so much of its width has to be in reach.
const TITLE_BAR: f64 = 40.0;
/// So much may stick out of a screen: Windows counts an edge nobody sees.
const SLACK: f64 = 12.0;
/// Written once it has rested for this long, not at every step of a drag…
const RESTS: Duration = Duration::from_secs(2);
/// …and so often it's looked at until then: that's how much later it can be.
const LOOKS: Duration = Duration::from_millis(250);

/// Where it stands, in the system's own units (a Mac's points, Windows' pixels:
/// one grid over all screens), and its size in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Place {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

/// What can be used of a screen (without the menu bar, the Dock, the taskbar),
/// in the same units, and how many of them are one logical pixel (a Mac: 1).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Screen {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    scale: f64,
}

impl Screen {
    /// How much of the window is on it, in its units.
    fn shares(&self, p: &Place) -> f64 {
        let part =
            |from: f64, size: f64, start: f64, room: f64| ((from + size).min(start + room) - from.max(start)).max(0.0);
        part(p.x, p.w * self.scale, self.x, self.w) * part(p.y, p.h * self.scale, self.y, self.h)
    }

    /// Would somebody find it there? Most of it, and what it's moved by.
    fn shows(&self, p: &Place) -> bool {
        let slack = SLACK * self.scale;
        self.shares(p) * 2.0 >= p.w * p.h * self.scale * self.scale
            && p.y >= self.y - slack
            && p.y + TITLE_BAR * self.scale <= self.y + self.h
    }
}

/// Where to open it. `screens`: the main one first. None: no screen is known, and
/// the system decides.
fn at_start(kept: Option<Place>, screens: &[Screen]) -> Option<Place> {
    let most = |p: &Place| screens.iter().max_by(|a, b| a.shares(p).total_cmp(&b.shares(p)));
    let home = kept.and_then(|p| most(&p).filter(|s| s.shows(&p)).map(|s| (p, *s)));
    let on = home.map(|(_, s)| s).or(screens.first().copied())?;
    // Never larger than the room there; and never smaller than it can be, whatever that hides
    let (w, h) = kept.map_or(FIRST, |p| (p.w, p.h));
    let (w, h) = (w.min(on.w / on.scale).max(LEAST.0), h.min(on.h / on.scale).max(LEAST.1));
    let place = |size: f64, start: f64, room: f64, was: Option<f64>| {
        let (last, slack) = ((start + room - size).max(start), SLACK * on.scale);
        match was {
            Some(at) if at >= start - slack && at <= last + slack => at,
            Some(at) => at.clamp(start, last),
            None => start + ((room - size) / 2.0).max(0.0),
        }
        .round()
    };
    let was = home.map(|(p, _)| p);
    let x = place(w * on.scale, on.x, on.w, was.map(|p| p.x));
    let y = place(h * on.scale, on.y, on.h, was.map(|p| p.y));
    Some(Place { x, y, w: w.floor(), h: h.floor() })
}

fn read(file: &Path) -> Option<Place> {
    let p: Place = serde_json::from_slice(&std::fs::read(file).ok()?).ok()?;
    let fine = |n: f64, most: f64| n.is_finite() && n.abs() <= most;
    (fine(p.x, 1e6) && fine(p.y, 1e6) && fine(p.w, 2e4) && fine(p.h, 2e4) && p.w > 0.0 && p.h > 0.0).then_some(p)
}

fn write(file: &Path, p: Place) {
    let written = serde_json::to_vec(&p).map_err(std::io::Error::from).and_then(|t| std::fs::write(file, t));
    if let Err(e) = written {
        tracing::warn!(target: "window", "couldn't keep where the window is: {e}");
    }
}

// ---- The window itself (the main thread) ---------------------------------------

static FILE: OnceLock<PathBuf> = OnceLock::new();
static NOW: Mutex<Option<Place>> = Mutex::new(None);
/// Something is still to be written.
static WAITS: AtomicBool = AtomicBool::new(false);

fn now() -> std::sync::MutexGuard<'static, Option<Place>> {
    NOW.lock().unwrap_or_else(|e| e.into_inner())
}

/// Before anybody has seen it: where it was, or where it fits.
pub fn put(w: &WebviewWindow, data_dir: &Path) {
    let file = FILE.get_or_init(|| data_dir.join("window.json"));
    let screens = screens(w);
    let Some(p) = at_start(read(file), &screens) else { return };
    // Twice: on another screen a pixel may be another size, and the window changes with it
    let _ = imp::stand(w, p.x, p.y);
    let _ = w.set_size(LogicalSize::new(p.w, p.h));
    let _ = imp::stand(w, p.x, p.y);
}

/// It was moved or made larger, by whoever. (What a window that fills the screen
/// or is minimised says isn't its place: it goes back to the one before.)
pub fn changed(w: &WebviewWindow) {
    let is = |what: tauri::Result<bool>| what.unwrap_or(true);
    let shown = w.is_visible().unwrap_or(false);
    if !shown || is(w.is_minimized()) || is(w.is_maximized()) || is(w.is_fullscreen()) {
        return;
    }
    let (Ok(at), Ok(size), Ok(scale)) = (w.outer_position(), w.inner_size(), w.scale_factor()) else { return };
    let (x, y) = imp::units(at.x.into(), at.y.into(), scale);
    let size = size.to_logical::<f64>(scale);
    let p = Place { x, y, w: size.width.round(), h: size.height.round() };
    if now().replace(p) == Some(p) || WAITS.swap(true, Ordering::SeqCst) {
        return;
    }
    tauri::async_runtime::spawn(async move {
        let (mut last, mut rested) = (Some(p), Duration::ZERO);
        while rested < RESTS {
            tokio::time::sleep(LOOKS).await;
            let p = *now();
            rested = if p == std::mem::replace(&mut last, p) { rested + LOOKS } else { Duration::ZERO };
        }
        let _ = tauri::async_runtime::spawn_blocking(save).await;
    });
}

/// What's still to be written, now (Ithmo quits).
pub fn save() {
    if let (true, Some(file), Some(p)) = (WAITS.swap(false, Ordering::SeqCst), FILE.get(), *now()) {
        write(file, p);
    }
}

fn screens(w: &WebviewWindow) -> Vec<Screen> {
    let screen = |m: &tauri::window::Monitor| {
        let (area, scale) = (m.work_area(), m.scale_factor());
        let (x, y) = imp::units(area.position.x.into(), area.position.y.into(), scale);
        let (w, h) = imp::units(area.size.width.into(), area.size.height.into(), scale);
        Screen { x, y, w, h, scale: imp::scale(scale) }
    };
    let main = w.primary_monitor().ok().flatten().map(|m| screen(&m));
    let all = w.available_monitors().unwrap_or_default();
    main.into_iter().chain(all.iter().map(screen).filter(|s| Some(*s) != main)).collect()
}

/// A Mac counts in points everywhere; the framework hands them over times the scale of the screen.
#[cfg(target_os = "macos")]
mod imp {
    pub fn units(a: f64, b: f64, scale: f64) -> (f64, f64) {
        (a / scale, b / scale)
    }
    pub fn scale(_: f64) -> f64 {
        1.0
    }
    pub fn stand(w: &tauri::WebviewWindow, x: f64, y: f64) -> tauri::Result<()> {
        w.set_position(tauri::LogicalPosition::new(x, y))
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    pub fn units(a: f64, b: f64, _: f64) -> (f64, f64) {
        (a, b)
    }
    pub fn scale(scale: f64) -> f64 {
        scale
    }
    pub fn stand(w: &tauri::WebviewWindow, x: f64, y: f64) -> tauri::Result<()> {
        w.set_position(tauri::PhysicalPosition::new(x as i32, y as i32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A MacBook's own screen, under its menu bar and over its Dock.
    const MAC: Screen = Screen { x: 0.0, y: 34.0, w: 1470.0, h: 850.0, scale: 1.0 };
    /// A monitor to the right of it, a little higher up.
    const MONITOR: Screen = Screen { x: 1470.0, y: -200.0, w: 1920.0, h: 1055.0, scale: 1.0 };
    /// Windows at 100, 150 and 175 %, over its taskbar.
    const SMALL_PC: Screen = Screen { x: 0.0, y: 0.0, w: 1366.0, h: 728.0, scale: 1.0 };
    const PC: Screen = Screen { x: 0.0, y: 0.0, w: 1920.0, h: 1008.0, scale: 1.5 };
    const LARGE_LETTERS: Screen = Screen { x: 0.0, y: 0.0, w: 1920.0, h: 996.0, scale: 1.75 };

    fn at(x: f64, y: f64, w: f64, h: f64) -> Place {
        Place { x, y, w, h }
    }

    #[test]
    fn the_first_time_it_stands_in_the_middle_and_fits() {
        assert_eq!(at_start(None, &[MAC, MONITOR]), Some(at(459.0, 69.0, 552.0, 780.0)));
        assert_eq!(at_start(None, &[SMALL_PC]), Some(at(407.0, 0.0, 552.0, 728.0)), "not under the taskbar");
        assert_eq!(at_start(None, &[PC]), Some(at(546.0, 0.0, 552.0, 672.0)));
        assert_eq!(at_start(None, &[LARGE_LETTERS]), Some(at(477.0, 0.0, 552.0, 569.0)));
        // Less room than the least it can be: its title bar at least is there
        let tiny = Screen { w: 1024.0, h: 560.0, scale: 1.25, ..PC };
        assert_eq!(at_start(None, &[tiny]), Some(at(167.0, 0.0, 552.0, 560.0)));
        assert_eq!(at_start(None, &[]), None);
    }

    #[test]
    fn it_opens_where_it_was() {
        for (kept, screens) in [
            (at(100.0, 60.0, 700.0, 640.0), &[MAC, MONITOR][..]),
            (at(2400.0, -150.0, 552.0, 780.0), &[MAC, MONITOR]),
            (at(-7.0, 0.0, 640.0, 672.0), &[PC]), // at the left edge, as Windows counts
        ] {
            assert_eq!(at_start(Some(kept), screens), Some(kept));
        }
    }

    #[test]
    fn a_screen_thats_gone_or_a_window_off_it_is_the_middle_again_in_the_same_size() {
        let far = at(2400.0, -150.0, 600.0, 700.0);
        assert_eq!(at_start(Some(far), &[MAC]), Some(at(435.0, 109.0, 600.0, 700.0)));
        // More than half of it out of sight, or its title bar
        assert_eq!(at_start(Some(at(-400.0, 100.0, 600.0, 700.0)), &[MAC]), Some(at(435.0, 109.0, 600.0, 700.0)));
        assert_eq!(at_start(Some(at(100.0, -60.0, 600.0, 700.0)), &[MAC]), Some(at(435.0, 109.0, 600.0, 700.0)));
    }

    #[test]
    fn it_comes_back_in_when_the_screen_has_become_smaller() {
        let kept = at(800.0, 60.0, 1000.0, 1000.0);
        assert_eq!(at_start(Some(kept), &[MONITOR_ONLY]), Some(kept));
        assert_eq!(at_start(Some(kept), &[SMALL_PC]), Some(at(183.0, 0.0, 1000.0, 728.0)), "most of it was off");
        let kept = at(500.0, 60.0, 1000.0, 1000.0);
        assert_eq!(at_start(Some(kept), &[SMALL_PC]), Some(at(366.0, 0.0, 1000.0, 728.0)));
        // Sticking out a little on the right
        assert_eq!(at_start(Some(at(1000.0, 60.0, 600.0, 700.0)), &[MAC]), Some(at(870.0, 60.0, 600.0, 700.0)));
    }
    const MONITOR_ONLY: Screen = Screen { x: 0.0, y: 25.0, w: 1920.0, h: 1055.0, scale: 1.0 };

    #[test]
    fn a_file_that_makes_no_sense_is_no_file() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("window.json");
        assert_eq!(read(&file), None);
        for text in ["", "{", "[]", r#"{"x":1,"y":2,"w":0,"h":700}"#, r#"{"x":1e300,"y":2,"w":500,"h":700}"#] {
            std::fs::write(&file, text).unwrap();
            assert_eq!(read(&file), None, "{text}");
        }
        let p = at(12.0, -300.0, 640.0, 700.0);
        write(&file, p);
        assert_eq!(read(&file), Some(p));
    }
}
