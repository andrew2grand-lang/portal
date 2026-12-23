//! "Report a problem" (Mission 11 §11.2): a text file that a person can read,
//! and send to whoever gave them Ithmo. What they wrote; Ithmo's and the
//! systems' versions on both computers, and how they're connected; and the last
//! quarter of an hour of the technical log.
//!
//! **Hidden means hidden.** The log is full of names, addresses and paths, and
//! not all of them can be recognised: a file can be called anything. So this
//! goes the other way round and shows only what's known to say nothing about
//! anybody:
//!   - a line whose sentence is in `says.txt` is shown in the words that stand
//!     there. What else is in it is hidden behind a stand-in ("Computer B",
//!     "address 1", "file 1.jpg"), or shown because it looks exactly like a
//!     size, a number or a version;
//!   - of any other line only the words that Ithmo's own sentences are made of,
//!     and "…" for the rest.
//!
//! The same thing has the same stand-in all the way through. What the person
//! wrote stays as they wrote it.

mod hide;
mod says;

use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use hide::{Hider, computer_word};
use says::{Piece, SAYS};

use crate::consts::APP_NAME;
use crate::events::{LinkKind, PeerView, Snapshot};
use crate::model::{DeviceKind, Os};
use crate::node::Core;

/// How much of the log goes in
pub const LAST: Duration = Duration::from_secs(15 * 60);
/// A report is never larger than this (docs/REPORTS.md: the form that takes
/// them one day turns away what is); the oldest lines go first
pub const MOST: usize = 400 * 1024;
/// What a person can write
pub const MOST_WORDS: usize = 4000;
/// Its first line: what it is, and which form it has
pub const FIRST_LINE: &str = "Ithmo report, format 1";

/// What's known to be a name before a line is read.
#[derive(Clone, Debug, Default)]
pub struct Known {
    /// This computer first, then the ones it's paired with: "Computer A", "B" …
    pub computers: Vec<String>,
    /// What else one of those is called, and its place in that list: by
    /// itself, or before somebody gave it another name
    pub also: Vec<(String, usize)>,
    /// Others it has seen: they get a letter when they turn up
    pub others: Vec<String>,
    /// Folders it has sent or received
    pub folders: Vec<String>,
    /// What the person's own folder on this computer is called
    pub user: Option<String>,
}

// ---- The log -----------------------------------------------------------------

/// `2026-12-22T19:02:00.250000Z  INFO portal: link Connected to …`
struct Line<'t> {
    at_ms: u64,
    level: &'t str,
    /// Where in Ithmo it was written: a part of the core or the app
    target: &'t str,
    tag: &'t str,
    text: &'t str,
}

/// The parts of Ithmo that write to the log; and others that do, which are
/// named so that somebody knows where a line nobody can read came from
const OURS: &[&str] = &["portal", "launch", "window", "portal_core", "portal_sys", "portal_app_lib"];
const OTHERS: &[&str] =
    &["mdns_sd", "rustls", "tauri", "tauri_plugin_updater", "tao", "wry", "hyper", "reqwest", "tokio"];

impl<'t> Line<'t> {
    /// None: it doesn't begin like one (the rest of the one before it)
    fn read(line: &'t str) -> Option<Line<'t>> {
        let (stamp, rest) = line.split_once(' ')?;
        let at_ms = ms_of(stamp)?;
        let (level, rest) = rest.trim_start().split_once(' ')?;
        if !["ERROR", "WARN", "INFO", "DEBUG", "TRACE"].contains(&level) {
            return None;
        }
        let (target, message) = rest.split_once(": ").or_else(|| rest.strip_suffix(':').map(|t| (t, "")))?;
        let (tag, text) = match target {
            "portal" => message.split_once(' ').unwrap_or((message, "")),
            "launch" | "window" => (target, message),
            _ => ("log", message),
        };
        Some(Line { at_ms, level, target, tag, text })
    }

    fn part(&self) -> &'t str {
        self.target.split("::").next().unwrap_or_default()
    }

    /// What stands before it in a report: its tag, or which part of Ithmo it's from
    fn label(&self) -> &'t str {
        match self.part() {
            "portal" if SAYS.is_tag(self.tag) => self.tag,
            "portal" => "…",
            "launch" | "window" => self.tag,
            p if OURS.contains(&p) => {
                let last = self.target.rsplit("::").next().unwrap_or_default();
                let module = last.bytes().all(|c| c.is_ascii_lowercase() || c == b'_') && last.len() <= 12;
                if module && last != p { last } else { "app" }
            }
            p if OTHERS.contains(&p) => p,
            _ => "other",
        }
    }
}

/// The log from `since_ms` on, a line for each of its lines, with everything
/// private hidden. Its times are shown `utc_offset_min` from UTC.
pub fn hide(log: &str, known: &Known, since_ms: u64, utc_offset_min: i32) -> String {
    hidden(log, &mut Hider::new(known), since_ms, utc_offset_min).join("\n") + "\n"
}

fn hidden(log: &str, hider: &mut Hider, since_ms: u64, utc_offset_min: i32) -> Vec<String> {
    let mut lines: Vec<Option<Line>> = Vec::new();
    let mut before = true;
    for l in log.lines() {
        let line = Line::read(l);
        before = line.as_ref().map_or(before, |l| l.at_ms < since_ms);
        // (the rest of a line goes where its beginning goes; one mark says it all)
        if !before && (line.is_some() || !matches!(lines.last(), Some(None))) {
            lines.push(line);
        }
    }
    // First what the lines say about each other: a name in one may turn up in another
    let read: Vec<Option<Vec<Piece<&str>>>> = lines
        .iter()
        .map(|l| {
            let l = l.as_ref().filter(|l| OURS.contains(&l.part()))?;
            let read = SAYS.read(l.tag, l.text, &|name| hider.is_computer(name))?;
            hider.learn(l.tag, &read);
            Some(read)
        })
        .collect();
    lines
        .iter()
        .zip(read)
        .map(|(line, read)| {
            let Some(l) = line else { return "…".to_owned() };
            // (read again with what's known by now: "Desk to Desk PC" was a guess the first time)
            let read = read.and_then(|_| SAYS.read(l.tag, l.text, &|name| hider.is_computer(name)));
            let said = match read {
                Some(read) => hider.line(&read),
                None => hider.words(l.text, false),
            };
            let level = match l.level {
                "ERROR" => "error: ",
                "WARN" => "warning: ",
                _ => "",
            };
            format!("{}  {:<9}  {level}{said}", clock(l.at_ms, utc_offset_min), l.label()).trim_end().to_owned()
        })
        .collect()
}

/// Is there a sentence for this line of the log? (For the tests.)
#[doc(hidden)]
pub fn knows(line: &str) -> bool {
    Line::read(line).is_some_and(|l| OURS.contains(&l.part()) && SAYS.read(l.tag, l.text, &|_| false).is_some())
}

/// One of the words Ithmo's own sentences are made of? (For the tests.)
#[doc(hidden)]
pub fn is_word(word: &str) -> bool {
    SAYS.is_word(says::core(word)) || says::is_unit(word)
}

/// Every sentence, each {Thing} by its kind. (For the tests.)
#[doc(hidden)]
pub fn sentences() -> Vec<String> {
    SAYS.all()
}

/// The end of the log files in `dir`, the older one first: Ithmo starts a new
/// one when the old one has grown large.
pub fn read_log(dir: &Path, files: &[&str]) -> std::io::Result<String> {
    /// (a quarter of an hour is a small part of this)
    const END: u64 = 2 * 1024 * 1024;
    let mut out = String::new();
    let mut failed = None;
    for name in files {
        let end = || -> std::io::Result<Vec<u8>> {
            let mut f = std::fs::File::open(dir.join(name))?;
            let from = f.metadata()?.len().saturating_sub(END);
            f.seek(SeekFrom::Start(from))?;
            let mut bytes = Vec::new();
            f.read_to_end(&mut bytes)?;
            Ok(bytes)
        };
        match end() {
            Ok(bytes) => out.push_str(&String::from_utf8_lossy(&bytes)),
            Err(e) => failed = Some(e),
        }
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
    }
    match failed {
        Some(e) if out.is_empty() => Err(e),
        _ => Ok(out),
    }
}

// ---- The report --------------------------------------------------------------

/// What a report is made of.
pub struct Report<'t> {
    /// What the person wrote
    pub what: &'t str,
    /// Both computers, as the window shows them
    pub now: &'t Snapshot,
    pub known: Known,
    /// The technical log, as it is; None when it isn't to go in
    pub log: Option<Result<String, String>>,
    pub at_ms: u64,
    /// This computer's clock, from UTC
    pub utc_offset_min: i32,
}

impl Report<'_> {
    pub fn text(&self) -> String {
        let mut hider = Hider::new(&self.known);
        let since = self.at_ms.saturating_sub(LAST.as_millis() as u64);
        let mut lines = match &self.log {
            Some(Ok(log)) => hidden(log, &mut hider, since, self.utc_offset_min),
            _ => Vec::new(),
        };

        let what: String =
            self.what.trim().chars().filter(|c| !c.is_control() || *c == '\n').take(MOST_WORDS).collect();
        let mut out = format!("{FIRST_LINE}\n{}\n\nWHAT HAPPENED\n", when(self.at_ms, self.utc_offset_min));
        out += if what.is_empty() { "(nothing was written)" } else { &what };
        out += "\n\nTHE COMPUTERS\n";
        for line in self.computers(&hider) {
            out += &line;
            out.push('\n');
        }
        out += "\nTHE TECHNICAL LOG";
        match &self.log {
            None => out += "\n(it wasn’t added)\n",
            Some(Err(why)) => {
                out += "\n(it couldn’t be read: ";
                out += &hider.words(why, false);
                out += ")\n";
            }
            Some(Ok(_)) => {
                out += &format!(", THE LAST {} MINUTES\n", LAST.as_secs() / 60);
                out += "Names, addresses and file names are hidden. “Computer B”, “address 1” or “file 1.jpg” is the same one\n";
                out += "all the way through, and “…” is something that was left out.\n\n";
                let mut room = MOST.saturating_sub(out.len());
                let fit = lines.iter().rev().take_while(|l| {
                    let fits = l.len() < room;
                    room = room.saturating_sub(l.len() + 1);
                    fits
                });
                let from = lines.len() - fit.count();
                if from > 0 {
                    out += "(the lines before these didn’t fit)\n";
                }
                if lines.is_empty() {
                    lines.push("(nothing in this time)".into());
                }
                out += &lines.split_off(from).join("\n");
                out.push('\n');
            }
        }
        out
    }

    fn computers(&self, hider: &Hider) -> Vec<String> {
        let me = &self.now.me;
        let mut out = vec![format!(
            "{}, this one: {}",
            computer_word(0),
            [Some(app(Some(&me.app_version))), Some(system(Some(&me.os_version), me.os)), form(me.kind)]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(", ")
        )];
        let paired: Vec<&PeerView> = self.now.peers.iter().filter(|p| p.paired).collect();
        for p in &paired {
            let over = match p.link.filter(|_| p.online) {
                Some(LinkKind::Wifi) => "connected over Wi-Fi",
                Some(LinkKind::Ethernet | LinkKind::Cable) => "connected over Ethernet",
                Some(LinkKind::Other) => "connected over the network",
                None if p.online => "connected",
                None if p.disconnected => "disconnected here",
                None => "not connected right now",
            };
            let n = self.known.computers.iter().position(|n| *n == p.name).unwrap_or(0);
            let what = [
                Some(app(p.their_app.as_deref())),
                Some(system(p.their_system.as_deref(), p.os)),
                p.kind.and_then(form),
                Some(over.into()),
            ];
            out.push(format!("{}: {}", computer_word(n), what.into_iter().flatten().collect::<Vec<_>>().join(", ")));
        }
        let more = hider.more_computers(self.known.computers.len());
        if !more.is_empty() {
            out.push(format!("{}: not paired with this one now", crate::util::and_list(&more)));
        }
        out
    }
}

/// "Ithmo 0.6.0": what another computer says of itself has to look like it
fn app(version: Option<&str>) -> String {
    match version.filter(|v| says::is_version(v)) {
        Some(v) => format!("{APP_NAME} {v}"),
        None => format!("{APP_NAME}’s version isn’t known"),
    }
}

fn system(version: Option<&str>, os: Os) -> String {
    let word = match os {
        Os::Macos => "macOS",
        Os::Windows => "Windows",
        Os::Linux => "Linux",
        Os::Other => "another system",
    };
    let looks_right = |v: &&str| {
        let number = |w: &str| {
            w.len() <= 12
                && w.chars().any(|c| c.is_ascii_digit())
                && w.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'.')
        };
        v.strip_prefix(word).is_some_and(|rest| {
            rest.starts_with(' ')
                && rest.split_whitespace().all(|w| w == "(build" || number(w.trim_matches(['(', ')'])))
        })
    };
    version.filter(looks_right).map_or_else(|| format!("{word} (its version isn’t known)"), str::to_owned)
}

fn form(kind: DeviceKind) -> Option<String> {
    match kind {
        DeviceKind::Laptop => Some("a laptop".into()),
        DeviceKind::Desktop => Some("a desktop".into()),
        _ => None,
    }
}

impl Core {
    /// The text of a report, made now. `log`: the technical log as it is (or
    /// why it can't be read); None when the person left it out.
    pub async fn report(
        &self,
        what: &str,
        about: &str,
        log: Option<Result<String, String>>,
        utc_offset_min: i32,
    ) -> crate::Result<String> {
        let now = self.snapshot().await?;
        let history = self.history().await;
        let paired = now.peers.iter().filter(|p| p.paired).map(|p| p.name.clone());
        let folders = |name: &str, folder: bool| folder.then(|| name.to_owned());
        let known = Known {
            computers: std::iter::once(now.me.name.clone()).chain(paired).collect(),
            also: Vec::new(),
            others: now
                .peers
                .iter()
                .map(|p| p.name.clone())
                .chain(history.iter().map(|h| h.peer_name.clone()))
                .chain(portal_sys::host::computer_name())
                .collect(),
            folders: now
                .transfers
                .iter()
                .flat_map(|t| &t.items)
                .filter_map(|i| folders(&i.name, i.folder))
                .chain(history.iter().flat_map(|h| &h.items).filter_map(|i| folders(&i.name, i.folder)))
                .collect(),
            user: dirs::home_dir().and_then(|h| Some(h.file_name()?.to_string_lossy().into_owned())),
        };
        let _ = about;
        let (what, at_ms) = (what.to_owned(), crate::util::now_ms());
        // (a second of work for a long log: not where the transfers run)
        tokio::task::spawn_blocking(move || Report { what: &what, now: &now, known, log, at_ms, utc_offset_min }.text())
            .await
            .map_err(|e| crate::Error::Io(std::io::Error::other(e)))
    }
}

/// "Ithmo report 22 Dec": what the file is called
pub fn name(at_ms: u64, utc_offset_min: i32) -> String {
    let (_, month, day) = date(local(at_ms, utc_offset_min));
    format!("{APP_NAME} report {day} {}", &MONTHS[month - 1][..3])
}

/// Writes `text` to a new file in `dir`: "<name>.txt", or "<name> (2).txt" if
/// there's one already.
pub fn save(dir: &Path, name: &str, text: &str) -> std::io::Result<PathBuf> {
    for n in 1..1000 {
        let path = dir.join(if n == 1 { format!("{name}.txt") } else { format!("{name} ({n}).txt") });
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut f) => {
                f.write_all(text.as_bytes())?;
                return Ok(path);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::other("there are too many reports in that folder"))
}

/// Why it couldn't be written, for the person: what to do about it
pub fn why_not(e: &std::io::Error) -> &'static str {
    if crate::transfer::is_disk_full(e) {
        return "There’s no room left on this disk.";
    }
    match e.kind() {
        std::io::ErrorKind::PermissionDenied => "Ithmo isn’t allowed to put files in Downloads.",
        std::io::ErrorKind::NotFound => "There’s no Downloads folder.",
        _ => "Try again.",
    }
}

// ---- Times -------------------------------------------------------------------

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const DAY_MS: i64 = 86_400_000;

fn local(at_ms: u64, utc_offset_min: i32) -> i64 {
    at_ms as i64 + i64::from(utc_offset_min) * 60_000
}

/// "2026-12-22T19:02:00.250000Z" in ms since 1970
fn ms_of(stamp: &str) -> Option<u64> {
    let n = |s: &str| s.bytes().all(|c| c.is_ascii_digit()).then(|| s.parse::<i64>().ok()).flatten();
    let (day, time) = stamp.strip_suffix('Z')?.split_once('T')?;
    let day: Vec<i64> = day.split('-').map(n).collect::<Option<_>>()?;
    let (time, part) = time.split_once('.').unwrap_or((time, "0"));
    let time: Vec<i64> = time.split(':').map(n).collect::<Option<_>>()?;
    let ([y, m, d], [h, min, s]) = (day[..].try_into().ok()?, time[..].try_into().ok()?);
    if !(1970..=9999).contains(&y) || !(1..=12).contains(&m) || !(1..=31).contains(&d) || h > 23 || min > 59 || s > 60 {
        return None;
    }
    let ms = n(format!("{part:0<3}").get(..3)?)?;
    // Days since 1970-01-01 of a civil date (H. Hinnant's algorithm)
    let y = if m <= 2 { y - 1 } else { y };
    let (era, yoe) = (y.div_euclid(400), y.rem_euclid(400));
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let days = era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468;
    u64::try_from(days * DAY_MS + ((h * 60 + min) * 60 + s) * 1000 + ms).ok()
}

/// Year, month (1 to 12) and day of a local time (the other way round)
fn date(local_ms: i64) -> (i64, usize, i64) {
    let z = local_ms.div_euclid(DAY_MS) + 719_468;
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(month <= 2), month as usize, doy - (153 * mp + 2) / 5 + 1)
}

/// "19:02:00.250"
fn clock(at_ms: u64, utc_offset_min: i32) -> String {
    let ms = local(at_ms, utc_offset_min).rem_euclid(DAY_MS);
    let s = ms / 1000;
    format!("{:02}:{:02}:{:02}.{:03}", s / 3600, s / 60 % 60, s % 60, ms % 1000)
}

/// "22 December 2026, 20:16, UTC+1": two computers' reports can be laid side by side
fn when(at_ms: u64, utc_offset_min: i32) -> String {
    let at = local(at_ms, utc_offset_min);
    let (year, month, day) = date(at);
    let (sign, off) = (if utc_offset_min < 0 { '−' } else { '+' }, utc_offset_min.unsigned_abs());
    let half = if off % 60 == 0 { String::new() } else { format!(":{:02}", off % 60) };
    let zone = if off == 0 { "UTC".to_owned() } else { format!("UTC{sign}{}{half}", off / 60) };
    format!("{day} {} {year}, {}, {zone}", MONTHS[month - 1], &clock(at_ms, utc_offset_min)[..5])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-12-22 19:16:40.250 UTC
    const AT: u64 = 1_797_967_000_250;

    #[test]
    fn the_logs_times_are_read_and_shown_in_this_computers_time() {
        assert_eq!(ms_of("2026-12-22T19:16:40.250000Z"), Some(AT));
        assert_eq!(ms_of("2026-12-22T19:16:40Z"), Some(AT - 250));
        assert_eq!(ms_of("1970-01-01T00:00:00.000Z"), Some(0));
        assert_eq!(ms_of("2024-02-29T23:59:00.5Z"), Some(1_709_251_140_500));
        for no in [
            "",
            "Z",
            "2026-12-22",
            "2026-13-01T00:00:00Z",
            "2026-12-22T19:16:40",
            "2026-12-22T19:16Z",
            "x-12-22T19:16:40Z",
        ] {
            assert_eq!(ms_of(no), None, "{no}");
        }
        assert_eq!(clock(AT, 0), "19:16:40.250");
        assert_eq!(clock(AT, 60), "20:16:40.250");
        assert_eq!(clock(AT, -20 * 60), "23:16:40.250");
        assert_eq!(when(AT, 0), "22 December 2026, 19:16, UTC");
        assert_eq!(when(AT, 5 * 60 + 30), "23 December 2026, 00:46, UTC+5:30");
        assert_eq!(when(AT, -8 * 60), "22 December 2026, 11:16, UTC−8");
        assert_eq!(name(AT, 0), "Ithmo report 22 Dec");
        assert_eq!(name(AT, 5 * 60), "Ithmo report 23 Dec");
    }

    #[test]
    fn a_line_begins_with_its_time_its_level_and_where_it_was_written() {
        let l = Line::read("2026-12-22T19:16:40.250000Z  INFO portal: link Connected to B: it works").unwrap();
        assert_eq!((l.at_ms, l.level, l.label(), l.text), (AT, "INFO", "link", "Connected to B: it works"));
        let label = |target: &str| {
            let line = format!("2026-12-22T19:16:40Z  WARN {target}: text");
            Line::read(&line).unwrap().label().to_owned()
        };
        assert_eq!(label("portal_app_lib::updates"), "updates");
        assert_eq!(label("portal_app_lib"), "app");
        assert_eq!(label("mdns_sd::service_daemon"), "mdns_sd");
        assert_eq!(label("Zebedee"), "other");
        assert_eq!(label("portal_core::Zebedee"), "app");
        assert!(Line::read("thread 'main' panicked at x").is_none());
        assert!(Line::read("2026-12-22T19:16:40Z HELLO portal: x").is_none());
    }

    #[test]
    fn computers_go_on_after_z() {
        assert_eq!(
            [0, 1, 25, 26, 27, 52].map(computer_word),
            ["Computer A", "Computer B", "Computer Z", "Computer AA", "Computer AB", "Computer BA"]
        );
    }
}
