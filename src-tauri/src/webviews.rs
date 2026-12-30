//! WebView2's own processes end with Ithmo (Mission 11 §12.1), and Ithmo's window outlives them
//! (Mission 12). Windows only.
//!
//! They draw Ithmo's windows. When Ithmo is ended or crashes they notice and go,
//! but one that hangs doesn't, and the next Ithmo's window would attach to it.
//! So the browser process, which starts all the others and is the same one for
//! every window, is put in a job that Windows ends together with Ithmo
//! (`portal_sys::process::EndsWithUs`; Ithmo itself never goes in, or the file
//! somebody opened from Received would end with it). WebView2 says itself which
//! process that is: nobody looks for it.
//!
//! A clean end lets go of them first: they still write down what the page keeps
//! (which tips were seen, say), up to some seconds after it was set. And an
//! update, or Ithmo starting itself again, may already be using them.
//!
//! If Windows won't do it, Ithmo runs as before and says so in the log; what
//! hangs is then cleared at the next start (`instance.rs`).
//!
//! And when they end or crash while Ithmo runs, its window would stay there and
//! nobody would draw it any more: empty, or black (Mission 12, item 32). WebView2
//! says when that happens, and the window is made anew: where it was, as large as
//! it was, and only on screen if it was. If it ends again and again, that's done more
//! and more slowly; but whoever opens the window gets it at once. And never while the
//! computer is being shut down: Windows ends WebView2 before Ithmo, and a window that's
//! being built would keep Ithmo from saying goodbye.

use std::time::Duration;

/// What's to be done when one of WebView2's processes has ended or hangs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mend {
    /// The one that starts all the others has gone: nothing draws any window of Ithmo's any more
    Windows,
    /// Only the one that draws the page
    Page,
    /// WebView2 sees to it itself; or it may still come round
    Nothing,
}

/// So soon again, and it's still the same page that doesn't answer (WebView2 says so every few seconds).
const STILL_HANGS: Duration = Duration::from_secs(30);

/// `kind`: `COREWEBVIEW2_PROCESS_FAILED_KIND`. `hung`: how long ago it last said that the page hangs.
fn mend(kind: i32, hung: Option<Duration>) -> Mend {
    match kind {
        0 => Mend::Windows,
        1 => Mend::Page,
        2 if hung.is_some_and(|ago| ago < STILL_HANGS) => Mend::Page,
        _ => Mend::Nothing,
    }
}

/// How long to wait before the windows are made anew (or the page is loaded again), when that has been done so
/// often within the last minute: something that ends again at once would otherwise be started again without end.
fn pause(lately: usize) -> Duration {
    match lately {
        0..=2 => Duration::ZERO,
        n => Duration::from_secs(10 * (n as u64 - 2)).min(Duration::from_secs(60)),
    }
}

#[cfg(windows)]
pub use imp::{OnlyOnce, end_with_ithmo, let_go, somebody_opens};

#[cfg(windows)]
mod imp {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant};

    use portal_sys::process::EndsWithUs;
    use tauri::plugin::{Builder, TauriPlugin};
    use tauri::{AppHandle, Manager, Webview, Wry};
    use tracing_subscriber::layer::{Context, Filter};
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2;
    use webview2_com::ProcessFailedEventHandler;

    use super::{Mend, mend, pause};
    use crate::shell::QUITTING;

    /// The browser process, and the job it's in. A new one gets a new job: the old one's may still have
    /// helpers in it that are just going, and Windows then says no to another.
    static IN: Mutex<Option<(u32, EndsWithUs)>> = Mutex::new(None);
    static APP: OnceLock<AppHandle> = OnceLock::new();

    /// Hears of every window's web view, whoever builds it. (WebView2 starts a new
    /// browser process if the first one crashed: the next window brings it in.)
    pub fn end_with_ithmo() -> TauriPlugin<Wry> {
        Builder::new("webview-helpers")
            .on_webview_ready(|webview| {
                let _ = APP.set(webview.app_handle().clone());
                let label = webview.label().to_owned();
                asked(&webview, move |view| {
                    let mut browser = 0u32;
                    // SAFETY: WebView2's own interface, on the thread it belongs to.
                    match unsafe { view.BrowserProcessId(&mut browser) } {
                        Ok(()) => take_in(browser),
                        Err(e) => {
                            tracing::warn!(target: "launch", "WebView2 doesn’t say which process it is: {e}")
                        }
                    }
                    if let Err(e) = hear_of_its_end(view, label) {
                        tracing::warn!(target: "launch", "WebView2 doesn’t say when it ends: {e}");
                    }
                });
            })
            .build()
    }

    /// Does this with WebView2's own object, on the window thread.
    fn asked(webview: &Webview, what: impl FnOnce(&ICoreWebView2) + Send + 'static) {
        let done = webview.with_webview(move |view| {
            // SAFETY: WebView2's own interface, on the thread it belongs to.
            match unsafe { view.controller().CoreWebView2() } {
                Ok(view) => what(&view),
                Err(e) => tracing::warn!(target: "launch", "WebView2 doesn’t say which process it is: {e}"),
            }
        });
        if let Err(e) = done {
            tracing::warn!(target: "launch", "WebView2 couldn’t be asked which process it is: {e}");
        }
    }

    fn take_in(browser: u32) {
        let mut there = IN.lock().unwrap_or_else(|e| e.into_inner());
        if there.as_ref().is_some_and(|(pid, _)| *pid == browser) {
            return;
        }
        let job = match EndsWithUs::new() {
            Ok(job) => job,
            Err(e) => return tracing::warn!(target: "launch", "WebView2 can’t be tied to Ithmo: {e}"),
        };
        match job.take_in(browser) {
            Ok(()) => {
                // (what's left of the one before ends with its job)
                *there = Some((browser, job));
                tracing::info!(target: "launch", "WebView2 (process {browser}) ends with Ithmo");
            }
            Err(e) => {
                tracing::warn!(target: "launch", "WebView2 (process {browser}) can’t be tied to Ithmo: {e}")
            }
        }
    }

    /// Ithmo ends in good order, or hands over to an update.
    pub fn let_go() {
        if let Some((_, job)) = &*IN.lock().unwrap_or_else(|e| e.into_inner())
            && let Err(e) = job.let_go()
        {
            tracing::warn!(target: "launch", "WebView2 is still tied to Ithmo: {e}");
        }
    }

    // ---- When they end while Ithmo runs ------------------------------------------

    /// When it last said that a page hangs
    static HUNG: Mutex<Option<Instant>> = Mutex::new(None);

    /// How often this was done within the last minute, and that it's done once more.
    fn once_more(done: &Mutex<Vec<Instant>>) -> usize {
        let mut done = done.lock().unwrap_or_else(|e| e.into_inner());
        done.retain(|at| at.elapsed() < Duration::from_secs(60));
        done.push(Instant::now());
        done.len() - 1
    }

    /// When somebody last opened the window.
    static OPENED: Mutex<Option<Instant>> = Mutex::new(None);

    /// Waits that long; or until somebody opens the window, for whom it's done at once.
    async fn wait(so_long: Duration) {
        let began = Instant::now();
        let opened = || OPENED.lock().unwrap_or_else(|e| e.into_inner()).is_some_and(|at| at >= began);
        while began.elapsed() < so_long && !opened() {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    fn hear_of_its_end(view: &ICoreWebView2, label: String) -> windows::core::Result<()> {
        let hears = ProcessFailedEventHandler::create(Box::new(move |_, what| {
            let mut kind = Default::default();
            if let Some(what) = what {
                // SAFETY: WebView2's own object, while it tells of it.
                unsafe { what.ProcessFailedKind(&mut kind)? };
            }
            let hung = (kind.0 == 2)
                .then(|| HUNG.lock().unwrap_or_else(|e| e.into_inner()).replace(Instant::now()))
                .flatten()
                .map(|at| at.elapsed());
            let mend = mend(kind.0, hung);
            tracing::warn!(target: "launch", "one of WebView2’s processes has ended or hangs: kind {} ({label})", kind.0);
            match (mend, APP.get()) {
                (Mend::Windows, Some(app)) => anew(app, "WebView2 has ended"),
                (Mend::Page, Some(app)) => load_again(app, &label),
                _ => {}
            }
            Ok(())
        }));
        let mut token = 0i64;
        // SAFETY: the handler is WebView2's from here on, and `token` is ours.
        unsafe { view.add_ProcessFailed(&hears, &mut token) }
    }

    /// The pages that are about to be loaded again, by the names of their windows.
    static LOADING: Mutex<Vec<String>> = Mutex::new(Vec::new());
    static LOADED: Mutex<Vec<Instant>> = Mutex::new(Vec::new());

    fn load_again(app: &AppHandle, label: &str) {
        let mut loading = LOADING.lock().unwrap_or_else(|e| e.into_inner());
        if loading.iter().any(|l| l == label) {
            return;
        }
        loading.push(label.to_owned());
        let (app, label) = (app.clone(), label.to_owned());
        tauri::async_runtime::spawn(async move {
            wait(pause(once_more(&LOADED))).await;
            on_the_window_thread(&app, move |app| {
                LOADING.lock().unwrap_or_else(|e| e.into_inner()).retain(|l| *l != label);
                // (none by that name: it has been made anew meanwhile, or it's closed)
                let Some(window) = app.get_webview_window(&label) else { return };
                let _ = window.with_webview(|view| {
                    // SAFETY: WebView2's own interface, on the thread it belongs to.
                    match unsafe { view.controller().CoreWebView2().and_then(|v| v.Reload()) } {
                        Ok(()) => tracing::info!(target: "launch", "the page is loaded again"),
                        Err(e) => tracing::warn!(target: "launch", "the page couldn’t be loaded again: {e}"),
                    }
                });
            })
            .await;
        });
    }

    /// It's being done already. (Each window hears of the same end.)
    static UNDER_WAY: AtomicBool = AtomicBool::new(false);
    static DONE: Mutex<Vec<Instant>> = Mutex::new(Vec::new());
    /// Somebody has opened the window while there was none. True: with the keyboard.
    static WANTED: Mutex<Option<bool>> = Mutex::new(None);

    /// Somebody opens the window (or something brings it forward: not `front`). True: there's none at the
    /// moment, or one that nobody draws any more. It's made now, and comes as they want it.
    pub fn somebody_opens(app: &AppHandle, front: bool) -> bool {
        *OPENED.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
        let there = app.get_webview_window(crate::shell::MAIN).is_some();
        if there && !UNDER_WAY.load(Ordering::SeqCst) {
            return false;
        }
        let mut wanted = WANTED.lock().unwrap_or_else(|e| e.into_inner());
        *wanted = Some(front || wanted.unwrap_or(false));
        drop(wanted);
        // (the last time it couldn't be made)
        anew(app, "somebody opens it");
        true
    }

    /// Not while the computer is being shut down. If somebody stops that, it goes on.
    async fn after_the_session() {
        while portal_sys::one::session_ends() {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }

    /// All of Ithmo's windows again: from any thread, and at once.
    fn anew(app: &AppHandle, why: &'static str) {
        if QUITTING.load(Ordering::SeqCst) || UNDER_WAY.swap(true, Ordering::SeqCst) {
            return;
        }
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            wait(pause(once_more(&DONE))).await;
            after_the_session().await;
            let was = on_the_window_thread(&app, |app| {
                let (accept, was) = (crate::shell::close_accept(app), crate::window::take_down(app));
                crate::popup::take_down(app);
                (accept, was)
            })
            .await;
            let Some((accept, was)) = was else { return UNDER_WAY.store(false, Ordering::SeqCst) };
            let (mut why_not, mut failed) = (String::new(), 0);
            for _ in 0..500 {
                tokio::time::sleep(Duration::from_millis(10)).await;
                after_the_session().await;
                // (their names are free once the framework has heard that they're gone)
                let built = on_the_window_thread(&app, move |app| {
                    if app.get_webview_window(crate::shell::MAIN).is_some() {
                        return None;
                    }
                    // (Nothing is locked while it's built: that lets other messages through, and with them
                    // somebody who opens the window)
                    let wish = || WANTED.lock().unwrap_or_else(|e| e.into_inner());
                    let wanted = *wish();
                    let built = crate::window::put_back(app, was, wanted).map_err(|e| e.to_string());
                    if built.is_ok() {
                        // (at once: should WebView2 end again now, that counts anew)
                        UNDER_WAY.store(false, Ordering::SeqCst);
                        let late = wish().take();
                        if late == Some(true) && late != wanted {
                            crate::window::show(app, "it was opened while it was made anew");
                        }
                        crate::popup::back_again(app);
                        if accept {
                            crate::shell::open_accept(app);
                        }
                    }
                    Some(built)
                });
                match built.await {
                    Some(None) => continue,
                    Some(Some(Ok(()))) => {
                        let errors = ERRORS.swap(0, Ordering::SeqCst);
                        tracing::warn!(target: "launch", "the window is made anew: {why} (calls that failed meanwhile: {errors})");
                        return;
                    }
                    Some(Some(Err(e))) => {
                        why_not = e;
                        failed += 1;
                        // (after a minute it won't come by itself. It's tried again when somebody opens it)
                        if failed == 60 {
                            break;
                        }
                        tokio::time::sleep(Duration::from_secs(1)).await;
                    }
                    None => break,
                }
            }
            UNDER_WAY.store(false, Ordering::SeqCst);
            // (else Ithmo is just ending)
            if !why_not.is_empty() {
                tracing::error!(target: "launch", "the window couldn’t be made anew: {why_not}");
            }
        });
    }

    async fn on_the_window_thread<T: Send + 'static>(
        app: &AppHandle,
        what: impl FnOnce(&AppHandle) -> T + Send + 'static,
    ) -> Option<T> {
        let (tx, rx) = tokio::sync::oneshot::channel();
        let handle = app.clone();
        app.run_on_main_thread(move || {
            let _ = tx.send(what(&handle));
        })
        .ok()?;
        rx.await.ok()
    }

    // ---- The error that every call gets then ----------------------------------------

    /// "The group or resource is not in the correct state": there's no WebView2 behind the window any more.
    const GONE: &str = "0x8007139F";
    static ERRORS: AtomicUsize = AtomicUsize::new(0);

    /// The log has that error once, and with the window that's made anew how often it came: 101 times in
    /// one minute on the owner's PC. And should nobody have said that WebView2 ended, this says it.
    pub struct OnlyOnce;

    struct Says(bool);
    impl tracing::field::Visit for Says {
        fn record_debug(&mut self, _: &tracing::field::Field, value: &dyn std::fmt::Debug) {
            self.0 |= format!("{value:?}").contains(GONE);
        }
    }

    impl<S> Filter<S> for OnlyOnce {
        fn enabled(&self, _: &tracing::Metadata<'_>, _: &Context<'_, S>) -> bool {
            true
        }
        fn event_enabled(&self, event: &tracing::Event<'_>, _: &Context<'_, S>) -> bool {
            if *event.metadata().level() != tracing::Level::ERROR {
                return true;
            }
            let mut says = Says(false);
            event.record(&mut says);
            if !says.0 {
                return true;
            }
            let first = ERRORS.fetch_add(1, Ordering::SeqCst) == 0;
            if first && let Some(app) = APP.get() {
                look(app.clone());
            }
            first
        }
    }

    /// Is WebView2 still there? If it isn't, the windows are made anew.
    fn look(app: AppHandle) {
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_millis(300)).await;
            if UNDER_WAY.load(Ordering::SeqCst) {
                return;
            }
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || {
                let Some(window) = handle.get_webview_window(crate::shell::MAIN) else { return };
                let _ = window.with_webview(move |view| {
                    let mut browser = 0u32;
                    // SAFETY: WebView2's own interface, on the thread it belongs to.
                    let there =
                        unsafe { view.controller().CoreWebView2().and_then(|v| v.BrowserProcessId(&mut browser)) };
                    match there {
                        Err(_) => anew(&handle, "WebView2 doesn’t answer"),
                        // (it was something else: the next one counts anew)
                        Ok(()) => ERRORS.store(0, Ordering::SeqCst),
                    }
                });
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_has_ended_decides_what_is_made_anew() {
        assert_eq!(mend(0, None), Mend::Windows, "the browser process");
        assert_eq!(mend(1, None), Mend::Page, "the one that draws the page");
        for kind in 3..=9 {
            assert_eq!(mend(kind, None), Mend::Nothing, "kind {kind}: WebView2 starts it again itself");
        }
    }

    #[test]
    fn a_page_that_hangs_gets_a_second_chance_and_no_third() {
        assert_eq!(mend(2, None), Mend::Nothing);
        assert_eq!(mend(2, Some(Duration::from_secs(8))), Mend::Page);
        assert_eq!(mend(2, Some(Duration::from_secs(600))), Mend::Nothing, "that was another time");
    }

    #[test]
    fn what_ends_again_and_again_is_not_started_again_without_end() {
        assert_eq!([0, 1, 2].map(pause), [Duration::ZERO; 3]);
        assert_eq!([3, 4, 5].map(|n| pause(n).as_secs()), [10, 20, 30]);
        assert_eq!(pause(1000).as_secs(), 60);
    }
}
