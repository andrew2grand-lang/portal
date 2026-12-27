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
//! - **The watchdog:** a thread that asks the window thread to answer, every
//!   second while the window can be seen and every ten while it can't, and
//!   logs when it doesn't ("the window thread has not answered for 10 s (last
//!   step: …)").

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use portal_core::model::Appearance;
use tauri::AppHandle;

const GUARD_FILE: &str = "native.guard";

pub fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

// ---- The guard ---------------------------------------------------------------

/// Written before a native step that could stop the window thread, with who is in it.
pub fn enter(dir: &Path, what: &str) {
    let _ = std::fs::create_dir_all(dir);
    let _ = std::fs::write(dir.join(GUARD_FILE), format!("{what}\n{}", std::process::id()));
}

/// The step is done.
pub fn leave(dir: &Path) {
    let _ = std::fs::remove_file(dir.join(GUARD_FILE));
}

/// What the last run was doing when it stopped, if it stopped inside a step.
pub fn left_behind(dir: &Path) -> Option<String> {
    stopped_in(&std::fs::read_to_string(dir.join(GUARD_FILE)).ok()?, crate::instance::another_one)
}

/// Not when whoever wrote it still runs: that one is just doing it (26 Dec: two starts at the same
/// moment, and the second one set the saved Dark aside). An older version didn't write who it was.
fn stopped_in(said: &str, runs: impl Fn(u32) -> bool) -> Option<String> {
    let (what, who) = said.split_once('\n').unwrap_or((said, ""));
    let still = who.trim().parse().is_ok_and(runs);
    (!still).then(|| what.trim().to_owned())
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
    crate::instance::step();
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

/// Asked this often: while somebody can see the window, and while nobody can.
const LOOKS: Duration = Duration::from_secs(1);
const LOOKS_HIDDEN: Duration = Duration::from_secs(10);
/// So long it may take to answer before that's worth a line.
const ANSWERS_WITHIN: Duration = Duration::from_secs(5);

/// A wait that took this much longer than it was meant to, by the clock on the
/// wall: the computer slept. (Up to beta.4 the first look after a night saw a
/// window thread "silent for 28,000 s": 129 such lines in one log, §12.3.)
fn slept(meant: Duration, took: Duration) -> bool {
    took > meant + Duration::from_secs(3)
}

/// What the watchdog has to say about a question it asked.
#[derive(Debug, PartialEq, Eq)]
enum Says {
    Nothing,
    Silent(u64),
    AnswersAgain,
}

/// One question to the window thread, from asking it to its answer.
#[derive(Default)]
struct Question {
    /// How long it has waited, and up to where the log has been told.
    waited: Duration,
    told: u64,
}

impl Question {
    /// It has waited once more: so long was meant, and so long it took.
    fn waits(&mut self, meant: Duration, took: Duration) -> Says {
        if slept(meant, took) {
            // Nobody could have answered: counted from here again
            *self = Self::default();
            return Says::Nothing;
        }
        self.waited += took;
        let silent = self.waited.as_secs();
        if report_after(silent, &mut self.told) { Says::Silent(silent) } else { Says::Nothing }
    }

    fn answered(self) -> Says {
        if self.told > 0 { Says::AnswersAgain } else { Says::Nothing }
    }
}

/// Time by the clock on the wall: a Mac's own clocks stand still while it sleeps.
fn on_the_wall<T>(wait: impl FnOnce() -> T) -> (T, Duration) {
    let began = SystemTime::now();
    let done = wait();
    (done, began.elapsed().unwrap_or_default())
}

/// Starts the watchdog thread. Where nobody else can ask whether this copy
/// answers (`instance.rs`), it also writes the proof every second, as before.
pub fn watch(app: &AppHandle, identifier: &'static str) {
    let app = app.clone();
    let spawned = std::thread::Builder::new().name("ithmo-watchdog".into()).spawn(move || {
        loop {
            let beats = crate::instance::has_to_beat();
            let pause = if beats || crate::window::can_be_seen() { LOOKS } else { LOOKS_HIDDEN };
            std::thread::sleep(pause);
            let (tx, answer) = channel();
            let asked = app.run_on_main_thread(move || {
                alive();
                let _ = tx.send(());
            });
            if asked.is_err() || !wait_for(&answer, beats.then_some(identifier)) {
                return; // Ithmo is ending
            }
            if beats {
                crate::instance::beat(identifier);
            }
        }
    });
    if let Err(e) = spawned {
        tracing::warn!(target: "launch", "couldn't start the watchdog: {e}");
    }
}

/// Until the window thread answers, with a line in the log each time it's worth
/// one. False: it never will.
fn wait_for(answer: &Receiver<()>, beats: Option<&str>) -> bool {
    let mut question = Question::default();
    loop {
        let meant = if question.waited.is_zero() { ANSWERS_WITHIN } else { LOOKS };
        let (heard, took) = on_the_wall(|| answer.recv_timeout(meant));
        let says = match heard {
            Ok(()) => {
                if question.answered() == Says::AnswersAgain {
                    tracing::info!(target: "launch", "the window thread answered again");
                }
                return true;
            }
            Err(RecvTimeoutError::Disconnected) => return false,
            Err(RecvTimeoutError::Timeout) => question.waits(meant, took),
        };
        if let Says::Silent(silent) = says {
            let step = last_step();
            tracing::warn!(target: "launch", "the window thread has not answered for {silent} s (last step: {step})");
        }
        if let Some(id) = beats {
            crate::instance::beat(id);
        }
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

    /// Mission 12, item 32: only a run that's really gone counts.
    #[test]
    fn one_that_is_still_building_its_window_hasnt_stopped_in_it() {
        let said = "building the window\n4711";
        assert_eq!(stopped_in(said, |pid| pid == 4711), None);
        assert_eq!(stopped_in(said, |_| false).as_deref(), Some("building the window"));
        let by_an_older_version = stopped_in("switching the appearance", |_| true);
        assert_eq!(by_an_older_version.as_deref(), Some("switching the appearance"));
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

    /// What a window thread that stays silent, or a night asleep, comes to in the log.
    fn told(waits: &[(u64, u64)]) -> Vec<u64> {
        let mut q = Question::default();
        let secs = Duration::from_secs;
        let said = waits.iter().map(|&(meant, took)| q.waits(secs(meant), secs(took)));
        said.filter_map(|s| if let Says::Silent(n) = s { Some(n) } else { None }).collect()
    }

    #[test]
    fn a_window_thread_that_is_stuck_is_told_after_5_10_20_and_40_seconds() {
        let waits: Vec<_> = std::iter::once((5, 5)).chain((0..45).map(|_| (1, 1))).collect();
        assert_eq!(told(&waits), [5, 10, 20, 40]);
    }

    /// 129 of these in the owner's log, one at nearly every wake (§12.3).
    #[test]
    fn a_night_asleep_is_no_silence() {
        assert_eq!(told(&[(5, 8 * 3600)]), Vec::<u64>::new(), "asleep right after asking");
        assert_eq!(told(&[(5, 5), (1, 8 * 3600), (1, 1), (1, 1)]), [5], "and what came before doesn't count on");
        // Still stuck after the wake: that's said again
        let stuck: Vec<_> = [(5, 8 * 3600), (5, 5)].into_iter().chain((0..5).map(|_| (1, 1))).collect();
        assert_eq!(told(&stuck), [5, 10]);
        // A busy computer that is a second or two late isn't asleep
        assert!(!slept(LOOKS, Duration::from_secs(3)) && slept(LOOKS, Duration::from_secs(5)));
    }

    #[test]
    fn only_a_silence_that_was_told_is_told_to_be_over() {
        assert_eq!(Question::default().answered(), Says::Nothing);
        let mut q = Question::default();
        q.waits(ANSWERS_WITHIN, ANSWERS_WITHIN);
        assert_eq!(q.answered(), Says::AnswersAgain);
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
