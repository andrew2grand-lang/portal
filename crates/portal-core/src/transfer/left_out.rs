//! What should have gone and didn't, and why (Mission 12 §37): one list for everything that says how
//! a send ended. Sent, Received, "Nothing was sent", the pop-up, History and the log read it, so
//! they all say the same, on both computers.
//!
//! Links, and files a system makes for itself, never go: they aren't on it, and Sent says of them
//! what it always did.

use std::collections::HashSet;
use std::path::Path;

use super::LISTED;
use crate::consts::APP_NAME;
use crate::events::ListedItem;
use crate::proto::{CloudPlace, Named, NotSent, Offer, SkipNote, SkipReason, Summary};

/// Is it one that somebody wanted over there?
pub fn wanted(n: &SkipNote) -> bool {
    counts(n) && !is_taken(n)
}

/// One of them, by the path it would have gone under.
#[derive(Clone, Debug, PartialEq)]
struct Miss {
    path: Vec<String>,
    why: Why,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Why {
    /// It stayed where it was.
    Stayed(SkipReason, Option<NotSent>, Option<CloudPlace>),
    /// It had arrived, and wasn't there any more when it was to be saved.
    Vanished,
}

/// Was it counted as a file when it was offered? (Links and what a system makes for itself weren't.)
fn counts(n: &SkipNote) -> bool {
    matches!(n.reason, SkipReason::Unreadable | SkipReason::Gone)
}

fn is_taken(n: &SkipNote) -> bool {
    n.why == Some(NotSent::TakenOff)
}

/// The things that somebody took off a send that was under way: each by the name it was sent under.
fn things_taken_off(notes: &[SkipNote]) -> HashSet<String> {
    notes.iter().filter(|n| is_taken(n)).filter_map(|n| n.path.first().cloned()).collect()
}

/// For the report to the sender, which has room for the first ones only: what somebody misses comes before what
/// stayed on purpose, and what was taken off comes last (it's counted on its own).
pub fn first_ones(notes: &[SkipNote]) -> Vec<SkipNote> {
    let mut all: Vec<&SkipNote> = notes.iter().collect();
    all.sort_by_key(|n| (is_taken(n), !wanted(n)));
    all.into_iter().take(LISTED).cloned().collect()
}

/// …how many files somebody took off, and which things those were.
pub fn taken_off(notes: &[SkipNote]) -> Named {
    let things = things_taken_off(notes);
    let of_those = |n: &&SkipNote| n.path.first().is_some_and(|top| things.contains(top));
    let count = notes.iter().filter(of_those).filter(|n| counts(n)).count() as u64;
    let mut paths: Vec<Vec<String>> = things.into_iter().map(|thing| vec![thing]).collect();
    paths.sort();
    paths.truncate(LISTED);
    Named { count, paths }
}

/// All that a side knows itself of what stayed behind on the way: every one, where the report names the first 50.
#[derive(Clone, Debug, Default)]
pub struct Left {
    pub notes: Vec<SkipNote>,
    /// These had arrived, and weren't there any more when they were to be saved.
    pub gone: Vec<Vec<String>>,
    /// Things that were taken off when all of them was out.
    pub off: Vec<String>,
}

/// Of a send that's over.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Missed {
    pub files: u64,
    list: Vec<Miss>,
    /// These things were taken off again (Mission 12 §17), by name: nobody misses them, and they aren't there.
    taken: HashSet<String>,
    /// All of what was offered by these names isn't there.
    whole: HashSet<String>,
    /// So much more was left out on purpose: links, and files a system makes for itself.
    pub on_purpose: u64,
}

/// Which computer a sentence is read on, and what the one it's about is called there.
#[derive(Clone, Copy, Debug)]
pub enum Seen<'a> {
    /// On the computer that sent: "this Mac", and the other one's name.
    There { here: &'a str, to: &'a str },
    /// On the one that receives: the sender's name.
    Here { from: &'a str },
}

impl Missed {
    /// `before`: what was left out while the files were listed.
    pub fn of(offer: &Offer, before: &[SkipNote], s: &Summary, left: &Left) -> Self {
        let mut taken = things_taken_off(&left.notes);
        taken.extend(left.off.iter().cloned());
        taken.extend(s.taken_off.paths.iter().filter_map(|p| p.first().cloned()));
        let of_those = |path: &[String]| path.first().is_some_and(|top| taken.contains(top));
        // Counted, not taken from the names: only the first ones of those are said. (An older version doesn't count
        // what was taken off: then it's what this side knows of)
        let (files, links): (Vec<_>, Vec<_>) = left.notes.iter().filter(|n| of_those(&n.path)).partition(|n| counts(n));
        let off = s.taken_off.count.max(files.len() as u64);
        let on_the_way = offer.file_count.saturating_sub(s.files).saturating_sub(off);
        let late = s.skipped.saturating_sub(offer.skipped.len() as u64);
        let files_late = on_the_way.saturating_sub(s.missing.count).saturating_add(off);
        // (nor is a link in something that was taken off worth a word)
        let not_wanted = late.saturating_sub(files_late).saturating_sub(links.len() as u64);
        let (before, others): (Vec<_>, Vec<_>) = before.iter().filter(|n| !of_those(&n.path)).partition(|n| wanted(n));
        let notes = left.notes.iter().filter(|n| wanted(n) && !of_those(&n.path));
        let stayed = before.iter().copied().chain(notes);
        let stayed = stayed.map(|n| Miss { path: n.path.clone(), why: Why::Stayed(n.reason, n.why, n.cloud) });
        let gone = left.gone.iter().map(|p| Miss { path: p.clone(), why: Why::Vanished });
        let list: Vec<Miss> = stayed.chain(gone).collect();
        // (one that was left out before never was in the offer: what's called so there is another one)
        let offered = list.iter().skip(before.len());
        let alone = offered.filter(|m| m.path.len() == 1).map(|m| m.path[0].clone());
        Self {
            files: before.len() as u64 + on_the_way,
            whole: alone.chain(taken.iter().cloned()).collect(),
            list,
            taken,
            on_purpose: others.len() as u64 + not_wanted,
        }
    }

    /// Was this thing taken off the send again?
    pub fn taken_off(&self, name: &str) -> bool {
        self.taken.contains(name)
    }

    /// Of a send that was never offered.
    pub fn before(notes: &[SkipNote]) -> Self {
        Self::of(&Self::none(), notes, &Summary::default(), &Left::default())
    }

    fn none() -> Offer {
        Offer {
            tid: crate::proto::TransferId::from_number(0),
            items: Vec::new(),
            total_bytes: 0,
            file_count: 0,
            dir_count: 0,
            skipped: Vec::new(),
            sender_role: crate::model::Role::Both,
            chosen: Vec::new(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.files == 0
    }

    /// With those of a later part of the same send.
    pub fn and(mut self, later: Missed) -> Self {
        self.files += later.files;
        self.list.extend(later.list);
        self.taken.extend(later.taken);
        self.whole.extend(later.whole);
        self.on_purpose += later.on_purpose;
        self
    }

    /// Is it all of what was offered by this name? (Not of a folder: that's there, with less in it.)
    pub fn has(&self, name: &str) -> bool {
        self.whole.contains(name)
    }

    /// The first of them, as they're called on their own.
    pub fn first(&self) -> &str {
        self.list.first().and_then(|m| m.path.last()).map_or("", String::as_str)
    }

    /// Each by name, with its reason: what a screen lists.
    pub fn items(&self, seen: Seen) -> Vec<ListedItem> {
        let item = |m: &Miss| ListedItem { path: m.path.join("/"), why: m.why.words(1, seen) };
        self.list.iter().take(LISTED).map(item).collect()
    }

    /// None of it went: the reason, and on the computer that sent what to do about it.
    pub fn nothing(&self, seen: Seen) -> String {
        let why = self.list.first().map(|m| m.why).filter(|why| self.list.iter().all(|m| m.why == *why));
        let words = match why {
            Some(why) => why.words(self.files, seen),
            None => match seen {
                Seen::There { .. } => format!("None of the {} files could be read.", self.files),
                Seen::Here { from } => format!("None of the {} files could be read on {from}.", self.files),
            },
        };
        match (seen, why.and_then(|w| w.help(self.files))) {
            (Seen::There { .. }, Some(help)) => format!("{words} {help}"),
            _ => words,
        }
    }
}

impl CloudPlace {
    pub fn name(self) -> &'static str {
        match self {
            CloudPlace::Icloud => "iCloud",
            CloudPlace::OneDrive => "OneDrive",
            CloudPlace::GoogleDrive => "Google Drive",
            CloudPlace::Dropbox => "Dropbox",
            CloudPlace::Other => "the cloud",
        }
    }
}

/// The reason alone, for the log: "OneDrive isn’t running on this PC."
pub fn reason(n: &SkipNote, seen: Seen) -> String {
    Why::Stayed(n.reason, n.why, n.cloud).words(1, seen)
}

/// "the cloud" and "this Mac", at the start of a sentence. (A name stays as it is: "iCloud".)
fn capital(s: &str) -> String {
    let ours = s == CloudPlace::Other.name() || s.starts_with("this ");
    s.strip_prefix('t').filter(|_| ours).map_or_else(|| s.to_owned(), |rest| format!("T{rest}"))
}

impl Why {
    /// Of so many files. A whole sentence, about the computer the files are on.
    fn words(self, n: u64, seen: Seen) -> String {
        let (it, was, isnt) =
            if n == 1 { ("it", "It was", "It couldn’t") } else { ("them", "They were", "They couldn’t") };
        // " on Desk PC", where the files aren't on the computer this is read on
        let (place, there) = match seen {
            Seen::There { here, .. } => (here.to_owned(), String::new()),
            Seen::Here { from } => (from.to_owned(), format!(" on {from}")),
        };
        let (reason, why, cloud) = match (self, seen) {
            (Why::Stayed(reason, why, cloud), _) => (reason, why, cloud),
            (Why::Vanished, Seen::There { to, .. }) => {
                return format!("It went missing on {to} before it could be saved.");
            }
            (Why::Vanished, _) => return "It went missing before it could be saved.".into(),
        };
        let cloud = capital(cloud.unwrap_or(CloudPlace::Other).name());
        match why {
            Some(NotSent::NoAccess) => format!("{APP_NAME} isn’t allowed to open {it}{there}."),
            Some(NotSent::InUse) => format!("Another app has {it} open{there}."),
            Some(NotSent::CloudClosed) if cloud == "The cloud" => format!("The cloud’s app isn’t running on {place}."),
            Some(NotSent::CloudClosed) => format!("{cloud} isn’t running on {place}."),
            Some(NotSent::CloudSignedOut) => format!("{cloud} isn’t signed in on {place}."),
            Some(NotSent::CloudOffline) => format!("{} isn’t online.", capital(&place)),
            Some(NotSent::CloudSilent) => match seen {
                Seen::There { here, .. } => format!("{cloud} didn’t answer. Is {here} online?"),
                Seen::Here { .. } => format!("{cloud} didn’t answer on {place}."),
            },
            Some(NotSent::CloudNoRoom) => format!("There’s no room for {it} on {place}."),
            // (never on the list, but what it says in the log is true)
            Some(NotSent::TakenOff) => format!("{was} taken off."),
            None | Some(NotSent::Other) if reason == SkipReason::Gone => format!("{was} moved or deleted{there}."),
            None | Some(NotSent::Other) => format!("{isnt} be read{there}."),
        }
    }

    /// What to do about it, on the computer that sent. (Try again is the key under it.)
    fn help(self, n: u64) -> Option<String> {
        let Why::Stayed(reason, why, _) = self else { return None };
        let (it, opens) = if n == 1 { ("it", "it opens") } else { ("them", "they open") };
        Some(match why {
            Some(NotSent::NoAccess) => "Allow it, then try again.".into(),
            Some(NotSent::InUse) => format!("Close {it} there, then try again."),
            Some(NotSent::CloudClosed) => "Open it, then try again.".into(),
            Some(NotSent::CloudSignedOut) => "Sign in, then try again.".into(),
            Some(NotSent::CloudOffline) => "Go online, then try again.".into(),
            Some(NotSent::CloudSilent) => "Try again in a moment.".into(),
            Some(NotSent::CloudNoRoom) => "Free up space, then try again.".into(),
            Some(NotSent::TakenOff) => return None,
            None | Some(NotSent::Other) if reason == SkipReason::Gone => {
                format!("Put {it} back, or choose {it} again.")
            }
            None | Some(NotSent::Other) => format!("See if {opens}, then try again."),
        })
    }
}

/// Why a file couldn't be read, by what the system answered; `in_cloud`: it had to come from there.
pub fn why(e: &std::io::Error, in_cloud: bool) -> Option<NotSent> {
    // (`ERROR_CLOUD_FILE_…` in winerror.h)
    #[cfg(windows)]
    match e.raw_os_error() {
        Some(32 | 33) => return Some(NotSent::InUse),
        Some(362 | 382 | 404) => return Some(NotSent::CloudClosed),
        Some(386) => return Some(NotSent::CloudSignedOut),
        Some(388) => return Some(NotSent::CloudOffline),
        Some(395) => return Some(NotSent::NoAccess),
        _ => {}
    }
    // (a Mac: nobody is signed in, 80 and 81; no network, 50, 51 and 65)
    #[cfg(target_os = "macos")]
    match e.raw_os_error() {
        Some(libc::EAUTH | libc::ENEEDAUTH) if in_cloud => return Some(NotSent::CloudSignedOut),
        Some(libc::ENETDOWN | libc::ENETUNREACH | libc::EHOSTUNREACH) if in_cloud => {
            return Some(NotSent::CloudOffline);
        }
        _ => {}
    }
    match e.kind() {
        _ if in_cloud && super::is_disk_full(e) => Some(NotSent::CloudNoRoom),
        std::io::ErrorKind::PermissionDenied => Some(NotSent::NoAccess),
        // (a time-out, or a Mac's "Resource deadlock avoided": it won't wait for it)
        _ if in_cloud => Some(NotSent::CloudSilent),
        _ => None,
    }
}

/// Which cloud a file is from, by the folder it's in.
pub fn cloud_of(path: &Path) -> CloudPlace {
    let folder = |c: std::path::Component| {
        let name = c.as_os_str().to_string_lossy().to_lowercase();
        // "OneDrive", "OneDrive - Contoso", "OneDrive-Personal", "Dropbox (Personal)"
        let is = |cloud| name.strip_prefix(cloud).is_some_and(|rest| rest.is_empty() || rest.starts_with([' ', '-']));
        match () {
            _ if is("onedrive") => Some(CloudPlace::OneDrive),
            _ if is("dropbox") => Some(CloudPlace::Dropbox),
            _ if is("googledrive") || is("google drive") || name == "my drive" => Some(CloudPlace::GoogleDrive),
            _ if is("icloud") || is("iclouddrive") || name == "mobile documents" => Some(CloudPlace::Icloud),
            _ => None,
        }
    };
    // On a Mac Desktop and Documents can be in iCloud, and nothing in their path says so. Every other
    // cloud has its place there.
    let elsewhere = !cfg!(target_os = "macos") || path.components().any(|c| c.as_os_str() == "CloudStorage");
    let known = path.parent().into_iter().flat_map(Path::components).find_map(folder);
    known.unwrap_or(if elsewhere { CloudPlace::Other } else { CloudPlace::Icloud })
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAC: Seen = Seen::There { here: "this Mac", to: "Desk PC" };
    const PC: Seen = Seen::Here { from: "MacBook Pro" };

    fn note(path: &str, reason: SkipReason, why: Option<NotSent>, cloud: Option<CloudPlace>) -> SkipNote {
        SkipNote { path: path.split('/').map(str::to_owned).collect(), reason, why, cloud }
    }

    #[test]
    fn each_reason_in_words_on_both_computers() {
        use NotSent::*;
        let one = Some(CloudPlace::OneDrive);
        let said = |why, cloud| {
            let missed = Missed::before(&[note("a.pdf", SkipReason::Unreadable, why, cloud)]);
            (missed.nothing(MAC), missed.nothing(PC))
        };
        for (why, cloud, here, there) in [
            (
                Some(CloudClosed),
                one,
                "OneDrive isn’t running on this Mac. Open it, then try again.",
                "OneDrive isn’t running on MacBook Pro.",
            ),
            (
                Some(CloudClosed),
                None,
                "The cloud’s app isn’t running on this Mac. Open it, then try again.",
                "The cloud’s app isn’t running on MacBook Pro.",
            ),
            (
                Some(CloudSignedOut),
                one,
                "OneDrive isn’t signed in on this Mac. Sign in, then try again.",
                "OneDrive isn’t signed in on MacBook Pro.",
            ),
            (Some(CloudOffline), one, "This Mac isn’t online. Go online, then try again.", "MacBook Pro isn’t online."),
            (
                Some(CloudSilent),
                Some(CloudPlace::Icloud),
                "iCloud didn’t answer. Is this Mac online? Try again in a moment.",
                "iCloud didn’t answer on MacBook Pro.",
            ),
            (
                Some(CloudNoRoom),
                one,
                "There’s no room for it on this Mac. Free up space, then try again.",
                "There’s no room for it on MacBook Pro.",
            ),
            (
                Some(NoAccess),
                None,
                "Ithmo isn’t allowed to open it. Allow it, then try again.",
                "Ithmo isn’t allowed to open it on MacBook Pro.",
            ),
            (
                Some(InUse),
                None,
                "Another app has it open. Close it there, then try again.",
                "Another app has it open on MacBook Pro.",
            ),
            // (a reason from a newer version, and none at all, as from an older one)
            (
                Some(Other),
                None,
                "It couldn’t be read. See if it opens, then try again.",
                "It couldn’t be read on MacBook Pro.",
            ),
            (
                None,
                None,
                "It couldn’t be read. See if it opens, then try again.",
                "It couldn’t be read on MacBook Pro.",
            ),
        ] {
            assert_eq!(said(why, cloud), (here.to_owned(), there.to_owned()), "{why:?}");
        }
    }

    #[test]
    fn several_with_one_reason_and_with_different_ones() {
        let same = |n| {
            Missed::before(&(0..n).map(|i| note(&format!("{i}"), SkipReason::Gone, None, None)).collect::<Vec<_>>())
        };
        assert_eq!(same(2).nothing(MAC), "They were moved or deleted. Put them back, or choose them again.");
        let mut two = same(1);
        two = two.and(Missed::before(&[note("Trip/b", SkipReason::Unreadable, None, None)]));
        assert_eq!(two.nothing(MAC), "None of the 2 files could be read.");
        assert_eq!(
            two.items(PC).iter().map(|i| &*i.why).collect::<Vec<_>>(),
            ["It was moved or deleted on MacBook Pro.", "It couldn’t be read on MacBook Pro."]
        );
        assert!(!two.has("0"), "it was never offered: what has that name in the offer is another one");
    }

    /// More than the report has room for (50): every one counts, and has its reason, on both computers.
    #[test]
    fn what_was_taken_off_hides_nothing_that_stayed_behind() {
        use SkipReason::*;
        for n in [60, 101] {
            // A folder of so many was taken off (one of them couldn't be read before that); b.mov can't be read
            let off = |i| note(&format!("Trip/{i:03}.jpg"), Unreadable, Some(NotSent::TakenOff), None);
            let mut notes: Vec<SkipNote> = (0..n).map(off).collect();
            notes.push(note("Trip/deep/x.jpg", Unreadable, None, None));
            // (links don't count as files: one in the folder that was taken off hides none of the others)
            notes.push(note("Trip/ln", Symlink, None, None));
            notes.push(note("Tools/ln", Symlink, None, None));
            notes.push(note("b.mov", Unreadable, Some(NotSent::NoAccess), None));
            let report = Summary {
                files: 3,
                skipped: 1 + notes.len() as u64,
                skips: first_ones(&notes),
                taken_off: taken_off(&notes),
                ..Summary::default()
            };
            assert_eq!((report.skips.len(), &*report.skips[0].path[0]), (LISTED, "Trip"));
            assert!(report.skips.iter().any(|n| n.path == ["b.mov"]), "what's missed comes first");
            assert_eq!((report.taken_off.count, &report.taken_off.paths[..]), (n + 1, &[vec!["Trip".into()]][..]));
            let before = [note(".DS_Store", Junk, None, None)];
            let mut offer = Missed::none();
            (offer.file_count, offer.skipped) = (3 + n + 1 + 1, before.to_vec());
            let here = Left { notes: notes.clone(), ..Left::default() };
            // (an older version's report: no reasons, and nothing of what was taken off)
            let mut old = Summary { taken_off: Named::default(), ..report.clone() };
            old.skips = notes.iter().take(LISTED).map(|n| SkipNote::new(n.path.clone(), n.reason)).collect();
            let there = Left { notes: report.skips.clone(), ..Left::default() };
            for (who, s, left) in [("receiver", &report, &here), ("sender", &old, &here), ("names", &report, &there)] {
                let m = Missed::of(&offer, &before, s, left);
                assert_eq!((m.files, m.on_purpose), (1, 2), "{who}, {n}");
                let why = "Ithmo isn’t allowed to open it.";
                assert_eq!(m.items(MAC).iter().map(|i| (&*i.path, &*i.why)).collect::<Vec<_>>(), [("b.mov", why)]);
                assert!(m.taken_off("Trip") && m.has("Trip") && m.has("b.mov") && !m.has("Tools"), "{who}");
            }
        }
    }

    #[test]
    fn every_one_of_many_that_stayed_is_known_by_name() {
        let notes: Vec<_> = (0..101).map(|i| note(&format!("{i}"), SkipReason::Unreadable, None, None)).collect();
        let mut offer = Missed::none();
        offer.file_count = 104;
        let s = Summary { files: 3, skipped: 101, skips: first_ones(&notes), ..Summary::default() };
        let m = Missed::of(&offer, &[], &s, &Left { notes, ..Left::default() });
        assert_eq!((m.files, m.on_purpose, m.items(PC).len()), (101, 0, LISTED));
        assert!((0..101).all(|i| m.has(&i.to_string())), "none of them is in History");
        let inside = Left { notes: vec![note("Trip/b", SkipReason::Unreadable, None, None)], ..Left::default() };
        let m = Missed::of(&offer, &[], &Summary { files: 103, skipped: 1, ..Summary::default() }, &inside);
        assert!(m.files == 1 && !m.has("Trip"), "the folder is there, with less in it");
    }

    #[test]
    fn links_and_system_files_arent_missed() {
        let quiet = [SkipReason::Symlink, SkipReason::Junk, SkipReason::Special].map(|r| note("a", r, None, None));
        assert!(Missed::before(&quiet).is_empty());
        assert!(Missed::before(&[note("a", SkipReason::Unreadable, Some(NotSent::TakenOff), None)]).is_empty());
    }

    #[test]
    fn a_file_is_from_the_cloud_its_folder_is_in() {
        let of = |path: &str| cloud_of(Path::new(path));
        for (path, cloud) in [
            ("/Users/sam/Library/Mobile Documents/com~apple~CloudDocs/a.pdf", CloudPlace::Icloud),
            ("/Users/sam/Library/CloudStorage/OneDrive-Personal/a.pdf", CloudPlace::OneDrive),
            ("/Users/sam/Library/CloudStorage/GoogleDrive-sam/My Drive/a.pdf", CloudPlace::GoogleDrive),
            ("/Users/sam/Library/CloudStorage/Dropbox/a.pdf", CloudPlace::Dropbox),
            ("/Users/sam/Library/CloudStorage/Box-Box/a.pdf", CloudPlace::Other),
            ("/Users/sam/OneDrive - Contoso/Dropbox/a.pdf", CloudPlace::OneDrive),
            ("/Users/sam/Dropbox (Personal)/a.pdf", CloudPlace::Dropbox),
            ("/Users/sam/iCloudDrive/a.pdf", CloudPlace::Icloud),
        ] {
            assert_eq!(of(path), cloud, "{path}");
        }
        // What a file is called says nothing; on a Mac, Desktop can be in iCloud
        let desktop = of("/Users/sam/Desktop/OneDrive");
        assert_eq!(desktop, if cfg!(target_os = "macos") { CloudPlace::Icloud } else { CloudPlace::Other });
        #[cfg(windows)]
        assert_eq!(of(r"C:\Users\sam\OneDrive\Documents\a.pdf"), CloudPlace::OneDrive);
    }
}
