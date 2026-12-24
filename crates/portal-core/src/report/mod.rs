//! "Report a problem" (Mission 11 §11.2): a text file that a person can read,
//! and send to whoever gave them Ithmo. What they wrote; Ithmo's and the
//! systems' versions on both computers, and how they're connected; and the end
//! of the technical log.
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
//! wrote stays as they wrote it; what Ithmo had filled in before it is no word
//! of theirs, and is hidden like a line of the log.

mod hide;
mod says;

use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use hide::{Hider, computer_word};
use says::{Piece, SAYS};

use crate::consts::APP_NAME;
use crate::events::LinkKind;
use crate::model::{DeviceKind, Os};

/// How much of the log goes in
pub const LAST: Duration = Duration::from_secs(15 * 60);
/// …and never fewer of its lines than these, however old they are: a transfer
/// can stop while nobody is there, and a clock can be put right by an hour
pub const LINES: usize = 200;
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

/// Who's who, as the core knows it (`node/who.rs`).
#[derive(Clone, Debug, Default)]
pub struct Who {
    /// This computer first, then the ones it's paired with
    pub computers: Vec<Machine>,
    /// Names of others it has met
    pub others: Vec<String>,
    /// Names of folders in what it sent and received
    pub folders: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Machine {
    /// What it's called here; then everything else it's called
    pub names: Vec<String>,
    pub os: Os,
    pub kind: Option<DeviceKind>,
    pub app: Option<Told>,
    pub system: Option<Told>,
    pub reach: Reach,
}

/// A version, as a computer said it
#[derive(Clone, Debug)]
pub struct Told {
    pub version: String,
    /// It hasn't been heard since Ithmo was opened: this is from before
    pub earlier: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum Reach {
    This,
    Over(LinkKind),
    /// Disconnect was pressed here
    LetGo,
    Away,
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
const OURS: &[&str] = &["portal", "launch", "window", "key", "screen", "portal_core", "portal_sys", "portal_app_lib"];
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
            "launch" | "window" | "key" | "screen" => (target, message),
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
            "launch" | "window" | "key" | "screen" => self.tag,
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

/// Which lines of the log are shown, and how.
struct Show {
    since_ms: u64,
    /// …and so many of the last ones at least. Counted by their place in the
    /// log: a clock that was wrong for a while says nothing about it.
    at_least: usize,
    /// When it's read: a line from another day says so. None: only where the
    /// day changes.
    now_ms: Option<u64>,
    utc_offset_min: i32,
}

struct Shown {
    lines: Vec<String>,
    /// How many of them are the log's
    count: usize,
    /// Some are from before `since_ms`
    older: bool,
}

/// The log from `since_ms` on, a line for each of its lines, with everything
/// private hidden. Its times are shown `utc_offset_min` from UTC.
pub fn hide(log: &str, known: &Known, since_ms: u64, utc_offset_min: i32) -> String {
    let show = Show { since_ms, at_least: 0, now_ms: None, utc_offset_min };
    hidden(log, &mut Hider::new(known), &show).lines.join("\n") + "\n"
}

fn hidden(log: &str, hider: &mut Hider, show: &Show) -> Shown {
    let mut all: Vec<Option<Line>> = Vec::new();
    for l in log.lines() {
        let line = Line::read(l);
        // (the rest of a line that goes on; one mark says it all)
        if line.is_some() || matches!(all.last(), Some(Some(_))) {
            all.push(line);
        }
    }
    let last_ones = all.len().saturating_sub(show.at_least);
    let (mut recent, mut older) = (false, false);
    let mut lines: Vec<Option<Line>> = Vec::new();
    for (i, line) in all.into_iter().enumerate() {
        // (the rest of a line goes where its beginning goes)
        recent = line.as_ref().map_or(recent, |l| l.at_ms >= show.since_ms);
        if recent || i >= last_ones {
            older |= !recent;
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
    let day_of = |at_ms: u64| date(local(at_ms, show.utc_offset_min));
    let mut day = show.now_ms.map(day_of);
    let count = lines.len();
    let mut out = Vec::with_capacity(count);
    for (line, read) in lines.iter().zip(read) {
        let Some(l) = line else {
            out.push("…".to_owned());
            continue;
        };
        let today = day_of(l.at_ms);
        if day.is_some_and(|d| d != today) {
            out.push(day_words(today));
        }
        day = Some(today);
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
        let clock = clock(l.at_ms, show.utc_offset_min);
        out.push(format!("{clock}  {:<9}  {level}{said}", l.label()).trim_end().to_owned());
    }
    Shown { lines: out, count, older }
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

/// What a report is made of (`Core::report`).
pub(crate) struct Report {
    /// What's in the box
    pub what: String,
    /// What Ithmo had filled in there
    pub about: String,
    /// None: the core didn't answer
    pub who: Option<Who>,
    /// What the person's own folder on this computer is called
    pub user: Option<String>,
    /// The technical log, as it is; None when it isn't to go in
    pub log: Option<Result<String, String>>,
    pub at_ms: u64,
    /// This computer's clock, from UTC
    pub utc_offset_min: i32,
}

/// What Ithmo filled in, with everything private hidden. "Sending to Desk PC
/// stopped. Couldn’t read …": why it stopped is a sentence of the log's too, and
/// is read as one, so that a file in it has the number it has there.
fn own_words(hider: &mut Hider, text: &str) -> String {
    const STOPPED: &str = " stopped. ";
    for (at, _) in text.match_indices(STOPPED) {
        let (said, why) = text.split_at(at + STOPPED.len());
        if let Some(read) = SAYS.read_reason(why, &|name| hider.is_computer(name)) {
            hider.learn("stop", &read);
            return format!("{} {}", hider.words(said.trim_end(), false), hider.line(&read));
        }
    }
    hider.words(text, false)
}

/// What stands where the oldest lines didn't fit
const NOT_ALL: &str = "(the lines before these didn’t fit)\n";

impl Report {
    fn known(&self) -> Known {
        let who = self.who.clone().unwrap_or_default();
        let first = |m: &Machine| m.names.first().cloned().unwrap_or_default();
        let also =
            who.computers.iter().enumerate().flat_map(|(i, m)| m.names.iter().skip(1).map(move |n| (n.clone(), i)));
        Known {
            computers: who.computers.iter().map(first).collect(),
            also: also.collect(),
            others: who.others,
            folders: who.folders,
            user: self.user.clone(),
        }
    }

    pub fn text(&self) -> String {
        let mut hider = Hider::new(&self.known());
        let show = Show {
            since_ms: self.at_ms.saturating_sub(LAST.as_millis() as u64),
            at_least: LINES,
            now_ms: Some(self.at_ms),
            utc_offset_min: self.utc_offset_min,
        };
        let log = self.log.as_ref().map(|log| log.as_ref().map(|log| hidden(log, &mut hider, &show)));

        // (after the log: the same names have the same letters, and a new one is listed below)
        let what = self.words(&mut hider);
        let mut out = format!("{FIRST_LINE}\n{}\n\nWHAT HAPPENED\n", when(self.at_ms, self.utc_offset_min));
        out += if what.is_empty() { "(nothing was written)" } else { &what };
        out += "\n\nTHE COMPUTERS\n";
        for line in self.computers(&hider) {
            out += &line;
            out.push('\n');
        }
        out += "\nTHE TECHNICAL LOG";
        match log {
            None => out += "\n(it wasn’t added)\n",
            Some(Err(why)) => {
                out += "\n(it couldn’t be read: ";
                out += &hider.words(why, false);
                out += ")\n";
            }
            Some(Ok(mut shown)) => {
                out += &if shown.older {
                    format!(", THE LAST {} LINES\n", shown.count)
                } else {
                    format!(", THE LAST {} MINUTES\n", LAST.as_secs() / 60)
                };
                out += "Names, addresses and file names are hidden. “Computer B”, “address 1” or “file 1.jpg” is the same one\n";
                out += "all the way through, and “…” is something that was left out.\n\n";
                let mut room = MOST.saturating_sub(out.len() + NOT_ALL.len());
                let fit = shown.lines.iter().rev().take_while(|l| {
                    let fits = l.len() < room;
                    room = room.saturating_sub(l.len() + 1);
                    fits
                });
                let from = shown.lines.len() - fit.count();
                if from > 0 {
                    out += NOT_ALL;
                }
                if shown.lines.is_empty() {
                    shown.lines.push("(there’s nothing in it)".into());
                }
                out += &shown.lines.split_off(from).join("\n");
                out.push('\n');
            }
        }
        out
    }

    /// What's in the box: Ithmo's own part of it with the names hidden, also
    /// where it was changed, and what somebody typed as they typed it.
    fn words(&self, hider: &mut Hider) -> String {
        let tidy = |text: &str| text.trim().chars().filter(|c| !c.is_control() || *c == '\n').collect::<String>();
        let (what, about) = (tidy(&self.what), tidy(&self.about));
        let (own, typed) = what.split_at(filled_in(&what, &about));
        let end = own.trim_end().len();
        let said = own_words(hider, &own[..end]) + &own[end..];
        // Somebody who wrote in front of Ithmo's words, or in the middle of them, hasn't typed the names in them
        let typed = if own.len() == about.len() {
            typed.to_owned()
        } else {
            for said in about.lines() {
                own_words(hider, said); // (it learns them)
            }
            hider.typed(typed, &about)
        };
        (said + &typed).chars().take(MOST_WORDS).collect()
    }

    fn computers(&self, hider: &Hider) -> Vec<String> {
        let Some(who) = &self.who else {
            // (without it nobody knows either which letter is this computer)
            return vec!["(Ithmo didn’t answer, so they aren’t listed)".into()];
        };
        let mut out = Vec::new();
        for (i, m) in who.computers.iter().enumerate() {
            let reach = match m.reach {
                Reach::This => None,
                Reach::Over(LinkKind::Wifi) => Some("connected over Wi-Fi"),
                Reach::Over(LinkKind::Ethernet | LinkKind::Cable) => Some("connected over Ethernet"),
                Reach::Over(LinkKind::Other) => Some("connected over the network"),
                Reach::LetGo => Some("disconnected here"),
                Reach::Away => Some("not connected right now"),
            };
            // (two of one name are one in the log)
            let twin = who.computers[..i].iter().position(|o| o.names.first() == m.names.first());
            let twin =
                twin.map(|t| format!("called the same as {}, so the log can’t tell them apart", computer_word(t)));
            let what = [Some(versions(m)), m.kind.and_then(form), reach.map(str::to_owned), twin];
            let this = if matches!(m.reach, Reach::This) { ", this one" } else { "" };
            out.push(format!(
                "{}{this}: {}",
                computer_word(i),
                what.into_iter().flatten().collect::<Vec<_>>().join(", ")
            ));
        }
        let more = hider.more_computers(who.computers.len());
        if !more.is_empty() {
            out.push(format!("{}: no paired computer is called that now", crate::util::and_list(&more)));
        }
        out
    }
}

/// How much of `what` is still what Ithmo had filled in: all of it, or the
/// words up to where somebody changed it.
fn filled_in(what: &str, about: &str) -> usize {
    if what.starts_with(about) {
        return about.len();
    }
    let same = what.char_indices().zip(about.chars()).take_while(|((_, w), a)| w == a);
    same.filter(|((_, w), _)| w.is_whitespace()).last().map_or(0, |((i, w), _)| i + w.len_utf8())
}

/// "Ithmo 0.6.0, macOS 15.1 (24B83)", or from when it was last connected
fn versions(m: &Machine) -> String {
    let earlier = |t: &Option<Told>| t.as_ref().is_some_and(|t| t.earlier);
    let version = |t: &Option<Told>| t.as_ref().map(|t| t.version.clone());
    let (app, system) = (app(version(&m.app).as_deref()), system(version(&m.system).as_deref(), m.os));
    match (earlier(&m.app), earlier(&m.system)) {
        (true, true) => format!("{app} and {system} when last connected"),
        (true, false) => format!("{app} when last connected, {system}"),
        (false, true) => format!("{app}, {system} when last connected"),
        (false, false) => format!("{app}, {system}"),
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

/// "Ithmo report 22 Dec": what the file is called
pub fn name(at_ms: u64, utc_offset_min: i32) -> String {
    let (_, month, day) = date(local(at_ms, utc_offset_min));
    format!("{APP_NAME} report {day} {}", &MONTHS[month - 1][..3])
}

/// Writes `text` to a new file in `dir`: "<name>.txt", or "<name> (2).txt" if
/// there's one already.
pub fn save(dir: &Path, name: &str, text: &str) -> std::io::Result<PathBuf> {
    save_with(dir, name, |f| f.write_all(text.as_bytes()))
}

/// The same, called after today
pub fn save_as_of_now(dir: &Path, text: &str, utc_offset_min: i32) -> std::io::Result<PathBuf> {
    save(dir, &name(crate::util::now_ms(), utc_offset_min), text)
}

fn save_with(
    dir: &Path,
    name: &str,
    write: impl Fn(&mut std::fs::File) -> std::io::Result<()>,
) -> std::io::Result<PathBuf> {
    for n in 1..1000 {
        let path = dir.join(if n == 1 { format!("{name}.txt") } else { format!("{name} ({n}).txt") });
        let mut f = match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        };
        return match write(&mut f) {
            Ok(()) => Ok(path),
            Err(e) => {
                // Half a report under the plain name is the one people would send
                drop(f);
                let _ = std::fs::remove_file(&path);
                Err(e)
            }
        };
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
        std::io::ErrorKind::ReadOnlyFilesystem => "Downloads is on a disk that can only be read.",
        std::io::ErrorKind::NotFound => "There’s no Downloads folder.",
        _ => "It couldn’t be written to Downloads.",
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

/// "22 December 2026"
fn day_words((year, month, day): (i64, usize, i64)) -> String {
    format!("{day} {} {year}", MONTHS[month - 1])
}

/// "22 December 2026, 20:16, UTC+1": two computers' reports can be laid side by side
fn when(at_ms: u64, utc_offset_min: i32) -> String {
    let day = day_words(date(local(at_ms, utc_offset_min)));
    let (sign, off) = (if utc_offset_min < 0 { '−' } else { '+' }, utc_offset_min.unsigned_abs());
    let half = if off % 60 == 0 { String::new() } else { format!(":{:02}", off % 60) };
    let zone = if off == 0 { "UTC".to_owned() } else { format!("UTC{sign}{}{half}", off / 60) };
    format!("{day}, {}, {zone}", &clock(at_ms, utc_offset_min)[..5])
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

    /// A full disk, or a drive that's pulled out: what was begun goes again,
    /// and the next one has the plain name.
    #[test]
    fn half_a_report_is_never_left_behind() {
        let dir = tempfile::tempdir().unwrap();
        let full = save_with(dir.path(), "Ithmo report 22 Dec", |f| {
            f.write_all(b"Ithmo rep")?;
            Err(std::io::ErrorKind::StorageFull.into())
        });
        assert_eq!(why_not(&full.unwrap_err()), "There’s no room left on this disk.");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
        let path = save(dir.path(), "Ithmo report 22 Dec", "all of it").unwrap();
        assert_eq!(path.file_name().unwrap(), "Ithmo report 22 Dec.txt");
        // (one that's there already is nobody's to take away)
        let taken = save_with(dir.path(), "Ithmo report 22 Dec", |_| Err(std::io::ErrorKind::StorageFull.into()));
        assert!(taken.is_err() && std::fs::read_to_string(&path).unwrap() == "all of it");
        let read_only = why_not(&std::io::ErrorKind::ReadOnlyFilesystem.into());
        assert_eq!(read_only, "Downloads is on a disk that can only be read.");
    }

    #[test]
    fn what_was_filled_in_ends_where_somebody_changed_it() {
        let about = "Sending to Desk PC was slow: 12 MB/s.";
        let part = |what: &'static str| &what[..filled_in(what, about)];
        assert_eq!(part("Sending to Desk PC was slow: 12 MB/s. Since today."), about);
        assert_eq!(part("Sending to Desk PC was very slow"), "Sending to Desk PC was ");
        assert_eq!(part("Slow. Sending to Desk PC"), "");
        assert_eq!(filled_in("Anything", ""), 0);
    }

    /// Somebody writes in front of it, or in the middle: the names in it are still Ithmo's.
    #[test]
    fn names_ithmo_filled_in_are_hidden_wherever_somebody_moved_them() {
        let about = "Sending to Weaver’s MacBook stopped. Couldn’t read Taxes/2025.pdf: Permission denied (os error 13). Nothing was sent.";
        let who = |names: &[&str]| Who {
            computers: names
                .iter()
                .map(|n| Machine {
                    names: vec![(*n).to_owned()],
                    os: Os::Macos,
                    kind: None,
                    app: None,
                    system: None,
                    reach: Reach::Away,
                })
                .collect(),
            ..Who::default()
        };
        let text = |what: &str, who: Option<Who>| {
            let (what, about) = (what.to_owned(), about.to_owned());
            Report { what, about, who, user: None, log: None, at_ms: 0, utc_offset_min: 0 }.text()
        };
        // (known as a computer, or not: Ithmo's core may not have answered)
        for who in [Some(who(&["Home", "Weaver’s MacBook"])), None] {
            for what in [
                format!("Second time today. {about}"),
                about.replace("stopped", "stopped again"),
                format!("Look:\n{}\nWhy?", about.replace("Sending", "While sending")),
                "Taxes/2025.pdf doesn’t arrive on Weaver’s MacBook, and Weaver’s Macbook is new".to_owned(),
            ] {
                let text = text(&what, who.clone()).to_lowercase();
                for private in ["weaver", "taxes", "2025.pdf"] {
                    assert!(!text.contains(private), "{private}: {what}\n{text}");
                }
            }
        }
        // What was typed after it is somebody's own, as it is
        let after = text(&format!("{about} Weaver’s is new."), None);
        assert!(after.contains("Nothing was sent. Weaver’s is new."), "{after}");
    }

    #[test]
    fn computers_go_on_after_z() {
        assert_eq!(
            [0, 1, 25, 26, 27, 52].map(computer_word),
            ["Computer A", "Computer B", "Computer Z", "Computer AA", "Computer AB", "Computer BA"]
        );
    }
}
