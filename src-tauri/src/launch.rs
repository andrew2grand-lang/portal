//! What the app records about its own start (Mission 10 §1.0).
//!
//! On 19 Dec the Windows build froze while Settings → Appearance changed, and
//! then wouldn't open at all; the log held nothing about it. Three things
//! make the next one readable and survivable:
//!
//! - **Breadcrumbs:** a log line before and after each native step of the
//!   start (window, theme, tray, core). If Ithmo ever stops again, the last
//!   line says where.
//! - **The guard:** a marker file written before a native step that could stop
//!   the window thread and removed when it's done. If it is still there at the
//!   next start, the last run stopped inside that step, and the saved
//!   appearance (the step most likely to) is ignored: System, logged, carry on.
//! - **The watchdog:** a thread that asks the window thread to answer every
//!   second and logs when it doesn't ("the window thread has not answered for
//!   10 s (last step: …)"), and keeps the heartbeat file a new launch reads
//!   (`instance.rs`).

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use portal_core::model::Appearance;
use tauri::AppHandle;

const GUARD_FILE: &str = "native.guard";

pub fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

// ---- The guard ---------------------------------------------------------------

/// Written before a native step that could stop the window thread.
pub fn enter(dir: &Path, what: &str) {
    let _ = std::fs::create_dir_all(dir);
    let _ = std::fs::write(dir.join(GUARD_FILE), what);
}

/// The step is done.
pub fn leave(dir: &Path) {
    let _ = std::fs::remove_file(dir.join(GUARD_FILE));
}

/// What the last run was doing when it stopped, if it stopped inside a step.
pub fn left_behind(dir: &Path) -> Option<String> {
    std::fs::read_to_string(dir.join(GUARD_FILE)).ok().map(|s| s.trim().to_owned())
}

/// The appearance to start with: the saved one, unless the last run stopped
/// inside a native step, then System (the saved one is what changed windows).
/// The second value says the saved one was set aside, so it can be put right
/// (saved as System) and logged.
pub fn start_appearance(dir: &Path, saved: Appearance) -> (Appearance, bool) {
    match (left_behind(dir), saved) {
        (Some(_), Appearance::Light | Appearance::Dark) => (Appearance::System, true),
        _ => (saved, false),
    }
}

// ---- Breadcrumbs -------------------------------------------------------------

static LAST_STEP: Mutex<&'static str> = Mutex::new("not started");
static ALIVE_AT: AtomicU64 = AtomicU64::new(0);

/// A line in the log, and proof that the thread calling it is alive. Call it
/// from the window thread: the heartbeat treats it as "the window thread got
/// this far".
pub fn step(what: &'static str) {
    *LAST_STEP.lock().unwrap_or_else(|e| e.into_inner()) = what;
    ALIVE_AT.store(now_secs(), Ordering::SeqCst);
    tracing::info!(target: "launch", "{what}");
}

pub fn last_step() -> &'static str {
    *LAST_STEP.lock().unwrap_or_else(|e| e.into_inner())
}

/// The window thread answered (the watchdog's ping, or a step).
pub fn alive() {
    ALIVE_AT.store(now_secs(), Ordering::SeqCst);
}

/// When the window thread last proved it was alive (seconds since 1970).
pub fn alive_at() -> u64 {
    ALIVE_AT.load(Ordering::SeqCst)
}

// ---- The watchdog ------------------------------------------------------------

/// How long, in seconds, the window thread has been silent when the log is
/// told again: 5, 10, 20, 40, then every 60.
pub fn report_after(silent: u64, told: &mut u64) -> bool {
    let next = match *told {
        0 => 5,
        t if t < 40 => t * 2,
        t => t + 60,
    };
    if silent >= next {
        *told = next;
        true
    } else {
        false
    }
}

/// Starts the watchdog thread: every second it asks the window thread to
/// answer, logs when it doesn't, and keeps the heartbeat (`instance.rs`).
pub fn watch(app: &AppHandle, identifier: &'static str) {
    let app = app.clone();
    let spawned = std::thread::Builder::new().name("ithmo-watchdog".into()).spawn(move || {
        let mut told = 0u64;
        let mut was_silent = false;
        loop {
            std::thread::sleep(Duration::from_secs(1));
            let _ = app.run_on_main_thread(alive);
            let silent = now_secs().saturating_sub(alive_at());
            if silent >= 5 {
                was_silent = true;
                if report_after(silent, &mut told) {
                    tracing::warn!(
                        target: "launch",
                        "the window thread has not answered for {silent} s (last step: {})",
                        last_step()
                    );
                }
            } else if was_silent {
                tracing::info!(target: "launch", "the window thread answered again");
                was_silent = false;
                told = 0;
            }
            crate::instance::beat(identifier);
        }
    });
    if let Err(e) = spawned {
        tracing::warn!(target: "launch", "couldn't start the watchdog: {e}");
    }
}

/// The OS log folder, before the app exists (the same one Tauri's
/// `app_log_dir` gives: macOS ~/Library/Logs/<id>, Windows
/// %LOCALAPPDATA%\<id>\logs, elsewhere $XDG_DATA_HOME or ~/.local/share), so
/// logging can start before the first native step, not after the window.
pub fn early_log_dir(identifier: &str) -> Option<PathBuf> {
    early_log_dir_from(identifier, |k| std::env::var_os(k).map(PathBuf::from))
}

fn early_log_dir_from(identifier: &str, env: impl Fn(&str) -> Option<PathBuf>) -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        Some(env("HOME")?.join("Library").join("Logs").join(identifier))
    }
    #[cfg(windows)]
    {
        Some(env("LOCALAPPDATA")?.join(identifier).join("logs"))
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        let base = env("XDG_DATA_HOME").or_else(|| env("HOME").map(|h| h.join(".local").join("share")))?;
        Some(base.join(identifier).join("logs"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_marker_left_behind_sets_a_saved_light_or_dark_aside() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(start_appearance(dir.path(), Appearance::Light), (Appearance::Light, false), "no marker, no change");
        enter(dir.path(), "window: switching the theme");
        assert_eq!(left_behind(dir.path()).as_deref(), Some("window: switching the theme"));
        assert_eq!(start_appearance(dir.path(), Appearance::Light), (Appearance::System, true));
        assert_eq!(start_appearance(dir.path(), Appearance::Dark), (Appearance::System, true));
        // nothing to set aside when it was System anyway
        assert_eq!(start_appearance(dir.path(), Appearance::System), (Appearance::System, false));
        leave(dir.path());
        assert_eq!(left_behind(dir.path()), None);
        assert_eq!(start_appearance(dir.path(), Appearance::Dark), (Appearance::Dark, false));
    }

    #[test]
    fn leaving_without_a_marker_is_fine() {
        let dir = tempfile::tempdir().unwrap();
        leave(dir.path());
        assert_eq!(left_behind(&dir.path().join("not-there")), None);
    }

    #[test]
    fn silence_is_reported_at_5_10_20_40_then_every_minute() {
        let mut told = 0;
        let mut at = Vec::new();
        for silent in 0..=200 {
            if report_after(silent, &mut told) {
                at.push(silent);
            }
        }
        assert_eq!(at, vec![5, 10, 20, 40, 100, 160]);
    }

    #[test]
    fn the_early_log_folder_is_the_one_tauri_uses() {
        let env = |k: &str| match k {
            "HOME" => Some(PathBuf::from("/home/me")),
            "LOCALAPPDATA" => Some(PathBuf::from("C:/Users/me/AppData/Local")),
            _ => None,
        };
        let dir = early_log_dir_from("com.ithmo.desktop", env).unwrap();
        let s = dir.to_string_lossy().replace('\\', "/");
        if cfg!(target_os = "macos") {
            assert_eq!(s, "/home/me/Library/Logs/com.ithmo.desktop");
        } else if cfg!(windows) {
            assert_eq!(s, "C:/Users/me/AppData/Local/com.ithmo.desktop/logs");
        } else {
            assert_eq!(s, "/home/me/.local/share/com.ithmo.desktop/logs");
        }
        assert_eq!(early_log_dir_from("x", |_| None), None);
    }
}
