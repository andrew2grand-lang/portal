//! Commands from the webview into the core, events back out. File bytes
//! never cross this boundary: the UI only ever sends paths.

use std::collections::VecDeque;
use std::sync::Mutex;

use portal_core::Core;
use portal_core::events::{Event, ItemView, LogLine, PeerView, Snapshot};
use portal_core::ids::{ClipId, HistoryId, NextId, ShelfId, TransferId};
use portal_core::model::{DeviceId, Incoming};
use portal_core::node::SettingsPatch;
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};
use tokio::sync::mpsc;

/// Event channel the UI listens on.
pub const EVENT: &str = "portal:event";
const LOG_HISTORY: usize = 500;

pub struct Bridge {
    pub core: Core,
    logs: Mutex<VecDeque<LogLine>>,
}

impl Bridge {
    pub fn new(core: Core) -> Self {
        Self { core, logs: Mutex::new(VecDeque::with_capacity(LOG_HISTORY)) }
    }

    fn remember(&self, line: &LogLine) {
        let mut logs = self.logs.lock().unwrap_or_else(|e| e.into_inner());
        if logs.len() == LOG_HISTORY {
            logs.pop_front();
        }
        logs.push_back(line.clone());
    }
}

/// Forwards core events to every window (keeping recent log lines for windows
/// that open later), and keeps the tray and the pop-up in step.
pub async fn forward(app: AppHandle, mut events: mpsc::UnboundedReceiver<Event>) {
    use std::sync::atomic::Ordering;

    use portal_core::events::{Direction, TransferPhase};
    use tauri::Manager;

    let mut last_tray_progress = std::time::Instant::now();
    while let Some(event) = events.recv().await {
        match &event {
            Event::Log(line) => {
                if let Some(bridge) = app.try_state::<Bridge>() {
                    bridge.remember(line);
                }
            }
            Event::Snapshot(s) => {
                crate::popup::ON.store(s.me.show_popups, Ordering::SeqCst);
                crate::popup::follow(&app, s);
                crate::updates::on_snapshot(&app, s);
                crate::shell::apply_appearance(&app, s.me.appearance);
                let offer =
                    s.transfers.iter().any(|t| t.direction == Direction::In && t.phase == TransferPhase::Offered);
                crate::shell::OFFER_PENDING.store(offer, Ordering::SeqCst);
                crate::shell::BRING_FORWARD.store(s.me.bring_forward, Ordering::SeqCst);
                let (app2, snap) = (app.clone(), s.clone());
                let waiting = crate::badge::waiting(s);
                let _ = app.run_on_main_thread(move || {
                    crate::tray::update(&app2, &snap);
                    crate::badge::set(&app2, waiting);
                });
            }
            Event::Progress(p) => {
                if last_tray_progress.elapsed() >= std::time::Duration::from_secs(1) {
                    last_tray_progress = std::time::Instant::now();
                    let (app2, id, done, total) = (app.clone(), p.id, p.bytes, p.total);
                    let _ = app.run_on_main_thread(move || crate::tray::progress(&app2, id, done, total));
                }
            }
            // Said by the app itself, in the window or outside it: the window never gets this as it is
            Event::News(news) => {
                crate::popup::tell(&app, (**news).clone());
                continue;
            }
        }
        if let Err(e) = app.emit(EVENT, &event) {
            tracing::warn!("emit failed: {e}");
        }
    }
}

#[tauri::command]
pub async fn portal_snapshot(bridge: State<'_, Bridge>) -> Result<Snapshot, String> {
    bridge.core.snapshot().await.map_err(|e| e.to_string())
}

#[tauri::command]
pub fn portal_logs(bridge: State<'_, Bridge>) -> Vec<LogLine> {
    bridge.logs.lock().unwrap_or_else(|e| e.into_inner()).iter().cloned().collect()
}

/// A key in the window was pressed, and what came of it (Mission 11 §12.7).
#[tauri::command]
pub fn portal_pressed(key: String, failed: Option<String>) {
    tracing::info!(target: "key", "{}", pressed_line(&key, failed.as_deref()));
}

/// The page of the window that's showing from now on (its name only).
#[tauri::command]
pub fn portal_screen(name: String) {
    tracing::info!(target: "screen", "{}", short(&name, 100));
}

/// One line of at most this many characters, whatever it's given.
fn short(s: &str, most: usize) -> String {
    s.chars().map(|c| if c.is_control() { ' ' } else { c }).take(most).collect()
}

fn pressed_line(key: &str, failed: Option<&str>) -> String {
    match failed {
        None => format!("{}: done", short(key, 40)),
        Some(why) => format!("{}: didn't work ({})", short(key, 40), short(why, 200)),
    }
}

#[tauri::command]
pub async fn portal_connect(bridge: State<'_, Bridge>, address: String) -> Result<PeerView, String> {
    bridge.core.connect(&address).await
}

#[tauri::command]
pub async fn portal_retry(bridge: State<'_, Bridge>) -> Result<(), String> {
    bridge.core.retry_discovery().await;
    Ok(())
}

/// The person is looking at "Looking for your computers" or "Pair another
/// computer", or not any more: only then is every address asked (Mission 11 §2.3).
#[tauri::command]
pub async fn portal_looking(bridge: State<'_, Bridge>, on: bool) -> Result<(), String> {
    bridge.core.set_looking(on).await;
    Ok(())
}

#[tauri::command]
pub async fn portal_pair(bridge: State<'_, Bridge>, peer_id: DeviceId) -> Result<(), String> {
    bridge.core.pair(&peer_id).await
}

/// What the person did about a pairing, from the window.
#[derive(serde::Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum PairingAction {
    ShowCode,
    Ignore,
    Code { code: String },
    Cancel,
    Dismiss,
    AllowAgain,
}

#[tauri::command]
pub async fn portal_pairing(bridge: State<'_, Bridge>, action: PairingAction) -> Result<(), String> {
    use portal_core::node::PairAction;
    let action = match action {
        PairingAction::ShowCode => PairAction::ShowCode,
        PairingAction::Ignore => PairAction::Ignore,
        PairingAction::Code { code } => PairAction::Code(code),
        PairingAction::Cancel => PairAction::Cancel,
        PairingAction::Dismiss => PairAction::Dismiss,
        PairingAction::AllowAgain => PairAction::AllowAgain,
    };
    bridge.core.pairing(action).await
}

#[tauri::command]
pub async fn portal_remove_peer(bridge: State<'_, Bridge>, peer_id: DeviceId) -> Result<(), String> {
    bridge.core.remove_peer(&peer_id).await;
    Ok(())
}

#[tauri::command]
pub async fn portal_rename_peer(bridge: State<'_, Bridge>, peer_id: DeviceId, name: String) -> Result<(), String> {
    bridge.core.rename_peer(&peer_id, &name).await;
    Ok(())
}

/// "Files from <device>": ask, always or never.
#[tauri::command]
pub async fn portal_set_incoming(bridge: State<'_, Bridge>, peer_id: DeviceId, value: Incoming) -> Result<(), String> {
    bridge.core.set_incoming(&peer_id, value).await;
    Ok(())
}

#[tauri::command]
pub async fn portal_set_connected(bridge: State<'_, Bridge>, peer_id: DeviceId, value: bool) -> Result<(), String> {
    bridge.core.set_connected(&peer_id, value).await;
    Ok(())
}

#[tauri::command]
pub async fn portal_save_settings(bridge: State<'_, Bridge>, patch: SettingsPatch) -> Result<(), String> {
    bridge.core.update_settings(patch).await;
    Ok(())
}

/// One device's answer to a send: started, or why not (in plain words).
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SendResult {
    peer_id: DeviceId,
    error: Option<String>,
}

/// Sends the same paths to each device: one transfer each, side by side.
#[tauri::command]
pub async fn portal_send(
    bridge: State<'_, Bridge>,
    peer_ids: Vec<DeviceId>,
    paths: Vec<std::path::PathBuf>,
) -> Result<Vec<SendResult>, String> {
    let results = bridge.core.send_many(peer_ids, paths).await;
    Ok(results.into_iter().map(|(peer_id, r)| SendResult { peer_id, error: r.err() }).collect())
}

/// Something on the send list, and what of it is only in the cloud (Mission 12 §36).
#[derive(Serialize)]
pub struct Described {
    #[serde(flatten)]
    item: ItemView,
    #[serde(skip_serializing_if = "Option::is_none")]
    cloud: Option<UpThereView>,
}

#[derive(Serialize)]
pub struct UpThereView {
    place: portal_core::proto::CloudPlace,
    files: u64,
    bytes: u64,
    room: Option<u64>,
}

/// What there is to say about what somebody picked in Windows' own dialog (`portal_sys::pick`). The things
/// themselves wait for `portal_take_staged`: the page that asked may be gone by now.
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PickedView {
    /// So many more were marked and have no place on a disk: that's said, never left out in silence.
    pub left_out: usize,
    /// So many folders were marked and aren't among them. None: some may have been, Windows didn't say.
    pub folders: Option<usize>,
}

/// What's under Ready to send, by its paths. The window's page can be loaded anew, or made anew with its whole
/// window (Mission 12, item 32): it asks for them then. Only for as long as Ithmo runs.
#[tauri::command]
pub fn portal_ready() -> Vec<String> {
    crate::send_with::ready()
}

/// …and that's what's there now.
#[tauri::command]
pub fn portal_keep_ready(paths: Vec<String>) {
    crate::send_with::keep_ready(paths);
}

/// Windows: Add files, which takes the folders that are marked, too (Mission 12, item 31). None: Cancel.
/// (On a Mac the system's own dialog does that, through the dialog plugin.)
#[tauri::command]
pub async fn portal_pick(app: AppHandle) -> Result<Option<PickedView>, String> {
    #[cfg(windows)]
    {
        use tauri::Manager;
        let window = app.get_webview_window(crate::shell::MAIN).and_then(|w| w.hwnd().ok());
        let window = window.map_or(0, |h| h.0 as isize);
        let picked = tauri::async_runtime::spawn_blocking(move || {
            portal_sys::pick::pick(window, "Add files and folders", "Add")
        })
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
        let Some(picked) = picked else { return Ok(None) };
        if picked.folders.is_none() {
            tracing::warn!(target: "window", "the file dialog didn’t say what’s marked: folders may be missing");
        }
        crate::send_with::leave(&app, picked.paths);
        Ok(Some(PickedView { left_out: picked.left_out, folders: picked.folders }))
    }
    #[cfg(not(windows))]
    {
        let _ = app;
        Err("Only Windows needs this.".into())
    }
}

/// Name, kind, size and file count of each path, for the send list (None:
/// unreadable, or a link). Counted off the main thread: folders can be big.
#[tauri::command]
pub async fn portal_describe(
    bridge: State<'_, Bridge>,
    paths: Vec<std::path::PathBuf>,
) -> Result<Vec<Option<Described>>, String> {
    let skip_junk = bridge.core.snapshot().await.map(|s| s.me.skip_junk).unwrap_or(true);
    tauri::async_runtime::spawn_blocking(move || {
        paths
            .iter()
            .map(|p| {
                portal_core::transfer::plan::describe_with_cloud(p, skip_junk).map(|(i, up)| Described {
                    item: ItemView {
                        name: i.name,
                        folder: i.kind == portal_core::proto::ItemKind::Folder,
                        bytes: i.bytes,
                        files: i.files,
                        off: false,
                    },
                    cloud: up.map(|c| UpThereView { place: c.place, files: c.files, bytes: c.bytes, room: c.room }),
                })
            })
            .collect()
    })
    .await
    .map_err(|e| e.to_string())
}

/// A small picture of an image on the send list (the owner's Send review),
/// as a `data:` URL; None for anything else, or what this computer can't read.
/// Made off the async threads: a big photo takes a moment to read.
#[tauri::command]
pub async fn portal_preview(path: std::path::PathBuf) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || portal_core::preview::image_preview(&path))
        .await
        .map_err(|e| e.to_string())
}

/// How many thumbnails are made at the same moment: a grid of 500 photos asks for
/// many, but only this few are decoded at once, so the machine stays free for
/// everything else (the rest wait here, not in threads).
const THUMBS_AT_ONCE: usize = 3;

static THUMB_SLOTS: std::sync::LazyLock<tokio::sync::Semaphore> =
    std::sync::LazyLock::new(|| tokio::sync::Semaphore::new(THUMBS_AT_ONCE));
static THUMBS: std::sync::LazyLock<portal_core::thumbs::ThumbCache> =
    std::sync::LazyLock::new(|| portal_core::thumbs::ThumbCache::new(portal_core::thumbs::CACHE_BYTES));

/// A thumbnail of an image on the Ready to send grid (Mission 10 §10), as a
/// `data:` URL: a JPEG or PNG of at most 256 px on its longest side, never the
/// photo itself. None for anything this computer can't make one of (HEIC on
/// Windows, RAW, a huge or damaged file): that tile keeps its type icon.
/// Made on a blocking thread, three at a time, and remembered while the file
/// is unchanged (scrolling a grid of 500 photos back and forth costs nothing).
#[tauri::command]
pub async fn portal_thumbnail(path: std::path::PathBuf) -> Result<Option<String>, String> {
    let _slot = THUMB_SLOTS.acquire().await.map_err(|e| e.to_string())?;
    tauri::async_runtime::spawn_blocking(move || THUMBS.thumbnail(&path).map(|url| url.to_string()))
        .await
        .map_err(|e| e.to_string())
}

/// The one picture that stands large on Ready to send, in a wide window
/// (Mission 12, item 6). It isn't kept: there's one at a time.
#[tauri::command]
pub async fn portal_picture(path: std::path::PathBuf) -> Result<Option<String>, String> {
    let _slot = THUMB_SLOTS.acquire().await.map_err(|e| e.to_string())?;
    tauri::async_runtime::spawn_blocking(move || portal_core::thumbs::picture(&path)).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn portal_accept(bridge: State<'_, Bridge>, transfer_id: TransferId, always: bool) -> Result<(), String> {
    bridge.core.accept(transfer_id, always).await;
    Ok(())
}

#[tauri::command]
pub async fn portal_decline(bridge: State<'_, Bridge>, transfer_id: TransferId) -> Result<(), String> {
    bridge.core.decline(transfer_id).await;
    Ok(())
}

#[tauri::command]
pub async fn portal_cancel(bridge: State<'_, Bridge>, transfer_id: TransferId) -> Result<(), String> {
    bridge.core.cancel(transfer_id).await;
    Ok(())
}

/// Resume, or Send again, pressed on a transfer that asks (Mission 11 §2.7).
/// An error is for the person: what's gone still is.
#[tauri::command]
pub async fn portal_continue(bridge: State<'_, Bridge>, transfer_id: TransferId) -> Result<(), String> {
    bridge.core.continue_transfer(transfer_id).await
}

/// Send the rest, pressed where some files didn't come from the cloud (Mission 12 §36).
#[tauri::command]
pub async fn portal_send_the_rest(bridge: State<'_, Bridge>, transfer_id: TransferId) -> Result<(), String> {
    bridge.core.send_the_rest(transfer_id).await
}

/// A folder was picked for received files, in Settings or on Received (Mission 12 §16).
#[tauri::command]
pub async fn portal_receive_into(
    bridge: State<'_, Bridge>,
    dir: String,
    transfer_id: Option<TransferId>,
) -> Result<(), String> {
    bridge.core.receive_into(dir.into(), transfer_id).await
}

/// × on something that was added to a send, or on all of it (Mission 12 §17).
#[tauri::command]
pub async fn portal_take_off(
    bridge: State<'_, Bridge>,
    transfer_id: TransferId,
    ids: Option<Vec<u64>>,
) -> Result<(), String> {
    bridge.core.take_off(transfer_id, ids).await
}

/// Pause pressed on a transfer, on either side (Mission 07 §4.4.1).
#[tauri::command]
pub async fn portal_pause(bridge: State<'_, Bridge>, transfer_id: TransferId) -> Result<(), String> {
    bridge.core.pause(transfer_id).await;
    Ok(())
}

/// Resume pressed on a paused transfer, whoever paused it.
#[tauri::command]
pub async fn portal_resume(bridge: State<'_, Bridge>, transfer_id: TransferId) -> Result<(), String> {
    bridge.core.resume(transfer_id).await;
    Ok(())
}

/// "Try again now" (Mission 12 §5): this computer is tried at once. Trying by itself goes on underneath.
#[tauri::command]
pub async fn portal_try_now(bridge: State<'_, Bridge>, peer_id: DeviceId) -> Result<(), String> {
    bridge.core.try_now(&peer_id).await;
    Ok(())
}

/// The doctor's "Fix it" for Windows Firewall: removes Block rules for this
/// program and puts the Allow rules back. Ithmo does it itself, started once
/// more as an administrator for only that (Windows asks first).
#[tauri::command]
pub async fn portal_fix_firewall(app: AppHandle, bridge: State<'_, Bridge>) -> Result<String, String> {
    #[cfg(windows)]
    {
        use portal_sys::firewall::{FirewallFix, fix};
        let exe =
            std::env::current_exe().map_err(|e| format!("Couldn’t find {} itself ({e}).", app.package_info().name))?;
        let outcome = tauri::async_runtime::spawn_blocking(move || fix(&exe)).await.map_err(|e| e.to_string())?;
        // The doctor looks at the rules again on its next round.
        bridge.core.retry_discovery().await;
        match outcome {
            FirewallFix::Fixed => Ok(format!("Fixed. Windows Firewall allows {} again.", app.package_info().name)),
            FirewallFix::Declined => Err("Nothing changed: the administrator question was answered No.".into()),
            FirewallFix::Failed(why) => {
                Err(format!("Couldn’t fix it: {why}. Try again, or reinstall {}.", app.package_info().name))
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (app, bridge);
        Err("Only Windows has this firewall.".into())
    }
}

/// "Send again" after a send that stopped or was cancelled: the same items.
#[tauri::command]
pub async fn portal_send_again(bridge: State<'_, Bridge>, transfer_id: TransferId) -> Result<(), String> {
    bridge.core.send_again(transfer_id).await
}

/// Files from "Send with Ithmo" or a Dock or menu-bar drop, waiting for the
/// send list (Mission 07 §4.4.3); taken once.
#[tauri::command]
pub fn portal_take_staged() -> Vec<String> {
    crate::send_with::take_staged()
}

/// History (Mission 07 §4.4.2): every kept entry, newest first.
#[tauri::command]
pub async fn portal_history(bridge: State<'_, Bridge>) -> Result<Vec<portal_core::events::HistoryView>, String> {
    Ok(bridge.core.history().await)
}

/// Copy on a delivery: its files on the clipboard, as files (Mission 08
/// §6.1), and a single picture as the picture too. By its transfer, so it
/// works with History cleared (Mission 11 §4.2). The answer is what isn't
/// there any more, if some of it isn't.
#[tauri::command]
pub async fn portal_copy_received(
    bridge: State<'_, Bridge>,
    transfer_id: TransferId,
) -> Result<Option<String>, String> {
    bridge.core.copy_received(transfer_id).await
}

/// One of the pictures on Received: many at once loose or together, or, with
/// the first delivery ever, where files go from now on (Mission 11 §4.5, §8.2).
#[tauri::command]
pub async fn portal_put_away(
    bridge: State<'_, Bridge>,
    transfer_id: TransferId,
    place: portal_core::events::Place,
) -> Result<(), String> {
    bridge.core.put_away(transfer_id, place).await
}

/// Mission 08 §2.6: "Not now" to "Send your copies to <device>?".
#[tauri::command]
pub async fn portal_clip_not_now(bridge: State<'_, Bridge>, peer_id: DeviceId) -> Result<(), String> {
    bridge.core.clip_not_now(&peer_id).await;
    Ok(())
}

/// Send again from History: the same items to the same computer, if they're
/// all still where they were.
#[tauri::command]
pub async fn portal_history_send_again(bridge: State<'_, Bridge>, id: HistoryId) -> Result<(), String> {
    bridge.core.history_send_again(id).await
}

/// History's ✕ (one entry) or Clear all (no ids): off the list; the files
/// stay where they are.
#[tauri::command]
pub async fn portal_history_remove(bridge: State<'_, Bridge>, ids: Option<Vec<HistoryId>>) -> Result<(), String> {
    bridge.core.history_remove(ids).await;
    Ok(())
}

/// Settings → Advanced → Clear transfer history.
#[tauri::command]
pub async fn portal_clear_history(bridge: State<'_, Bridge>) -> Result<(), String> {
    bridge.core.clear_history().await;
    Ok(())
}

#[tauri::command]
pub async fn portal_dismiss(app: AppHandle, bridge: State<'_, Bridge>, transfer_id: TransferId) -> Result<(), String> {
    crate::popup::put_away(&app, transfer_id);
    bridge.core.dismiss(transfer_id).await;
    Ok(())
}

/// The update state (Settings → About, the update notice).
#[tauri::command]
pub fn portal_update_status(app: AppHandle) -> Option<crate::updates::UpdateView> {
    use tauri::Manager;
    app.try_state::<crate::updates::Updates>().map(|u| u.view())
}

/// "Check for updates".
#[tauri::command]
pub async fn portal_update_check(app: AppHandle) -> Result<(), String> {
    crate::updates::check(&app).await;
    Ok(())
}

/// What was typed for the Shelf and isn't kept on it yet, from before a start
/// or before the window was loaded again (Mission 12, item 27).
#[tauri::command]
pub fn portal_draft(bridge: State<'_, Bridge>) -> portal_core::draft::Draft {
    bridge.core.draft()
}

/// Something was pasted into a note: is it a private copy? Then its lock closes
/// before a word of it is written down.
#[tauri::command]
pub async fn portal_is_private_copy(bridge: State<'_, Bridge>, text: String) -> Result<bool, String> {
    Ok(bridge.core.is_private_copy(&text).await)
}

/// That's what's typed there by now: it's written down, never anything
/// private. False: the one before couldn't be.
#[tauri::command]
pub fn portal_keep_draft(bridge: State<'_, Bridge>, draft: portal_core::draft::Draft) -> bool {
    bridge.core.keep_draft(draft)
}

/// Something typed on the Shelf would be lost, or no more: yes or no, never
/// what (it's private). An update doesn't restart over it by itself, and Quit
/// asks first. (Said once more when the window is asked to ask: it lives.)
#[tauri::command]
pub fn portal_writing(app: AppHandle, on: bool) {
    crate::updates::writing(&app, on);
    crate::quit::heard();
}

/// "Quit anyway", over a note that isn't kept.
#[tauri::command]
pub async fn portal_quit(app: AppHandle) -> Result<(), String> {
    crate::shell::quits(&app).await;
    Ok(())
}

/// "Restart to update" / "Update and restart" (waits for a running transfer).
/// `anyway`: also over a note that isn't kept.
#[tauri::command]
pub async fn portal_update_restart(app: AppHandle, anyway: bool) -> Result<(), String> {
    crate::updates::restart(&app, anyway).await;
    Ok(())
}

/// "Later": no notice for this version.
#[tauri::command]
pub fn portal_update_later(app: AppHandle) {
    crate::updates::later(&app);
}

/// Send clipboard (the window's key): to these devices, or (none given)
/// the remembered choice. The answer is a sentence either way; files on the
/// clipboard come back to be offered ("2 files on the clipboard · Send them
/// to Desk PC"), not sent.
#[tauri::command]
pub async fn portal_send_clipboard(
    bridge: State<'_, Bridge>,
    peer_ids: Option<Vec<DeviceId>>,
) -> Result<portal_core::clip::ClipSent, String> {
    bridge.core.send_clipboard(peer_ids).await
}

/// The Shelf's text box: typed or pasted text, sent like a copy (`private`:
/// marked private on the other computer, with no preview there).
#[tauri::command]
pub async fn portal_send_text(
    bridge: State<'_, Bridge>,
    peer_ids: Option<Vec<DeviceId>>,
    text: String,
    private: Option<bool>,
) -> Result<String, String> {
    bridge.core.send_text(peer_ids, text, private.unwrap_or(false)).await
}

/// Agree (or stop agreeing) to sync the clipboard with one device.
#[tauri::command]
pub async fn portal_set_clip_sync(bridge: State<'_, Bridge>, peer_id: DeviceId, on: bool) -> Result<(), String> {
    bridge.core.set_clip_sync(&peer_id, on).await;
    Ok(())
}

/// "Turn off clipboard sync": with every device.
#[tauri::command]
pub async fn portal_clip_sync_off(bridge: State<'_, Bridge>) -> Result<(), String> {
    bridge.core.clip_sync_off().await;
    Ok(())
}

/// Pause sync here for `minutes`, or (none) until Ithmo restarts.
#[tauri::command]
pub async fn portal_pause_clip_sync(bridge: State<'_, Bridge>, minutes: Option<u64>) -> Result<(), String> {
    bridge.core.pause_clip_sync(minutes.map(|m| std::time::Duration::from_secs(m * 60))).await;
    Ok(())
}

#[tauri::command]
pub async fn portal_resume_clip_sync(bridge: State<'_, Bridge>) -> Result<(), String> {
    bridge.core.resume_clip_sync().await;
    Ok(())
}

/// Where a device's clipboard items go here: "clipboard" or "shelf".
#[tauri::command]
pub async fn portal_set_clip_to(
    bridge: State<'_, Bridge>,
    peer_id: DeviceId,
    to: portal_core::model::ClipTo,
) -> Result<(), String> {
    bridge.core.set_clip_to(&peer_id, to).await;
    Ok(())
}

/// All of an item in Recent, to look at.
#[tauri::command]
pub async fn portal_clip_read(bridge: State<'_, Bridge>, id: ClipId) -> Result<portal_core::clip::Whole, String> {
    bridge.core.clip_read(id).await
}

/// Copy again, from the received list.
#[tauri::command]
pub async fn portal_copy_clip(bridge: State<'_, Bridge>, id: ClipId) -> Result<(), String> {
    bridge.core.copy_clip(id).await
}

/// How much of the log file the technical log carries (the newest part)
const TECHNICAL_LOG_MAX: u64 = 512 * 1024;

/// The technical log, for support: the app, its version and the OS, then
/// the newest part of the log file (every line Details showed, with its
/// technical part, and what only the log file has). Never clipboard content:
/// the core never logs it.
fn technical_log(app: &AppHandle) -> String {
    use std::io::{Read, Seek, SeekFrom};
    use tauri::Manager;

    let info = app.package_info();
    let mut out =
        format!("{} {} · {} ({})\n\n", info.name, info.version, portal_sys::host::os_version(), std::env::consts::ARCH);
    let path = app.path().app_log_dir().map(|d| d.join(crate::LOG_FILE));
    let read = path.as_ref().map_err(|e| e.to_string()).and_then(|p| {
        let mut f = std::fs::File::open(p).map_err(|e| e.to_string())?;
        let len = f.metadata().map_err(|e| e.to_string())?.len();
        f.seek(SeekFrom::Start(len.saturating_sub(TECHNICAL_LOG_MAX))).map_err(|e| e.to_string())?;
        let mut bytes = Vec::new();
        f.read_to_end(&mut bytes).map_err(|e| e.to_string())?;
        // Cut mid-file: start at the next whole line
        let start =
            if len > TECHNICAL_LOG_MAX { bytes.iter().position(|&b| b == b'\n').map_or(0, |i| i + 1) } else { 0 };
        Ok(String::from_utf8_lossy(&bytes[start..]).into_owned())
    });
    match read {
        Ok(text) => out.push_str(&text),
        Err(e) => out.push_str(&format!("(the log file couldn’t be read: {e})\n")),
    }
    out
}

/// Settings → Received files go to … → Open: the folder itself (created if
/// it isn't there yet). Only ever this folder: the page can't name another.
#[tauri::command]
pub async fn portal_open_received(app: AppHandle, bridge: State<'_, Bridge>) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;

    let dir = bridge.core.snapshot().await.map_err(|e| e.to_string())?.me.receive_dir;
    let _ = std::fs::create_dir_all(&dir);
    app.opener().open_path(dir, None::<&str>).map_err(|e| e.to_string())
}

/// The done screen's Open (Mission 05 §1.6): only a file a finished
/// transfer offered (the core's `result.open`), checked again here: a
/// document, image or media file, never an app, script or archive.
#[tauri::command]
pub async fn portal_open_file(app: AppHandle, bridge: State<'_, Bridge>, path: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;

    let offered = bridge
        .core
        .snapshot()
        .await
        .map_err(|e| e.to_string())?
        .transfers
        .iter()
        .any(|t| t.result.as_ref().and_then(|r| r.open.as_deref()) == Some(path.as_str()));
    if !offered || !portal_core::open::safe_to_open(&path) {
        return Err("That file can’t be opened from here.".into());
    }
    let there = std::path::PathBuf::from(&path);
    if !there.is_file() {
        return Err(portal_core::open::not_there_words(&[there]));
    }
    app.opener().open_path(path, None::<&str>).map_err(|e| e.to_string())
}

/// "Send anyway" on a private copy (Mission 11 §7.2): the one with this change
/// count, if it's still on the clipboard, to this person's own computers.
#[tauri::command]
pub async fn portal_send_private(bridge: State<'_, Bridge>, count: u64) -> Result<String, String> {
    bridge.core.send_private(count).await.map(|sent| sent.said)
}

/// "Put on Shelf", for what's on the clipboard now (`count`: only that copy).
#[tauri::command]
pub async fn portal_clip_to_shelf(bridge: State<'_, Bridge>, count: Option<u64>) -> Result<(), String> {
    bridge.core.clip_to_shelf(count).await
}

/// Details → Copy technical log. Automatic clipboard sync doesn't carry it.
#[tauri::command]
pub async fn portal_copy_technical_log(app: AppHandle, bridge: State<'_, Bridge>) -> Result<(), String> {
    bridge.core.copy_text(technical_log(&app), false).await
}

/// "2026-11-15 19-31 UTC" (the log file's times are UTC too)
fn utc_stamp(t: std::time::SystemTime) -> String {
    let secs = t.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) as i64;
    let (days, rest) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Civil date from days since 1970-01-01 (H. Hinnant's algorithm)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02} {:02}-{:02} UTC", rest / 3600, rest % 3600 / 60)
}

/// Saves the technical log as a file in Downloads ("Ithmo technical log
/// 2026-11-15 19-31 UTC.txt") and returns its path, for Show in Finder.
#[tauri::command]
pub fn portal_save_technical_log(app: AppHandle) -> Result<String, String> {
    let dir = downloads().map_err(|e| e.to_string())?;
    let path =
        dir.join(format!("{} technical log {}.txt", app.package_info().name, utc_stamp(std::time::SystemTime::now())));
    std::fs::write(&path, technical_log(&app)).map_err(|e| e.to_string())?;
    Ok(path.display().to_string())
}

/// Downloads, as for files that arrive: where the system has none by that name, the folder in the
/// person's home. One that isn't there (yet) is made.
fn downloads() -> std::io::Result<std::path::PathBuf> {
    let dir = portal_core::store::downloads_dir();
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// "Report a problem" (Mission 11 §11.2): what's in the box, which begins with
/// what Ithmo filled in (`about`: names are hidden in that part), and, with
/// `log`, the end of the technical log, every name, address and file name in it
/// hidden, as a text file in Downloads. Returns its path, or what to tell the
/// person. The log's times are UTC; `utc_offset_min` is this computer's clock.
#[tauri::command]
pub async fn portal_save_report(
    app: AppHandle,
    bridge: State<'_, Bridge>,
    what: String,
    about: String,
    log: bool,
    utc_offset_min: i32,
) -> Result<String, String> {
    use portal_core::report;
    use tauri::Manager;

    let log = log.then(|| {
        let dir = app.path().app_log_dir().map_err(|e| e.to_string())?;
        report::read_log(&dir, &[crate::OLD_LOG_FILE, crate::LOG_FILE]).map_err(|e| e.to_string())
    });
    let saved = async {
        let text = bridge.core.report(&what, &about, log, utc_offset_min).await.map_err(std::io::Error::other)?;
        report::save_as_of_now(&downloads()?, &text, utc_offset_min)
    };
    match saved.await {
        Ok(path) => Ok(path.display().to_string()),
        Err(e) => {
            tracing::warn!(target: "portal", "error Couldn’t save the report ({e})");
            Err(report::why_not(&e).to_owned())
        }
    }
}

#[tauri::command]
pub async fn portal_clear_clips(bridge: State<'_, Bridge>) -> Result<(), String> {
    bridge.core.clear_clips().await;
    Ok(())
}

/// The Shelf (Mission 05 §3.2): Add to Shelf.
#[tauri::command]
pub async fn portal_shelf_add(
    bridge: State<'_, Bridge>,
    name: String,
    text: String,
    private: bool,
) -> Result<(), String> {
    bridge.core.shelf_add(&name, &text, private).await
}

/// Renames (or edits) a Shelf item: only what was changed. `seen`: the version
/// its page was opened with. What became of it comes back.
#[tauri::command]
pub async fn portal_shelf_edit(
    bridge: State<'_, Bridge>,
    id: ShelfId,
    name: Option<String>,
    text: Option<String>,
    private: Option<bool>,
    seen: Option<portal_core::shelf::Seen>,
) -> Result<portal_core::shelf::Edited, String> {
    bridge.core.shelf_edit_page(&id, name, text, private, seen).await
}

/// ✕ on items (or Clear Shelf: none named), on every device it's shared with.
#[tauri::command]
pub async fn portal_shelf_remove(bridge: State<'_, Bridge>, ids: Option<Vec<ShelfId>>) -> Result<(), String> {
    bridge.core.shelf_remove(ids).await;
    Ok(())
}

#[tauri::command]
pub async fn portal_shelf_undo(bridge: State<'_, Bridge>) -> Result<(), String> {
    bridge.core.shelf_undo().await
}

/// Copy: on the clipboard (private items with the private marks).
#[tauri::command]
pub async fn portal_shelf_copy(bridge: State<'_, Bridge>, id: ShelfId) -> Result<(), String> {
    bridge.core.shelf_copy(&id).await
}

/// Reveal: a private item's text, for the window to show a few seconds.
#[tauri::command]
pub async fn portal_shelf_reveal(bridge: State<'_, Bridge>, id: ShelfId) -> Result<Option<String>, String> {
    Ok(bridge.core.shelf_reveal(&id).await)
}

/// "Is this your computer?" (after pairing, and Settings → Devices):
/// yours gets files, the clipboard and the Shelf; someone else's files only.
#[tauri::command]
pub async fn portal_set_yours(bridge: State<'_, Bridge>, peer: DeviceId, yours: bool) -> Result<(), String> {
    bridge.core.set_yours(&peer, yours).await;
    Ok(())
}

/// Text of the app's own on the clipboard (the download link, words of a
/// private note): automatic sharing and Recent leave it. `private`: clipboard
/// history too.
#[tauri::command]
pub async fn portal_copy_text(bridge: State<'_, Bridge>, text: String, private: bool) -> Result<(), String> {
    bridge.core.copy_text(text, private).await
}

#[tauri::command]
pub async fn portal_set_shelf_share(bridge: State<'_, Bridge>, peer: DeviceId, on: bool) -> Result<(), String> {
    bridge.core.set_shelf_share(&peer, on).await;
    Ok(())
}

#[tauri::command]
pub async fn portal_shelf_put_received(bridge: State<'_, Bridge>, id: ClipId) -> Result<(), String> {
    bridge.core.shelf_put_received(id).await
}

/// Save as file, for a received image: the path it was saved at.
#[tauri::command]
pub async fn portal_save_clip_image(bridge: State<'_, Bridge>, id: ClipId, name: String) -> Result<String, String> {
    bridge.core.save_clip_image(id, &name).await
}

/// Text that's too long for the Shelf, as a file to be sent: its path. (Never
/// a private one.)
#[tauri::command]
pub async fn portal_text_file(bridge: State<'_, Bridge>, name: String, text: String) -> Result<String, String> {
    bridge.core.text_file(&name, text).await
}

/// ✕ on files waiting for a busy device.
#[tauri::command]
pub async fn portal_unqueue_next(bridge: State<'_, Bridge>, id: NextId) -> Result<(), String> {
    bridge.core.unqueue_next(id).await;
    Ok(())
}

/// Takes one item off the Shelf.
#[tauri::command]
pub async fn portal_remove_clip(bridge: State<'_, Bridge>, id: ClipId) -> Result<(), String> {
    bridge.core.remove_clip(id).await;
    Ok(())
}

/// The Send clipboard shortcut, and why it isn't working if it isn't.
#[tauri::command]
pub fn portal_shortcut(app: AppHandle) -> crate::clipboard::ShortcutView {
    crate::clipboard::view(&app)
}

/// A new shortcut ("" for the default); refused with a sentence if taken.
#[tauri::command]
pub async fn portal_set_shortcut(app: AppHandle, shortcut: String) -> Result<crate::clipboard::ShortcutView, String> {
    crate::clipboard::change(&app, shortcut).await
}

/// Whether this build can have an "Open at login" switch: only a build made on GitHub's
/// computers can (login_item.rs). Anywhere else the window greys the switch out and never asks
/// the system for a login item.
#[tauri::command]
pub fn portal_login_item_available() -> bool {
    crate::login_item::available()
}

/// Windows: whether it really starts Ithmo at login, as its own list and Task Manager say (Mission 12,
/// item 45). None anywhere else: there the plugin knows. Only looked at in a build that can have the switch.
#[tauri::command]
pub fn portal_login_item_on() -> Result<Option<bool>, String> {
    crate::login_item::starts()
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, UNIX_EPOCH};

    #[test]
    fn a_key_gets_one_short_line_whatever_it_says() {
        assert_eq!(super::pressed_line("send", None), "send: done");
        assert_eq!(
            super::pressed_line("pause", Some("It isn’t\nconnected.")),
            "pause: didn't work (It isn’t connected.)"
        );
        assert!(super::pressed_line(&"x".repeat(5000), Some(&"y".repeat(5000))).len() < 300);
    }

    #[test]
    fn stamps_are_utc_dates_and_times() {
        assert_eq!(super::utc_stamp(UNIX_EPOCH), "1970-01-01 00-00 UTC");
        // 2026-11-15 19:31:42 UTC
        assert_eq!(super::utc_stamp(UNIX_EPOCH + Duration::from_secs(1_794_771_102)), "2026-11-15 19-31 UTC");
        // 2024-02-29 (a leap day) 23:59
        assert_eq!(super::utc_stamp(UNIX_EPOCH + Duration::from_secs(1_709_251_140)), "2024-02-29 23-59 UTC");
    }
}
