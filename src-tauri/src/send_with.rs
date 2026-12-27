//! "Send with Ithmo" (Mission 07 §4.4.3), and files dropped on the Dock icon.
//!
//! Paths arrive from Finder's Services menu (macOS, `macos::services`), from
//! File Explorer's context menu (Windows: one launch per selected item,
//! `Ithmo.exe --send <path>`, handed to the running app by the single-instance
//! plugin), or from a drop on the Dock icon (`RunEvent::Opened`). Explorer
//! starts one process per item, so they're gathered for a moment and 200
//! right-clicked files make one list. The list is staged in the window's send
//! list for the current target; nothing is ever sent until Send is pressed,
//! so a path handed over by another program can at most be shown, never sent.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use tauri::{AppHandle, Emitter};

/// `Ithmo --send <path> [<path>…]` (what the Windows context-menu verb runs).
pub const SEND_ARG: &str = "--send";
/// Tells the window that paths are waiting (`portal_take_staged` hands them over).
pub const EVENT: &str = "portal:staged";
/// How long a burst of launches or Services calls is gathered into one list.
const GATHER: Duration = Duration::from_millis(400);
/// More than anyone right-clicks at once; the rest of a runaway list is left out.
const MAX_PATHS: usize = 10_000;

/// The paths after `--send` in a command line. Only absolute paths to
/// something that exists are taken (an Explorer verb always passes those).
pub fn paths_from_args(args: &[String]) -> Vec<PathBuf> {
    let Some(at) = args.iter().position(|a| a == SEND_ARG) else { return Vec::new() };
    args[at + 1..].iter().map(PathBuf::from).filter(|p| usable(p)).take(MAX_PATHS).collect()
}

fn usable(p: &Path) -> bool {
    p.is_absolute() && p.exists()
}

/// Paths gathered so far: each once, in the order they came.
#[derive(Default)]
pub struct Gatherer {
    paths: Vec<PathBuf>,
    open: bool,
}

impl Gatherer {
    /// Adds paths; true when this starts a new gathering (the caller hands
    /// the list over `GATHER` later).
    pub fn add(&mut self, paths: impl IntoIterator<Item = PathBuf>) -> bool {
        for p in paths {
            if self.paths.len() < MAX_PATHS && !self.paths.contains(&p) {
                self.paths.push(p);
            }
        }
        !std::mem::replace(&mut self.open, true)
    }

    /// The gathered list; the next path starts a new one.
    pub fn take(&mut self) -> Vec<PathBuf> {
        self.open = false;
        std::mem::take(&mut self.paths)
    }
}

static GATHERING: Mutex<Option<Gatherer>> = Mutex::new(None);
/// Handed over and waiting for the window to take them.
static STAGED: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

/// Paths to send: gathered for a moment, then the window comes to the front
/// with them in its send list.
pub fn add(app: &AppHandle, paths: Vec<PathBuf>) {
    let paths: Vec<PathBuf> = paths.into_iter().filter(|p| usable(p)).collect();
    if paths.is_empty() {
        return;
    }
    let starts = GATHERING.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Gatherer::default).add(paths);
    if !starts {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(GATHER).await;
        let list = GATHERING.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Gatherer::default).take();
        let n = list.len();
        tracing::info!("send with: {n} {} staged", if n == 1 { "item" } else { "items" });
        STAGED.lock().unwrap_or_else(|e| e.into_inner()).extend(list);
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            // Asked for from Finder or Explorer: Ithmo comes to the front (§4.11)
            #[cfg(target_os = "macos")]
            crate::macos::activate_app();
            crate::window::show(&handle, "Send with Ithmo")
        });
        let _ = app.emit(EVENT, ());
    });
}

/// Windows: what somebody picked in Ithmo's own dialog. The page that asked takes it at once
/// (`portal_take_staged`). If what draws it has crashed while the dialog was open, that page isn't there any
/// more: then the next one takes it when it's loaded, or hears of it here.
#[cfg(windows)]
pub fn leave(app: &AppHandle, paths: Vec<PathBuf>) {
    if paths.is_empty() {
        return;
    }
    let left = || STAGED.lock().unwrap_or_else(|e| e.into_inner());
    left().extend(paths);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        let nobody_took_it = !left().is_empty();
        if nobody_took_it {
            let _ = app.emit(EVENT, ());
        }
    });
}

/// The window's own send list, as it last said it is.
static READY: Mutex<Vec<String>> = Mutex::new(Vec::new());

pub fn ready() -> Vec<String> {
    READY.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

pub fn keep_ready(paths: Vec<String>) {
    *READY.lock().unwrap_or_else(|e| e.into_inner()) = paths;
}

/// What's waiting for the window's send list (taken once; the window asks
/// through `bridge::portal_take_staged`).
pub fn take_staged() -> Vec<String> {
    std::mem::take(&mut *STAGED.lock().unwrap_or_else(|e| e.into_inner()))
        .into_iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree() -> (tempfile::TempDir, Vec<PathBuf>) {
        let dir = tempfile::tempdir().unwrap();
        let mut made = Vec::new();
        for name in
            ["plain.txt", "with spaces in it.pdf", "Résumé – 2026 (final).docx", "日本語のファイル.txt", "emoji 🎉.png"]
        {
            let p = dir.path().join(name);
            std::fs::write(&p, name).unwrap();
            made.push(p);
        }
        let folder = dir.path().join("A folder with spaces");
        std::fs::create_dir_all(folder.join("inside")).unwrap();
        std::fs::write(folder.join("inside/x.txt"), "x").unwrap();
        made.push(folder);
        (dir, made)
    }

    fn args(paths: &[PathBuf]) -> Vec<String> {
        let mut a = vec!["C:\\Program Files\\Ithmo\\Ithmo.exe".to_owned(), SEND_ARG.to_owned()];
        a.extend(paths.iter().map(|p| p.to_string_lossy().into_owned()));
        a
    }

    #[test]
    fn spaces_unicode_a_folder_and_a_mix_come_through_whole() {
        let (_dir, made) = tree();
        assert_eq!(paths_from_args(&args(&made)), made);
    }

    #[test]
    fn only_what_follows_send_and_exists_is_taken() {
        let (_dir, made) = tree();
        assert!(paths_from_args(&["Ithmo".into(), "--hidden".into()]).is_empty());
        let mut a = vec!["Ithmo".to_owned(), "--hidden".to_owned()];
        a.extend(args(&made[..1]).into_iter().skip(1));
        a.push("relative/path.txt".into());
        a.push(made[0].with_file_name("not there.txt").to_string_lossy().into_owned());
        assert_eq!(paths_from_args(&a), made[..1]);
    }

    #[test]
    fn two_hundred_launches_make_one_list_each_path_once() {
        let dir = tempfile::tempdir().unwrap();
        let files: Vec<PathBuf> = (0..200)
            .map(|i| {
                let p = dir.path().join(format!("photo {i:03}.jpg"));
                std::fs::write(&p, [i as u8]).unwrap();
                p
            })
            .collect();
        let mut g = Gatherer::default();
        // Explorer: one launch per selected file, each `--send <one path>`
        let starts: Vec<bool> = files.iter().map(|f| g.add(paths_from_args(&args(std::slice::from_ref(f))))).collect();
        assert_eq!(starts.iter().filter(|s| **s).count(), 1, "one gathering");
        g.add(paths_from_args(&args(&files[..3]))); // the same again: still once each
        assert_eq!(g.take(), files);
        assert!(g.add(files[..1].to_vec()), "after a hand-over, a new gathering starts");
    }
}
