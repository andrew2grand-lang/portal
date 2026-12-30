//! What the core tells its UI. Serialised to the webview as camelCase JSON.

use serde::{Deserialize, Serialize};

use crate::ids::{ClipId, HistoryId, NextId, ShelfId, TransferId, as_text};
use crate::model::{ClipTo, DeviceId, DeviceKind, Incoming, KindChoice, KindReason, Os};
use crate::net::discovery::Via;
use crate::proto::CloudPlace;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Event {
    /// Full state; sent whenever anything the UI shows changes.
    Snapshot(Box<Snapshot>),
    /// One line for the Details log.
    Log(LogLine),
    /// Transfer progress, at most ~10 per second.
    Progress(ProgressView),
    /// Something worth saying to somebody who isn't looking at Ithmo (Mission 11
    /// §7.1). For the app itself, which decides where: never sent to a window as
    /// it is.
    #[serde(skip)]
    News(Box<crate::news::News>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    Out,
    In,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TransferPhase {
    /// Sender: walking the files.
    Preparing,
    /// Waiting for the receiver to accept.
    Offered,
    Running,
    Done,
    Failed,
    /// The receiver said no.
    Declined,
    /// The receiver doesn't accept files from us (see `block`).
    Blocked,
    /// The connection dropped: it continues by itself when the device is
    /// back (see `paused_since_ms`).
    Paused,
    /// Cancel was pressed on this computer (`failure` says what happened to
    /// the files).
    Cancelled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Block {
    /// The receiver's "Files from <this device>" is set to Never.
    NotAccepted,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemView {
    pub name: String,
    pub folder: bool,
    pub bytes: u64,
    pub files: u64,
    /// Somebody took it off the send while that went (Mission 12 §17).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
}

/// One item a done screen can name: "Docs/link.txt", "a link (shortcut)".
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedItem {
    /// Where it sits in what was sent, with "/" between folders.
    pub path: String,
    pub why: String,
}

/// Something had that name already.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TakenName {
    pub name: String,
    pub saved_as: String,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultView {
    /// Receiver: the folder files were saved to.
    pub saved_to: Option<String>,
    /// Received: what Show in Finder shows, the first item or the folder
    /// they're together in. Sent: the first item, where it was sent from.
    pub reveal: Option<String>,
    /// Which item the success screen shows, by its name in `items`, and where it
    /// is on this computer: the same one on both (`transfer::cover`, Mission 12 §20).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cover: Option<String>,
    pub first: Option<String>,
    /// …and its own picture is worth asking for. (Looked at after the finish: its
    /// page stands there until then, and stays if it's a picture of a few pixels.)
    pub picture: bool,
    /// Receiver: one file that's safe to Open (a document, image or media;
    /// never an app, installer, script, shortcut or archive: `open.rs`).
    pub open: Option<String>,
    pub files: u64,
    pub bytes: u64,
    pub renamed: u64,
    pub skipped: u64,
    pub long_paths: u64,
    /// Bytes that were already there after a pause and weren't sent again
    /// (the finished speed leaves them out).
    pub kept_bytes: u64,
    /// Which items were left out, and why (the first 50).
    pub skipped_items: Vec<ListedItem>,
    /// Which names changed, to what, and why (the first 50).
    pub renamed_items: Vec<ListedItem>,
    /// Receiver: so many of the names were taken there, and which (the first 50).
    pub taken: u64,
    pub taken_names: Vec<TakenName>,
    /// Plain sentences for the done screen.
    pub notes: Vec<String>,
}

impl ResultView {
    /// What an earlier part of the same send had to say is said at its end too.
    pub fn after(mut self, mut before: ResultView) -> ResultView {
        self.renamed += before.renamed;
        self.skipped += before.skipped;
        self.long_paths += before.long_paths;
        self.taken += before.taken;
        before.skipped_items.append(&mut self.skipped_items);
        before.renamed_items.append(&mut self.renamed_items);
        before.taken_names.append(&mut self.taken_names);
        before.notes.extend(self.notes.drain(..).filter(|n| !before.notes.contains(n)).collect::<Vec<_>>());
        self.skipped_items = before.skipped_items;
        self.renamed_items = before.renamed_items;
        self.taken_names = before.taken_names;
        self.notes = before.notes;
        // (one file that can be opened: not when others came before it)
        self.open = None;
        self
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferView {
    #[serde(serialize_with = "as_text")]
    pub id: TransferId,
    pub direction: Direction,
    pub peer_id: DeviceId,
    pub peer_name: String,
    pub phase: TransferPhase,
    /// Accepted here and getting ready to receive (still `Offered` for a
    /// moment): the window says "Receiving…" (Mission 08 §1.3, §4.2).
    #[serde(default)]
    pub accepting: bool,
    /// Sender: offered a second ago, and a person there has to answer. (One
    /// that takes files by itself answers sooner, or is busy.)
    pub unanswered: bool,
    /// Cancelled by a person on the other computer (Mission 08 §2.3): its name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cancelled_by: Option<String>,
    pub block: Option<Block>,
    pub items: Vec<ItemView>,
    /// (with what's `added`)
    pub total_bytes: u64,
    pub file_count: u64,
    /// Files added while it's under way, which wait to join it (Mission 11 §3.2).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub added: Option<AddedView>,
    /// Sender: the other computer's person took some of them off (Mission 12 §17).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub taken_off: Option<TakenOffView>,
    /// What went before it in the same send (or came), as transfers of their
    /// own: "Sent" and "Received" at the end count them all.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub earlier: Option<EarlierView>,
    pub auto_accepted: bool,
    /// Bytes moved so far.
    pub bytes: u64,
    pub elapsed_ms: Option<u64>,
    pub link: Option<LinkKind>,
    /// While it's under way: how it's going (Mission 11 §2.8). Everything
    /// that says something about a transfer says it from this.
    pub shown: Option<crate::transfer::shown::Shown>,
    /// "Try again now" was just pressed, and it's being tried (Mission 12 §5).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub trying: bool,
    pub result: Option<ResultView>,
    /// It's over, and not all that should have gone did (Mission 12 §37). With nothing gone at all
    /// it's `Failed`, and no `result`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub missed: Option<MissedView>,
    /// Receiver: what Received asks about where it is (Mission 11 §4.5, §8.2).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub put_away: Option<PutAwayView>,
    /// Receiver, while it comes: more than fifty loose things, and they go into one folder (Mission 12 §15).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub one_folder: bool,
    pub failure: Option<String>,
    /// Receiver: the folder its files are (or will be) saved in.
    pub save_to: Option<String>,
    /// Paused since (unix ms).
    pub paused_since_ms: Option<u64>,
    /// Sender, stopped or cancelled: "Send again" sends the same items.
    pub can_send_again: bool,
    /// It can't go on by itself: what it asks the person here (Mission 11 §2.7).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asks: Option<Asks>,
    /// Sender, `Waiting`: for this file, which is only in the cloud and is being
    /// fetched (Mission 11 §13.7).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cloud: Option<String>,
    /// Files that are only in the cloud come first, all of them (Mission 12 §36): here, or on the
    /// computer that sends.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from_cloud: Option<FromCloudView>,
    /// The percentage is known for sure (a sender after a crash only knows
    /// once the receiver says what it kept).
    pub percent_known: bool,
    /// Paused by a person (Mission 07 §4.4.1): here, or on the other
    /// computer. Either side's Resume continues it; nothing else does.
    pub paused_by: Option<PausedBy>,
}

/// Where a delivery can be put, once it's there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    /// Beside each other in the folder.
    Loose,
    /// Many at once, in one folder named after the computer and the day.
    Together,
    /// In the Ithmo folder.
    AppFolder,
    /// In a new folder for each delivery.
    Numbered,
    /// Only said, never where something is: so many at once, with the first delivery's question, are to lie loose after
    /// all. (The key in the line about them. `Loose` is the picture, and that's about what comes from now on.)
    Apart,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PutAwayView {
    /// More than fifty at once: loose, or together. Else the first delivery
    /// ever: loose, in the Ithmo folder or numbered, from now on.
    pub many: bool,
    /// What was pressed last; while it's `moving`, they're on their way there. (So many at once stay where `together`
    /// says, whatever is chosen with the first delivery ever.)
    pub chosen: Place,
    /// Somebody has pressed one of them here.
    pub answered: bool,
    /// …and "Do this whenever more than 50 arrive" was ticked for it here.
    pub ticked: bool,
    /// "From Desk PC, 22 Dec": the folder they'd be together in, or are in.
    pub folder: String,
    /// "Downloads": the folder they're loose in, by its name.
    pub loose: String,
    pub moving: bool,
    /// "2 files stayed in Downloads."
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// With the first delivery ever, when that's more than fifty at once: they're together in one folder and can be left
    /// loose; or they're loose (Mission 12 §5).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub together: Option<bool>,
}

/// How far that has come: files and bytes, of what's only there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FromCloudView {
    pub place: CloudPlace,
    pub files: u64,
    pub of: u64,
    pub bytes: u64,
    pub total: u64,
    /// Only files that were added: what's under way goes on.
    pub added: bool,
    /// On the sender: they're here, and now they're sent.
    pub over: bool,
    /// On the sender: none has come for ten minutes. They're still waited for, and so many others could go without them
    /// (`Core::send_the_rest`).
    pub slow: bool,
    pub rest: u64,
}

/// Files that should have gone and didn't: so many of so many, and which (the first 50), each with the
/// reason in a sentence. Links and a system's own files, which never go, aren't among them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MissedView {
    pub files: u64,
    pub of: u64,
    pub items: Vec<ListedItem>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EarlierView {
    pub items: u64,
    pub files: u64,
    pub bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AddedView {
    /// Things picked; the rest is known once they're listed.
    pub items: u64,
    pub files: u64,
    pub bytes: u64,
    /// The other computer asks its person first.
    pub asks: bool,
    /// Each of them, once they're listed: they can be taken off again (Mission 12 §17). On the receiver only
    /// when the sender's version can do that.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub things: Vec<AddedThingView>,
    /// These were added, too, and are a part of the send by now; the last of them isn't through yet. (With none
    /// waiting, `items` is 0.)
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub joined: Vec<AddedThingView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AddedThingView {
    pub id: u64,
    pub name: String,
    pub folder: bool,
    pub bytes: u64,
    pub files: u64,
    /// Where it ends, in bytes of the whole send, once it's a part of that.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ends: Option<u64>,
}

/// The other computer's person took so many of the added things off.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TakenOffView {
    pub items: u64,
}

/// What a transfer that can't go on by itself asks (Mission 11 §2.7).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "why", rename_all = "snake_case")]
pub enum Asks {
    /// Ithmo closed unexpectedly twice in a row at this place: Resume all the same?
    Twice,
    /// Nothing that's left to send is there any more: the first one by name,
    /// and how many more. It goes on by itself once it's back.
    Gone { name: String, more: u64 },
    /// The file that was on its way changed while Ithmo was closed: Send again
    /// sends it as it is now.
    Changed { name: String },
    /// These didn't come from the cloud, each with its reason (the first 50); so many others could go
    /// (Mission 12 §36). Try again (`Core::continue_transfer`), or `Core::send_the_rest`.
    Cloud { place: CloudPlace, files: u64, rest: u64, items: Vec<ListedItem> },
    /// On the receiver: the folder files are saved in isn't there, its drive
    /// say (Mission 11 §13). What's missing of it, by name. It goes on by itself
    /// once it's back.
    Away { name: String },
}

/// Who pressed Pause.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PausedBy {
    Here,
    There,
    /// Paused on both sides (Mission 08 §2.2): each lifts only its own.
    Both,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgressView {
    #[serde(serialize_with = "as_text")]
    pub id: TransferId,
    /// Bytes that arrived (on the sender: what the receiver says it has).
    pub bytes: u64,
    pub total: u64,
    /// Bytes per second over the last 6 s (for Details).
    pub rate: f64,
    /// The speed to show, in steps a person can read; it changes at most once
    /// a second. None for the first 2 s of a run, and while nothing moves.
    pub speed: Option<f64>,
    /// Time left, in words the window spells out (`Eta::words`).
    pub eta: crate::transfer::estimate::Eta,
    pub file: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub me: Me,
    pub peers: Vec<PeerView>,
    pub pairing: Option<PairingView>,
    /// Every transfer on screen, oldest first: any number across devices,
    /// at most one active per device (Mission 04 §3).
    pub transfers: Vec<TransferView>,
    /// The connection doctor's checklist (problems first).
    pub doctor: Vec<crate::doctor::Check>,
    /// Milliseconds since discovery (re)started; the UI shows the doctor's
    /// suggestions after 10 s with nothing found.
    pub search_ms: u64,
    /// Clipboard items received, newest first (memory only).
    pub clips: Vec<ClipView>,
    /// What goes next to a busy device, earliest first (Mission 05 §1.5).
    pub next: Vec<NextView>,
    /// The Shelf, newest first (Mission 05 §3.2).
    pub shelf: Vec<ShelfView>,
    /// The newest few delivered transfers (Mission 07 §4.4.2: Send's Recent);
    /// the whole list comes from `Core::history`.
    pub history: Vec<HistoryView>,
    /// How many are kept in all.
    pub history_count: usize,
}

/// One delivered transfer in History.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryView {
    #[serde(serialize_with = "as_text")]
    pub id: HistoryId,
    pub at_ms: u64,
    pub direction: Direction,
    pub peer_id: DeviceId,
    pub peer_name: String,
    pub items: Vec<HistoryItemView>,
    pub files: u64,
    /// So many more should have come along, and didn't (Mission 12 §37).
    pub missed: u64,
    pub bytes: u64,
    /// Sent: every item is still where it was. Received: something of it is
    /// still where it was saved.
    pub available: bool,
    /// Sent, still available, and that computer is still paired.
    pub can_send_again: bool,
    /// Received: what to show in Finder / File Explorer, if still there.
    pub reveal: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryItemView {
    pub name: String,
    pub folder: bool,
}

/// Files waiting for a busy device: "Next for Desk PC: 2 files".
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NextView {
    pub id: NextId,
    pub peer_id: DeviceId,
    pub peer_name: String,
    /// What was dropped, by name (files and folders).
    pub names: Vec<String>,
    /// How many of them are folders.
    pub folders: u64,
    /// The device's slot is taken by a paused transfer (not a moving one).
    pub waiting_for_paused: bool,
}

/// One received clipboard item. Its contents stay in the core.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipView {
    pub id: ClipId,
    pub from: String,
    /// The device it came from (None: typed here).
    pub from_id: Option<DeviceId>,
    pub at_ms: u64,
    /// "text", "rich text" or "image"
    pub kind: String,
    /// "text, 1.2 KB"
    pub summary: String,
    /// “meeting notes…”, "An image, 1200 × 800"
    pub preview: String,
    /// Still held, so Copy again works (big items are let go after a while).
    pub copyable: bool,
    /// Also put on this computer's clipboard (false: "Shelf only").
    pub pasted: bool,
    /// Sent as private on purpose: no preview, and marked private when copied
    pub private: bool,
    /// An image: a small preview (`data:` URL), for Recently received.
    pub thumb: Option<String>,
    /// The same text is on the Shelf: which item it is there (Mission 12, item 28).
    pub shelf: Option<crate::ids::ShelfId>,
}

/// A paired device and the clipboard (Mission 04 §3–4).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipPeerView {
    /// "Send my copies to <device>" (Mission 08 §2.6): this computer's own
    /// switch; it decides only what this computer sends.
    pub mine: bool,
    /// Just paired: "Send your copies to <device>?" not answered yet.
    pub ask: bool,
    /// Where its clipboard items go here.
    pub to: ClipTo,
}

/// Sharing the Shelf with one paired device (Mission 05 §3.2).
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShelfPeerView {
    /// This computer agreed.
    pub mine: bool,
    /// It agreed.
    pub theirs: bool,
    /// The person here has answered "Share the Shelf with it?".
    pub answered: bool,
}

/// One item on the Shelf. A private item's text never leaves the core here
/// (Reveal and Copy ask for it).
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShelfView {
    pub id: ShelfId,
    /// "Vercel key", or empty.
    pub name: String,
    /// The first line (up to 80 characters); None for a private item.
    pub preview: Option<String>,
    pub private: bool,
    /// Where it was added: this computer, or a device it shares with.
    pub from_id: DeviceId,
    pub from_name: String,
    pub mine: bool,
    /// When it was added (unix ms).
    pub at_ms: u64,
    /// Its version: another number once its text, its lock or its name was
    /// changed, on whichever computer.
    pub stamp: u64,
    /// Kept from Clipboard's Recent: its row says so (the owner's round).
    pub kept: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Me {
    pub id: DeviceId,
    pub name: String,
    pub os: Os,
    pub port: u16,
    /// Protocol version this computer speaks (compare with a peer's `incompatible`).
    pub proto: u32,
    pub receive_dir: String,
    pub skip_junk: bool,
    /// Install updates automatically (Settings → About).
    pub auto_update: bool,
    /// Get test builds (Settings → About): the beta feed is checked too.
    pub test_builds: bool,
    /// Copies sync with at least one device right now (both agreed; not
    /// paused). Per device: `PeerView::clip`.
    pub clipboard_sync: bool,
    /// Sync is paused here until then (unix ms; 0: until Ithmo restarts).
    pub clipboard_paused: Option<u64>,
    /// Where files and the clipboard go: the remembered choice (every
    /// paired device until one is made).
    pub send_to: Vec<DeviceId>,
    /// The Send clipboard shortcut, if changed from the default.
    pub clipboard_shortcut: Option<String>,
    /// System, Light or Dark (Settings, the tray)
    pub appearance: crate::model::Appearance,
    /// "A folder for each device" (Settings)
    pub folder_per_device: bool,
    /// How received files are put away (Mission 05 §4), and their dates.
    pub receive_mode: crate::store::ReceiveMode,
    /// Somebody chose a folder of their own: files go there, or into one inside it, and not to Downloads.
    pub receive_chosen: bool,
    /// More than fifty at once (Mission 11 §4.5)
    pub many: crate::store::Many,
    pub keep_dates: bool,
    /// What changed about received files with the update, said once.
    pub receive_note: Option<String>,
    /// "Bring Ithmo forward when something arrives" (Mission 08 §2.4).
    pub bring_forward: bool,
    pub show_popups: bool,
    pub say_not_shared: bool,
    /// The window-edge light (Mission 08 §2.5).
    pub edge_light: bool,
    /// Too many wrong pairing codes: requests are turned down until the
    /// person allows them again.
    pub pairing_locked: bool,
    /// Who typed the last wrong code: "Desk PC (192.168.1.31)"
    pub pairing_locked_by: Option<String>,
    /// When (epoch ms)
    pub pairing_locked_at_ms: Option<u64>,
    /// The app's version and the OS's, for a report of a problem ("Ithmo
    /// 0.4.0", "macOS 15.1 (24B83)")
    pub app_version: String,
    /// The welcome and the tour, until they're finished or skipped (Mission 09)
    pub first_run: crate::model::FirstRun,
    /// What this computer shows as on the others, and why (Mission 09 §2.3)
    pub kind: DeviceKind,
    pub kind_choice: KindChoice,
    pub kind_reason: KindReason,
    pub os_version: String,
    /// Where the other computer can reach this one (shown for "Type its address").
    pub addresses: Vec<AddressView>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AddressView {
    /// "Wi-Fi" or "Ethernet"
    pub label: String,
    pub address: String,
}

/// What kind of path a link takes. The UI shows Wi-Fi, Ethernet or Network.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LinkKind {
    /// A direct wired link (no router). Preferred when there is one, but
    /// not advertised: it's shown as Ethernet (see `LinkKind::shown`).
    Cable,
    /// Wired, through a router.
    Ethernet,
    Wifi,
    Other,
}

impl LinkKind {
    /// What the UI is told: a direct link is just Ethernet to it.
    pub fn shown(self) -> LinkKind {
        if self == LinkKind::Cable { LinkKind::Ethernet } else { self }
    }
}

/// Of two computers that can't talk to each other, the one behind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Outdated {
    /// This computer: "Update this computer to use Ithmo with <device>."
    #[serde(rename = "self")]
    ThisComputer,
    /// The other one: "Update Ithmo on <device>: Settings, then Check for updates."
    #[serde(rename = "peer")]
    Peer,
    /// Neither (the same version): "<device> isn't compatible with this version."
    #[serde(rename = "neither")]
    Neither,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PeerView {
    pub id: DeviceId,
    pub name: String,
    pub os: Os,
    /// In our trusted list.
    pub paired: bool,
    /// We have a live, authenticated connection.
    pub online: bool,
    /// It's back since a moment, and not shown as there yet (Mission 12 §21): whatever is
    /// pressed for it goes, and shows it at once.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub arriving: bool,
    pub link: Option<LinkKind>,
    /// Best address, for Details.
    pub addr: Option<String>,
    pub via: Option<Via>,
    /// What this computer does with files from it.
    pub incoming: Incoming,
    /// What it does with files from this computer, once it has told us.
    pub accepts: Option<Incoming>,
    /// More than fifty loose things from here arrive together in one folder there
    /// (Mission 12 §15). Only when it has said so.
    pub one_folder: bool,
    /// Runs a different protocol version (the UI says which side to update).
    pub incompatible: Option<u32>,
    /// With `incompatible`: which computer needs the update, decided here
    /// (the app versions, then the protocol numbers) so every screen says
    /// the same thing. Beta.1's tile ignored the side and said "Older
    /// version" about a newer computer.
    pub outdated: Option<Outdated>,
    /// Its app version ("0.6.0-beta.3"), when it sent one.
    pub their_app: Option<String>,
    /// Laptop or desktop, when it said (Mission 09 §2.3); None from older
    /// versions, which keep today's icon.
    pub kind: Option<DeviceKind>,
    /// It was paired, but it removed us: pair again to send.
    pub revoked: bool,
    /// Paired, but Disconnect was pressed here: not connecting until Connect.
    pub disconnected: bool,
    /// Paired and not connected: how connecting is going (Mission 04 §1.1).
    /// The UI says "Connecting…" or "isn't reachable" from this alone.
    pub reach: Option<ReachView>,
    /// Paired: the clipboard with it.
    pub clip: Option<ClipPeerView>,
    /// Sharing the Shelf with it (paired devices only).
    pub shelf: Option<ShelfPeerView>,
    /// Paired: "Is this your computer?" (the owner's round). Yours: files,
    /// the clipboard and the Shelf; someone else's: files, the clipboard by
    /// hand. None until answered (and it counts as someone else's).
    pub yours: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReachState {
    /// Still within the grace period, or not enough attempts failed yet.
    Connecting,
    /// The grace period is over and real attempts failed.
    Unreachable,
}

/// Why a paired computer isn't there: only what's known (Mission 12 §12). It
/// was one word for all of them, also for one that was awake on another network.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WhyAway {
    /// It's this computer that has no network at all.
    Offline,
    /// It said so before it went.
    Asleep,
    Closed,
    /// This computer is on another network than the one where the two last met,
    /// and has looked for it there for ten seconds.
    OtherNetwork,
    /// Somebody pressed Disconnect there.
    Disconnected,
    /// Anything else.
    NotFound,
}

/// What connecting is doing right now, for plain words in the UI.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReachStep {
    /// No address to try: looking on this network.
    Looking,
    /// Trying the address it was last seen at.
    TryingKnown,
    /// Trying an address it was just found at.
    TryingFound,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReachView {
    pub state: ReachState,
    pub why: WhyAway,
    /// When this connecting period started (unix ms).
    pub since_ms: u64,
    /// Dials made in this period.
    pub attempts: u32,
    /// The last failure, in plain words ("Nothing answered at 192.168.1.31").
    pub last_failure: Option<String>,
    /// When the next dial is due (unix ms), if one is booked.
    pub next_try_ms: Option<u64>,
    pub step: ReachStep,
}

/// Where a pairing by typed code is (Mission 04 §2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PairStep {
    /// Asker: waiting for the other computer's person (who may ignore it)
    Asking,
    /// Shower: "… wants to pair · Show code / Ignore"
    Asked,
    /// Asker: type the code now. Shower: showing it
    Code,
    /// Checking a typed code
    Checking,
    /// That wasn't the code: the asker types it again
    Wrong,
    /// "Paired with …" (for a few seconds)
    Paired,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PairingView {
    pub peer_id: DeviceId,
    pub peer_name: String,
    /// Its address: "MacBook Pro (192.168.1.20) wants to pair"
    pub peer_addr: String,
    /// This computer asked (its person types the code).
    pub mine: bool,
    pub step: PairStep,
    /// The shower's code, once shown. The asker never has it.
    pub code: Option<String>,
    /// Wrong codes still allowed in this pairing
    pub tries_left: u32,
    /// Why it ended without trust (shown until dismissed).
    pub failed: Option<String>,
    /// How long this step has left (the code works for 2 minutes), at the
    /// time of the snapshot.
    pub left_ms: u64,
}

/// How a line of Details reads (Mission 04 §1.6). None is the default:
/// neutral. Amber only when something is wrong and affects the person; red
/// only when something failed and needs them; dim for the quiet ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Tone {
    Warn,
    Err,
    Dim,
}

/// One line of the story Details tells: what happened in plain words, then
/// the technical part. Never clipboard content.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogLine {
    /// Unix milliseconds; the UI formats local time.
    pub at_ms: u64,
    /// What it's about, for the technical log ("link", "verify")
    pub tag: String,
    /// Plain words: "Found Desk PC on this network"
    pub text: String,
    /// The technical part: "192.168.1.20:47920 via mDNS"
    pub detail: Option<String>,
    pub tone: Option<Tone>,
}
