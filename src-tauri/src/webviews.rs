//! WebView2's own processes end with Ithmo (Mission 11 §12.1). Windows only.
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

use std::sync::{Mutex, OnceLock};

use portal_sys::process::EndsWithUs;
use tauri::Runtime;
use tauri::plugin::{Builder, TauriPlugin};

static JOB: OnceLock<Option<EndsWithUs>> = OnceLock::new();
/// The browser process that's in it
static IN: Mutex<u32> = Mutex::new(0);

fn job() -> Option<&'static EndsWithUs> {
    JOB.get_or_init(|| {
        EndsWithUs::new().inspect_err(|e| tracing::warn!(target: "launch", "WebView2 can’t be tied to Ithmo: {e}")).ok()
    })
    .as_ref()
}

/// Hears of every window's web view, whoever builds it. (WebView2 starts a new
/// browser process if the first one crashed: the next window brings it in.)
pub fn end_with_ithmo<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("webview-helpers")
        .on_webview_ready(|webview| {
            let asked = webview.with_webview(|view| {
                let mut browser = 0u32;
                // SAFETY: WebView2's own interface, on the thread it belongs to.
                let known = unsafe { view.controller().CoreWebView2().and_then(|w| w.BrowserProcessId(&mut browser)) };
                match known {
                    Ok(()) => take_in(browser),
                    Err(e) => tracing::warn!(target: "launch", "WebView2 doesn’t say which process it is: {e}"),
                }
            });
            if let Err(e) = asked {
                tracing::warn!(target: "launch", "WebView2 couldn’t be asked which process it is: {e}");
            }
        })
        .build()
}

fn take_in(browser: u32) {
    let mut there = IN.lock().unwrap_or_else(|e| e.into_inner());
    if *there == browser {
        return;
    }
    let Some(job) = job() else { return };
    match job.take_in(browser) {
        Ok(()) => {
            *there = browser;
            tracing::info!(target: "launch", "WebView2 (process {browser}) ends with Ithmo");
        }
        Err(e) => tracing::warn!(target: "launch", "WebView2 (process {browser}) can’t be tied to Ithmo: {e}"),
    }
}

/// Ithmo ends in good order, or hands over to an update.
pub fn let_go() {
    if let Some(Some(job)) = JOB.get()
        && let Err(e) = job.let_go()
    {
        tracing::warn!(target: "launch", "WebView2 is still tied to Ithmo: {e}");
    }
}
