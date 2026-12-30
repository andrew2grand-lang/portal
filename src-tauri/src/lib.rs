//! Thin Tauri bridge over `portal-core`: commands in, events out, plus the
//! desktop shell (windows, tray, the pop-up).

mod badge;
pub mod bridge;
mod clipboard;
#[cfg(all(feature = "e2e-remote", target_os = "macos"))]
mod e2e_remote;
mod instance;
mod launch;
mod login_item;
#[cfg(target_os = "macos")]
mod macos;
mod popup;
mod quit;
pub(crate) mod send_with;
mod shell;
mod tray;
pub mod updates;
#[cfg_attr(not(windows), allow(dead_code, reason = "only Windows has WebView2; its rules are tried on every system"))]
mod webviews;
mod window;
mod window_place;

// The end-to-end test's way into the page (e2e_remote.rs) can do all the window can: no Ithmo
// that anybody downloads may have it
#[cfg(all(feature = "e2e-remote", not(debug_assertions)))]
compile_error!("the feature e2e-remote is for the end-to-end test: a release build can't have it");

use std::sync::atomic::Ordering;

use portal_core::{Config, Core};
use tauri::{Manager, RunEvent, WindowEvent};

/// The app's identifier (tauri.conf.json; windowConfig.test.ts keeps them equal):
/// it names the log folder and the heartbeat file before the app exists.
const IDENTIFIER: &str = "com.ithmo.desktop";

/// Launched by "Open at login": start in the background.
const HIDDEN_ARG: &str = "--hidden";
/// Check for an update at once and, if there is one, install it and restart
/// (support and the end-to-end update test; the same as pressing Restart).
const UPDATE_NOW_ARG: &str = "--update-now";
/// To the Ithmo that runs: start yourself again, as after an update. For the end-to-end test alone: no Ithmo
/// that anybody downloads knows it.
const RESTART_NOW_ARG: &str = "--restart-now";

/// In the data folder: which version was started last. It's gone when somebody has pressed "Restart".
const LAST_VERSION_FILE: &str = "last-version";

/// Does this start come without its window? Only the one at login does. After an update, and when Ithmo
/// starts itself again, the new one is given the words of the one before, also "quietly"; but there somebody
/// has pressed a key, and waits for the window. (The updater has no way to change those words, and up to
/// beta.5 it's the old version that writes them.) So the first start of a version is never a quiet one.
fn comes_quietly(hidden: bool, last: Option<&str>, version: &str) -> bool {
    hidden && last == Some(version)
}

/// Ithmo starts itself again: somebody has pressed a key for that. Its core has stopped by now.
pub(crate) fn starts_again(app: &tauri::AppHandle) -> ! {
    shell::QUITTING.store(true, Ordering::SeqCst);
    instance::ending();
    if let Ok(dir) = app.path().app_data_dir() {
        let _ = std::fs::remove_file(dir.join(LAST_VERSION_FILE));
    }
    app.restart()
}

/// A window as automation can reach it on Windows: Edge's WebDriver asks for a debugging port
/// through WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS, and wry's own browser arguments would otherwise
/// win (e2e, beta.2). Every window goes through here: WebView2 refuses a second one whose
/// arguments aren't the first one's (0x8007139F). Without that variable nothing changes.
pub(crate) fn driveable(
    window: tauri::WebviewWindowBuilder<'_, tauri::Wry, tauri::AppHandle>,
) -> tauri::WebviewWindowBuilder<'_, tauri::Wry, tauri::AppHandle> {
    #[cfg(windows)]
    if let Ok(extra) = std::env::var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS") {
        // wry's defaults, then what the driver asked for
        return window.additional_browser_args(&format!(
            "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection {extra}"
        ));
    }
    window
}

/// Ithmo was started once more while it runs (instance.rs): "Send with Ithmo" hands its paths over; a
/// person sees the window. Open at login only wants it to run.
pub(crate) fn started_again(app: &tauri::AppHandle, args: &[String]) {
    let paths = send_with::paths_from_args(args);
    if !paths.is_empty() {
        send_with::add(app, paths)
    } else if cfg!(debug_assertions) && args.iter().any(|a| a == RESTART_NOW_ARG) {
        let app = app.clone();
        tauri::async_runtime::spawn(async move { updates::starts_again(&app).await });
    } else if args.iter().any(|a| a == HIDDEN_ARG) {
        tracing::info!(target: "launch", "started quietly while it runs: nothing to show");
    } else {
        // on the window thread: this may run on another one (macOS), and
        // asking whether the window shows waits on it (Mission 10 §10b)
        let app2 = app.clone();
        let _ = app.run_on_main_thread(move || shell::open_for_attention(&app2, "Ithmo was started again"));
    }
}

/// The main window, from its entry in tauri.conf.json ("create": false), built
/// here so automation can reach it (`driveable`).
pub(crate) fn main_window(
    app: &tauri::AppHandle,
    appearance: portal_core::model::Appearance,
    data_dir: &std::path::Path,
) -> tauri::Result<()> {
    let Some(config) = app.config().app.windows.iter().find(|w| w.label == "main").cloned() else {
        return Ok(());
    };
    let mut builder = driveable(tauri::WebviewWindowBuilder::from_config(app, &config)?);
    // The saved appearance is part of building the window, not a change made
    // to it while the app opens (Mission 10 §1.0: that change, made from the
    // wrong thread, is what froze the PC and then kept it from opening).
    if let Some(theme) = shell::theme_of(appearance) {
        let (r, g, b) = shell::first_paint(theme);
        builder = builder.theme(Some(theme)).background_color(tauri::window::Color(r, g, b, 255));
    }
    let window = builder.build()?;
    // Under System nobody knows before the window is there whether the computer is dark, so it was
    // built with the light ground of tauri.conf.json. It answers at once (this is its own thread) and
    // isn't showing yet: on a dark computer its ground is dark before anyone sees it, not only once
    // the first snapshot has come (Mission 11 §10). A question and a colour, never `set_theme`.
    if shell::theme_of(appearance).is_none() && window.theme().is_ok_and(|t| t == tauri::Theme::Dark) {
        let _ = window.set_background_color(Some(shell::opening_ground(appearance, Some(tauri::Theme::Dark))));
    }
    window_place::put(&window, data_dir);
    #[cfg(windows)]
    instance::hear_closing(&window);
    Ok(())
}

fn start_core(app: &tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    if let Ok(dir) = app.path().app_log_dir() {
        init_logging(&dir, false); // already started by `run`, unless that folder couldn't be worked out
    }
    tracing::info!("{} {} starting", app.package_info().name, app.package_info().version);
    let data_dir = app.path().app_data_dir()?;
    let version = app.package_info().version.to_string();
    // Ithmo starts fresh: nothing is brought over from SeamDrop or Portal
    // (Mission 07 §1.2; their data folders are left where they are).
    let mut config = Config::new(data_dir, &version);
    // Laptop or desktop, asked once (Mission 09 §2.3; the Change sheet can override it)
    config.form_factor = portal_core::model::FormFactor::detect();
    tracing::info!(target: "portal", "kind {:?}", config.form_factor);
    let (core, events) = tauri::async_runtime::block_on(Core::start(config))?;
    app.manage(bridge::Bridge::new(core));
    tauri::async_runtime::spawn(bridge::forward(app.handle().clone(), events));
    Ok(())
}

/// The log file's name in the OS log folder (see `init_logging`)
pub(crate) const LOG_FILE: &str = "ithmo.log";
/// What it's called once it has grown large and a new one was begun
pub(crate) const OLD_LOG_FILE: &str = "ithmo.old.log";

/// The log file, once it's open: what it has only counted is written down when Ithmo ends.
static LOG: std::sync::OnceLock<portal_core::calm::Shared<std::fs::File>> = std::sync::OnceLock::new();

/// Logs go to stdout and to `ithmo.log` in the OS log folder
/// (macOS ~/Library/Logs/com.ithmo.desktop, Windows
/// %LOCALAPPDATA%\com.ithmo.desktop\logs), so a release build on
/// Windows, which has no console, can still be diagnosed.
fn init_logging(dir: &std::path::Path, rotate: bool) {
    use tracing_subscriber::fmt::writer::MakeWriterExt;
    use tracing_subscriber::prelude::*;
    static STARTED: std::sync::Once = std::sync::Once::new();
    let mut first = false;
    STARTED.call_once(|| first = true);
    if !first {
        return;
    }
    let _ = std::fs::create_dir_all(dir);
    let path = dir.join(LOG_FILE);
    // Only when no other copy is running: a launch that hands over to a running one must not
    // move the file that copy is writing to (its later lines would follow the rename)
    if rotate && std::fs::metadata(&path).is_ok_and(|m| m.len() > 5 * 1024 * 1024) {
        let _ = std::fs::rename(&path, dir.join(OLD_LOG_FILE));
    }
    // The updater plugin logs a 404 as an ERROR before returning it; a feed
    // with nothing published yet isn't one (Mission 08 §1.9): `updates.rs`
    // says what the check found, at info.
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| "info,tauri_plugin_updater=off".into());
    #[cfg(windows)]
    let filter = tracing_subscriber::filter::FilterExt::and(filter, webviews::OnlyOnce);
    match std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        Ok(file) => {
            // (the same failure within ten minutes is a count: Mission 12 §42)
            let log = LOG.get_or_init(|| portal_core::calm::Shared::new(portal_core::calm::Calm::new(file)));
            let writer = std::io::stdout.and(move || log.clone());
            let lines = tracing_subscriber::fmt::layer().with_ansi(false).with_writer(writer);
            let _ = tracing_subscriber::registry().with(lines.with_filter(filter)).try_init();
        }
        Err(_) => {
            let _ =
                tracing_subscriber::registry().with(tracing_subscriber::fmt::layer().with_filter(filter)).try_init();
        }
    }
}

pub fn run() {
    // Started as an administrator only to write its firewall rules ("Fix it", the installer): that
    // comes before everything else. No log, no look at another copy, no window, no core; then it ends.
    #[cfg(windows)]
    if let Some(code) = portal_sys::firewall::do_it_if_asked(portal_core::consts::APP_NAME) {
        std::process::exit(code);
    }
    // Logging before anything native, so a start that stops leaves its last step
    // in the log; then the handover check: a copy of Ithmo that has stopped
    // answering is ended here, before the single-instance plugin would hand
    // this launch over to it (Mission 10 §1.0)
    if let Some(dir) = launch::early_log_dir(IDENTIFIER) {
        init_logging(&dir, !instance::copy_running(IDENTIFIER));
    }
    tracing::info!(target: "launch", "process {} starting", std::process::id());
    instance::before_start(IDENTIFIER);
    let builder = tauri::Builder::default()
        // Must be first: a second launch focuses this instance and exits. (On Windows only an older
        // version still comes by here: a launch of this one has handed over before, in instance.rs.)
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| started_again(app, &args)))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build());
    #[cfg(windows)]
    let builder = builder.plugin(webviews::end_with_ithmo());
    // "Open at login": the plugin exists only in a build made on GitHub's computers
    // (login_item.rs, CLAUDE.md "This Mac"). In any other build there is nothing to register a
    // login item with, whatever the window asks for.
    let builder = if login_item::available() {
        builder.plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec![HIDDEN_ARG]),
        ))
    } else {
        builder
    };
    builder
        .invoke_handler(tauri::generate_handler![
            bridge::portal_take_staged,
            bridge::portal_snapshot,
            bridge::portal_logs,
            bridge::portal_pressed,
            bridge::portal_screen,
            bridge::portal_connect,
            bridge::portal_retry,
            bridge::portal_looking,
            bridge::portal_pair,
            bridge::portal_pairing,
            bridge::portal_remove_peer,
            bridge::portal_rename_peer,
            bridge::portal_set_incoming,
            bridge::portal_set_connected,
            bridge::portal_save_settings,
            bridge::portal_send,
            bridge::portal_pick,
            bridge::portal_ready,
            bridge::portal_keep_ready,
            bridge::portal_describe,
            bridge::portal_preview,
            bridge::portal_thumbnail,
            bridge::portal_picture,
            bridge::portal_accept,
            bridge::portal_decline,
            bridge::portal_cancel,
            bridge::portal_continue,
            bridge::portal_send_the_rest,
            bridge::portal_take_off,
            bridge::portal_receive_into,
            bridge::portal_pause,
            bridge::portal_history,
            bridge::portal_history_send_again,
            bridge::portal_copy_received,
            bridge::portal_put_away,
            bridge::portal_clip_not_now,
            bridge::portal_history_remove,
            bridge::portal_clear_history,
            bridge::portal_resume,
            bridge::portal_try_now,
            bridge::portal_send_again,
            bridge::portal_fix_firewall,
            bridge::portal_dismiss,
            bridge::portal_update_status,
            bridge::portal_update_check,
            bridge::portal_writing,
            bridge::portal_draft,
            bridge::portal_is_private_copy,
            bridge::portal_keep_draft,
            bridge::portal_quit,
            bridge::portal_update_restart,
            bridge::portal_update_later,
            bridge::portal_send_clipboard,
            bridge::portal_set_clip_sync,
            bridge::portal_clip_sync_off,
            bridge::portal_pause_clip_sync,
            bridge::portal_resume_clip_sync,
            bridge::portal_set_clip_to,
            bridge::portal_copy_clip,
            bridge::portal_clip_read,
            bridge::portal_copy_technical_log,
            bridge::portal_open_received,
            bridge::portal_open_file,
            bridge::portal_send_text,
            bridge::portal_text_file,
            bridge::portal_save_technical_log,
            bridge::portal_save_report,
            bridge::portal_clear_clips,
            bridge::portal_remove_clip,
            bridge::portal_unqueue_next,
            bridge::portal_shelf_add,
            bridge::portal_shelf_edit,
            bridge::portal_shelf_remove,
            bridge::portal_shelf_undo,
            bridge::portal_shelf_copy,
            bridge::portal_shelf_reveal,
            bridge::portal_set_shelf_share,
            bridge::portal_set_yours,
            bridge::portal_copy_text,
            bridge::portal_shelf_put_received,
            bridge::portal_save_clip_image,
            bridge::portal_shortcut,
            bridge::portal_set_shortcut,
            bridge::portal_login_item_available,
            bridge::portal_login_item_on,
            bridge::portal_send_private,
            bridge::portal_clip_to_shelf,
            popup::popup_ready,
            popup::popup_size,
            popup::popup_gone,
            popup::popup_press,
            popup::portal_note_press,
        ])
        // Closing the main window hides it: the app keeps receiving from the
        // menu bar / system tray. "Quit" is the only real exit (`quit`).
        .on_window_event(|window, event| {
            if let WindowEvent::ThemeChanged(theme) = event {
                shell::system_theme_changed(window, *theme);
            }
            if window.label() == shell::MAIN
                && let WindowEvent::CloseRequested { api, .. } = event
                && !shell::QUITTING.load(Ordering::SeqCst)
            {
                api.prevent_close();
                instance::window_closed();
                window::hide(window.app_handle(), "closed; Ithmo goes on without it");
            }
            // The pop-up is there for as long as Ithmo is. It has nothing to close it with, so this comes from
            // outside ("End task", taskkill), and it would never have come up again
            if window.label() == popup::LABEL
                && let WindowEvent::CloseRequested { api, .. } = event
                && !shell::QUITTING.load(Ordering::SeqCst)
            {
                api.prevent_close();
            }
            if window.label() == shell::MAIN
                && let WindowEvent::Focused(_) | WindowEvent::Resized(_) = event
            {
                window::event(window.app_handle(), matches!(event, WindowEvent::Focused(false)));
                if matches!(event, WindowEvent::Focused(true)) {
                    popup::window_in_front(window.app_handle());
                }
            }
            if window.label() == shell::MAIN
                && let WindowEvent::Moved(_) | WindowEvent::Resized(_) = event
                && let Some(w) = window.app_handle().get_webview_window(shell::MAIN)
            {
                window_place::changed(&w);
            }
        })
        .setup(|app| {
            instance::primary();
            launch::step("setup: begin");
            launch::watch(app.handle(), IDENTIFIER);
            let data_dir = app.path().app_data_dir()?;
            shell::set_guard_dir(data_dir.clone());
            // The saved appearance, unless the last run stopped inside a native
            // step: then System (logged), so a bad setting never keeps Ithmo shut
            let saved = portal_core::store::peek_appearance(&data_dir);
            let (appearance, set_aside) = launch::start_appearance(&data_dir, saved);
            if set_aside {
                tracing::warn!(
                    target: "launch",
                    "the last run stopped while {}; opening in System appearance instead of the saved {saved:?}",
                    launch::left_behind(&data_dir).unwrap_or_default()
                );
            }
            launch::enter(&data_dir, "building the window");
            launch::step("window: building");
            main_window(app.handle(), appearance, &data_dir)?;
            launch::step("window: built");
            shell::launched_in(appearance);
            // The guard covers the native steps that apply the saved appearance (the window's
            // build); the rest of the start has its breadcrumbs, but a failure there must not set
            // the person's appearance aside
            launch::leave(&data_dir);
            launch::step("core: starting");
            start_core(app)?;
            launch::step("core: started");
            if set_aside && let Some(bridge) = app.try_state::<bridge::Bridge>() {
                // put the saved setting right too, so the window and the page agree
                let core = bridge.core.clone();
                tauri::async_runtime::block_on(core.update_settings(portal_core::node::SettingsPatch {
                    appearance: Some(portal_core::model::Appearance::System),
                    ..Default::default()
                }));
            }
            launch::step("tray: building");
            tray::build(app.handle())?;
            launch::step("tray: built");
            updates::start(app.handle());
            clipboard::start(app.handle());
            if std::env::args().any(|a| a == UPDATE_NOW_ARG) {
                let handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    updates::check(&handle).await;
                    updates::restart(&handle, false).await;
                });
            }
            #[cfg(target_os = "macos")]
            {
                portal_core::net::trigger_local_network_prompt();
                // Finder → Quick Actions / Services → Send with Ithmo
                macos::register_services(app.handle());
                // Files dropped on the menu-bar icon (built just above)
                macos::accept_tray_drops(app.handle());
                // ⌘Q and the Dock's Quit ask, too, before a note is lost
                macos::hear_quit(app.handle());
                if let Err(e) = quit::in_the_menu(app.handle()) {
                    tracing::warn!("couldn't put Quit in the menu: {e}");
                }
            }
            // Started by "Send with Ithmo" (Windows) with paths to stage
            let staged = send_with::paths_from_args(&std::env::args().collect::<Vec<_>>());
            if !staged.is_empty() {
                send_with::add(app.handle(), staged);
            }
            let (version, last_version) = (app.package_info().version.to_string(), data_dir.join(LAST_VERSION_FILE));
            let last = std::fs::read_to_string(&last_version).ok();
            if !comes_quietly(std::env::args().any(|a| a == HIDDEN_ARG), last.as_deref(), &version) {
                launch::step("window: showing");
                window::show(app.handle(), "Ithmo started");
            }
            if last.as_deref() != Some(&version)
                && let Err(e) = std::fs::write(&last_version, &version)
            {
                tracing::warn!(target: "launch", "which version this is couldn’t be written down: {e}");
            }
            window::changed(app.handle());
            instance::running(app.handle());
            #[cfg(all(feature = "e2e-remote", target_os = "macos"))]
            e2e_remote::start(app.handle());
            launch::step("ready");
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building the app")
        .run(|app, event| match event {
            RunEvent::Exit => {
                shell::session_ends(app);
                window_place::save();
                #[cfg(windows)]
                webviews::let_go();
                // (its socket first: a launch that finds no file must not find that either)
                tauri_plugin_single_instance::destroy(app);
                instance::gone(IDENTIFIER);
                if let Some(log) = LOG.get() {
                    log.end();
                }
                tracing::info!(target: "launch", "Ithmo has ended");
            }
            // Last window closed (or hidden): stay alive in the tray.
            RunEvent::ExitRequested { code: None, api, .. } if !shell::QUITTING.load(Ordering::SeqCst) => {
                api.prevent_exit()
            }
            #[cfg(target_os = "macos")]
            RunEvent::Reopen { .. } => window::show(app, "its icon in the Dock"),
            // Files dropped on the Dock icon, or opened with Ithmo
            #[cfg(target_os = "macos")]
            RunEvent::Opened { urls } => {
                send_with::add(app, urls.iter().filter_map(|u| u.to_file_path().ok()).collect())
            }
            _ => {
                let _ = app;
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_start_at_login_comes_without_the_window() {
        assert!(comes_quietly(true, Some("0.6.0-beta.6"), "0.6.0-beta.6"), "at login");
        assert!(!comes_quietly(false, Some("0.6.0-beta.6"), "0.6.0-beta.6"), "by a person");
        assert!(!comes_quietly(true, Some("0.6.0-beta.6"), "0.6.0-beta.7"), "after an update");
        assert!(!comes_quietly(true, None, "0.6.0-beta.6"), "after one from beta.5, or it has started itself again");
    }
}
