//! Updates (Mission 03 §3): checked quietly 10 s after launch and every 4
//! hours from the public releases repo. With "Install updates automatically"
//! on (the default) a new version is downloaded and verified in the
//! background, then offered as "Restart Ithmo to update"; with it off, it's offered
//! first. The app never restarts while a transfer runs: it waits for it to
//! end and says so. Anything that goes wrong is said in plain words, and the
//! current version keeps running.

use std::sync::Mutex;
use std::time::Duration;

use portal_sys::host::Version;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Error, Update, Updater, UpdaterExt};

/// Event the UI listens on for the update state.
pub const EVENT: &str = "portal:update";
const FIRST_CHECK: Duration = Duration::from_secs(10);

/// The stable feed (the same as in tauri.conf.json): the newest release
/// that isn't a pre-release.
pub const STABLE_FEED: &str =
    "https://github.com/andrew2grand-lang/ithmo-releases/releases/latest/download/latest.json";
/// The test-build feed (Mission 05 §8.2): a fixed file in the public
/// releases repo that each beta's publish replaces. The stable feed never
/// sees a beta.
pub const BETA_FEED: &str = "https://raw.githubusercontent.com/andrew2grand-lang/ithmo-releases/main/beta.json";

/// The feeds to check: the stable one, and with "Get test builds" on the
/// beta one too.
pub fn feeds(test_builds: bool) -> &'static [&'static str] {
    if test_builds { &[STABLE_FEED, BETA_FEED] } else { &[STABLE_FEED] }
}
const CHECK_EVERY: Duration = Duration::from_secs(4 * 60 * 60);

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum State {
    /// Not checked yet.
    Idle,
    Checking,
    UpToDate,
    /// No feed has published anything yet (beta.2: before the first stable
    /// release the stable feed is empty, which isn't an error).
    NothingYet,
    /// There's a newer version, and this Mac is too old for it: "macOS 14".
    NeedsNewer {
        needs: String,
    },
    /// Install automatically is off: offered, not downloaded yet.
    Available,
    Downloading {
        percent: u8,
    },
    /// Downloaded and verified: a restart installs it.
    Ready,
    /// Restart pressed while a transfer runs: it restarts when that ends.
    Waiting {
        peer: String,
    },
    Installing,
    Failed {
        message: String,
    },
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateView {
    /// The running version.
    pub current: String,
    #[serde(flatten)]
    pub state: State,
    /// The version on offer, and what's new in it.
    pub version: Option<String>,
    pub notes: Option<String>,
    /// "Later" was pressed for this version: no notice until the next one.
    pub dismissed: bool,
    /// Restart was pressed: the window shows the download and the install.
    pub requested: bool,
    /// When it last checked (epoch ms).
    pub checked_ms: Option<u64>,
}

struct Inner {
    view: UpdateView,
    update: Option<Update>,
    bytes: Option<Vec<u8>>,
    /// The version "Later" was pressed for.
    later: Option<String>,
    /// An install is under way (downloading, checking for a transfer,
    /// installing): a second request leaves it alone.
    installing: bool,
    /// Something private typed on the Shelf isn't kept yet: it's only in the
    /// window's memory, so a restart would lose it (what isn't private is there
    /// again afterwards). (The window says that there is something, never what.)
    writing: bool,
    /// "Restart anyway" was pressed over that note.
    anyway: bool,
}

impl Inner {
    fn writing(&mut self, on: bool) {
        self.writing = on;
        // (it was said of the note that was there, not of the next one)
        if !on {
            self.anyway = false;
        }
    }

    /// Would a restart lose a note that nobody has let go of?
    fn would_lose_a_note(&self) -> bool {
        self.writing && !self.anyway
    }

    /// Not now: what was downloaded stays, and the offer is there again.
    fn offer_again(&mut self, bytes: Vec<u8>) {
        self.installing = false;
        self.bytes = Some(bytes);
        self.view.requested = false;
        self.view.state = State::Ready;
    }
}

pub struct Updates(Mutex<Inner>);

/// What a check found.
pub enum Found {
    UpToDate,
    /// Every feed checked is empty: nothing has been published there yet.
    NothingYet,
    /// The only newer version there is needs a newer macOS than this Mac has.
    NeedsNewerMac {
        version: String,
        needs: Version,
    },
    /// Offered, not downloaded (install automatically is off).
    Available(Update),
    /// Downloaded and its signature checked.
    Ready(Update, Vec<u8>),
}

/// What the feeds said, together.
pub enum Newest {
    Update(Box<Update>),
    /// A feed answered and nothing in it is newer.
    UpToDate,
    /// No feed has anything published yet.
    NothingYet,
    /// Everything newer needs a newer macOS than this Mac has.
    NeedsNewerMac {
        version: String,
        needs: Version,
    },
}

/// The oldest macOS an update opens on, as its feed says (`needs.macos`, written by
/// scripts/feed.mjs; Mission 11 §12.6). The update can't be asked itself before it's
/// there, and once put in, one that can't open is all there is. None: the feed doesn't
/// say, as up to beta.4, or nobody can read it; then it's for any.
fn oldest_mac_for(update: &Update) -> Option<Version> {
    let said = update.raw_json.get("needs")?.get("macos")?;
    let needs = said.as_str().and_then(Version::parse);
    if needs.is_none() {
        tracing::warn!("update check: the feed says {said} for the oldest macOS");
    }
    needs
}

/// Checks every feed and keeps the highest version on offer. Each check
/// uses the updater's default comparator (only a version newer than the
/// running one counts), so turning test builds off never goes back: a beta
/// stays until a stable release passes it. A feed that isn't there yet (the
/// stable feed before the first stable release: the updater's
/// `ReleaseNotFound`, from a 404) is empty, not an error. A feed that can't
/// be read (no network, a broken file) doesn't hide an update another one
/// has; with no update anywhere, that failure is said. `mac`: the macOS this
/// is (None on Windows): a version that needs a newer one doesn't count as an
/// offer, and is said only when there's nothing else.
pub async fn newest(updaters: &[Updater], mac: Option<Version>) -> Result<Newest, Error> {
    let mut best: Option<Update> = None;
    let mut too_new: Option<(String, Version)> = None;
    let mut answered = false;
    let mut failed = None;
    for updater in updaters {
        match updater.check().await {
            Ok(Some(u))
                if let (Some(mac), Some(needs)) = (mac, oldest_mac_for(&u))
                    && needs > mac =>
            {
                if too_new.as_ref().is_none_or(|(v, _)| higher(&u.version, v)) {
                    too_new = Some((u.version, needs));
                }
            }
            Ok(Some(u)) => {
                if best.as_ref().is_none_or(|b| higher(&u.version, &b.version)) {
                    best = Some(u);
                }
            }
            Ok(None) => answered = true,
            Err(Error::ReleaseNotFound) => {
                tracing::info!("update check: a feed has nothing published yet (only test builds so far)");
            }
            Err(e) => {
                failed.get_or_insert(e);
            }
        }
    }
    match (best, too_new, failed) {
        (Some(u), ..) => Ok(Newest::Update(Box::new(u))),
        (None, Some((version, needs)), _) => Ok(Newest::NeedsNewerMac { version, needs }),
        (None, None, Some(e)) => Err(e),
        (None, None, None) if answered => Ok(Newest::UpToDate),
        (None, None, None) => Ok(Newest::NothingYet),
    }
}

/// `a` is a higher version than `b` (semver: 0.5.0 is above 0.5.0-beta.2).
fn higher(a: &str, b: &str) -> bool {
    match (semver::Version::parse(a), semver::Version::parse(b)) {
        (Ok(a), Ok(b)) => a > b,
        (Ok(_), Err(_)) => true,
        _ => false,
    }
}

/// Checks the feeds and, when `download`, fetches and verifies the newest
/// update this computer can run (`mac`, as in [`newest`]). Errors come back as
/// a sentence for the window.
pub async fn fetch(
    updaters: &[Updater],
    download: bool,
    current: &str,
    mac: Option<Version>,
    mut on_percent: impl FnMut(u8),
) -> Result<Found, String> {
    let update = match newest(updaters, mac).await {
        Ok(Newest::UpToDate) => return Ok(Found::UpToDate),
        Ok(Newest::NothingYet) => return Ok(Found::NothingYet),
        Ok(Newest::NeedsNewerMac { version, needs }) => return Ok(Found::NeedsNewerMac { version, needs }),
        Ok(Newest::Update(u)) => *u,
        Err(e) => return Err(plain(&e, current)),
    };
    if !download {
        return Ok(Found::Available(update));
    }
    let mut got = 0usize;
    let bytes = update
        .download(
            |n, total| {
                got += n;
                if let Some(total) = total.filter(|t| *t > 0) {
                    on_percent(((got as u64 * 100) / total).min(100) as u8);
                }
            },
            || {},
        )
        .await
        .map_err(|e| plain(&e, current))?;
    Ok(Found::Ready(update, bytes))
}

/// The updater's errors in plain words.
pub fn plain(e: &Error, current: &str) -> String {
    let app = portal_core::consts::APP_NAME;
    match e {
        Error::Reqwest(_) | Error::Network(_) | Error::Http(_) => {
            format!("Couldn’t reach the update server. Check the internet connection; {app} tries again later.")
        }
        Error::Minisign(_)
        | Error::Base64(_)
        | Error::SignatureUtf8(_)
        | Error::SignedVersionMismatch { .. }
        | Error::MissingSignedVersion => format!(
            "The update didn’t download correctly, so it was thrown away. Nothing on this computer changed; {app} {current} keeps running and tries again later."
        ),
        Error::ReleaseNotFound
        | Error::TargetNotFound(_)
        | Error::TargetsNotFound(_)
        | Error::Serialization(_)
        | Error::Semver(_)
        | Error::UrlParse(_) => format!("The update information couldn’t be read. {app} tries again later."),
        other => format!("Couldn’t update ({other}). {app} {current} keeps running."),
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

impl Updates {
    pub fn new(current: String) -> Self {
        Self(Mutex::new(Inner {
            view: UpdateView {
                current,
                state: State::Idle,
                version: None,
                notes: None,
                dismissed: false,
                requested: false,
                checked_ms: None,
            },
            update: None,
            bytes: None,
            later: None,
            installing: false,
            writing: false,
            anyway: false,
        }))
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn view(&self) -> UpdateView {
        self.lock().view.clone()
    }
}

fn set(app: &AppHandle, f: impl FnOnce(&mut Inner)) {
    let Some(updates) = app.try_state::<Updates>() else { return };
    let view = {
        let mut inner = updates.lock();
        f(&mut inner);
        inner.view.dismissed = inner.view.version.is_some() && inner.later == inner.view.version;
        inner.view.clone()
    };
    if let Err(e) = app.emit(EVENT, &view) {
        tracing::warn!("emit failed: {e}");
    }
    let app2 = app.clone();
    let _ = app.run_on_main_thread(move || crate::tray::update_offer(&app2, &view));
}

/// Starts the quiet checks: soon after launch, then every few hours.
pub fn start(app: &AppHandle) {
    app.manage(Updates::new(app.package_info().version.to_string()));
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(FIRST_CHECK).await;
        loop {
            check(&app).await;
            tokio::time::sleep(CHECK_EVERY).await;
        }
    });
}

/// Checks now (also "Check for updates" in Settings). Leaves a download or
/// a ready update alone.
pub async fn check(app: &AppHandle) {
    let busy = app.try_state::<Updates>().is_some_and(|u| {
        matches!(
            u.lock().view.state,
            State::Checking | State::Downloading { .. } | State::Ready | State::Waiting { .. } | State::Installing
        )
    });
    if busy {
        return;
    }
    set(app, |i| i.view.state = State::Checking);
    let (auto, test_builds) = match app.try_state::<crate::bridge::Bridge>() {
        Some(b) => b.core.snapshot().await.map(|s| (s.me.auto_update, s.me.test_builds)).unwrap_or((true, false)),
        None => (true, false),
    };
    let current = app.package_info().version.to_string();
    let updaters = match updaters(app, test_builds) {
        Ok(u) => u,
        Err(e) => return set(app, |i| i.view.state = State::Failed { message: plain(&e, &current) }),
    };
    let progress_app = app.clone();
    let found = fetch(&updaters, auto, &current, portal_sys::host::macos(), |percent| {
        set(&progress_app, |i| i.view.state = State::Downloading { percent })
    })
    .await;
    set(app, |i| {
        i.view.checked_ms = Some(now_ms());
        match found {
            Ok(Found::UpToDate) => {
                i.view.state = State::UpToDate;
                i.view.version = None;
                i.view.notes = None;
            }
            Ok(Found::NothingYet) => {
                i.view.state = State::NothingYet;
                i.view.version = None;
                i.view.notes = None;
            }
            Ok(Found::NeedsNewerMac { version, needs }) => {
                i.view.state = State::NeedsNewer { needs: format!("macOS {needs}") };
                i.view.version = Some(version);
                i.view.notes = None;
                i.update = None;
            }
            Ok(Found::Available(update)) => {
                i.view.version = Some(update.version.clone());
                i.view.notes = update.body.clone();
                i.view.state = State::Available;
                i.update = Some(update);
            }
            Ok(Found::Ready(update, bytes)) => {
                i.view.version = Some(update.version.clone());
                i.view.notes = update.body.clone();
                i.view.state = State::Ready;
                i.update = Some(update);
                i.bytes = Some(bytes);
            }
            Err(message) => i.view.state = State::Failed { message },
        }
    });
    if let Some(v) = app.try_state::<Updates>().map(|u| u.view()) {
        tracing::info!("update check: {:?} {:?}", v.state, v.version);
    }
}

/// One updater per feed to check.
fn updaters(app: &AppHandle, test_builds: bool) -> Result<Vec<Updater>, Error> {
    feeds(test_builds).iter().map(|feed| app.updater_builder().endpoints(vec![feed.parse()?])?.build()).collect()
}

/// Something typed on the Shelf would be lost, or no more.
pub fn writing(app: &AppHandle, on: bool) {
    if let Some(updates) = app.try_state::<Updates>() {
        updates.lock().writing(on);
    }
}

/// Is there something typed on the Shelf that would be lost?
pub fn unkept(app: &AppHandle) -> bool {
    app.try_state::<Updates>().is_some_and(|updates| updates.lock().writing)
}

/// "Restart to update" / "Update and restart". During a transfer it waits.
/// `anyway`: the window has asked about a note that isn't kept.
pub async fn restart(app: &AppHandle, anyway: bool) {
    set(app, |i| {
        i.anyway = anyway;
        i.view.requested = true;
        i.later = None;
    });
    if let Some(peer) = running_transfer(app).await {
        tracing::info!("update waits for the transfer with {peer}");
        return set(app, |i| i.view.state = State::Waiting { peer });
    }
    install_now(app).await;
}

/// "Later": no notice for this version (Settings still offers it).
pub fn later(app: &AppHandle) {
    set(app, |i| {
        i.later = i.view.version.clone();
        i.view.requested = false;
        // Not restarting after the transfer either.
        if matches!(i.view.state, State::Waiting { .. }) {
            i.view.state = if i.bytes.is_some() { State::Ready } else { State::Available };
        }
    });
}

/// The bridge calls this on every snapshot: a restart that was waiting for
/// a transfer goes ahead once nothing is moving.
pub fn on_snapshot(app: &AppHandle, s: &portal_core::events::Snapshot) {
    let waiting = app.try_state::<Updates>().is_some_and(|u| matches!(u.lock().view.state, State::Waiting { .. }));
    if waiting && !moving(s) {
        let app = app.clone();
        tauri::async_runtime::spawn(async move { install_now(&app).await });
    }
}

/// A transfer is offered, preparing or running (a paused one resumes after
/// a restart, so it doesn't count).
fn moving(s: &portal_core::events::Snapshot) -> bool {
    !moving_with(s).is_empty()
}

/// The devices transfers are moving with (any number at once).
fn moving_with(s: &portal_core::events::Snapshot) -> Vec<String> {
    use portal_core::events::TransferPhase::*;
    s.transfers
        .iter()
        .filter(|t| matches!(t.phase, Preparing | Offered | Running))
        .map(|t| t.peer_name.clone())
        .collect()
}

/// "Desk PC", "Desk PC and MacBook Air", "Desk PC, MacBook Air and Studio"
pub fn names(list: &[String]) -> String {
    match list {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

async fn running_transfer(app: &AppHandle) -> Option<String> {
    let bridge = app.try_state::<crate::bridge::Bridge>()?;
    let s = bridge.core.snapshot().await.ok()?;
    let with = moving_with(&s);
    (!with.is_empty()).then(|| names(&with))
}

async fn install_now(app: &AppHandle) {
    let current = app.package_info().version.to_string();
    let (update, bytes) = {
        let Some(u) = app.try_state::<Updates>() else { return };
        let mut inner = u.lock();
        if inner.installing || inner.update.is_none() {
            return;
        }
        inner.installing = true;
        (inner.update.clone(), inner.bytes.take())
    };
    let Some(update) = update else { return };
    let fail = |app: &AppHandle, bytes: Option<Vec<u8>>, message: String| {
        set(app, |i| {
            i.installing = false;
            if bytes.is_some() {
                i.bytes = bytes;
            }
            i.view.state = State::Failed { message }
        })
    };
    let bytes = match bytes {
        Some(b) => b,
        None => {
            set(app, |i| i.view.state = State::Downloading { percent: 0 });
            let progress_app = app.clone();
            let mut got = 0usize;
            let downloaded = update
                .download(
                    |n, total| {
                        got += n;
                        if let Some(total) = total.filter(|t| *t > 0) {
                            let percent = ((got as u64 * 100) / total).min(100) as u8;
                            set(&progress_app, |i| i.view.state = State::Downloading { percent });
                        }
                    },
                    || {},
                )
                .await;
            match downloaded {
                Ok(b) => b,
                Err(e) => return fail(app, None, plain(&e, &current)),
            }
        }
    };
    // A transfer may have started while it downloaded: wait for it.
    if let Some(peer) = running_transfer(app).await {
        tracing::info!("update waits for the transfer with {peer}");
        return set(app, |i| {
            i.installing = false;
            i.bytes = Some(bytes);
            i.view.state = State::Waiting { peer };
        });
    }
    // A note may have been begun while it waited or downloaded. Ithmo never
    // restarts over one by itself, and it doesn't wait for the note to go
    // either: somebody who clears it to begin anew would be cut off.
    if app.try_state::<Updates>().is_some_and(|u| u.lock().would_lose_a_note()) {
        tracing::info!("update put off: something on the Shelf isn't kept yet");
        return set(app, |i| i.offer_again(bytes));
    }
    set(app, |i| i.view.state = State::Installing);
    // Windows: the installer closes this process itself, so stop the core
    // cleanly first. macOS: the new bundle replaces this one on disk (this
    // process keeps running), and the core stops just before the restart.
    if cfg!(windows) {
        stop_core(app).await;
        // (the installer's start ends this process at once, past everything a clean end does)
        #[cfg(windows)]
        crate::webviews::let_go();
    }
    if let Err(e) = update.install(&bytes) {
        tracing::warn!("update install failed: {e}");
        if cfg!(windows) {
            // The core is stopped: start again on the version that's here.
            crate::shell::QUITTING.store(true, std::sync::atomic::Ordering::SeqCst);
            app.restart();
        }
        return fail(app, Some(bytes), plain(&e, &current));
    }
    tracing::info!("installed {}; restarting", update.version);
    stop_core(app).await;
    crate::shell::QUITTING.store(true, std::sync::atomic::Ordering::SeqCst);
    app.restart();
}

/// Stop the core cleanly for the update: transfers under way pause and say
/// "update", so they continue by themselves after the restart (Mission 05
/// §1.4; a plain quit asks first).
async fn stop_core(app: &AppHandle) {
    if let Some(bridge) = app.try_state::<crate::bridge::Bridge>() {
        let why = portal_core::transfer::journal::Stopped::Update;
        let _ = portal_core::in_time::within(Duration::from_secs(4), bridge.core.shutdown_for(why)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Mission 11 §13: an update never loses what's typed on the Shelf.
    #[test]
    fn a_note_that_is_not_kept_holds_an_update_unless_somebody_said_anyway() {
        let updates = Updates::new("0.6.0".into());
        let mut i = updates.lock();
        assert!(!i.would_lose_a_note(), "nothing is typed");
        i.writing(true);
        assert!(i.would_lose_a_note());
        i.anyway = true;
        assert!(!i.would_lose_a_note(), "Restart anyway");
        // That was about the note that was there. It was kept, and there's another
        i.writing(false);
        i.writing(true);
        assert!(i.would_lose_a_note(), "a new note isn't let go of by an old answer");
    }

    #[test]
    fn an_update_that_was_put_off_is_offered_again_as_it_was() {
        let updates = Updates::new("0.6.0".into());
        let mut i = updates.lock();
        i.view.state = State::Waiting { peer: "Desk PC".into() };
        (i.view.requested, i.installing) = (true, true);
        i.offer_again(vec![1, 2, 3]);
        assert_eq!(i.view.state, State::Ready);
        assert_eq!(i.bytes, Some(vec![1, 2, 3]), "it isn't downloaded again");
        assert!(!i.installing && !i.view.requested, "nothing is under way: a press starts it");
    }
}
