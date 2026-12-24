//! The end-to-end test's way into the page on macOS (Mission 11 §1.1), where no WebDriver can
//! drive the window of an app: `e2e/lib/remote.mjs` sends a script, it runs in the page, and
//! what it returns goes back.
//!
//! Whoever gets in here can do all the window can: read the Shelf, pair, send files. So:
//!
//! - it's behind the feature `e2e-remote`. Only e2e.yml names it (`e2e/lib/remote.test.mjs`
//!   holds the other workflows to that), and a release build with it doesn't compile (`lib.rs`);
//! - it starts only in a build made on GitHub's computers, and only when `ITHMO_E2E_REMOTE`
//!   asks for it;
//! - it listens on 127.0.0.1 only, on a port the system picks, and serves one at a time;
//! - the first line it hears has to be the token: 32 random bytes, new at every start, told on
//!   standard output (to whoever started Ithmo) and nowhere else, not in the log. A web page
//!   that tries the port, or anybody else, is hung up on without a word;
//! - the page can't reach it. What a script returns comes back through the web view itself, so
//!   there's no command for it that anything in the page could call.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::mpsc;
use std::time::Duration;

use serde_json::json;
use tauri::{AppHandle, Manager};

/// The longest line it takes (the test's scripts are a few KB)
const LONGEST: u64 = 1024 * 1024;
/// Who doesn't show the token in this time is hung up on, so nobody holds the line
const PATIENCE: Duration = Duration::from_secs(5);
/// The window thread is busy for a moment now and then (a system dialog, a slow start)
const ANSWERS_WITHIN: Duration = Duration::from_secs(20);

#[derive(serde::Deserialize)]
struct Ask {
    id: u64,
    /// "main", "accept" or "popup"; or "panel": no script then, but where the pop-up's panel is
    window: String,
    script: String,
}

pub fn start(app: &AppHandle) {
    if !crate::login_item::available() || std::env::var_os("ITHMO_E2E_REMOTE").is_none() {
        return;
    }
    let opened = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).and_then(|l| Ok((l.local_addr()?.port(), token()?, l)));
    let (port, token, listener) = match opened {
        Ok(opened) => opened,
        // (for the test's own output: this is in no build that anybody gets, so its log needs no sentence for it)
        Err(e) => return eprintln!("the end-to-end test can't get in: {e}"),
    };
    println!("e2e-remote {port} {token}");
    let app = app.clone();
    std::thread::spawn(move || {
        for client in listener.incoming().flatten() {
            let _ = serve(&client, &token, |ask| run(&app, ask));
        }
    });
}

fn token() -> std::io::Result<String> {
    let mut bytes = [0u8; 32];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// One line in, one line out, until it hangs up or says something that isn't an `Ask`.
fn serve(mut client: &TcpStream, token: &str, run: impl Fn(&Ask) -> Result<String, String>) -> std::io::Result<()> {
    client.set_read_timeout(Some(PATIENCE))?;
    let mut lines = BufReader::new(client);
    let mut first = String::new();
    (&mut lines).take(token.len() as u64 + 1).read_line(&mut first)?;
    if !same(first.trim_end().as_bytes(), token.as_bytes()) {
        return Ok(());
    }
    client.set_read_timeout(None)?;
    client.set_nodelay(true)?;
    loop {
        let mut line = String::new();
        if (&mut lines).take(LONGEST).read_line(&mut line)? == 0 {
            return Ok(());
        }
        let ask: Ask = serde_json::from_str(&line)?;
        let answer = match run(&ask) {
            Ok(said) => json!({ "id": ask.id, "said": said }),
            Err(why) => json!({ "id": ask.id, "failed": why }),
        };
        writeln!(client, "{answer}")?;
    }
}

/// Looks at all of it, wherever it differs, so the time it takes tells nothing.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0, |differs, (x, y)| differs | (x ^ y)) == 0
}

/// What the script comes to, as JSON; nothing when it threw (the test's scripts catch that
/// themselves, and return a string).
fn run(app: &AppHandle, ask: &Ask) -> Result<String, String> {
    if ask.window == "panel" {
        return panel(app);
    }
    let page = app.get_webview_window(&ask.window).ok_or("there’s no such window")?;
    let (tx, rx) = mpsc::channel();
    let answer = move |said| {
        let _ = tx.send(said);
    };
    page.eval_with_callback(ask.script.as_str(), answer).map_err(|e| e.to_string())?;
    rx.recv_timeout(ANSWERS_WITHIN).map_err(|_| "the page didn’t answer".to_owned())
}

/// Where Ithmo's own pop-up is, as JSON; null when there hasn't been one yet.
fn panel(app: &AppHandle) -> Result<String, String> {
    let (tx, rx) = mpsc::channel();
    let look = move || {
        let _ = tx.send(crate::popup::stands());
    };
    app.run_on_main_thread(look).map_err(|e| e.to_string())?;
    let at = rx.recv_timeout(ANSWERS_WITHIN).map_err(|_| "Ithmo didn’t answer".to_owned())?;
    let said = at
        .map(|(shown, front, [x, y, w, h])| json!({ "shown": shown, "front": front, "x": x, "y": y, "w": w, "h": h }));
    Ok(json!(said).to_string())
}
