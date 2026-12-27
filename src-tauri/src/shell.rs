//! Windows of the app: how they look (Appearance), and the compact accept
//! window that the pop-up and the tray open. The main window is shown,
//! brought forward and hidden by `window.rs`, and nowhere else.

use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

use crate::window;

pub const MAIN: &str = "main";
pub const ACCEPT: &str = "accept";

/// Set by "Quit": the only way the app really exits.
pub static QUITTING: AtomicBool = AtomicBool::new(false);
/// An incoming offer is waiting for an answer (kept current by the bridge).
pub static OFFER_PENDING: AtomicBool = AtomicBool::new(false);

/// What the appearance code needs from the windows. Behind a trait so the
/// locking rules can be tested against a fake that behaves like the real
/// thing (Mission 10 §1.0): a call from another thread is only *posted* to the
/// window thread, a getter *waits* for it, and a change of the effective theme
/// is reported back on the window thread while that thread is handling the
/// call.
pub(crate) trait Windows {
    /// The OS draws the windows in this theme (None: follow the OS)
    fn set_theme(&self, theme: Option<tauri::Theme>);
    /// The theme the main window is drawn in now. Waits for the window thread.
    fn theme(&self) -> Option<tauri::Theme>;
    /// The native background, before the page paints
    fn paint(&self, rgb: (u8, u8, u8));
}

/// Settings → Appearance, as last applied to the windows
pub(crate) struct AppearanceState(std::sync::Mutex<Option<portal_core::model::Appearance>>);

/// What a window shows before its page paints, per theme: tokens.css's
/// `--window-first-paint` in each theme (windowConfig.test.ts keeps them in
/// step), so opening never flashes (Mission 09 §8.3).
pub const FIRST_PAINT_LIGHT: (u8, u8, u8) = (0xf7, 0xf6, 0xfa);
pub const FIRST_PAINT_DARK: (u8, u8, u8) = (0x05, 0x05, 0x05);

pub(crate) fn first_paint(theme: tauri::Theme) -> (u8, u8, u8) {
    if theme == tauri::Theme::Dark { FIRST_PAINT_DARK } else { FIRST_PAINT_LIGHT }
}

/// What a new window shows until its page has painted: the ground of the appearance that's set, or
/// under System the one the computer shows now (`computer`; None when no window could say).
pub(crate) fn opening_ground(
    appearance: portal_core::model::Appearance,
    computer: Option<tauri::Theme>,
) -> tauri::window::Color {
    let theme = theme_of(appearance).or(computer).unwrap_or(tauri::Theme::Light);
    let (r, g, b) = first_paint(theme);
    tauri::window::Color(r, g, b, 255)
}

impl AppearanceState {
    pub(crate) const fn new() -> Self {
        Self(std::sync::Mutex::new(None))
    }

    /// The OS draws every window (title bar, and what the page's
    /// `prefers-color-scheme` says) in the chosen appearance: System follows
    /// the OS, Light and Dark are fixed (Mission 04 §1.7). The native
    /// background follows too.
    pub(crate) fn apply_with(&self, w: &dyn Windows, appearance: portal_core::model::Appearance) {
        // The lock is for the compare-and-set only and is never held across a
        // call into the windows (Mission 10 §1.0): `set_theme` makes the window
        // thread report `ThemeChanged`, which comes back here to
        // `system_changed_with` and takes the lock, and `theme()` waits for that
        // same thread. Held across them, the two waited for each other: the
        // freeze on the PC when Appearance changed.
        {
            let mut last = self.0.lock().unwrap_or_else(|e| e.into_inner());
            if *last == Some(appearance) {
                return;
            }
            *last = Some(appearance);
        }
        w.set_theme(theme_of(appearance));
        let theme = theme_of(appearance).or_else(|| w.theme()).unwrap_or(tauri::Theme::Light);
        w.paint(first_paint(theme));
    }

    /// The OS switched between light and dark: with System, the native
    /// background follows (the page follows by itself)
    pub(crate) fn system_changed_with(&self, w: &dyn Windows, theme: tauri::Theme) {
        let last = *self.0.lock().unwrap_or_else(|e| e.into_inner());
        if matches!(last, None | Some(portal_core::model::Appearance::System)) {
            w.paint(first_paint(theme));
        }
    }

    pub(crate) fn current(&self) -> Option<portal_core::model::Appearance> {
        *self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The window was built in this appearance: nothing to change at start
    pub(crate) fn launched_in(&self, appearance: portal_core::model::Appearance) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(appearance);
    }
}

static APPEARANCE: AppearanceState = AppearanceState::new();

/// Every window the app has
struct AppWindows<'a>(&'a AppHandle);

impl Windows for AppWindows<'_> {
    fn set_theme(&self, theme: Option<tauri::Theme>) {
        for w in self.0.webview_windows().values() {
            let _ = w.set_theme(theme);
        }
    }
    fn theme(&self) -> Option<tauri::Theme> {
        self.0.get_webview_window(MAIN).and_then(|w| w.theme().ok())
    }
    fn paint(&self, rgb: (u8, u8, u8)) {
        // (the pop-up has no ground: what's behind it shows)
        for w in self.0.webview_windows().values().filter(|w| w.label() != crate::popup::LABEL) {
            let _ = w.as_ref().window().set_background_color(Some(tauri::window::Color(rgb.0, rgb.1, rgb.2, 255)));
        }
    }
}

/// One window, from its own event
struct OneWindow<'a>(&'a tauri::Window);

impl Windows for OneWindow<'_> {
    fn set_theme(&self, theme: Option<tauri::Theme>) {
        let _ = self.0.set_theme(theme);
    }
    fn theme(&self) -> Option<tauri::Theme> {
        self.0.theme().ok()
    }
    fn paint(&self, rgb: (u8, u8, u8)) {
        let _ = self.0.set_background_color(Some(tauri::window::Color(rgb.0, rgb.1, rgb.2, 255)));
    }
}

/// Where the launch guard lives (the data folder), set by the setup hook
static GUARD_DIR: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

pub fn set_guard_dir(dir: std::path::PathBuf) {
    let _ = GUARD_DIR.set(dir);
}

/// The window was built in this appearance (the setup hook): the first
/// snapshot then has nothing to change. System isn't recorded, so the first
/// snapshot still paints the native background for a dark OS.
pub fn launched_in(appearance: portal_core::model::Appearance) {
    if appearance != portal_core::model::Appearance::System {
        APPEARANCE.launched_in(appearance);
    }
}

/// The appearance the person last asked for, and whether a job to apply it is already on its way
/// to the window thread: every snapshot repeats the setting, and a window thread that is slow or
/// stuck must not collect a pile of jobs (and a quick Dark → Light → Dark must end on Dark).
static WANTED: std::sync::Mutex<Option<portal_core::model::Appearance>> = std::sync::Mutex::new(None);
static PENDING: AtomicBool = AtomicBool::new(false);

/// Settings → Appearance changed. Every native call is made on the window
/// thread, in one job, so nothing waits on it from another thread; the guard
/// marker is there while the job runs, so if it ever stops inside, the next
/// start sets the saved appearance aside (`launch::start_appearance`).
pub fn apply_appearance(app: &AppHandle, appearance: portal_core::model::Appearance) {
    *WANTED.lock().unwrap_or_else(|e| e.into_inner()) = Some(appearance);
    if APPEARANCE.current() == Some(appearance) && !PENDING.load(Ordering::SeqCst) {
        return;
    }
    // a job is already on its way and reads the newest value when it runs
    if PENDING.swap(true, Ordering::SeqCst) {
        return;
    }
    let app2 = app.clone();
    let queued = app.run_on_main_thread(move || {
        PENDING.store(false, Ordering::SeqCst);
        let Some(appearance) = *WANTED.lock().unwrap_or_else(|e| e.into_inner()) else { return };
        if APPEARANCE.current() == Some(appearance) {
            return;
        }
        let dir = GUARD_DIR.get();
        if let Some(dir) = dir {
            crate::launch::enter(dir, "switching the appearance");
        }
        crate::launch::step("appearance: switching");
        APPEARANCE.apply_with(&AppWindows(&app2), appearance);
        crate::launch::step("appearance: switched");
        if let Some(dir) = dir {
            crate::launch::leave(dir);
        }
    });
    if let Err(e) = queued {
        PENDING.store(false, Ordering::SeqCst);
        tracing::warn!(target: "launch", "couldn't queue the appearance change: {e}");
    }
}

pub fn system_theme_changed(window: &tauri::Window, theme: tauri::Theme) {
    APPEARANCE.system_changed_with(&OneWindow(window), theme);
}

pub(crate) fn theme_of(appearance: portal_core::model::Appearance) -> Option<tauri::Theme> {
    use portal_core::model::Appearance;
    match appearance {
        Appearance::System => None,
        Appearance::Light => Some(tauri::Theme::Light),
        Appearance::Dark => Some(tauri::Theme::Dark),
    }
}

/// The appearance the windows have now.
#[cfg(windows)]
pub fn appearance() -> portal_core::model::Appearance {
    APPEARANCE.current().unwrap_or_default()
}

/// "Bring Ithmo forward when something arrives" (Settings → General, kept
/// current by the bridge from the snapshot).
pub static BRING_FORWARD: AtomicBool = AtomicBool::new(true);

/// The compact accept / decline window (created on demand, one at a time).
pub fn open_accept(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(ACCEPT) {
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    let title = app.package_info().name.clone();
    // It shows at once, so it needs its ground from the start: without one the web view is white
    // until the page has painted, on a dark computer too (Mission 11 §10). The main window is always
    // there to say what the computer shows (hidden or not), and this is the window thread.
    let appearance = APPEARANCE.current().unwrap_or_default();
    let computer = app.get_webview_window(MAIN).and_then(|w| w.theme().ok());
    let window = WebviewWindowBuilder::new(app, ACCEPT, WebviewUrl::App("index.html?view=accept".into()));
    let built = crate::driveable(window)
        .title(title)
        .inner_size(440.0, 560.0)
        .resizable(false)
        .minimizable(false)
        .maximizable(false)
        .always_on_top(true)
        .center()
        .focused(true)
        .theme(theme_of(appearance))
        .background_color(opening_ground(appearance, computer))
        .build();
    if let Err(e) = built {
        tracing::warn!("couldn't open the accept window: {e}");
        window::show(app, "the small window didn’t open");
    }
}

/// Windows: the small window goes, because nothing draws it any more. Was it there?
#[cfg(windows)]
pub fn close_accept(app: &AppHandle) -> bool {
    app.get_webview_window(ACCEPT).is_some_and(|w| w.destroy().is_ok())
}

/// So long Ithmo may take when the computer is being shut down.
const SESSION_ENDS_WITHIN: std::time::Duration = std::time::Duration::from_millis(900);

/// The computer is being shut down or started again, or its person logs out; an installer that wants
/// Ithmo out of the way asks the same way. Nobody pressed Quit, and nobody is asked: the other computers
/// hear that Ithmo closes here, and what's under way is saved as with Quit. (Up to beta.5 only Quit did
/// that, and the other side spent over a minute on "Reconnecting".) On the window thread: when this
/// returns, the system ends the program.
pub fn session_ends(app: &AppHandle) {
    if QUITTING.swap(true, Ordering::SeqCst) {
        return; // it was quitting, or it's done
    }
    let began = std::time::Instant::now();
    crate::instance::ending();
    let mut done = false;
    if let Some(core) = app.try_state::<crate::bridge::Bridge>().map(|bridge| bridge.core.clone()) {
        let why = portal_core::transfer::journal::Stopped::Quit;
        let goodbye = core.shutdown_within(why, SESSION_ENDS_WITHIN);
        // (a core that's stuck holds nothing up either)
        done = tauri::async_runtime::block_on(portal_core::in_time::within(SESSION_ENDS_WITHIN, goodbye)) == Some(true);
    }
    tracing::info!(target: "launch", "the session is ending: {}", goodbye_in_words(done, began.elapsed()));
}

/// For the log: only a goodbye that was said counts as one.
fn goodbye_in_words(done: bool, took: std::time::Duration) -> String {
    let ms = took.as_millis();
    if done { format!("goodbye said in {ms} ms") } else { format!("not everything was said or saved after {ms} ms") }
}

/// Opens what the person most likely wants: the offer if one waits, else the
/// app. `why` is for the log.
pub fn open_for_attention(app: &AppHandle, why: &'static str) {
    if OFFER_PENDING.load(Ordering::SeqCst) && !window::visible(app) {
        open_accept(app);
    } else {
        window::show(app, why);
    }
}

/// Ithmo ends, whatever is typed in its window (`quit::pressed` asks first).
pub fn quit(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move { quits(&app).await });
}

/// The same, for whoever may wait for it ("Quit anyway", in the window).
pub async fn quits(app: &AppHandle) {
    if QUITTING.swap(true, Ordering::SeqCst) {
        return; // pressed twice
    }
    tracing::info!(target: "launch", "Quit was pressed");
    crate::instance::ending();
    // For whoever pressed it that was it: what's left to do takes up to 4 s, and nobody needs to see it
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        window::hide(&handle, "Quit");
        crate::tray::hide(&handle);
        crate::popup::hide();
    });
    // A transfer that's running pauses and saves where it got to, so it
    // continues after the next start (bounded: quitting never hangs, not even
    // while the core is stuck).
    let core = app.try_state::<crate::bridge::Bridge>().map(|bridge| bridge.core.clone());
    if let Some(core) = core {
        let _ = portal_core::in_time::within(std::time::Duration::from_secs(4), core.shutdown()).await;
    }
    app.exit(0);
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{self, Sender};
    use std::sync::{Arc, Mutex};
    use std::thread::{self, ThreadId};
    use std::time::Duration;

    use portal_core::model::Appearance;
    use tauri::Theme;

    use super::*;

    enum Msg {
        SetTheme(Option<Theme>),
        GetTheme(Sender<Theme>),
        Paint((u8, u8, u8)),
        /// The OS changed its own theme
        Os(Theme),
        Sync(Sender<()>),
    }

    /// A window thread like tao's on Windows. A call from another thread is
    /// posted to it (`set_theme`, `paint`); a getter waits for its answer
    /// (tauri-runtime-wry's `getter!` waits with no timeout); when the effective
    /// theme changes the window thread reports it, on itself, while it is still
    /// handling the call (`ThemeChanged` inside `set_theme`'s message).
    #[derive(Clone)]
    struct Fake {
        tx: Sender<Msg>,
        ui: Arc<Mutex<Option<ThreadId>>>,
        effective: Arc<Mutex<Theme>>,
        painted: Arc<Mutex<Vec<(u8, u8, u8)>>>,
    }

    impl Windows for Fake {
        fn set_theme(&self, theme: Option<Theme>) {
            let _ = self.tx.send(Msg::SetTheme(theme));
        }
        fn theme(&self) -> Option<Theme> {
            if Some(thread::current().id()) == *self.ui.lock().unwrap() {
                return Some(*self.effective.lock().unwrap());
            }
            let (tx, rx) = mpsc::channel();
            self.tx.send(Msg::GetTheme(tx)).ok()?;
            rx.recv().ok()
        }
        fn paint(&self, rgb: (u8, u8, u8)) {
            let _ = self.tx.send(Msg::Paint(rgb));
        }
    }

    struct Harness {
        fake: Fake,
        state: Arc<AppearanceState>,
    }

    impl Harness {
        /// `system`: what the OS is set to
        fn start(system: Theme) -> Self {
            let (tx, rx) = mpsc::channel();
            let fake = Fake {
                tx,
                ui: Arc::new(Mutex::new(None)),
                effective: Arc::new(Mutex::new(system)),
                painted: Arc::new(Mutex::new(Vec::new())),
            };
            let state = Arc::new(AppearanceState::new());
            let (f, st) = (fake.clone(), state.clone());
            thread::spawn(move || {
                *f.ui.lock().unwrap() = Some(thread::current().id());
                let mut preferred: Option<Theme> = None;
                let mut os = system;
                for msg in rx {
                    match msg {
                        Msg::SetTheme(t) => {
                            preferred = t;
                            let new = t.unwrap_or(os);
                            let changed = std::mem::replace(&mut *f.effective.lock().unwrap(), new) != new;
                            if changed {
                                st.system_changed_with(&f, new);
                            }
                        }
                        Msg::Os(t) => {
                            os = t;
                            if preferred.is_none() {
                                *f.effective.lock().unwrap() = t;
                                st.system_changed_with(&f, t);
                            }
                        }
                        Msg::GetTheme(reply) => {
                            let _ = reply.send(*f.effective.lock().unwrap());
                        }
                        Msg::Paint(rgb) => f.painted.lock().unwrap().push(rgb),
                        Msg::Sync(reply) => {
                            let _ = reply.send(());
                        }
                    }
                }
            });
            Self { fake, state }
        }

        /// Runs `job` on a worker thread (as the event forwarder does) and
        /// fails, instead of hanging the test run, if it doesn't finish.
        fn worker(&self, job: impl FnOnce(&AppearanceState, &Fake) + Send + 'static) {
            let (state, fake) = (self.state.clone(), self.fake.clone());
            let (done, finished) = mpsc::channel();
            thread::spawn(move || {
                job(&state, &fake);
                let _ = done.send(());
            });
            finished.recv_timeout(Duration::from_secs(3)).expect(
                "deadlock: the worker never finished, because the window thread was waiting for a lock the worker holds while waiting for the window thread",
            );
        }

        /// Waits until the window thread has handled everything sent so far
        fn settle(&self) {
            let (tx, rx) = mpsc::channel();
            self.fake.tx.send(Msg::Sync(tx)).unwrap();
            rx.recv_timeout(Duration::from_secs(3)).expect("the window thread stopped answering");
            thread::sleep(Duration::from_millis(20));
            let (tx, rx) = mpsc::channel();
            self.fake.tx.send(Msg::Sync(tx)).unwrap();
            rx.recv_timeout(Duration::from_secs(3)).expect("the window thread stopped answering");
        }

        fn last_paint(&self) -> Option<(u8, u8, u8)> {
            self.fake.painted.lock().unwrap().last().copied()
        }
    }

    /// The owner's freeze, Mission 10 §1.0: Light or Dark → System while the
    /// OS is dark changes the effective theme; the window thread reports that
    /// while it handles the call, and takes the same lock the caller holds
    /// while it waits for the window thread's answer.
    #[test]
    fn switching_back_to_system_never_deadlocks_the_window_thread() {
        let h = Harness::start(Theme::Dark);
        h.worker(|state, w| {
            state.apply_with(w, Appearance::Light);
            state.apply_with(w, Appearance::System);
        });
        h.settle();
        assert_eq!(h.last_paint(), Some(FIRST_PAINT_DARK), "System on a dark OS paints the dark ground");
    }

    #[test]
    fn every_switch_in_a_row_settles_on_the_last_one() {
        let h = Harness::start(Theme::Dark);
        h.worker(|state, w| {
            for a in [Appearance::Light, Appearance::Dark, Appearance::System, Appearance::Light, Appearance::System] {
                state.apply_with(w, a);
            }
        });
        h.settle();
        assert_eq!(h.state.current(), Some(Appearance::System));
        assert_eq!(h.last_paint(), Some(FIRST_PAINT_DARK));
        assert_eq!(*h.fake.effective.lock().unwrap(), Theme::Dark);
    }

    #[test]
    fn light_on_a_dark_os_paints_light_and_ignores_the_os() {
        let h = Harness::start(Theme::Dark);
        h.worker(|state, w| state.apply_with(w, Appearance::Light));
        h.settle();
        assert_eq!(h.last_paint(), Some(FIRST_PAINT_LIGHT));
        h.fake.tx.send(Msg::Os(Theme::Dark)).unwrap();
        h.settle();
        assert_eq!(h.last_paint(), Some(FIRST_PAINT_LIGHT), "a fixed appearance doesn't follow the OS");
    }

    #[test]
    fn system_follows_the_os_both_ways() {
        let h = Harness::start(Theme::Light);
        h.worker(|state, w| state.apply_with(w, Appearance::System));
        h.settle();
        assert_eq!(h.last_paint(), Some(FIRST_PAINT_LIGHT));
        h.fake.tx.send(Msg::Os(Theme::Dark)).unwrap();
        h.settle();
        assert_eq!(h.last_paint(), Some(FIRST_PAINT_DARK));
        h.fake.tx.send(Msg::Os(Theme::Light)).unwrap();
        h.settle();
        assert_eq!(h.last_paint(), Some(FIRST_PAINT_LIGHT));
    }

    #[test]
    fn applying_the_same_appearance_twice_does_nothing_the_second_time() {
        let h = Harness::start(Theme::Dark);
        h.worker(|state, w| {
            state.apply_with(w, Appearance::Dark);
            state.apply_with(w, Appearance::Dark);
        });
        h.settle();
        assert_eq!(h.fake.painted.lock().unwrap().len(), 1);
    }

    #[test]
    fn the_log_says_goodbye_only_when_it_was_said() {
        let ms = Duration::from_millis;
        assert_eq!(goodbye_in_words(true, ms(42)), "goodbye said in 42 ms");
        assert!(!goodbye_in_words(false, ms(900)).contains("goodbye"));
    }

    /// Mission 11 §10: a window that shows before its page has painted shows this
    #[test]
    fn a_new_window_opens_in_the_appearance_that_is_set_else_in_the_computers() {
        let solid = |(r, g, b): (u8, u8, u8)| tauri::window::Color(r, g, b, 255);
        assert_eq!(opening_ground(Appearance::System, Some(Theme::Dark)), solid(FIRST_PAINT_DARK));
        assert_eq!(opening_ground(Appearance::System, Some(Theme::Light)), solid(FIRST_PAINT_LIGHT));
        assert_eq!(opening_ground(Appearance::Dark, Some(Theme::Light)), solid(FIRST_PAINT_DARK));
        assert_eq!(opening_ground(Appearance::Light, Some(Theme::Dark)), solid(FIRST_PAINT_LIGHT));
        assert_eq!(opening_ground(Appearance::System, None), solid(FIRST_PAINT_LIGHT), "nobody could say");
    }
}
