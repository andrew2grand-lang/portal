//! What should have gone and didn't, and why (Mission 12 §37): one list for everything that says how
//! a send ended. Sent, Received, "Nothing was sent", the pop-up, History and the log read it, so
//! they all say the same, on both computers.
//!
//! Links, and files a system makes for itself, never go: they aren't on it, and Sent says of them
//! what it always did.

use std::path::Path;

use super::LISTED;
use crate::consts::APP_NAME;
use crate::events::ListedItem;
use crate::proto::{CloudPlace, NotSent, Offer, SkipNote, SkipReason, Summary};

/// Is it one that somebody wanted over there?
pub fn wanted(n: &SkipNote) -> bool {
    matches!(n.reason, SkipReason::Unreadable | SkipReason::Gone) && n.why != Some(NotSent::TakenOff)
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

/// The things that somebody took off a send that was under way: each by the name it was sent under.
pub fn things_taken_off(skips: &[SkipNote]) -> Vec<String> {
    let taken = skips.iter().filter(|n| n.why == Some(NotSent::TakenOff));
    let mut things: Vec<String> = taken.filter_map(|n| n.path.first().cloned()).collect();
    things.sort();
    things.dedup();
    things
}

/// Of all that was `skipped`, how much was left out on purpose: what's missed isn't, nor what was taken off.
pub fn on_purpose(skipped: u64, missed: &Missed, s: &Summary) -> u64 {
    let late = missed.files.saturating_sub(s.missing.count);
    let taken = s.skips.iter().filter(|n| n.why == Some(NotSent::TakenOff)).count();
    // (only the first ones have a name: if all of those were taken off, so was the rest)
    let taken = if taken == LISTED { skipped } else { taken as u64 };
    skipped.saturating_sub(late).saturating_sub(taken)
}

/// Of a send that's over.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Missed {
    pub files: u64,
    /// The first of them.
    list: Vec<Miss>,
    /// These things were taken off again (Mission 12 §17), by name: nobody misses them, and they aren't there.
    taken: Vec<String>,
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
    pub fn of(offer: &Offer, before: &[SkipNote], summary: &Summary) -> Self {
        // (counted, not taken from the names: only the first ones of those are said)
        let on_the_way = offer.file_count.saturating_sub(summary.files);
        // …without what somebody took off again (Mission 12 §17). (If that's all there is a name for, it's all of it)
        let taken = summary.skips.iter().filter(|n| n.why == Some(NotSent::TakenOff)).count();
        let only_that = taken > 0 && taken == summary.skips.len() && summary.missing.count == 0;
        let on_the_way = if only_that { 0 } else { on_the_way.saturating_sub(taken as u64) };
        let notes = before.iter().chain(&summary.skips).filter(|n| wanted(n));
        let stayed = notes.map(|n| Miss { path: n.path.clone(), why: Why::Stayed(n.reason, n.why, n.cloud) });
        let vanished = summary.missing.paths.iter().map(|p| Miss { path: p.clone(), why: Why::Vanished });
        Self {
            files: before.iter().filter(|n| wanted(n)).count() as u64 + on_the_way,
            list: stayed.chain(vanished).collect(),
            taken: things_taken_off(&summary.skips),
        }
    }

    /// Was this thing taken off the send again?
    pub fn taken_off(&self, name: &str) -> bool {
        self.taken.iter().any(|t| t == name)
    }

    /// Of a send that was never offered.
    pub fn before(notes: &[SkipNote]) -> Self {
        let none = Offer {
            tid: crate::proto::TransferId::from_number(0),
            items: Vec::new(),
            total_bytes: 0,
            file_count: 0,
            dir_count: 0,
            skipped: Vec::new(),
            sender_role: crate::model::Role::Both,
            chosen: vec![],
        };
        Self::of(&none, notes, &Summary::default())
    }

    pub fn is_empty(&self) -> bool {
        self.files == 0
    }

    /// With those of a later part of the same send.
    pub fn and(mut self, later: Missed) -> Self {
        self.files += later.files;
        self.list.extend(later.list);
        self.taken.extend(later.taken);
        self
    }

    /// Is it all of what was offered by this name? (Not of a folder: that's there, with less in it.)
    pub fn has(&self, name: &str) -> bool {
        self.taken_off(name) || self.list.iter().any(|m| m.path.len() == 1 && m.path[0] == name)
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
        assert!(two.has("0") && !two.has("Trip"), "the folder is there, with less in it");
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
