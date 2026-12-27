//! What's private in the log, and what stands there instead.

use std::collections::{HashMap, HashSet};

use unicode_normalization::UnicodeNormalization;

use super::Known;
use super::says::{self, Piece, SAYS, Thing};
use crate::consts::APP_NAME;

/// What stands where something was left out
const LEFT_OUT: &str = "…";

/// The types a file keeps: only ones everybody knows. (Of "minutes.Weaver"
/// the last part is a name.)
const TYPES: &[&str] = &[
    // pictures
    "jpg", "jpeg", "png", "gif", "heic", "heif", "webp", "tif", "tiff", "bmp", "avif", "svg", "ico", "raw", "dng",
    "nef", "cr2", "cr3", "arw", "raf", "psd", "ai", "eps", "xcf", "sketch", "fig", // film and sound
    "mp4", "m4v", "mov", "mkv", "avi", "webm", "wmv", "mpg", "mpeg", "3gp", "mts", "srt", "mp3", "m4a", "aac", "wav",
    "flac", "aiff", "aif", "ogg", "opus", "mid", "midi", // documents
    "pdf", "txt", "md", "rtf", "csv", "tsv", "doc", "docx", "xls", "xlsx", "xlsm", "ppt", "pptx", "odt", "ods", "odp",
    "pages", "numbers", "key", "epub", "mobi", "html", "htm", "ics", "vcf", "eml", "msg", "tex", "log",
    // drawings and models
    "dwg", "dxf", "stl", "obj", "step", "stp", "skp", "blend", "3ds", "fbx", "gltf", "glb", // packed, apps, disks
    "zip", "7z", "rar", "tar", "gz", "bz2", "xz", "tgz", "dmg", "pkg", "iso", "img", "exe", "msi", "app", "apk", "ipa",
    "deb", "rpm", "appimage", "jar", "vmdk", "vhd", "vhdx", // code and data
    "js", "mjs", "ts", "tsx", "jsx", "css", "scss", "json", "xml", "yml", "yaml", "toml", "ini", "cfg", "conf", "py",
    "ipynb", "rb", "go", "rs", "java", "kt", "swift", "c", "cc", "cpp", "h", "hpp", "cs", "php", "sh", "bat", "ps1",
    "sql", "db", "sqlite", "bin", "dat", "bak", "tmp", "lnk", "url", "webloc", "ttf", "otf", "woff", "woff2",
    "torrent",
];

/// Files the systems make for themselves: their names are everybody's
const SYSTEM_FILES: &[&str] = &[".DS_Store", ".localized", "Thumbs.db", "ehthumbs.db", "desktop.ini"];

/// Folders every computer has
const COMMON_FOLDERS: &[&str] =
    &["Downloads", "Desktop", "Documents", "Pictures", "Movies", "Music", "Videos", "Public", "OneDrive", "Ithmo"];

/// What a copy can hold, and how an app marks one as private: only what the
/// systems themselves call it (other names say which app it was)
const COPY_TYPES: &[&str] = &[
    "public.png",
    "public.tiff",
    "public.jpeg",
    "public.html",
    "public.rtf",
    "public.utf8-plain-text",
    "public.utf16-plain-text",
    "public.file-url",
    "public.url",
    "Apple PNG pasteboard type",
    "Apple HTML pasteboard type",
    "NeXT TIFF v4.0 pasteboard type",
    "NeXT Rich Text Format v1.0 pasteboard type",
    "NSStringPboardType",
    "NSFilenamesPboardType",
    "org.nspasteboard.ConcealedType",
    "org.nspasteboard.TransientType",
    "CF_TEXT",
    "CF_OEMTEXT",
    "CF_UNICODETEXT",
    "CF_LOCALE",
    "CF_BITMAP",
    "CF_DIB",
    "CF_DIBV5",
    "CF_HDROP",
    "PNG",
    "HTML Format",
    "Rich Text Format",
    "DataObject",
    "Ole Private Data",
    "Preferred DropEffect",
    "FileName",
    "FileNameW",
    "ExcludeClipboardContentFromMonitorProcessing",
    "CanIncludeInClipboardHistory",
    "CanUploadToCloudClipboard",
    "Clipboard Viewer Ignore",
    "ClipboardHistoryItemId",
];
const MARKS: &[&str] = &[
    "org.nspasteboard.ConcealedType",
    "org.nspasteboard.TransientType",
    "ExcludeClipboardContentFromMonitorProcessing",
    "Clipboard Viewer Ignore",
    "CanIncludeInClipboardHistory = 0",
    "CanUploadToCloudClipboard = 0",
    // The kinds of page a browser says a copy is from (Mission 12, item 24): never which page
    "https:",
    "http:",
    "file:",
    "read:",
    "about:",
    "chrome:",
    "edge:",
    "brave:",
    "opera:",
    "vivaldi:",
    "arc:",
    "chrome-extension:",
    "moz-extension:",
];

/// The same name gives the same number, all through a report.
#[derive(Default)]
struct Numbers {
    of: HashMap<String, usize>,
    given: usize,
}

impl Numbers {
    fn of(&mut self, name: &str) -> usize {
        // (a Mac and a PC write "é" differently: one name all the same)
        *self.of.entry(name.nfc().collect()).or_insert_with(|| {
            self.given += 1;
            self.given - 1
        })
    }
}

/// Names of any kind, for finding them in a line nobody knows.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Name {
    Computer,
    File,
    /// The person's own folder: nothing stands for it
    User,
}

/// Known names, found in a line without trying each of them: a log can hold
/// many thousands, and most of those begin alike ("IMG_0001.jpg").
#[derive(Default)]
struct Names {
    all: HashMap<String, Name>,
    /// By the first word in them: where in the name it stands, and how long
    /// such a name is
    by_word: HashMap<String, Vec<(usize, usize)>>,
    /// Ones without a letter or a digit
    others: Vec<String>,
}

impl Names {
    /// (the first one to say what a name is of is right)
    fn add(&mut self, name: &str, kind: Name) {
        if name.trim().is_empty() || self.all.contains_key(name) {
            return;
        }
        self.all.insert(name.to_owned(), kind);
        match words_of(name).next() {
            Some((at, word)) => {
                let same = self.by_word.entry(word.to_owned()).or_default();
                if !same.contains(&(at, name.len())) {
                    same.push((at, name.len()));
                }
            }
            None => self.others.push(name.to_owned()),
        }
    }

    /// Where they stand in `text`, each on its own (not "Bob" in "Bobsleigh")
    fn all_in(&self, text: &str) -> Vec<(usize, usize, Name, &str)> {
        let alone = |from: usize, to: usize| {
            !text[..from].chars().next_back().is_some_and(char::is_alphanumeric)
                && !text[to..].chars().next().is_some_and(char::is_alphanumeric)
        };
        let mut found = Vec::new();
        for (at, word) in words_of(text) {
            for (before, len) in self.by_word.get(word).into_iter().flatten() {
                let Some(from) = at.checked_sub(*before) else { continue };
                let to = from + len;
                if let Some((name, kind)) = text.get(from..to).and_then(|t| self.all.get_key_value(t))
                    && alone(from, to)
                {
                    found.push((from, to, *kind, name.as_str()));
                }
            }
        }
        for name in &self.others {
            let kind = self.all.get(name).copied().unwrap_or(Name::File);
            found.extend(text.match_indices(name.as_str()).map(|(i, _)| (i, i + name.len(), kind, name.as_str())));
        }
        found
    }
}

/// The runs of letters and digits in a text, and where they begin
fn words_of(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut from = 0;
    text.split(|c: char| !c.is_alphanumeric()).filter_map(move |word| {
        let at = from + text[from..].find(word)?;
        from = at + word.len();
        (!word.is_empty()).then_some((at, word))
    })
}

pub(super) struct Hider {
    computers: Numbers,
    /// Known, though it hasn't turned up yet
    others: HashSet<String>,
    files: Numbers,
    folders: Numbers,
    /// Which of the names are folders
    is_folder: HashSet<String>,
    addresses: Numbers,
    apps: Numbers,
    user: Option<String>,
    names: Names,
}

impl Hider {
    pub fn new(known: &Known) -> Hider {
        // By their place in the list, which is the letter they have at the top of a report. Of two
        // with one name the first keeps it: the log can't tell them apart
        let places = known.computers.iter().enumerate().map(|(i, c)| (c, i));
        let mut computers = Numbers { given: known.computers.len(), ..Numbers::default() };
        for (name, place) in places.chain(known.also.iter().map(|(c, i)| (c, *i))) {
            computers.of.entry(name.nfc().collect()).or_insert(place);
        }
        let mut hider = Hider {
            computers,
            others: known.others.iter().map(|n| n.nfc().collect()).collect(),
            files: Numbers::default(),
            folders: Numbers::default(),
            is_folder: known.folders.iter().map(|n| n.nfc().collect()).collect(),
            addresses: Numbers::default(),
            apps: Numbers::default(),
            user: known.user.clone().filter(|u| !u.is_empty()),
            names: Names::default(),
        };
        // (what's a computer's name too is a computer's)
        for name in known.computers.iter().chain(known.also.iter().map(|(n, _)| n)).chain(&known.others) {
            hider.names.add(name, Name::Computer);
        }
        if let Some(user) = &known.user {
            hider.names.add(user, Name::User);
        }
        hider
    }

    pub fn is_computer(&self, name: &str) -> bool {
        let name: String = name.nfc().collect();
        self.computers.of.contains_key(&name) || self.others.contains(&name)
    }

    /// What a line tells about others: which names are computers', and which
    /// are folders. All lines first, then `line`.
    pub fn learn(&mut self, tag: &str, read: &[Piece<&str>]) {
        // This computer had another name when that was written
        if ["start", "name"].contains(&tag)
            && let Some(Piece::Thing(Thing::Computer, name)) = read.iter().find(|p| matches!(p, Piece::Thing(..)))
            && !self.is_computer(name)
            && self.computers.given > 0
        {
            self.computers.of.insert(name.nfc().collect(), 0);
            self.names.add(name, Name::Computer);
        }
        for p in read {
            match p {
                Piece::Thing(Thing::Computer, name) if !name.is_empty() && !self.is_computer(name) => {
                    self.others.insert(name.nfc().collect());
                    self.names.add(name, Name::Computer);
                }
                Piece::Thing(Thing::File | Thing::What, path) if !is_count(path) => {
                    let parts: Vec<&str> = path.split('/').collect();
                    for (i, part) in parts.iter().enumerate() {
                        if i + 1 < parts.len() {
                            self.is_folder.insert(part.nfc().collect());
                        }
                        self.names.add(part, Name::File);
                    }
                }
                _ => {}
            }
        }
    }

    /// The computers that turned up besides the ones known from the start
    pub fn more_computers(&self, than: usize) -> Vec<String> {
        (than..self.computers.given).map(computer_word).collect()
    }

    /// A line whose sentence is known, with everything private in it hidden.
    pub fn line(&mut self, read: &[Piece<&str>]) -> String {
        let mut out = String::new();
        for p in read {
            match p {
                Piece::Text(t) => out += t,
                Piece::Thing(thing, text) => {
                    let shown = self.thing(*thing, text);
                    // ("app {app}": "app 2", not "app app 2")
                    out += shown.strip_prefix("app ").filter(|_| out.ends_with(" app ")).unwrap_or(&shown);
                }
            }
        }
        out
    }

    fn thing(&mut self, thing: Thing, text: &str) -> String {
        match thing {
            Thing::Computer => self.computer(text),
            Thing::Computers => self.computer_list(text),
            Thing::What if is_count(text) => text.to_owned(),
            Thing::What | Thing::File => self.in_a_send(text),
            Thing::Place => self.on_this_computer(text, false),
            Thing::Path => self.on_this_computer(text, true),
            Thing::Address => self.address(text).unwrap_or_else(|| LEFT_OUT.into()),
            Thing::App => self.app(text),
            Thing::Types => copy_types(text),
            Thing::Mark => if MARKS.contains(&text) { text } else { "a mark of its own" }.to_owned(),
            Thing::Size | Thing::Number | Thing::Version => text.to_owned(),
            Thing::Words => self.words(text, true),
            Thing::Said => self.words(text, false),
        }
    }

    fn computer(&mut self, name: &str) -> String {
        if name.is_empty() { LEFT_OUT.into() } else { computer_word(self.computers.of(name)) }
    }

    fn computer_list(&mut self, text: &str) -> String {
        let names = says::split_names(text, &|n| self.is_computer(n)).unwrap_or_else(|| vec![text]);
        let shown: Vec<String> = names.into_iter().map(|n| self.computer(n)).collect();
        crate::util::and_list(&shown)
    }

    fn folder(&mut self, name: &str) -> String {
        format!("folder {}", self.folders.of(name) + 1)
    }

    fn file(&mut self, name: &str) -> String {
        if SYSTEM_FILES.contains(&name) {
            return name.to_owned();
        }
        if self.is_folder.contains(&name.nfc().collect::<String>()) {
            return self.folder(name);
        }
        let n = self.files.of(name) + 1;
        let ending = name.rsplit_once('.').map(|(_, e)| e).filter(|e| TYPES.contains(&e.to_lowercase().as_str()));
        ending.map_or_else(|| format!("file {n}"), |e| format!("file {n}.{e}"))
    }

    /// "Site photos/raw/a.jpg", as it stands in what was sent
    fn in_a_send(&mut self, path: &str) -> String {
        let (folders, name) = path.rsplit_once('/').map_or((None, path), |(f, n)| (Some(f), n));
        let mut out: Vec<String> = folders.into_iter().flat_map(|f| f.split('/')).map(|f| self.folder(f)).collect();
        out.push(self.file(name));
        out.join("/")
    }

    /// "/Users/sam/Downloads" and "sam/Downloads" are "~/Downloads". `file`:
    /// the last part is one.
    fn on_this_computer(&mut self, path: &str, file: bool) -> String {
        let mut parts: Vec<&str> = path.split(['/', '\\']).filter(|p| !p.is_empty()).collect();
        parts.retain(|p| !(p.len() == 2 && p.ends_with(':')));
        let whole = path.starts_with('/') || path.get(1..3) == Some(":\\");
        let home = if whole && parts.len() > 1 && ["Users", "home"].contains(&parts[0]) {
            2
        } else {
            usize::from(!whole && parts.first().is_some_and(|p| self.user.as_deref() == Some(p)))
        };
        let last = parts.len().saturating_sub(1);
        let mut out: Vec<String> = if home > 0 { vec!["~".into()] } else { Vec::new() };
        for (i, part) in parts.iter().enumerate().skip(home) {
            out.push(match part {
                _ if file && i == last => self.file(part),
                p if COMMON_FOLDERS.contains(p) => (*p).to_owned(),
                p => self.folder(p),
            });
        }
        if out.is_empty() { LEFT_OUT.into() } else { out.join("/") }
    }

    fn address(&mut self, text: &str) -> Option<String> {
        let (address, port) = says::address(text)?;
        let n = self.addresses.of(&address) + 1;
        Some(port.map_or_else(|| format!("address {n}"), |p| format!("address {n}:{p}")))
    }

    fn app(&mut self, text: &str) -> String {
        let name = text.to_lowercase();
        let name = name.trim_end_matches(".exe");
        if name == "unknown" {
            name.into()
        } else if name == APP_NAME.to_lowercase() || name == "com.ithmo.desktop" {
            APP_NAME.into()
        } else {
            format!("app {}", self.apps.of(name) + 1)
        }
    }

    // ---- words -------------------------------------------------------------

    /// Of `text` only Ithmo's own words, numbers and stand-ins. `ours`: it's a
    /// part of a sentence that's known, so a short number in it is Ithmo's own.
    /// In a line nobody knows it could be anything: only a number that says
    /// how much stays.
    pub fn words(&mut self, text: &str, ours: bool) -> String {
        let mut out = Out::default();
        let mut from = 0;
        for (start, end) in left_out_whole(text, ours) {
            self.around_names(&text[from..start], ours, &mut out);
            out.leave_out();
            from = end;
        }
        self.around_names(&text[from..], ours, &mut out);
        out.text
    }

    /// What somebody typed, with some of what Ithmo had filled in (`about`) still
    /// in it: its names are hidden, wherever they stand now. All the rest is as
    /// it was typed.
    pub fn typed(&mut self, text: &str, about: &str) -> String {
        let filled: HashSet<&str> =
            self.names_in(about, false).into_iter().map(|(from, to, _)| &about[from..to]).collect();
        let words: Vec<&str> = about.split_whitespace().collect();
        let next = |i: usize| words.get(i + 1).copied();
        let private = words.iter().enumerate().map(|(i, w)| (says::core(w), next(i)));
        let private: HashSet<String> = private
            .filter(|(w, next)| !w.is_empty() && !may_stay(w, *next, false))
            .map(|(w, _)| w.to_lowercase())
            .collect();
        // (one nobody knew as a name: each word of it)
        let without = |part: &str| -> String {
            let words = part.split_inclusive(char::is_whitespace);
            words
                .map(|token| {
                    let word = says::core(token.trim_end());
                    if private.contains(&word.to_lowercase()) {
                        token.replacen(word, LEFT_OUT, 1)
                    } else {
                        token.to_owned()
                    }
                })
                .collect()
        };
        let (mut out, mut at) = (String::new(), 0);
        for (from, to, name) in self.names_in(text, false) {
            if !filled.contains(&text[from..to]) {
                continue;
            }
            out += &without(&text[at..from]);
            out += &match name {
                Name::Computer => self.computer(&text[from..to]),
                Name::File => self.file(&text[from..to]),
                Name::User => LEFT_OUT.into(),
            };
            at = to;
        }
        out + &without(&text[at..])
    }

    fn around_names(&mut self, text: &str, ours: bool, out: &mut Out) {
        let mut from = 0;
        for (start, end, name) in self.names_in(text, ours) {
            self.plain_words(&text[from..start], ours, out);
            match name {
                Name::Computer => out.keep(&self.computer(&text[start..end])),
                Name::File => out.keep(&self.file(&text[start..end])),
                Name::User => out.leave_out(),
            }
            from = end;
        }
        self.plain_words(&text[from..], ours, out);
    }

    /// Where known names stand. In Ithmo's own sentences a name made only of
    /// Ithmo's words ("Files") isn't looked for: there it's the word.
    fn names_in(&self, text: &str, ours: bool) -> Vec<(usize, usize, Name)> {
        let own_words = |name: &str| name.split_whitespace().all(|w| SAYS.is_word(says::core(w)));
        let mut all = self.names.all_in(text);
        // A folder called "12" is no name to look for: every size and speed has one
        all.retain(|(_, _, _, name)| name.chars().any(char::is_alphabetic));
        all.retain(|(_, _, kind, name)| !own_words(name) || !(ours || *kind != Name::Computer));
        // …and one called "cafe" none in the middle of an address
        let whole = in_one_piece(text);
        all.retain(|(from, to, ..)| !whole.iter().any(|(f, t)| f <= from && to <= t && (f, t) != (from, to)));
        // The longest first: "Desk PC (old)" before "Desk PC"
        all.sort_by_key(|(from, to, ..)| (std::cmp::Reverse(to - from), *from));
        let mut found: Vec<(usize, usize, Name)> = Vec::new();
        for (from, to, kind, _) in all {
            if found.iter().all(|(s, e, _)| to <= *s || from >= *e) {
                found.push((from, to, kind));
            }
        }
        found.sort_by_key(|(s, ..)| *s);
        found
    }

    fn plain_words(&mut self, text: &str, ours: bool, out: &mut Out) {
        let mut rest = text;
        while !rest.is_empty() {
            let space = rest.len() - rest.trim_start().len();
            if space > 0 {
                out.keep(" ");
                rest = &rest[space..];
                continue;
            }
            // The system's number for what went wrong, in any line
            if let Some(number) = rest.strip_prefix(OS_ERROR).and_then(|r| r.split(')').next())
                && says::is_number(number.trim_start_matches('-'))
            {
                let end = (OS_ERROR.len() + number.len() + 1).min(rest.len());
                out.keep(&rest[..end]);
                rest = &rest[end..];
                continue;
            }
            let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
            let next = rest[end..].split_whitespace().next();
            self.token(&rest[..end], next, ours, out);
            rest = &rest[end..];
        }
    }

    /// One word, with the punctuation around it
    fn token(&mut self, token: &str, next: Option<&str>, ours: bool, out: &mut Out) {
        let bare = token.trim_matches(AROUND_ADDRESS);
        if let Some(address) = self.address(bare) {
            let at = token.find(bare).unwrap_or(0);
            out.keep(&token[..at]);
            out.keep(&address);
            out.keep(&token[at + bare.len()..]);
            return;
        }
        let core = says::core(token);
        if !core.chars().any(char::is_alphanumeric) {
            return if core.chars().all(|c| SIGNS.contains(c)) { out.keep(token) } else { out.leave_out() };
        }
        let at = token.find(core).unwrap_or(0);
        out.keep(&token[..at]);
        if core.contains("://") || core.contains('@') {
            out.leave_out();
        } else if may_stay(core, next, ours) {
            out.keep(core);
        } else {
            let mut from = 0;
            for (i, c) in core.char_indices().filter(|(_, c)| says::SPLITS.contains(c)) {
                self.part(&core[from..i], ours, out);
                out.keep(&core[i..i + c.len_utf8()]);
                from = i + c.len_utf8();
            }
            self.part(&core[from..], ours, out);
        }
        out.keep(&token[at + core.len()..]);
    }

    fn part(&mut self, part: &str, ours: bool, out: &mut Out) {
        if part.is_empty() {
            return;
        }
        match self.address(part) {
            Some(address) => out.keep(&address),
            None if may_stay(part, None, ours) => out.keep(part),
            None => out.leave_out(),
        }
    }
}

/// Where addresses and versions stand in a text: names aren't looked for inside
/// them (one that's a whole address, "studio.local", still is a name)
fn in_one_piece(text: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut at = 0;
    for word in text.split_whitespace() {
        let start = at + text[at..].find(word).unwrap_or(0);
        at = start + word.len();
        let is_whole = |part: &str| says::address(part).is_some() || says::is_version(part);
        let bare = word.trim_matches(AROUND_ADDRESS);
        let from = start + word.find(bare).unwrap_or(0);
        if is_whole(bare) {
            out.push((from, from + bare.len()));
            continue;
        }
        let mut begins = start;
        for part in word.split(says::SPLITS) {
            if is_whole(part) {
                out.push((begins, begins + part.len()));
            }
            begins += part.len() + text[begins + part.len()..].chars().next().map_or(0, char::len_utf8);
        }
    }
    out
}

/// "3 items", "1 file": a count, not a name
fn is_count(text: &str) -> bool {
    text.split_once(' ').is_some_and(|(n, what)| {
        says::is_number(n)
            && ["item", "items", "file", "files", "more item", "more items", "more file", "more files"].contains(&what)
    })
}

/// Of a word: is it Ithmo's own, or a number that says how much?
fn may_stay(word: &str, next: Option<&str>, ours: bool) -> bool {
    let number = word.strip_prefix('+').unwrap_or(word);
    let number = number.strip_suffix(['×', '%']).map_or((number, false), |n| (n, true));
    if says::is_number(number.0) {
        // Ithmo's own are a port, a count, a system's error. A longer one, or one that begins with
        // a 0, is a date, a phone number or somebody's id
        let short =
            number.0.len() <= 5 && (!number.0.starts_with('0') || number.0.len() == 1 || number.0.starts_with("0."));
        return (ours && short) || number.1 || next.is_some_and(|n| says::is_unit(says::core(n)));
    }
    SAYS.is_word(word) || says::is_unit(word) || (ours && says::is_version(word)) || is_interface(word)
}

/// "en0", "utun3": what the system calls a way out of the computer
fn is_interface(word: &str) -> bool {
    let name = word.trim_end_matches(|c: char| c.is_ascii_digit());
    word.len() - name.len() <= 2
        && word.len() > name.len()
        && ["en", "eth", "wlan", "utun", "bridge", "awdl", "llw", "ap", "lo"].contains(&name)
}

const OS_ERROR: &str = "(os error ";
/// What can stand around an address in a sentence
const AROUND_ADDRESS: &[char] = &[',', ';', '(', ')', '“', '”', '"', '.', ':'];
/// Signs that Ithmo's own sentences have
const SIGNS: &str = "→–—-+=·✓&/|*%×";

/// What's never shown, not even in part: a path (it may have spaces, so it
/// goes on to the end, or to the system's number for what went wrong), and in
/// a line nobody knows what stands in quotes, which is always a name.
fn left_out_whole(text: &str, ours: bool) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(word) = text[at..].split_whitespace().next() {
        let start = at + text[at..].find(word).unwrap_or(0);
        if let Some(from) = path_in(word).map(|from| start + from) {
            let end = text.rfind(" (os error ").filter(|end| *end > from).unwrap_or(text.len());
            out.push((from, end));
            at = end;
        } else if let Some((open, close)) = quoted(&text[start..]).filter(|_| !ours) {
            out.push((start + open, start + close));
            at = start + close;
        } else {
            at = start + word.len();
        }
    }
    out
}

/// Where a path begins in a word: "/Users/…", "C:\…", "\\server\…", "~/…"
fn path_in(token: &str) -> Option<usize> {
    let lead = token.len() - token.trim_start_matches(['(', '“', '"', '‘', '\'', '[']).len();
    let rest = &token[lead..];
    let letter = |i: usize| rest[i..].chars().next().is_some_and(|c| c.is_alphanumeric() || c == '.' || c == '_');
    let drive = rest.get(1..3) == Some(":\\") && rest.starts_with(|c: char| c.is_ascii_alphabetic());
    let whole = (rest.starts_with('/') && letter(1)) || rest.starts_with("~/") || rest.starts_with("\\\\") || drive;
    // …or in the middle of one ("at:/Users/sam")
    let inside = || {
        let i = ["/Users/", "/home/", "/Volumes/", ":\\"].iter().filter_map(|p| rest.find(p)).min()?;
        let drive = rest[i..].starts_with(':') && rest[..i].ends_with(|c: char| c.is_ascii_alphabetic());
        Some(if drive { i - 1 } else { i })
    };
    if whole { Some(lead) } else { inside().map(|i| lead + i) }
}

/// `“holiday.mov” isn’t there`: from where to where what's in the quotes goes
fn quoted(text: &str) -> Option<(usize, usize)> {
    let open = text.chars().next()?;
    let close = match open {
        '“' => '”',
        '"' => '"',
        '‘' => '’',
        _ => return None,
    };
    let n = open.len_utf8();
    Some((n, text[n..].rfind(close).map_or(text.len(), |i| n + i)))
}

fn copy_types(text: &str) -> String {
    if text.is_empty() {
        return "none".into();
    }
    let (known, others): (Vec<&str>, Vec<&str>) = text.split(", ").partition(|t| COPY_TYPES.contains(t));
    let mut out: Vec<String> = known.into_iter().map(str::to_owned).collect();
    if !others.is_empty() {
        out.push(format!("{} of its own", others.len()));
    }
    out.join(", ")
}

/// Computer A, B … Z, AA, AB …
pub(super) fn computer_word(n: usize) -> String {
    let mut letters = String::new();
    let mut left = n + 1;
    while left > 0 {
        letters.insert(0, char::from(b'A' + ((left - 1) % 26) as u8));
        left = (left - 1) / 26;
    }
    format!("Computer {letters}")
}

/// Text as it grows, with one mark where more than one thing was left out
#[derive(Default)]
struct Out {
    text: String,
    /// Where the last mark ends
    mark: Option<usize>,
}

impl Out {
    fn keep(&mut self, text: &str) {
        self.text.extend(text.chars().filter(|c| !c.is_control()));
    }

    fn leave_out(&mut self) {
        let between = self.mark.map(|at| &self.text[at..]);
        match (self.mark, between) {
            (Some(at), Some(b)) if b.chars().all(|c| " -–,./\\&+'’:=_".contains(c)) => self.text.truncate(at),
            _ => self.text.push_str(LEFT_OUT),
        }
        self.mark = Some(self.text.len());
    }
}
