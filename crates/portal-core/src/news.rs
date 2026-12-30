//! What Ithmo says outside its window (Mission 11 §7.1), as data: what
//! happened and to what, and in one place its words, its icon, its keys and
//! how long it stays. The shell decides where it shows (Ithmo's own pop-up, or
//! a note in the window when Ithmo is in front) and when; the page only draws.
//!
//! Small, it's the title: two or three words. Open, there's one line more and
//! at most two keys. Short, plain, nobody's fault.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::model::DeviceId;
use crate::preview::is_image_name;
use crate::proto::TransferId;

/// Something worth saying to somebody who isn't looking at Ithmo.
#[derive(Clone, Debug, PartialEq)]
pub enum News {
    /// A private copy stayed on this computer. `count`: the clipboard's change
    /// count, so that Send anyway means this copy and no other.
    /// `guessed`: no app marked it, and Ithmo holds it back because of this.
    NotShared {
        app: Option<String>,
        count: u64,
        guessed: Option<crate::clip::Guess>,
    },
    /// Send clipboard, from the shortcut or the menu: it went to these. `files`:
    /// so many were on it, and are on their way as a transfer.
    ClipboardSent {
        to: Vec<String>,
        files: Option<u64>,
    },
    /// …or it didn't, and what helps.
    ClipboardNotSent {
        why: String,
        help: Help,
    },
    /// All of a send is here. `together`: more than fifty at once, in one folder
    /// of their own (Mission 12 §15).
    Arrived {
        transfer: TransferId,
        from: String,
        what: Arrived,
        place: String,
        together: bool,
        /// Not all of it came (Mission 12 §37).
        part: Option<Part>,
        /// Its bar moved for so long: a window that can be seen shows it for a moment, and the
        /// pop-up waits for that (§39).
        moved: Duration,
    },
    /// All of a send is there, or a part of it (none: `NothingSent`); to several computers,
    /// once the last one has it (Mission 12 §11).
    Sent {
        transfer: TransferId,
        /// The transfer to each of them.
        each: Vec<TransferId>,
        to: Vec<String>,
        what: Arrived,
        part: Option<Part>,
        moved: Duration,
    },
    WantsToSend {
        transfer: TransferId,
        from: String,
        laptop: bool,
        what: String,
    },
    WantsToPair {
        peer: DeviceId,
        from: String,
        laptop: bool,
    },
    Stopped {
        transfer: TransferId,
        why: String,
    },
    /// It's over, and none of it went: said on the computer that sent, and on the other one.
    NothingSent {
        transfer: TransferId,
        why: String,
    },
    NothingArrived {
        transfer: TransferId,
        why: String,
    },
    /// Files that are only in the cloud didn't come, and nothing goes until somebody has said what to do
    /// (Mission 12 §36).
    CloudAsks {
        transfer: TransferId,
        what: String,
        why: String,
    },
    /// A copy that didn't sync by itself. `file`: it's too big for that, and can go as a file.
    NotSynced {
        why: String,
        file: bool,
    },
    ShelfFull {
        why: String,
    },
    PairingLocked {
        why: String,
    },
    /// "Put on Shelf" was pressed, and it's there.
    OnShelf,
    /// A key was pressed and it didn't work: "Not copied", and why.
    NotDone {
        what: String,
        why: String,
    },
}

/// So many files of so many are there; the first that isn't, by name.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub came: u64,
    pub of: u64,
    pub first: String,
}

impl Part {
    /// `word`: "arrived", "sent"
    fn title(&self, word: &str) -> Title {
        Title::of(format!("{} of {} {word}", self.came, self.of))
    }

    /// "2 didn’t come: IMG_2042.heic and 1 more"; `word`: "come", "go"
    fn line(&self, word: &str) -> String {
        let missed = self.of.saturating_sub(self.came);
        let more = if missed > 1 { format!(" and {} more", missed - 1) } else { String::new() };
        format!("{missed} didn’t {word}: {}{more}", self.first)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Help {
    /// It's text: it can wait on the Shelf until the other computer is there.
    PutOnShelf,
    /// It's marked private (`News::NotShared`).
    SendAnyway {
        count: u64,
    },
    Open,
}

/// What arrived, or was sent, in the words of a title.
#[derive(Clone, Debug, PartialEq)]
pub enum Arrived {
    One { name: String, folder: bool },
    Several { count: u64, kind: Several },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Several {
    Photos,
    Files,
    /// Folders are among them.
    Items,
}

impl Arrived {
    /// Of these things, by name, and whether each is a folder.
    pub fn of<'a>(items: impl IntoIterator<Item = (&'a str, bool)>) -> Self {
        let items: Vec<_> = items.into_iter().collect();
        if let [(name, folder)] = items[..] {
            return Arrived::One { name: name.to_owned(), folder };
        }
        let kind = match () {
            _ if items.iter().any(|(_, folder)| *folder) => Several::Items,
            _ if items.iter().all(|(name, _)| is_image_name(name)) => Several::Photos,
            _ => Several::Files,
        };
        Arrived::Several { count: items.len() as u64, kind }
    }

    /// How many things.
    pub fn count(&self) -> u64 {
        match self {
            Arrived::One { .. } => 1,
            Arrived::Several { count, .. } => *count,
        }
    }

    /// `word`: "arrived", "sent"
    fn title(&self, word: &str) -> Title {
        match self {
            Arrived::One { name, .. } => Title { name: Some(name.clone()), words: word.into() },
            Arrived::Several { count, kind } => {
                let (one, more) = match kind {
                    Several::Photos => ("photo", "photos"),
                    Several::Files => ("file", "files"),
                    Several::Items => ("item", "items"),
                };
                Title::of(format!("{count} {} {word}", if *count == 1 { one } else { more }))
            }
        }
    }

    fn icon(&self) -> Icon {
        match self {
            Arrived::One { folder: true, .. } | Arrived::Several { kind: Several::Items, .. } => Icon::Folder,
            Arrived::One { name, .. } if is_image_name(name) => Icon::Photo,
            Arrived::Several { kind: Several::Photos, .. } => Icon::Photo,
            _ => Icon::File,
        }
    }
}

/// What the pop-up, or the note in the window, shows.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub kind: Kind,
    pub icon: Icon,
    pub title: Title,
    /// Open, it adds this.
    pub line: String,
    /// The names in it (computers, files, folders): without room for all of the line they're shortened, and what
    /// happened stays. What stands in “…” is one as well, and the shell adds the computers it knows.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub names: Vec<String>,
    /// At most two, the main one last.
    pub keys: Vec<Key>,
    /// It has a × of its own (one that nobody has to answer, with a key on it).
    pub close: bool,
    /// So long (ms); none: until it's answered, or taken back.
    pub stays: Option<u64>,
}

/// One of a kind shows at a time: a newer one takes the older one's place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    NotShared,
    ClipboardSent,
    ClipboardNotSent,
    Arrived,
    Sent,
    WantsToSend,
    WantsToPair,
    Stopped,
    NotSynced,
    ShelfFull,
    PairingLocked,
    NotDone,
}

impl Kind {
    /// Somebody waits for an answer: it stays until there is one, and news waits for it.
    pub fn asks(self) -> bool {
        matches!(self, Kind::WantsToSend | Kind::WantsToPair)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Icon {
    Lock,
    Ok,
    Warn,
    Photo,
    File,
    Folder,
    Laptop,
    Desktop,
}

/// "Anna’s laptop" and "wants to send": where there's no room, the name gives way.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Title {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub words: String,
}

impl Title {
    fn of(words: impl Into<String>) -> Self {
        Self { name: None, words: words.into() }
    }

    fn who(name: &str, words: &str) -> Self {
        Self { name: Some(name.to_owned()), words: words.to_owned() }
    }

    /// The whole of it, for a screen reader and the log.
    pub fn whole(&self) -> String {
        self.name.as_ref().map_or_else(|| self.words.clone(), |n| format!("{n} {}", self.words))
    }
}

/// What a key does. The same ones in the pop-up and in the window's note.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Does {
    SendAnyway,
    PutOnShelf,
    SendAsFile,
    SendClipboard,
    Copy,
    Show,
    Decline,
    Accept,
    Ignore,
    Open,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Key {
    pub does: Does,
    pub label: &'static str,
    /// The one most people will want.
    pub main: bool,
}

fn key(does: Does) -> Key {
    let label = match does {
        Does::SendAnyway => "Send anyway",
        Does::PutOnShelf => "Put on Shelf",
        Does::SendAsFile => "Send as file",
        Does::SendClipboard => "Send it now",
        Does::Copy => "Copy",
        Does::Show => "Show",
        Does::Decline => "Decline",
        Does::Accept => "Accept",
        Does::Ignore => "Ignore",
        Does::Open => "Open",
    };
    Key { does, label, main: false }
}

fn main_key(does: Does) -> Key {
    Key { main: true, ..key(does) }
}

/// "Desk PC", "Desk PC and Studio", "3 computers"
fn names(list: &[String]) -> String {
    match list {
        [] => "nobody".into(),
        [one] => one.clone(),
        [a, b] => format!("{a} and {b}"),
        more => format!("{} computers", more.len()),
    }
}

/// The first sentence, without its full stop: there's one line for it. ("Desk
/// PC ran out of space. Your files are still on this Mac; …")
fn one_line(why: &str) -> String {
    let end = why.match_indices(". ").map(|(at, _)| at).find(|at| !why[..*at].ends_with(|c: char| c.is_ascii_digit()));
    end.map_or(why, |at| &why[..at]).trim_end_matches('.').to_owned()
}

impl News {
    pub fn kind(&self) -> Kind {
        match self {
            News::NotShared { .. } => Kind::NotShared,
            // (good news about what's on the clipboard, both: one takes the other's place)
            News::ClipboardSent { .. } | News::OnShelf => Kind::ClipboardSent,
            News::ClipboardNotSent { .. } => Kind::ClipboardNotSent,
            News::Arrived { .. } => Kind::Arrived,
            News::Sent { .. } => Kind::Sent,
            News::WantsToSend { .. } => Kind::WantsToSend,
            News::WantsToPair { .. } => Kind::WantsToPair,
            News::Stopped { .. } | News::NothingSent { .. } | News::NothingArrived { .. } | News::CloudAsks { .. } => {
                Kind::Stopped
            }
            News::NotSynced { .. } => Kind::NotSynced,
            News::ShelfFull { .. } => Kind::ShelfFull,
            News::PairingLocked { .. } => Kind::PairingLocked,
            News::NotDone { .. } => Kind::NotDone,
        }
    }

    /// The words, all of them in this one place.
    pub fn message(&self) -> Message {
        let computer = |laptop: bool| if laptop { Icon::Laptop } else { Icon::Desktop };
        let app = crate::consts::APP_NAME;
        let (icon, title, line, keys, close, stays) = match self {
            News::NotShared { app, guessed, .. } => {
                let line = crate::clip::private_line(app.as_deref(), *guessed);
                (Icon::Lock, Title::of("Not shared"), line, vec![key(Does::SendAnyway)], true, Some(5000))
            }
            News::ClipboardSent { to, files } => {
                let title = match files {
                    None => "Clipboard sent".to_owned(),
                    Some(1) => "Sending 1 file".into(),
                    Some(n) => format!("Sending {n} files"),
                };
                // (as files it has only begun: a tick would say that it's there)
                let icon = if files.is_some() { Icon::File } else { Icon::Ok };
                (icon, Title::of(title), format!("To {}", names(to)), vec![], false, Some(2500))
            }
            News::ClipboardNotSent { why, help } => {
                let help = key(match help {
                    Help::PutOnShelf => Does::PutOnShelf,
                    Help::SendAnyway { .. } => Does::SendAnyway,
                    Help::Open => Does::Open,
                });
                (Icon::Warn, Title::of("Clipboard not sent"), one_line(why), vec![help], true, Some(8000))
            }
            // Not all of it: what's missing and why stands on the screen (§37)
            News::Sent { part: Some(part), .. } => {
                (Icon::Warn, part.title("sent"), part.line("go"), vec![key(Does::Open)], true, Some(8000))
            }
            News::Sent { to, what, .. } => {
                (Icon::Ok, what.title("sent"), format!("To {}", names(to)), vec![], false, Some(5000))
            }
            News::Arrived { from, what, place, together, part, .. } => {
                let keys = vec![key(Does::Copy), main_key(Does::Show)];
                let (title, line) = match part {
                    // (many at once: Received has the way back, Mission 12 §15)
                    None if *together => (what.title("arrived"), format!("From {from} · in one folder in {place}")),
                    None => (what.title("arrived"), format!("From {from} · in {place}")),
                    Some(part) => (part.title("arrived"), part.line("come")),
                };
                (what.icon(), title, line, keys, false, Some(8000))
            }
            News::WantsToSend { from, laptop, what, .. } => {
                let keys = vec![key(Does::Decline), main_key(Does::Accept)];
                (computer(*laptop), Title::who(from, "wants to send"), what.clone(), keys, false, None)
            }
            News::WantsToPair { from, laptop, .. } => {
                let keys = vec![key(Does::Ignore), main_key(Does::Open)];
                let line = format!("Open {app} to show the code");
                (computer(*laptop), Title::who(from, "wants to pair"), line, keys, false, None)
            }
            News::Stopped { why, .. } => {
                (Icon::Warn, Title::of("Transfer stopped"), one_line(why), vec![key(Does::Open)], true, Some(8000))
            }
            News::NothingSent { why, .. } => {
                (Icon::Warn, Title::of("Nothing was sent"), one_line(why), vec![key(Does::Open)], true, Some(8000))
            }
            News::NothingArrived { why, .. } => {
                (Icon::Warn, Title::of("Nothing arrived"), one_line(why), vec![key(Does::Open)], true, Some(8000))
            }
            News::NotSynced { why, file } => {
                let help = key(if *file { Does::SendAsFile } else { Does::SendClipboard });
                (Icon::Warn, Title::of("Not synced"), one_line(why), vec![help], true, Some(8000))
            }
            News::ShelfFull { why } => {
                (Icon::Warn, Title::of("Shelf full"), one_line(why), vec![key(Does::Open)], true, Some(8000))
            }
            News::PairingLocked { why } => {
                (Icon::Warn, Title::of("Pairing is locked"), one_line(why), vec![key(Does::Open)], true, Some(8000))
            }
            News::OnShelf => {
                let line = "Your other computers have it there too".into();
                (Icon::Ok, Title::of("On the Shelf"), line, vec![], false, Some(2500))
            }
            News::CloudAsks { what, why, .. } | News::NotDone { what, why } => {
                (Icon::Warn, Title::of(what.clone()), one_line(why), vec![key(Does::Open)], true, Some(8000))
            }
        };
        let names = self.names().into_iter().filter(|name| line.contains(name)).map(str::to_owned).collect();
        Message { kind: self.kind(), icon, title, line, names, keys, close, stays }
    }

    fn names(&self) -> Vec<&str> {
        match self {
            News::NotShared { app, .. } => app.iter().map(String::as_str).collect(),
            News::ClipboardSent { to, .. } => to.iter().map(String::as_str).collect(),
            News::Sent { part: Some(part), .. } | News::Arrived { part: Some(part), .. } => vec![&part.first],
            News::Sent { to, .. } => to.iter().map(String::as_str).collect(),
            News::Arrived { from, place, .. } => vec![from, place],
            _ => vec![],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clip::Guess;

    fn arrived(what: Arrived, together: bool) -> News {
        News::Arrived {
            transfer: TransferId::from_number(1),
            from: "Desk PC".into(),
            what,
            place: "Downloads".into(),
            together,
            part: None,
            moved: Duration::ZERO,
        }
    }

    fn sent(to: &[&str], what: Arrived, part: Option<Part>) -> News {
        let to = to.iter().map(|t| (*t).into()).collect();
        let transfer = TransferId::from_number(1);
        News::Sent { transfer, each: vec![transfer], to, what, part, moved: Duration::ZERO }
    }

    /// The brief's table, row by row: (small, open, keys, how long)
    #[test]
    fn every_message_says_what_the_table_says() {
        let several = |count, kind| Arrived::Several { count, kind };
        let peer = DeviceId::parse(&"a".repeat(32)).unwrap();
        let from = || "Anna’s laptop".to_owned();
        let tid = TransferId::from_number(1);
        let table = [
            (
                News::NotShared { app: Some("Tor Browser".into()), count: 7, guessed: None },
                ("Not shared", "“Tor Browser” marks copies as private", "Send anyway", Some(5000)),
            ),
            (
                News::NotShared { app: Some("Edge".into()), count: 7, guessed: Some(Guess::Password) },
                ("Not shared", "It may be a password from Edge", "Send anyway", Some(5000)),
            ),
            (
                News::NotSynced { why: "It’s on the Desktop, where macOS asks first".into(), file: false },
                ("Not synced", "It’s on the Desktop, where macOS asks first", "Send it now", Some(8000)),
            ),
            (
                News::NotShared { app: Some("Edge".into()), count: 7, guessed: Some(Guess::Picture) },
                ("Not shared", "A picture from Edge itself, not a web page", "Send anyway", Some(5000)),
            ),
            (
                News::ClipboardSent { to: vec!["Desk PC".into()], files: None },
                ("Clipboard sent", "To Desk PC", "", Some(2500)),
            ),
            (
                News::ClipboardSent { to: vec!["Desk PC".into()], files: Some(3) },
                ("Sending 3 files", "To Desk PC", "", Some(2500)),
            ),
            (
                News::ClipboardNotSent { why: "Desk PC isn’t connected right now.".into(), help: Help::PutOnShelf },
                ("Clipboard not sent", "Desk PC isn’t connected right now", "Put on Shelf", Some(8000)),
            ),
            (
                News::ClipboardNotSent {
                    why: "“Tor Browser” marks copies as private".into(),
                    help: Help::SendAnyway { count: 7 },
                },
                ("Clipboard not sent", "“Tor Browser” marks copies as private", "Send anyway", Some(8000)),
            ),
            (
                arrived(several(3, Several::Photos), false),
                ("3 photos arrived", "From Desk PC · in Downloads", "Copy, Show", Some(8000)),
            ),
            (
                arrived(several(427, Several::Files), true),
                ("427 files arrived", "From Desk PC · in one folder in Downloads", "Copy, Show", Some(8000)),
            ),
            // Mission 12, item 11: a send that's complete is said, too
            (
                sent(&["Desk PC"], Arrived::One { name: "3gb.bin".into(), folder: false }, None),
                ("3gb.bin sent", "To Desk PC", "", Some(5000)),
            ),
            (
                sent(&["Desk PC", "Studio", "MacBook Air"], several(3, Several::Photos), None),
                ("3 photos sent", "To 3 computers", "", Some(5000)),
            ),
            // …and what didn't go isn't called sent (§37; none of it: `NothingSent`)
            (
                sent(
                    &["Desk PC"],
                    several(25, Several::Files),
                    Some(Part { came: 25, of: 27, first: "IMG_2042.heic".into() }),
                ),
                ("25 of 27 sent", "2 didn’t go: IMG_2042.heic and 1 more", "Open", Some(8000)),
            ),
            (
                News::WantsToSend { transfer: tid, from: from(), laptop: true, what: "3 files, 24 MB".into() },
                ("Anna’s laptop wants to send", "3 files, 24 MB", "Decline, Accept", None),
            ),
            (
                News::WantsToPair { peer, from: from(), laptop: true },
                ("Anna’s laptop wants to pair", "Open Ithmo to show the code", "Ignore, Open", None),
            ),
            (
                News::Stopped { transfer: tid, why: "Desk PC ran out of space. Nothing was saved there.".into() },
                ("Transfer stopped", "Desk PC ran out of space", "Open", Some(8000)),
            ),
            (
                News::Arrived {
                    transfer: tid,
                    from: "Desk PC".into(),
                    what: Arrived::One { name: "Trip".into(), folder: true },
                    place: "Downloads".into(),
                    together: false,
                    part: Some(Part { came: 25, of: 27, first: "IMG_2042.heic".into() }),
                    moved: Duration::ZERO,
                },
                ("25 of 27 arrived", "2 didn’t come: IMG_2042.heic and 1 more", "Copy, Show", Some(8000)),
            ),
            (
                News::NothingSent {
                    transfer: tid,
                    why: "OneDrive isn’t running on this PC. Open it, then try again.".into(),
                },
                ("Nothing was sent", "OneDrive isn’t running on this PC", "Open", Some(8000)),
            ),
            (
                News::NothingArrived { transfer: tid, why: "OneDrive isn’t running on Desk PC.".into() },
                ("Nothing arrived", "OneDrive isn’t running on Desk PC", "Open", Some(8000)),
            ),
            (
                News::CloudAsks {
                    transfer: tid,
                    what: "1 file didn’t come from iCloud".into(),
                    why: "iCloud didn’t answer. Is this Mac online?".into(),
                },
                ("1 file didn’t come from iCloud", "iCloud didn’t answer", "Open", Some(8000)),
            ),
            (
                News::NotSynced { why: "Too big".into(), file: true },
                ("Not synced", "Too big", "Send as file", Some(8000)),
            ),
            (News::NotSynced { why: "Busy".into(), file: false }, ("Not synced", "Busy", "Send it now", Some(8000))),
            (News::ShelfFull { why: "Full".into() }, ("Shelf full", "Full", "Open", Some(8000))),
            (News::PairingLocked { why: "Why".into() }, ("Pairing is locked", "Why", "Open", Some(8000))),
            (News::OnShelf, ("On the Shelf", "Your other computers have it there too", "", Some(2500))),
            (
                News::NotDone {
                    what: "Not copied".into(), why: "It isn’t in Downloads any more. It may have…".into()
                },
                ("Not copied", "It isn’t in Downloads any more", "Open", Some(8000)),
            ),
        ];
        for (news, (title, line, keys, stays)) in table {
            let m = news.message();
            let labels = m.keys.iter().map(|k| k.label).collect::<Vec<_>>().join(", ");
            assert_eq!((&*m.title.whole(), &*m.line, &*labels, m.stays), (title, line, keys, stays));
            // Two keys at most, one of them the main one; who has to be answered has no ×
            assert!(m.keys.len() <= 2 && m.keys.iter().filter(|k| k.main).count() <= 1, "{m:?}");
            assert_eq!(m.stays.is_none(), m.kind.asks(), "{m:?}");
            assert!(!(m.close && m.kind.asks()), "{m:?}");
        }
    }

    #[test]
    fn a_line_says_which_names_are_in_it() {
        let names = |news: News| news.message().names;
        assert_eq!(
            names(arrived(Arrived::One { name: "plan.pdf".into(), folder: false }, false)),
            ["Desk PC", "Downloads"]
        );
        assert_eq!(
            names(sent(&["Desk PC", "Studio"], Arrived::One { name: "a".into(), folder: false }, None)),
            ["Desk PC", "Studio"]
        );
        // (only what's in the line: "To 3 computers")
        let three = sent(&["Desk PC", "Studio", "Attic"], Arrived::One { name: "a".into(), folder: false }, None);
        assert_eq!(names(three), [""; 0]);
        let part = Part { came: 25, of: 27, first: "IMG_2042.heic".into() };
        let some = Arrived::Several { count: 25, kind: Several::Files };
        assert_eq!(names(sent(&["Desk PC"], some, Some(part))), ["IMG_2042.heic"]);
    }

    #[test]
    fn an_app_nobody_can_name_is_that_app() {
        let line = |guessed| News::NotShared { app: None, count: 1, guessed }.message().line;
        assert_eq!(
            [line(None), line(Some(Guess::Password))],
            ["That app marks copies as private", "It may be a password"]
        );
    }

    #[test]
    fn a_reason_is_one_line() {
        for (why, line) in [
            ("Desk PC ran out of space. Nothing was saved.", "Desk PC ran out of space"),
            ("Cancelled.", "Cancelled"),
            ("The connection to Desk PC dropped at 44%. Send it again.", "The connection to Desk PC dropped at 44%"),
            ("Ithmo couldn’t read “v1. 2.txt”", "Ithmo couldn’t read “v1. 2.txt”"),
        ] {
            assert_eq!(one_line(why), line);
        }
    }

    #[test]
    fn what_arrived_is_called_what_it_is() {
        let title = |items: &[(&str, bool)]| Arrived::of(items.iter().copied()).title("arrived").whole();
        let icon = |items: &[(&str, bool)]| Arrived::of(items.iter().copied()).icon();
        assert_eq!(title(&[("plan.pdf", false)]), "plan.pdf arrived");
        assert_eq!(title(&[("Site photos", true)]), "Site photos arrived");
        assert_eq!(title(&[("a.jpg", false), ("b.HEIC", false)]), "2 photos arrived");
        assert_eq!(title(&[("a.jpg", false), ("b.pdf", false)]), "2 files arrived");
        assert_eq!(title(&[("a.jpg", false), ("Trip", true)]), "2 items arrived");
        assert_eq!(
            [&[("plan.pdf", false)][..], &[("a.jpg", false)], &[("Trip", true)], &[("a.jpg", false), ("b.jpg", false)]]
                .map(icon),
            [Icon::File, Icon::Photo, Icon::Folder, Icon::Photo]
        );
    }

    #[test]
    fn sent_to_one_two_or_many() {
        let to = |n: usize| (0..n).map(|i| format!("PC {i}")).collect::<Vec<_>>();
        let line = |n| News::ClipboardSent { to: to(n), files: None }.message().line;
        assert_eq!([line(1), line(2), line(3)], ["To PC 0", "To PC 0 and PC 1", "To 3 computers"]);
    }
}
