//! Prints what's on the clipboard by name only, as one JSON line: every
//! format (Windows) or type (macOS), the two "Can…" DWORDs on Windows, the
//! app that put it there, the app in front (macOS) or the clipboard's owner
//! (Windows), the kind of page a browser says it's from ("https:", never the
//! address), and what Ithmo would make of it ("private" with the marker,
//! "files", "contents" or "empty"). Never the content.
//!
//!   cargo run -p portal-sys --example clip_formats            # once
//!   cargo run -p portal-sys --example clip_formats -- --watch # a line per change, until Ctrl+C
//!
//! `--watch` is for Mission 08 §1.1: copy a password every way an app offers
//! (Copy Password, select and ⌘C, the menu-bar extension) and see which ways
//! carry a private mark. Each line has the change count and the time since
//! the last change, so a clipboard that goes back to an earlier copy shows up
//! as a second line within a second. `scripts/browser-markers.mjs` runs the
//! single form after each browser copy (Mission 04 §4.3).

use std::time::{Duration, Instant};

fn quote(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

fn line(count: Option<(u64, Option<Duration>)>) -> String {
    let f = portal_sys::clipboard::formats();
    let verdict = match portal_sys::clipboard::read() {
        portal_sys::clipboard::Read::Private { marker, .. } => format!("private: {marker}"),
        portal_sys::clipboard::Read::Files(p) => format!("files: {}", p.len()),
        portal_sys::clipboard::Read::Contents { ours: true, .. } => "contents (Ithmo's own)".into(),
        portal_sys::clipboard::Read::Contents { contents, beside, .. } => {
            let app = portal_sys::clipboard::source_app();
            {
                use portal_sys::clipboard::browser::{Made, held_back};
                let made = if cfg!(windows) { Made::In(app.as_deref()) } else { Made::Near(app.as_deref()) };
                held_back(made, &beside, contents.text.as_deref(), contents.only_a_picture())
            }
            .map_or("contents".into(), |why| format!("held back: {why}"))
        }
        portal_sys::clipboard::Read::Empty => "empty".into(),
        portal_sys::clipboard::Read::Busy => "busy".into(),
    };
    let names: Vec<String> = f.names.iter().map(|n| quote(n)).collect();
    let opt = |v: Option<u32>| v.map_or("null".to_owned(), |v| v.to_string());
    let opt_s = |v: Option<String>| v.map_or("null".to_owned(), |s| quote(&s));
    let change = match count {
        Some((n, since)) => {
            format!("\"change\":{n},\"afterMs\":{},", since.map_or("null".to_owned(), |d| d.as_millis().to_string()))
        }
        None => format!("\"change\":{},", portal_sys::clipboard::change_count()),
    };
    format!(
        "{{{change}\"formats\":[{}],\"canIncludeInClipboardHistory\":{},\"canUploadToCloudClipboard\":{},\"source\":{},\"app\":{},\"page\":{},\"ithmo\":{}}}",
        names.join(","),
        opt(f.can_include_in_history),
        opt(f.can_upload_to_cloud),
        opt_s(f.source),
        opt_s(portal_sys::clipboard::source_app()),
        opt_s(f.page),
        quote(&verdict)
    )
}

fn main() {
    if !std::env::args().any(|a| a == "--watch") {
        println!("{}", line(None));
        return;
    }
    let mut seen = portal_sys::clipboard::change_count();
    let mut last: Option<Instant> = None;
    eprintln!("Watching the clipboard (names only, never what's copied). Ctrl+C to stop.");
    loop {
        std::thread::sleep(Duration::from_millis(50));
        let now = portal_sys::clipboard::change_count();
        if now != seen {
            seen = now;
            let since = last.map(|t| t.elapsed());
            last = Some(Instant::now());
            println!("{}", line(Some((now, since))));
        }
    }
}
