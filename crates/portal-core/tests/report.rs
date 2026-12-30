//! "Report a problem" (Mission 11 §11.2): what's hidden is hidden.
//!
//! The made-up log (`fixtures/report/log.txt`) has every kind of line the
//! technical log can hold, with names chosen to be difficult: with spaces, dots
//! and brackets, ordinary words ("Files"), one that's a person's folder too
//! ("sam"), files with a computer's name in theirs. Nothing in it is anybody's.

mod common;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use common::{TestNode, Transfers, pair, paired_online, start};
use portal_core::clip::MemoryClipboard;
use portal_core::events::TransferPhase;
use portal_core::node::SettingsPatch;
use portal_core::report::{self, Known};

const LOG: &str = include_str!("fixtures/report/log.txt");
/// 2026-12-22 19:16:40 UTC, when the report is made
const NOW: u64 = 1_797_967_000_000;
const QUARTER: u64 = 15 * 60 * 1000;

fn known() -> Known {
    Known {
        computers: ["Sam’s MacBook Pro", "Desk PC", "Files", "sam"].map(String::from).to_vec(),
        also: Vec::new(),
        others: Vec::new(),
        folders: vec!["Weaver family".into()],
        user: Some("sam".into()),
    }
}

/// What must not be in a report, in any case: every name in the made-up log
/// that isn't an ordinary word, and every address, path, app and id
const PRIVATE: &[&str] = &[
    "sam’s",
    "macbook",
    "work mac",
    "desk pc",
    "desk",
    "stranger",
    "laptop (2nd",
    "2nd floor",
    "lab.pc",
    "[new]",
    "zebedee",
    "imac",
    "holiday",
    "mountains",
    "weaver",
    "priya",
    "signed",
    "passport",
    "scan",
    "results",
    "letter",
    "docx’",
    "made in may",
    "big one",
    "latest",
    "very long",
    "an hour ago",
    "will?",
    "will_",
    "192.",
    "172.",
    "168",
    "fe80",
    "2001",
    "db8",
    "::",
    "3c:22",
    ".local",
    "%5",
    "users",
    "c:\\",
    "\\",
    "/sam",
    "sam/",
    "volumes",
    "ssd",
    "nas",
    "appdata",
    "001 –",
    ".rs",
    "code/",
    "keepass",
    "firefox",
    "tor browser",
    "brave",
    "com.example",
    "weavernotes",
    "helper.exe",
    ".exe",
    "chromium",
    "dyn.",
    "0a1b2c3d",
    "aabbcc",
    "1f2e3d",
    "zugriff",
    "verweigert",
    "hello",
];

fn leaks(text: &str) -> Vec<String> {
    let low = text.to_lowercase();
    PRIVATE
        .iter()
        .filter(|p| low.contains(&p.to_lowercase()))
        .map(|p| {
            let at = low.lines().find(|l| l.contains(&p.to_lowercase())).unwrap_or_default();
            format!("{p:?} in: {at}")
        })
        .collect()
}

#[test]
fn nothing_private_is_left_of_a_log_with_every_kind_of_line() {
    let text = report::hide(LOG, &known(), NOW - QUARTER, 0);
    // All of it is there but the two lines that are too old (and a panic's two lines share one mark)
    assert_eq!(text.lines().count(), LOG.lines().count() - 3);
    let left = leaks(&text);
    assert!(left.is_empty(), "{} private things are left:\n  {}", left.len(), left.join("\n  "));
    // The computers are only known by the lines about them: one that was removed, renamed or never paired
    let stranger = report::hide(LOG, &Known::default(), NOW - QUARTER, 0);
    let left = leaks(&stranger);
    assert!(left.is_empty(), "with nothing known, {} are left:\n  {}", left.len(), left.join("\n  "));
}

/// What the made-up log looks like in a report, all of it, to be read. After a
/// change on purpose: `UPDATE_REPORT=1 cargo test -p portal-core --test report`.
#[test]
fn a_report_reads_like_this() {
    let at = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/report/hidden.txt");
    let text = report::hide(LOG, &known(), NOW - QUARTER, 60);
    if std::env::var_os("UPDATE_REPORT").is_some() {
        std::fs::write(&at, &text).unwrap();
    }
    let wanted = std::fs::read_to_string(&at).unwrap_or_default().replace("\r\n", "\n");
    for (i, (is, should)) in text.lines().zip(wanted.lines()).enumerate() {
        assert_eq!(is, should, "line {}", i + 1);
    }
    assert_eq!(text.lines().count(), wanted.lines().count());
}

/// One line, a second before the report is made
fn line(target: &str, message: &str) -> String {
    format!("2026-12-22T19:16:39.000000Z  INFO {target}: {message}")
}

/// What it says in a report, without its time and its tag
fn said(message: &str, known: &Known) -> String {
    let text = report::hide(&line("portal", message), known, 0, 0);
    let (_, rest) = text.trim_end().split_once("  ").expect("a time");
    rest.trim_start().split_once("  ").map_or(rest, |(_, said)| said).trim_start().to_owned()
}

// ---- Names that are hard to tell from what's around them ---------------------

/// Whatever a name is like, nothing of it comes through, in any place of any
/// sentence: also where the names aren't known, and where one breaks the line.
#[test]
fn no_name_comes_through_in_any_place_of_any_sentence() {
    const NAMES: &[&str] = &[
        "Zebedee",
        "Zebedee’s iMac",
        "the Zebedee and the files from Zebedee",
        "Zebedee to Zebedee (Zebedee), Zebedee",
        "(Zebedee)",
        "[Zebedee].zebedee",
        "Zebedee: Zebedee; 3 items",
        "3 items for Zebedee",
        "“Zebedee” isn’t on this Mac any more",
        "Zebedee.pdf",
        "Zebedee/a/Zebedee.zebedee",
        "/Users/zebedee/My Zebedee files/a.zebedee",
        "C:\\Users\\zebedee\\Zebedee",
        "\\\\ZEBEDEE\\zebedee",
        "zebedee.local",
        "zebedee@zebedee.example https://zebedee.example/zebedee",
        "{Zebedee-0000-ZEBEDEE}",
        "Zebedee 🦓 Zebedee",
        "Zebedee\u{301}\u{202e}Zebedee",
        "Zebedee\nZebedee\n2026-12-22T19:16:39.000000Z  INFO zebedee: Zebedee Zebedee",
        "Zebedee\n2026-12-22T19:16:39.000000Z  INFO portal: zebedee Zebedee",
        "Zebedee\r\n2026-12-22T19:16:39.000000Z  WARN portal_core::zebedee_zebedee_zebedee: Zebedee",
        "Zebedee, from 203.0.113.77:50001",
        "07700 900123",
        "900123 Zebedee 07700.900123",
        "Zebedee 20261222.pdf",
        "1",
        "12",
        "-",
    ];
    /// What Ithmo itself puts in brackets: none of it is a name, and no name cuts it in two
    const AMOUNTS: &str = "1.8 GB in 22.4 s, 10.0 MB/s, from 203.0.113.12:47920";
    let sentences = report::sentences();
    assert!(sentences.len() > 250, "only {} sentences", sentences.len());
    for sentence in &sentences {
        for name in NAMES {
            for in_words in ["no answer", AMOUNTS, *name] {
                let mut message = sentence.replace("{Address}", "203.0.113.77:50001");
                for private in ["Computer", "Computers", "File", "What", "Place", "Path", "App", "Types", "Mark"] {
                    message = message.replace(&format!("{{{private}}}"), name);
                }
                let shown = [
                    ("Size", "3.2 GB"),
                    ("Number", "7"),
                    ("Version", "0.6.0"),
                    ("Words", in_words),
                    ("Said", in_words),
                ];
                for (shown, like) in shown {
                    message = message.replace(&format!("{{{shown}}}"), like);
                }
                let log = match message.split_once(' ') {
                    Some(("log", text)) => line("portal_core::node", text),
                    Some((target @ ("launch" | "window" | "key" | "screen"), text)) => line(target, text),
                    _ => line("portal", &message),
                };
                let own = Known { computers: vec!["This one".into(), (*name).to_owned()], ..Known::default() };
                for known in [Known::default(), own] {
                    let text = report::hide(&log, &known, 0, 0).to_lowercase();
                    assert!(!text.contains("zebedee") && !text.contains("203.0"), "{log}\n  became\n{text}");
                    assert!(!text.contains(".example") && !text.contains("🦓") && !text.contains('\u{202e}'), "{text}");
                    if in_words == AMOUNTS && sentence.contains("{Words}") && !name.contains(['/', '\\', '\n']) {
                        assert!(text.contains("1.8 gb in 22.4 s, 10.0 mb/s, from address "), "{log}\n  became\n{text}");
                    }
                    // (a name can be a number)
                    for digits in ["07700", "900123", "20261222"] {
                        assert!(!text.contains(digits), "{log}\n  became\n{text}");
                    }
                }
            }
        }
    }
}

/// Mission 11 §12.7: which key was pressed, what came of it, and the page that's showing. They're
/// Ithmo's own lines, and in what somebody was told a name stands in quotes, whatever it's made of.
#[test]
fn a_pressed_key_is_ithmos_own_line_and_the_name_in_its_answer_is_hidden() {
    let shown = |target: &str, message: &str| report::hide(&line(target, message), &Known::default(), 0, 0);
    let text = shown("key", "send: done");
    assert!(text.contains("key") && text.contains("send: done") && !text.contains("other"), "{text}");
    let text = shown("screen", "settings about");
    assert!(text.contains("screen") && text.contains("settings about") && !text.contains("other"), "{text}");
    let text = shown("key", "resume: didn't work (“Page 2025” still isn’t there.)");
    assert!(text.contains("resume: didn't work (") && !text.contains("Page") && !text.contains("2025"), "{text}");
}

/// Brackets at the end of a name aren't Ithmo's technical part.
#[test]
fn a_names_own_brackets_are_hidden_with_it() {
    for (message, wanted) in [
        ("name This computer is now called MacBook (Will Page)", "This computer is now called Computer A"),
        ("pair Ignored a pairing request from Long (4021)", "Ignored a pairing request from Computer A"),
        (
            "saved Moved 60 items of a delivery to Case (4021) (0 stayed)",
            "Moved 60 items of a delivery to folder 1 (0 stayed)",
        ),
    ] {
        assert_eq!(said(message, &Known::default()), wanted, "{message}");
    }
}

/// A computer called "Files" isn't told from the word by its looks, only by its place.
#[test]
fn names_that_are_ordinary_words_are_hidden_where_they_are_names() {
    let known =
        Known { computers: ["Mac", "Files", "Sent", "the network"].map(String::from).to_vec(), ..Known::default() };
    for (line, wanted) in [
        ("trust Files from Files: always accept", "Files from Computer B: always accept"),
        (
            "sent Sent 2 files (1.0 KB) to Sent (in 0.1 s, 9.0 KB/s)",
            "Sent 2 files (1.0 KB) to Computer C (in 0.1 s, 9.0 KB/s)",
        ),
        (
            "link Connected to the network over the network (192.0.2.7:1, dialled)",
            "Connected to Computer D over the network (address 1:1, dialled)",
        ),
        (
            "pause Files is asleep, or Ithmo was closed there; it carries on when it’s back (at 3 %)",
            "Computer B is asleep, or Ithmo was closed there; it carries on when it’s back (at 3 %)",
        ),
        (
            "clipboard Clipboard synced to Files, Sent and the network (text, 9 bytes)",
            "Clipboard synced to Computer B, Computer C and Computer D (text, 9 bytes)",
        ),
        (
            "resume Files has 1.0 GB of 2.0 GB: continuing from 50 % (file 1 of 2)",
            "Computer B has 1.0 GB of 2.0 GB: continuing from 50 % (file 1 of 2)",
        ),
        (
            "stop Files ran out of space. Your files are still on this Mac; nothing was saved on Files. (cancelled )",
            "Computer B ran out of space. Your files are still on this Mac; nothing was saved on Computer B. (cancelled )",
        ),
        ("send Files isn’t connected right now.", "Computer B isn’t connected right now."),
        // …and in a line that nobody knows
        ("offer Files wobbles, says Sent", "Computer B …, says Computer C"),
    ] {
        assert_eq!(said(line, &known), wanted);
    }
}

#[test]
fn a_file_with_a_computers_name_in_its_own_is_one_file() {
    let known = Known { computers: ["Mac", "Desk PC", "Bob"].map(String::from).to_vec(), ..Known::default() };
    assert_eq!(
        said("offer Offered letter to Bob to Desk PC (1.0 KB)", &known),
        "Offered file 1 to Computer B (1.0 KB)"
    );
    assert_eq!(
        said("offer Offered letter to Bob.pdf to Desk PC (1.0 KB)", &known),
        "Offered file 1.pdf to Computer B (1.0 KB)"
    );
    assert_eq!(
        said("offer Desk PC offers Desk PC offers.txt (1.0 KB)", &known),
        "Computer B offers file 1.txt (1.0 KB)"
    );
    assert_eq!(
        said("skip Left out a (b) (link (shortcut), skipped)", &known),
        "Left out file 1 (link (shortcut), skipped)"
    );
    assert_eq!(
        said("saved Saved made in May.txt in sam/Downloads (1.0 KB, /Users/sam/Downloads)", &known),
        "Saved file 1.txt in folder 1/Downloads (1.0 KB, ~/Downloads)"
    );
}

/// A folder can be called "12", as cameras and photo apps do, and one "cafe":
/// that's nothing to look for in an address, a size, a speed or a version.
#[test]
fn a_name_never_cuts_an_address_or_a_number_in_two() {
    let log = [
        "skip Left out Weaver/12/.DS_Store (system file, skipped)",
        "skip Left out 1/22/.DS_Store (system file, skipped)",
        "skip Left out cafe/-/beta/.DS_Store (system file, skipped)",
        "link Connected to studio.local over Wi-Fi (10.0.1.12:47920, dialled)",
        "link Connected to studio.local over Wi-Fi ([2001:db8:cafe:77:aa01:bb02:cc03:dd04]:47920, dialled)",
        "sent Sent 2 files (1.8 GB) to studio.local (in 22.4 s, 10.0 MB/s)",
        "refuse studio.local needs an update to work with this one. (from 203.0.113.12:50111, protocol 5, version 0.6.0-beta.5)",
        "refuse Update Ithmo on studio.local: Settings, then Check for updates. (from 203.0.113.12:50111, protocol 5, version 0.6.0-beta.5)",
        "error studio.local reported a problem (Protocol: studio.local says cafe from 10.0.1.12)",
    ]
    .map(|m| line("portal", m))
    .join("\n");
    let text = report::hide(&log, &Known::default(), 0, 0);
    let said: Vec<&str> = text.lines().map(|l| l[25..].trim()).collect();
    assert_eq!(
        said,
        [
            "Left out folder 1/folder 2/.DS_Store (system file, skipped)",
            "Left out folder 3/folder 4/.DS_Store (system file, skipped)",
            "Left out folder 5/folder 6/folder 7/.DS_Store (system file, skipped)",
            "Connected to Computer A over Wi-Fi (address 1:47920, dialled)",
            "Connected to Computer A over Wi-Fi (address 2:47920, dialled)",
            "Sent 2 files (1.8 GB) to Computer A (in 22.4 s, 10.0 MB/s)",
            "Computer A needs an update to work with this one. (from address 3:50111, protocol 5, version 0.6.0-beta.5)",
            "Update Ithmo on Computer A: Settings, then Check for updates. (from address 3:50111, protocol 5, version 0.6.0-beta.5)",
            // (a name that is an address is a name all the same)
            "Computer A reported a problem (Protocol: Computer A says folder 5 from address 1)",
        ]
    );
}

/// Why it stopped is what a report is for. It's Ithmo's own words for what it
/// was doing: "writing" is no file's name, here or in a later line.
#[test]
fn why_a_transfer_stopped_is_said_in_words() {
    for doing in [
        "creating a folder",
        "creating a file",
        "making a link",
        "opening a file",
        "writing",
        "moving into place",
        "unpacking",
        "saving",
        "finishing",
        "writer stopped",
        "close without a file",
    ] {
        let why = format!("{doing}: Input/output error (os error 5)");
        for (tagged, computer) in [
            (format!("stop The transfer stopped: {why}. Nothing was saved. (io {why})"), ""),
            (
                format!(
                    "stop Ithmo isn’t allowed to write to the receive folder ({doing}). Nothing was saved. (access_denied {doing})"
                ),
                "",
            ),
            (
                format!(
                    "stop Desk PC couldn’t save the files ({doing}). Your files are still on this Mac; nothing was saved on Desk PC. (cancelled {doing})"
                ),
                "Desk PC",
            ),
            (
                format!(
                    "stop Desk PC stopped the transfer (io). Your files are still on this Mac; nothing was saved on Desk PC. (cancelled {why})"
                ),
                "Desk PC",
            ),
        ] {
            let wanted = tagged
                .strip_prefix("stop ")
                .unwrap()
                .replace(if computer.is_empty() { "\0" } else { computer }, "Computer A");
            assert_eq!(said(&tagged, &Known::default()), wanted);
        }
    }
    let there = "/Volumes/Weaver/Zebedee: No space left on device (os error 28)";
    let text = said(&format!("stop The transfer stopped: {there}. Nothing was saved. (io {there})"), &Known::default());
    assert!(!text.contains("Weaver") && !text.contains("Volumes") && text.ends_with("(os error 28))"), "{text}");
}

#[test]
fn a_file_keeps_its_type_only_if_everybody_knows_it() {
    let shows = |name: &str| said(&format!("skip Left out {name} (system file, skipped)"), &Known::default());
    for (name, shown) in [
        ("Holiday.MOV", "file 1.MOV"),
        ("archive.tar.gz", "file 1.gz"),
        ("minutes.Weaver", "file 1"),
        ("Dr. Weaver", "file 1"),
        (".weaver", "file 1"),
        ("README", "file 1"),
        ("a/b/Thumbs.db", "folder 1/folder 2/Thumbs.db"),
    ] {
        assert_eq!(shows(name), format!("Left out {shown} (system file, skipped)"), "{name}");
    }
}

/// …also when a Mac and a PC write its "é" differently, and when one line only has its folder
/// A send of many thousands of files names every one of them, and each name is
/// looked for in each line: that mustn't take minutes, with a send going on.
#[test]
fn a_log_with_very_many_names_takes_no_time() {
    // (as a camera calls them: they all begin alike)
    let log: Vec<String> = (0..20_000)
        .map(|i| match i % 3 {
            0 => line("portal", &format!("skip Left out Weaver {i}/IMG_{i}.mov (link (shortcut), skipped)")),
            1 => line("portal", &format!("newer wobbly Weaver {} and IMG_{}.mov is not in the list", i - 1, i - 1)),
            _ => line("portal", &format!("error Couldn’t save History (IMG_{}.mov was wobbly)", i - 2)),
        })
        .collect();
    let began = std::time::Instant::now();
    let text = report::hide(&log.join("\n"), &Known::default(), 0, 0);
    assert!(!text.contains("Weaver") && !text.contains("IMG"), "{}", &text[..2000]);
    assert_eq!(text.lines().count(), log.len());
    assert!(text.contains("… folder 6667 and file 6667.mov is not in the …"), "{}", &text[text.len() - 600..]);
    // (well under a second here; looked for one by one it takes minutes)
    assert!(began.elapsed() < std::time::Duration::from_secs(20), "{:?}", began.elapsed());
}

#[test]
fn the_same_thing_has_the_same_stand_in_all_the_way_through() {
    let log = [
        "offer Offered Re\u{301}sume\u{301}s to Desk PC (1.0 KB)",
        "skip Left out R\u{e9}sum\u{e9}s/old/a.pdf (link (shortcut), skipped)",
        "offer Desk PC offers a.pdf (1.0 KB)",
        "link Connected to Desk PC over Wi-Fi ([fe80::1%5]:47920, dialled)",
        "found Desk PC also at [fe80:0::1%9]:47920 via mDNS",
        "newer wobbly thing about a.pdf and Desk PC at fe80::1",
    ]
    .map(|m| line("portal", m))
    .join("\n");
    let text = report::hide(&log, &Known::default(), 0, 0);
    let said: Vec<&str> = text.lines().map(|l| l[25..].trim()).collect();
    assert_eq!(
        said,
        [
            "Offered folder 1 to Computer A (1.0 KB)",
            "Left out folder 1/folder 2/file 1.pdf (link (shortcut), skipped)",
            "Computer A offers file 1.pdf (1.0 KB)",
            "Connected to Computer A over Wi-Fi (address 1:47920, dialled)",
            "Computer A also at address 1:47920 via mDNS",
            "… about file 1.pdf and Computer A at address 1",
        ]
    );
}

/// Of a line that nobody knows: Ithmo's own words, and numbers only where they say how much.
#[test]
fn a_line_nobody_knows_shows_only_ithmos_own_words() {
    let says = |text: &str| said(text, &Known::default());
    assert_eq!(says("newer flat 12, 7 Mill Lane, 07700 900123"), "…");
    assert_eq!(
        says("pause the wobbly pause was 12 min for 3.2 GB at 44 % (os error 13)"),
        "the … pause was 12 min for 3.2 GB at 44 % (os error 13)"
    );
    assert_eq!(says("link closed: “the files for the other computer” wobbled on it"), "closed: “…” … on it");
    assert_eq!(
        says("error it can’t be opened: /Users/sam/the files for the other computer (os error 2)"),
        "it can’t be opened: … (os error 2)"
    );
    assert_eq!(says("Weaver Weaver"), "…");
    // Other people's code writes to the log too
    let other = report::hide(&line("weaver::weaver", "Weaver is connected to the network"), &Known::default(), 0, 0);
    assert!(other.trim_end().ends_with("other      … is connected to the network"), "{other}");
}

/// What the system calls something that went wrong is what helps most, and
/// says nothing about anybody.
#[test]
fn the_systems_words_for_what_went_wrong_are_shown() {
    use std::io::ErrorKind::*;
    for kind in [
        AddrInUse,
        AddrNotAvailable,
        AlreadyExists,
        BrokenPipe,
        ConnectionAborted,
        ConnectionRefused,
        ConnectionReset,
        Deadlock,
        DirectoryNotEmpty,
        FileTooLarge,
        HostUnreachable,
        Interrupted,
        InvalidData,
        InvalidInput,
        IsADirectory,
        NetworkDown,
        NetworkUnreachable,
        NotADirectory,
        NotConnected,
        NotFound,
        Other,
        OutOfMemory,
        PermissionDenied,
        QuotaExceeded,
        ReadOnlyFilesystem,
        ResourceBusy,
        StorageFull,
        TimedOut,
        UnexpectedEof,
        Unsupported,
        WouldBlock,
    ] {
        let says = kind.to_string();
        assert!(says.split_whitespace().all(report::is_word), "{says}");
    }
    // (macOS and Windows have more of them than Rust has kinds for)
    let line = said("link dial Desk PC: no link (192.0.2.7:47920 uncategorized error)", &Known::default());
    assert_eq!(line, "dial Computer A: no link (address 1:47920 uncategorized error)");
}

// ---- Nothing is written that a report wouldn't know ----------------------------

/// Functions that put a whole sentence into words for somebody else to say:
/// where, and the tag of the line it becomes.
const WORDERS: &[(&str, &str, &str)] = &[
    ("src/clip.rs", "fn private_words(", "clipboard"),
    ("src/clip.rs", "fn maybe_words(", "clipboard"),
    ("src/node/mod.rs", "fn update_advice(", "refuse"),
    ("src/node/xfer.rs", "fn failure_text(", "stop"),
    ("src/node/xfer.rs", "fn checked_words(", "verify"),
    ("src/transfer/mod.rs", "fn changing_words(", "file"),
    ("../../src-tauri/src/bridge.rs", "fn pressed_line(", "key"),
];
/// Places that say what was put into words elsewhere, where this test doesn't
/// follow it: the file, and what it says. How its sentences get into `says.txt`:
const WORDED_ELSEWHERE: &[(&str, &str)] = &[
    // by WORDERS
    ("src/node/clip.rs", "clip::private_words(app)"),
    ("src/node/clip.rs", "clip::maybe_words(app, guess)"),
    ("src/node/mod.rs", "advice"),
    ("src/node/xfer.rs", "msg.clone()"),
    ("src/node/xfer.rs", "words"),
    ("src/node/xfer.rs", "text.clone()"),
    ("src/node/resume.rs", "text.clone()"),
    ("../../src-tauri/src/bridge.rs", "pressed_line(&key, failed.as_deref())"),
    // by who calls the function this is in (`calls` reads those too)
    ("src/node/netwatch.rs", "what"),
    ("src/node/pair.rs", "why.to_owned()"),
    ("src/node/xfer.rs", "n.clone()"),
    // by hand: one sentence that's a constant; one put together in a `map`; what came of a
    // transfer that was read back; what Send answers; and one with too little written out in it
    ("src/node/xfer.rs", "SAVE_FAILED"),
    ("src/node/join.rs", "super::xfer::SAVE_FAILED"),
    ("src/node/xfer.rs", "line"),
    ("src/node/resume.rs", "note.clone()"),
    ("src/node/xfer.rs", "e"),
    ("src/node/clip.rs", "{what} from {from}, {where_}"),
    // the page that's showing, by its own name (`screenName` in the window)
    ("../../src-tauri/src/bridge.rs", "short(&name, 100)"),
];

/// Every place in the source that writes to the log has its sentence in
/// `says.txt`. Without it a report hides nearly all of such a line: nothing
/// leaks, but it's no help either. (A new line? Add its sentence there, and
/// mark what's private in it.)
#[test]
fn every_line_ithmo_writes_has_its_sentence() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let sentences = report::sentences();
    let (mut missing, mut looked_at) = (Vec::new(), 0);
    for dir in ["src", "../portal-sys/src", "../../src-tauri/src"] {
        for file in rust_files(&here.join(dir)) {
            let source = std::fs::read_to_string(&file).unwrap().replace("\r\n", "\n");
            let source = source.split("\n#[cfg(test)]\n").next().unwrap();
            let name = file.strip_prefix(here).unwrap().display().to_string().replace('\\', "/");
            for (_, start, tag) in WORDERS.iter().filter(|(file, ..)| name == *file) {
                let body = &source[source.find(start).unwrap_or_else(|| panic!("{name} has no {start}"))..];
                let body = &body[body.find(" {\n").unwrap() + 2..];
                let said = values_in(&until(body, '}'), None);
                assert!(!said.is_empty(), "{name}: {start} says nothing");
                let call = Call { sentences: said.iter().map(|s| format!("{tag} {s}")).collect(), ..Call::of(tag) };
                missing.extend(call.unknown(&sentences).map(|why| format!("{name}, {start}…): {why}")));
            }
            let elsewhere = |what: &str| WORDED_ELSEWHERE.contains(&(&*name, what));
            for mut call in calls(source) {
                looked_at += 1;
                call.sentences.retain(|s| !elsewhere(s.strip_prefix(&call.tag).unwrap_or(s).trim_start()));
                if let Some(why) = call.unknown(&sentences) {
                    missing.push(format!("{name}:{}: {why}", call.at));
                }
                if let Some(what) = call.unseen.as_deref().filter(|w| !elsewhere(w)) {
                    missing.push(format!(
                        "{name}:{}: whatever `{what}` can be, and the place itself in WORDED_ELSEWHERE",
                        call.at
                    ));
                }
            }
        }
    }
    assert!(looked_at > 200, "only {looked_at} places found: has the way Ithmo writes to its log changed?");
    assert!(
        missing.is_empty(),
        "a report can’t show these; add them to src/report/says.txt, with what’s private in them marked:\n  {}",
        missing.join("\n  ")
    );
}

/// (The comparison itself: it has to tell a new sentence from one that's there.)
#[test]
fn a_sentence_is_the_same_only_if_nothing_else_is_written_in_it() {
    let known = "link {Computer} can be reached over Wi-Fi; not paired ({Words})";
    for yes in [
        "link {name} can be reached over {over}; not paired ({} of {})",
        "link {} can be reached over Wi-Fi; not paired ({:?})",
        "link {name} can be reached over {over}; not paired (no answer from {addr})",
    ] {
        assert!(same(yes, known), "{yes}");
    }
    for no in [
        "link {name} can be reached over {over}; not paired",
        "link {name} can’t be reached over {over}; not paired ({})",
        "link the {name} can be reached over {over}; not paired ({})",
        "net {name} can be reached over {over}; not paired ({})",
    ] {
        assert!(!same(no, known), "{no}");
    }
    let known = "stop {Words} ran out of space. Nothing was saved. Free up space or choose another folder.";
    assert!(same("stop {} ran out of space. {nothing} Free up space or choose another folder.", known));
    assert!(!same("stop The connection to {name} dropped at {percent}%. {nothing} {again}", known));
}

/// (And it has to find what a variable can hold, and nothing else.)
#[test]
fn a_sentence_is_found_where_a_variable_gets_it() {
    let source = r#"
    fn before(&self) { let what = "not this"; }
    fn here(&mut self, code: &str) {
        let (what, why) = match outcome {
            Err(e) => {
                let note = "nor this";
                self.note = Some("nor that".into());
                ("Couldn’t move it".to_owned(), Some(e))
            }
            Ok(n) => (format!("Moved {n} to {}", name(&n, "x; {y}")), None),
        };
        let text = if code == "disk_full" {
            "There’s no room"
        } else {
            match code {
                "a" | "b" => "It’s \"one\" of two; (both)",
                _ => return format!("It’s {code}"),
            }
        };
"#;
    assert_eq!(values_of(source, "what"), ["Couldn’t move it", "Moved {n} to {}"]);
    assert_eq!(values_of(source, "text.clone()"), ["There’s no room", "It’s \"one\" of two; (both)", "It’s {code}"]);
    assert!(values_of(source, "why").is_empty() && values_of(source, "code").is_empty());
}

fn rust_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).unwrap() {
        let path = e.unwrap().path();
        if path.is_dir() {
            out.extend(rust_files(&path));
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
    out.sort();
    out
}

/// One place that writes to the log: `self.say("link", format!("Connected to {name}"), …)`
struct Call {
    at: usize,
    tag: String,
    /// The sentence as it's written there, if it's written there: "link Connected to {name}"
    sentences: Vec<String>,
    /// Words that stand beside it: its technical part, "file" and "files"
    words: Vec<String>,
    /// It says something this test can't follow to where it's put into words
    unseen: Option<String>,
}

impl Call {
    fn of(tag: &str) -> Call {
        Call { at: 0, tag: tag.to_owned(), sentences: Vec::new(), words: Vec::new(), unseen: None }
    }

    fn unknown(&self, sentences: &[String]) -> Option<String> {
        let mut new = Vec::new();
        for s in &self.sentences {
            let own = s.strip_prefix(&self.tag).unwrap_or(s);
            // (what's only put together there was written somewhere else)
            // (its technical part is only written out in the table where something in it is private)
            let detailed = format!("{s} ({{}})");
            let known = || sentences.iter().any(|k| same(s, k) || same(&detailed, k));
            if fixed(own).chars().any(char::is_alphabetic) && !known() {
                new.push(format!("{s:?}"));
            }
        }
        if !new.is_empty() {
            return Some(new.join(", "));
        }
        let unknown: Vec<String> = self
            .words
            .iter()
            .flat_map(|w| {
                fixed(w)
                    .split(|c: char| c.is_whitespace() || "()[],;:/".contains(c))
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            })
            .filter(|w| w.chars().any(char::is_alphabetic) && !report::is_word(w))
            .collect();
        (!unknown.is_empty()).then(|| format!("the words {unknown:?} (for a line that begins with +)"))
    }
}

/// What's written out in a format string: "Sent {what} to {name}" is "Sent  to "
fn fixed(format: &str) -> String {
    let mut out = String::new();
    let mut rest = format;
    while let Some((before, after)) = rest.split_once('{') {
        out += before;
        out.push(' ');
        rest = after.split_once('}').map_or("", |(_, r)| r);
    }
    out + rest
}

/// Can the format string `written` come out as the sentence `known`? What it
/// puts in is one of the things there, or some words ("Wi-Fi"); what a sentence
/// only has as {Words} can be written out in it. The last one can be all the
/// rest (a technical part that was put together before). Everything else has to
/// be the same, and be a good part of the sentence: otherwise one that begins
/// with {Words} would be whatever ends in something that's put in.
fn same(written: &str, known: &str) -> bool {
    #[derive(Clone, Copy, PartialEq)]
    enum P {
        Is(char),
        Any,
        Words,
    }
    let read = |s: &str, known: bool| -> Vec<P> {
        let mut out = Vec::new();
        let mut rest = s;
        while let Some((before, after)) = rest.split_once('{') {
            let (name, r) = after.split_once('}').unwrap_or((after, ""));
            out.extend(before.chars().map(P::Is));
            out.push(if known && name == "Words" { P::Words } else { P::Any });
            rest = r;
        }
        out.extend(rest.chars().map(P::Is));
        out
    };
    let (w, k) = (read(written, false), read(known, true));
    if w.iter()
        .zip(&k)
        .find(|(a, b)| !matches!((a, b), (P::Is(x), P::Is(y)) if x == y))
        .is_some_and(|(a, b)| matches!((a, b), (P::Is(_), P::Is(_))))
    {
        return false; // (nearly all of them: another tag, another first word)
    }
    let last = w.iter().rposition(|p| *p == P::Any);
    // (the tag is the same anyway)
    let tag = known.chars().take_while(|c| *c != ' ').count();
    let letter = |j: usize| u32::from(j > tag && matches!(k[j], P::Is(c) if c.is_alphabetic()));
    // can[i][j]: what's left of `written` from i on can be what's left of `known` from j on,
    // with so many letters that are written out in both
    let mut can: Vec<Vec<Option<u32>>> = vec![vec![None; k.len() + 2]; w.len() + 2];
    // …where what's put in at i stands for the words from j on
    let mut words = can.clone();
    for i in (0..=w.len()).rev() {
        for j in (0..=k.len()).rev() {
            words[i][j] =
                k.get(j).filter(|p| matches!(p, P::Is(_))).and_then(|_| can[i + 1][j + 1].max(words[i][j + 1]));
            can[i][j] = match (w.get(i), k.get(j)) {
                (None, None) => Some(0),
                (_, Some(P::Words)) => can[i][j + 1].max(can[i + 1][j]),
                (Some(P::Any), Some(_)) if Some(i) == last => can[i + 1][j + 1].max(can[i][j + 1]),
                (Some(P::Any), Some(P::Is(_))) => words[i][j],
                (Some(P::Any), Some(P::Any)) => can[i + 1][j + 1],
                (Some(P::Is(a)), Some(P::Is(b))) if a == b => can[i + 1][j + 1].map(|n| n + letter(j)),
                _ => None,
            };
        }
    }
    let all: u32 = (0..k.len()).map(letter).sum();
    can[0][0].is_some_and(|both| both * 4 >= all)
}

fn calls(source: &str) -> Vec<Call> {
    let mut out = Vec::new();
    for (start, how) in [
        (".say(", "say"),
        (".tech(", "say"),
        // (these say what they're given: which of their arguments, and under which tag)
        (".on_network_change(", "0 net"),
        (".end_pairing(", "1 pair"),
        ("notes.note(", "0 resume"),
        ("tracing::info!(", "log"),
        ("tracing::warn!(", "log"),
        ("tracing::error!(", "log"),
        ("launch::step(", "launch"),
        ("window::show(", "window"),
        ("window::hide(", "window"),
        ("window::bring_forward(", "window"),
        ("open_for_attention(", "window"),
    ] {
        for (i, _) in source.match_indices(start) {
            let args = arguments(&source[i + start.len()..]);
            let at = source[..i].matches('\n').count() + 1;
            let literal = |arg: &str| strings(arg).into_iter().next().unwrap_or_default();
            let call = match how {
                "say" | "0 net" | "1 pair" | "0 resume" => {
                    let (n, tag) = match how.split_once(' ') {
                        Some((n, tag)) => (n.parse().unwrap(), tag.to_owned()),
                        None => (1, literal(args.first().map_or("", String::as_str))),
                    };
                    let Some(text) = args.get(n).filter(|_| !tag.is_empty()) else { continue };
                    let all = strings(text);
                    let written = ["\"", "format!(", "if "].iter().any(|w| text.starts_with(w));
                    let sentences = match all.split_first() {
                        Some(_) if text.starts_with("if ") => all.clone(),
                        Some((first, _)) if written => vec![first.clone()],
                        _ => values_of(&source[..i], text),
                    };
                    let unseen = (!written && sentences.is_empty()).then(|| text.clone());
                    let words = if text.starts_with("format!(") { all[1..].to_vec() } else { Vec::new() };
                    let detail = args.get(2).filter(|_| start == ".say(").map(|d| strings(d)).unwrap_or_default();
                    Call {
                        at,
                        sentences: sentences.iter().map(|s| format!("{tag} {s}")).collect(),
                        tag,
                        words: [words, detail].concat(),
                        unseen,
                    }
                }
                "log" => {
                    let target = args.first().and_then(|a| a.strip_prefix("target: ")).map(literal);
                    let text = literal(&args[usize::from(target.is_some())]);
                    let words = args[1 + usize::from(target.is_some())..].iter().flat_map(|a| strings(a)).collect();
                    // (what goes to "portal" begins with its tag)
                    let tag = target.unwrap_or_else(|| "log".into());
                    let sentence = if tag == "portal" { text } else { format!("{tag} {text}") };
                    Call { at, sentences: vec![sentence], tag, words, unseen: None }
                }
                "launch" => Call {
                    at,
                    tag: "launch".into(),
                    sentences: vec![format!("launch {}", literal(&args[0]))],
                    words: Vec::new(),
                    unseen: None,
                },
                _ => Call {
                    at,
                    tag: "window".into(),
                    sentences: Vec::new(),
                    words: args.iter().flat_map(|a| strings(a)).collect(),
                    unseen: None,
                },
            };
            out.push(call);
        }
    }
    out
}

/// The sentences a variable can hold, from where the function it's in gives
/// it its value: `let text = if … { "…" } else { format!("…") }`, or one of
/// several at once, `let (what, why) = match … { … => (format!("…"), None) }`.
fn values_of(before: &str, what: &str) -> Vec<String> {
    let name = what.trim_start_matches('&').split('.').next().unwrap_or_default();
    let body = &before[before.rfind("fn ").unwrap_or(0)..];
    let given = body.match_indices("let ").filter_map(|(i, _)| {
        let (pattern, value) = body[i + 4..].split_once(" = ")?;
        let mut names = pattern.trim_matches(['(', ')']).split(", ");
        let place = names.position(|n| n.trim_start_matches("mut ").split(':').next() == Some(name))?;
        Some((value, pattern.starts_with('(').then_some(place)))
    });
    given.last().map(|(value, place)| values_in(&until(value, ';'), place)).unwrap_or_default()
}

/// The sentences that are written where the value of `source` comes from: at
/// the end of each of its blocks and branches. `place`: it's one of several,
/// which stand in brackets.
fn values_in(source: &str, place: Option<usize>) -> Vec<String> {
    // (what's kept for later in there isn't it)
    let mut value = String::new();
    let mut rest = source;
    while let Some(i) = rest.find("let ") {
        if rest[..i].chars().next_back().is_some_and(|c| !c.is_whitespace()) {
            value += &rest[..i + 4];
            rest = &rest[i + 4..];
            continue;
        }
        value += &rest[..i];
        rest = &rest[i..];
        rest = &rest[(until(rest, ';').len() + 1).min(rest.len())..];
    }
    value += rest;
    let begins =
        |before: &str| before.is_empty() || ["{", "}", ";", "=>", "return"].iter().any(|b| before.ends_with(b));
    let (mut out, mut next) = (Vec::new(), 0);
    while let Some(c) = value[next..].chars().next() {
        let i = next;
        next += if c == '"' { quoted(&value[i..]) } else { c.len_utf8() };
        if c.is_whitespace() || !begins(value[..i].trim_end()) {
            continue;
        }
        let here = match (place, value[i..].strip_prefix('(')) {
            (Some(n), Some(several)) => arguments(several).into_iter().nth(n).unwrap_or_default(),
            (Some(_), None) => continue,
            (None, _) => value[i..].to_owned(),
        };
        let text = here.strip_prefix("format!(").unwrap_or(&here).trim_start();
        // (`"disk_full" => …`: that's what it's compared with)
        let after = text[quoted(text)..].trim_start();
        if text.starts_with('"') && !after.starts_with("=>") && !after.starts_with('|') {
            out.extend(strings(&text[..quoted(text)]));
        }
    }
    out
}

/// How long the string is that begins here, with its quotes
fn quoted(source: &str) -> usize {
    let mut chars = source.char_indices().skip(1);
    while let Some((i, c)) = chars.next() {
        match c {
            '\\' => drop(chars.next()),
            '"' => return i + 1,
            _ => {}
        }
    }
    source.len()
}

/// What stands between here and `end`, at this level
fn until(source: &str, end: char) -> String {
    let mut depth = 0;
    let mut chars = source.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '"' => {
                while let Some((_, c)) = chars.next().filter(|(_, c)| *c != '"') {
                    if c == '\\' {
                        chars.next();
                    }
                }
            }
            c if depth == 0 && (c == end || [')', ']', '}'].contains(&c)) => return source[..i].to_owned(),
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            _ => {}
        }
    }
    source.to_owned()
}

/// The arguments of a call, from just after its bracket
fn arguments(source: &str) -> Vec<String> {
    let (mut depth, mut args, mut now) = (0, Vec::new(), String::new());
    let mut chars = source.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                now.push(c);
                while let Some(c) = chars.next() {
                    now.push(c);
                    match c {
                        '\\' => now.extend(chars.next()),
                        '"' => break,
                        _ => {}
                    }
                }
                continue;
            }
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' if depth == 0 => break,
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => {
                args.push(std::mem::take(&mut now).trim().to_owned());
                continue;
            }
            _ => {}
        }
        now.push(c);
    }
    if !now.trim().is_empty() {
        args.push(now.trim().to_owned());
    }
    args
}

/// The strings written in a piece of source, as they come out in the log
fn strings(source: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = source;
    while let Some(from) = rest.find('"') {
        let mut end = from + 1;
        while rest.as_bytes().get(end).is_some_and(|c| *c != b'"') {
            end += if rest.as_bytes()[end] == b'\\' { 2 } else { 1 };
        }
        let text = rest[from + 1..end.min(rest.len())].replace("\\\"", "\"").replace("{APP_NAME}", "Ithmo");
        // (a string that goes on in the next line of the source)
        let mut lines = text.split("\\\n");
        let mut joined = lines.next().unwrap_or_default().to_owned();
        for l in lines {
            joined += l.trim_start();
        }
        out.push(joined);
        rest = &rest[(end + 1).min(rest.len())..];
    }
    out
}

// ---- The whole report ------------------------------------------------------------

/// The technical log of this test program, as the app writes it to its file
static WRITTEN: Mutex<Vec<u8>> = Mutex::new(Vec::new());
fn written() -> String {
    String::from_utf8(WRITTEN.lock().unwrap().clone()).unwrap()
}

struct ToLog;
impl std::io::Write for ToLog {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        WRITTEN.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

async fn send(from: &mut TestNode, to: &mut TestNode, paths: Vec<PathBuf>) {
    from.core.send(&to.id().await, paths).await.unwrap();
    to.wait_for("the offer", |s| s.transfer().is_some_and(|t| t.phase == TransferPhase::Offered)).await;
}

/// Two computers do what people do with them, one called with an ordinary word
/// and one with a hard name, and then a report is made on one of them: each
/// line its core wrote is one that a report can show, and no name comes through.
#[tokio::test(flavor = "multi_thread")]
async fn a_report_of_a_real_session_tells_everything_but_names() {
    let _ = tracing_subscriber::fmt()
        .with_ansi(false)
        .with_max_level(tracing::Level::INFO)
        .with_writer(|| ToLog)
        .try_init();
    let clip = Arc::new(MemoryClipboard::default());
    let on_mac = clip.clone();
    let mut mac = start("Weaver’s iMac – attic (old)", move |c| {
        c.clipboard = on_mac;
        c.app_version = "0.6.0-beta.5".into();
    })
    .await;
    let mut pc = start("Files", |c| c.app_version = "0.6.0-beta.5".into()).await;
    pair(&mut mac, &mut pc).await;

    let home = tempfile::tempdir().unwrap();
    let there = |name: &str, bytes: usize| {
        let path = home.path().join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, vec![7u8; bytes]).unwrap();
        path
    };
    // Sent and received, in both directions
    there("Weaver to Weaver (2026)/Zebedee.jpg", 3000);
    there("Weaver to Weaver (2026)/.DS_Store", 10);
    let folder = home.path().join("Weaver to Weaver (2026)");
    let letter = there("letter from Weaver to Files.pdf", 40_000);
    send(&mut mac, &mut pc, vec![folder, letter.clone()]).await;
    pc.accept(false).await;
    for n in [&mut mac, &mut pc] {
        n.wait_for("arrived", |s| s.transfer().is_some_and(|t| t.phase == TransferPhase::Done)).await;
        n.dismiss().await;
    }
    send(&mut pc, &mut mac, vec![there("Weaver offers Zebedee.weaver", 2000)]).await;
    mac.decline().await;
    pc.wait_for("declined", |s| s.transfer().is_some_and(|t| t.phase != TransferPhase::Offered)).await;
    // A clipboard, a private copy, the Shelf
    mac.core.set_clip_sync(&pc.id().await, true).await;
    mac.wait_for("shared", |s| s.peers.iter().any(|p| p.clip.as_ref().is_some_and(|c| c.mine))).await;
    clip.copy_private_from("org.nspasteboard.ConcealedType", Some("Weaver Vault"));
    // (said once it has stayed there for a while)
    let not_sent = || written().contains("marked it as private (for example");
    for _ in 0..100 {
        if not_sent() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    assert!(not_sent(), "the private copy:\n{}", written());
    mac.core.shelf_add("Zebedee’s number", "Weaver 07700 900123", true).await.unwrap();
    // Another name, and the connection lost and found
    mac.core.update_settings(SettingsPatch { device_name: Some("Zebedee".into()), ..SettingsPatch::default() }).await;
    pc.core.fault_drop_links().await;
    mac.wait_for("connected again", paired_online).await;
    pc.wait_for("the new name", |s| s.peers.iter().any(|p| p.name == "Zebedee")).await;

    let log = written();
    let unknown: Vec<&str> = log.lines().filter(|l| l.contains(" portal") && !report::knows(l)).collect();
    assert!(unknown.is_empty(), "these aren’t in src/report/says.txt:\n  {}", unknown.join("\n  "));
    assert!(log.lines().count() > 25, "{log}");

    // What Ithmo filled in has names (they’re on the screen anyway), and the file hasn’t. What
    // somebody typed after it stays as they typed it, also where it says "Files"
    let slow = "Sending to Files was slow: 64 MB/s over Wi-Fi.";
    let typed = "Files take an hour.\nTwice.";
    let stopped = "Sending to Files stopped. Couldn’t read Weaver to Weaver (2026)/Zebedee.jpg: Permission denied (os error 13). Nothing was sent.";
    // (after a lost connection both dial, and one of the two links goes again)
    let mut text = String::new();
    for _ in 0..100 {
        text = mac.core.report(&format!("{slow} {typed}"), slow, Some(Ok(log.clone())), 0).await.unwrap();
        if text.contains(", connected over ") {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    let (head, _) = text.split_once("THE TECHNICAL LOG, THE LAST 15 MINUTES\n").unwrap();
    let hidden = "Sending to Computer B was slow: 64 MB/s over Wi-Fi.";
    assert!(head.contains(&format!("WHAT HAPPENED\n{hidden} {typed}\n\nTHE COMPUTERS\n")), "{head}");
    assert!(!head.replace(typed, "").contains("Files"), "{head}");
    let nobody = |text: &str| {
        for private in ["weaver", "zebedee", "attic", "imac", "vault", "07700"] {
            assert!(!text.to_lowercase().contains(private), "{private}: {text}");
        }
    };
    nobody(&text);
    // …also with the log left out, and where somebody changed the end of what was filled in
    for log in [Some(Ok(log.clone())), None] {
        let text = mac.core.report(stopped, stopped, log.clone(), 0).await.unwrap();
        nobody(&text);
        // (why it stopped is a sentence of the log's: the same file has the same number there)
        let said = text.split_once("WHAT HAPPENED\n").unwrap().1.lines().next().unwrap();
        let said: String = said.chars().filter(|c| !c.is_ascii_digit()).collect();
        let wanted = "Sending to Computer B stopped. Couldn’t read folder /file .jpg: Permission denied (os error ). Nothing was sent.";
        assert_eq!(said, wanted, "{text}");
        let text = mac.core.report("Sending to Files was so slow!", slow, log, 0).await.unwrap();
        assert!(text.contains("WHAT HAPPENED\nSending to Computer B was so slow!\n"), "{text}");
    }
    let text = mac.core.report("Files is what I called it.", "", None, 0).await.unwrap();
    assert!(text.contains("WHAT HAPPENED\nFiles is what I called it.\n"), "{text}");
    let text = mac.core.report(slow, slow, Some(Ok(log.clone())), 0).await.unwrap();
    let lines = text.split_once("THE TECHNICAL LOG, THE LAST 15 MINUTES\n").map_or("", |(_, lines)| lines);
    let home = dirs_of(&log);
    assert!(home.iter().all(|h| !lines.contains(h.as_str())), "{home:?}: {lines}");
    // Both computers’ versions, and how they’re connected
    let system = this_system();
    let mine = format!("Computer A, this one: Ithmo 0.6.0-beta.5, {system}");
    let theirs = format!("Computer B: Ithmo 0.6.0-beta.5, {system}");
    let told = |start: &str| text.lines().find(|l| l.starts_with(start)).unwrap_or_else(|| panic!("{start}: {text}"));
    told(&mine);
    assert!(told(&theirs).contains(", connected over "), "{text}");
    for wanted in [
        "Paired with Computer ",
        "Offered 2 items to Computer B (",
        "marked it as private (for example a password), so it wasn’t sent (org.nspasteboard.ConcealedType, from app 1)",
        "private (org.nspasteboard.ConcealedType); app unknown; types none",
        "is now called Computer A",
    ] {
        assert!(lines.contains(wanted), "{wanted}: {lines}");
    }
    // (which number the file has is up to the tests beside this one: they write into the same log)
    let declined = |l: &str| l.contains("Declined file ") && l.ends_with(" from Computer B");
    assert!(lines.lines().any(declined), "{lines}");

    // Without the log there’s none of it, and one that can’t be read is said
    let without = mac.core.report("", "", None, 0).await.unwrap();
    assert!(without.contains("WHAT HAPPENED\n(nothing was written)\n"), "{without}");
    assert!(without.ends_with("THE TECHNICAL LOG\n(it wasn’t added)\n"), "{without}");
    let unread =
        mac.core.report("", "", Some(Err("No such file: /Users/weaver/Library (os error 2)".into())), 0).await.unwrap();
    assert!(unread.ends_with("THE TECHNICAL LOG\n(it couldn’t be read: No such file: … (os error 2))\n"), "{unread}");
}

/// This computer's system, as a report has it. (Ithmo isn't made for Linux, where GitHub runs these
/// tests too: a version that looks like none of the systems' it knows isn't shown.)
fn this_system() -> String {
    if cfg!(target_os = "linux") { "Linux (its version isn’t known)".into() } else { portal_sys::host::os_version() }
}

/// Every folder's name in the paths of a log (this computer's own: the test's
/// folder is somewhere under it)
fn dirs_of(log: &str) -> Vec<String> {
    let mut out: Vec<String> = log
        .split(|c: char| c.is_whitespace() || "(),".contains(c))
        .filter(|w| w.starts_with('/') || w.get(1..3) == Some(":\\"))
        .flat_map(|w| w.split(['/', '\\']).filter(|p| p.len() > 5).map(str::to_owned).collect::<Vec<_>>())
        .collect();
    out.sort();
    out.dedup();
    out
}

/// A very long one keeps its end: what happened last
#[tokio::test]
async fn a_report_is_never_larger_than_the_form_will_take() {
    let mac = start("Mac", |_| {}).await;
    let log: Vec<String> = (1..=12_000)
        .map(|i| format!("{}  INFO portal: skip Left out Weaver {i} (link (shortcut), skipped)", ago(MINUTE)))
        .collect();
    let log = log.join("\n");
    // (each line is a little longer than what says that some are missing: of two reports whose
    // words are that much apart, one would be over)
    for long in [report::MOST_WORDS, report::MOST_WORDS - 36, 0, 17] {
        let words = "word ".repeat(1000);
        let text = mac.core.report(&words[..long], "", Some(Ok(log.clone())), 0).await.unwrap();
        assert!(text.len() <= report::MOST, "{} with {long} letters", text.len());
        assert!(text.len() > report::MOST - 200, "{} with {long} letters", text.len());
        assert!(text.contains("(the lines before these didn’t fit)"));
        assert!(
            text.trim_end().ends_with("Left out file 12000 (link (shortcut), skipped)"),
            "{}",
            &text[text.len() - 300..]
        );
    }
    let text = mac.core.report(&"word ".repeat(5000), "", None, 0).await.unwrap();
    assert!(text.matches("word").count() <= report::MOST_WORDS / 5 + 1);
}

const MINUTE: u64 = 60_000;

/// When that was, as the log writes it
fn ago(ms: u64) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
    let at = now - ms;
    let (y, mo, d) = civil((at / 86_400_000) as i64);
    let (s, part) = (at / 1000 % 86_400, at % 1000);
    format!("{y}-{mo:02}-{d:02}T{:02}:{:02}:{:02}.{part:03}000Z", s / 3600, s / 60 % 60, s % 60)
}

/// Lines of the log, so long ago
fn log_of(ms: u64, said: &[&str]) -> String {
    said.iter().map(|m| format!("{}  INFO portal: {m}\n", ago(ms))).collect()
}

/// "22 December 2026", on a line of its own
fn is_day(line: &str) -> bool {
    line.split(' ').count() == 3 && line.split(' ').nth(2).is_some_and(|y| y.len() == 4 && y.parse::<u32>().is_ok())
}

/// The log's part of a report, without times, tags and days
fn what_it_says(text: &str) -> Vec<&str> {
    let (_, log) = text.split_once("something that was left out.\n\n").unwrap_or_else(|| panic!("{text}"));
    log.lines().filter(|l| !is_day(l)).map(|l| l.get(25..).unwrap_or(l).trim()).collect()
}

/// Somebody calls the other computer "Study PC" here; it calls itself
/// something else, and the log has both names. It's still one computer.
#[tokio::test(flavor = "multi_thread")]
async fn a_renamed_computer_is_still_one_computer() {
    let mut mac = start("Weaver’s iMac", |_| {}).await;
    let mut pc = start("DESKTOP-7Q2", |_| {}).await;
    pair(&mut mac, &mut pc).await;
    let (idm, idp) = (mac.id().await, pc.id().await);
    // (something for History, which keeps the name it had then)
    let letter = mac.dir.path().join("letter.pdf");
    std::fs::write(&letter, "Dear Zebedee").unwrap();
    send(&mut mac, &mut pc, vec![letter]).await;
    pc.accept(false).await;
    mac.wait_for("sent", |s| s.transfer().is_some_and(|t| t.phase == TransferPhase::Done)).await;
    mac.core.rename_peer(&idp, "Study PC").await;
    mac.wait_for("renamed here", |s| s.peers.iter().any(|p| p.id == idp && p.name == "Study PC")).await;
    // …and then it gets another name of its own
    pc.core.update_settings(SettingsPatch { device_name: Some("Attic".into()), ..SettingsPatch::default() }).await;
    pc.wait_for("renamed there", |s| s.me.name == "Attic").await;
    pc.core.fault_drop_links().await;
    mac.wait_for("connected again", paired_online).await;
    pc.wait_for("connected again", |s| s.peers.iter().any(|p| p.id == idm && p.online)).await;

    let log = log_of(
        MINUTE,
        &[
            "link Connected to DESKTOP-7Q2 over Wi-Fi (192.0.2.7:47920, dialled)",
            "offer Offered 3 items to Study PC (1.0 GB)",
            "accept DESKTOP-7Q2 accepted; sending (1 MiB chunks)",
            "pause Lost the connection to Study PC at 13 %; reconnecting by itself",
            "link The connection to Attic closed (the other side closed the connection)",
            "outage Attic: 0.7 s without a connection; 1 try to 1 address; nothing heard from it; ended: a connection made there, from 192.0.2.7:51563",
        ],
    );
    let text = mac.core.report("", "", Some(Ok(log)), 0).await.unwrap();
    assert!(text.contains("\nComputer B: "), "{text}");
    assert!(
        !text.contains("Computer C") && !text.contains("DESKTOP") && !text.contains("Study") && !text.contains("Attic"),
        "{text}"
    );
    let says = what_it_says(&text);
    assert_eq!(says[0], "Connected to Computer B over Wi-Fi (address 1:47920, dialled)", "{text}");
    assert_eq!(says.iter().filter(|l| l.contains("Computer B")).count(), 6, "{text}");
}

/// Nothing keeps two computers from having one name. They can't be told apart
/// in the log then, but all the others have the letter they have on top.
#[tokio::test(flavor = "multi_thread")]
async fn with_two_computers_of_one_name_the_others_keep_their_letters() {
    let mut mac = start("MacBook Air", |_| {}).await;
    let mut others = Vec::new();
    for name in ["MacBook Air", "Desk PC", "Studio"] {
        let mut other = start(name, |_| {}).await;
        pair(&mut mac, &mut other).await;
        others.push(other);
    }
    // (who's off is told apart on top without a name)
    let desk = others[1].id().await;
    mac.core.set_connected(&desk, false).await;
    let all = mac.wait_for("off", |s| s.peers.iter().any(|p| p.id == desk && p.disconnected)).await;
    let log = log_of(
        MINUTE,
        &[
            "offer Offered 1 file to Desk PC (1.0 GB)",
            "offer Offered 1 file to Studio (1.0 GB)",
            "offer Offered 1 file to MacBook Air (1.0 GB)",
            "offer Offered 1 file to Somebody (1.0 GB)",
        ],
    );
    let text = mac.core.report("", "", Some(Ok(log)), 0).await.unwrap();
    assert_eq!(all.peers.iter().filter(|p| p.paired).count(), 3);
    let on_top: Vec<&str> = text.lines().filter(|l| l.starts_with("Computer ")).collect();
    assert!(on_top[0].starts_with("Computer A, this one: "), "{text}");
    let letters: Vec<&str> = on_top.iter().map(|l| &l[..10]).collect();
    assert_eq!(letters, ["Computer A", "Computer B", "Computer C", "Computer D", "Computer E"], "{text}");
    let off = on_top.iter().find(|l| l.contains("disconnected here")).unwrap_or_else(|| panic!("{text}"));
    let says = what_it_says(&text);
    assert_eq!(says[0], format!("Offered 1 file to {} (1.0 GB)", &off[..10]), "{text}");
    assert_eq!(says[2], "Offered 1 file to Computer A (1.0 GB)", "{text}");
    assert_eq!(says[3], "Offered 1 file to Computer E (1.0 GB)", "{text}");
    assert!(on_top[4].contains("no paired computer is called that now"), "{text}");
}

/// When the core is stuck a report is needed most. It has what somebody wrote
/// and the log then, and says that it doesn't know about the computers.
///
/// (One worker, so that the core is always stuck on the one that also drives tokio's clock. With more
/// it's a matter of luck: once in a while no time ran out before the core was free again.)
#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn a_report_comes_also_while_the_core_is_stuck() {
    let mac = start("Weaver’s iMac", |_| {}).await;
    mac.core.fault_busy(std::time::Duration::from_secs(9)).await;
    let began = std::time::Instant::now();
    let log = log_of(MINUTE, &["link Connected to Desk PC over Wi-Fi (192.0.2.7:47920, dialled)"]);
    let text = mac.core.report("It’s stuck.", "", Some(Ok(log)), 0).await.unwrap();
    assert!(began.elapsed() < std::time::Duration::from_secs(8), "{:?}", began.elapsed());
    assert!(text.contains("WHAT HAPPENED\nIt’s stuck.\n"), "{text}");
    assert!(text.contains("THE COMPUTERS\n(Ithmo didn’t answer, so they aren’t listed)\n"), "{text}");
    assert!(!text.contains("this one"), "{text}");
    assert_eq!(what_it_says(&text), ["Connected to Computer A over Wi-Fi (address 1:47920, dialled)"]);
}

/// A transfer stopped while nobody was there, or the clock was put right: the
/// lines that tell about it are older than 15 minutes, and are there anyway.
#[tokio::test]
async fn the_last_lines_are_there_however_old_they_are() {
    let mac = start("Weaver’s iMac", |_| {}).await;
    let hour = 60 * MINUTE;
    let one = |i: u64| format!("skip Left out Zebedee {i} (link (shortcut), skipped)");
    let old = |n: std::ops::Range<u64>, ms: u64| n.map(|i| log_of(ms, &[&one(i)])).collect::<String>();
    // (one line from another time altogether doesn't bring in all that came after it)
    let odd = "1999-01-01T00:00:00.000000Z  INFO portal: search Looking again\n";
    let log = old(0..250, 2 * hour) + odd + &old(250..300, hour);
    let text = mac.core.report("", "", Some(Ok(log)), 0).await.unwrap();
    assert!(text.contains("THE TECHNICAL LOG, THE LAST 200 LINES\n"), "{text}");
    assert!(!text.contains("Zebedee"), "{text}");
    let says = what_it_says(&text);
    let lines = says.iter().filter(|l| l.contains("Left out") || l.contains("Looking again")).count();
    assert_eq!(lines, 200, "{text}");
    // A busy quarter of an hour has more, and needs no older ones
    let log = old(0..50, hour) + &old(50..350, MINUTE);
    let text = mac.core.report("", "", Some(Ok(log)), 0).await.unwrap();
    assert!(text.contains("THE TECHNICAL LOG, THE LAST 15 MINUTES\n"), "{text}");
    assert_eq!(what_it_says(&text).len(), 300, "{text}");
    // Yesterday’s lines say that they are
    let log = log_of(26 * hour, &["search Looking again"]) + &log_of(MINUTE, &["search Looking again"]);
    let text = mac.core.report("", "", Some(Ok(log)), 0).await.unwrap();
    assert!(text.contains("THE TECHNICAL LOG, THE LAST 2 LINES\n"), "{text}");
    let days: Vec<usize> = text.lines().enumerate().filter(|(_, l)| is_day(l)).map(|(i, _)| i).collect();
    assert_eq!(days.len(), 2, "{text}");
    assert_eq!(days[1], days[0] + 2, "one line of that day, then today: {text}");
    assert_eq!(what_it_says(&text).len(), 2, "{text}");
}

/// The first thing people try is to quit and open it again. What the other
/// computer runs is still known then, though it can't be reached.
#[tokio::test(flavor = "multi_thread")]
async fn versions_are_known_also_after_opening_it_again() {
    let mut mac = start("Weaver’s iMac", |_| {}).await;
    let mut pc = start("Desk PC", |c| c.app_version = "0.6.0-beta.7".into()).await;
    pair(&mut mac, &mut pc).await;
    let system = this_system();
    let versions = format!("Computer B: Ithmo 0.6.0-beta.7, {system}");
    let mut text = String::new();
    for _ in 0..50 {
        text = mac.core.report("", "", None, 0).await.unwrap();
        if text.contains(&versions) {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    assert!(text.contains(&versions) && !text.contains("when last connected"), "{text}");
    pc.core.shutdown().await;
    mac.core.shutdown().await;
    let mac = common::start_in("Weaver’s iMac", mac.dir, |_| {}).await;
    let text = mac.core.report("", "", None, 0).await.unwrap();
    let wanted = format!("Computer B: Ithmo 0.6.0-beta.7 and {system} when last connected, ");
    assert!(text.contains(&wanted) && text.contains("not connected right now"), "{text}");
}

/// Year, month and day of a number of days since 1970 (H. Hinnant's algorithm)
fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + z.div_euclid(146_097) * 400 + i64::from(month <= 2), month, doy - (153 * mp + 2) / 5 + 1)
}

#[test]
fn a_report_never_takes_another_ones_place() {
    let dir = tempfile::tempdir().unwrap();
    let name = |p: std::io::Result<PathBuf>| p.unwrap().file_name().unwrap().to_string_lossy().into_owned();
    assert_eq!(name(report::save(dir.path(), "Ithmo report 22 Dec", "one")), "Ithmo report 22 Dec.txt");
    assert_eq!(name(report::save(dir.path(), "Ithmo report 22 Dec", "two")), "Ithmo report 22 Dec (2).txt");
    assert_eq!(name(report::save(dir.path(), "Ithmo report 22 Dec", "three")), "Ithmo report 22 Dec (3).txt");
    assert_eq!(std::fs::read_to_string(dir.path().join("Ithmo report 22 Dec.txt")).unwrap(), "one");
    let missing = report::save(&dir.path().join("not there"), "Ithmo report 22 Dec", "x").unwrap_err();
    assert_eq!(report::why_not(&missing), "There’s no Downloads folder.");
}

#[test]
fn the_log_is_read_from_its_end_and_over_a_new_file() {
    let dir = tempfile::tempdir().unwrap();
    let files = ["ithmo.old.log", "ithmo.log"];
    assert!(report::read_log(dir.path(), &files).is_err(), "there’s none");
    std::fs::write(dir.path().join("ithmo.log"), "new\n").unwrap();
    assert_eq!(report::read_log(dir.path(), &files).unwrap(), "new\n");
    // (a file that ends in the middle of a line, and one that isn’t text all the way)
    std::fs::write(dir.path().join("ithmo.old.log"), b"old \xff").unwrap();
    assert_eq!(report::read_log(dir.path(), &files).unwrap(), "old \u{fffd}\nnew\n");
    let long = format!("{}\nlast\n", "x".repeat(3 * 1024 * 1024));
    std::fs::write(dir.path().join("ithmo.log"), &long).unwrap();
    let read = report::read_log(dir.path(), &["ithmo.log"]).unwrap();
    assert!(read.len() < long.len() && read.ends_with("x\nlast\n"));
}

/// For a person: a report from a log of your own, whole, to read before anybody
/// else does (`cargo test -p portal-core --test report from_a_log -- --ignored`,
/// with REPORT_LOG=<the log> and REPORT_OUT=<a file for it>). `REPORT_KNOWN`:
/// names Ithmo would know already, with a | between them, this computer's first.
#[test]
#[ignore = "it needs a log"]
fn from_a_log_of_your_own() {
    let var = |name: &str| std::env::var(name).unwrap_or_default();
    let log = std::fs::read_to_string(var("REPORT_LOG")).expect("REPORT_LOG");
    let computers = var("REPORT_KNOWN").split('|').filter(|n| !n.is_empty()).map(str::to_owned).collect();
    let text = report::hide(&log, &Known { computers, ..Known::default() }, 0, 0);
    let unknown: Vec<&str> = log.lines().filter(|l| l.contains("Z ") && !report::knows(l)).collect();
    std::fs::write(
        var("REPORT_OUT"),
        format!("{text}\n---- no sentence for ({})\n{}\n", unknown.len(), unknown.join("\n")),
    )
    .unwrap();
}
