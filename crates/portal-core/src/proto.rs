//! Ithmo's wire protocol: length-prefixed frames over one TLS stream.
//!
//! `[kind: u8][len: u32 big-endian][payload]`
//! - kind 1: control message, JSON (≤ 4 MiB)
//! - kind 2: file data for the file currently being streamed (≤ 1 MiB)
//!
//! Every connection starts with both sides sending `hello`. A peer on another
//! protocol version gets `error{incompatible_version}` and is disconnected.

use serde::{Deserialize, Serialize};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

pub use crate::consts::PROTOCOL_VERSION;
use crate::model::{DeviceId, DeviceKind, Incoming, Os, Role};
use crate::util::{from_hex, to_hex};
use crate::{Error, Result};

pub const MAX_CONTROL_LEN: u32 = 4 * 1024 * 1024;
pub const MAX_DATA_LEN: u32 = 1024 * 1024;
const KIND_CONTROL: u8 = 1;
const KIND_DATA: u8 = 2;

pub use crate::ids::TransferId;

#[derive(Clone, Debug, PartialEq)]
pub enum Frame {
    Control(Msg),
    Data(Vec<u8>),
}

/// 32 bytes, hex on the wire (nonces, commitments, BLAKE3 digests).
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct B32(pub [u8; 32]);

impl Serialize for B32 {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(&to_hex(&self.0))
    }
}

impl<'de> Deserialize<'de> for B32 {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        let bytes =
            from_hex(&s).filter(|b| b.len() == 32).ok_or_else(|| serde::de::Error::custom("expected 32 hex bytes"))?;
        let mut out = [0u8; 32];
        out.copy_from_slice(&bytes);
        Ok(B32(out))
    }
}

impl std::fmt::Debug for B32 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "B32({}…)", &to_hex(&self.0)[..8])
    }
}

/// A SPAKE2 share: an uncompressed SEC1 point, 65 bytes, hex on the wire.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Share(pub [u8; crate::spake2::SHARE_LEN]);

impl Serialize for Share {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(&to_hex(&self.0))
    }
}

impl<'de> Deserialize<'de> for Share {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        let bytes = from_hex(&s)
            .filter(|b| b.len() == crate::spake2::SHARE_LEN)
            .ok_or_else(|| serde::de::Error::custom("expected 65 hex bytes"))?;
        let mut out = [0u8; crate::spake2::SHARE_LEN];
        out.copy_from_slice(&bytes);
        Ok(Share(out))
    }
}

impl std::fmt::Debug for Share {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Share({}…)", &to_hex(&self.0)[..8])
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hello {
    pub proto: u32,
    pub id: DeviceId,
    pub name: String,
    pub os: Os,
    /// Always Both since Mission 02 (Mission 01 builds require the field).
    pub role: Role,
    /// App version, for the log and "Update Ithmo" messages.
    pub app: String,
    /// The sender's listen port, so the other side can dial back.
    pub port: u16,
    /// What this build can do beyond the protocol number (Mission 11 §2):
    /// an older version sends nothing and is spoken to as before.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub can: Vec<String>,
    /// The sender's clock (unix ms), for the log: two logs of one evening can
    /// only be laid side by side when it's known how far apart they are
    /// (Mission 11 §12.7). Older versions leave it out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub now: Option<u64>,
}

/// How far the other computer's clock is from this one's, in words.
pub fn clock_words(ahead_ms: i64) -> String {
    let secs = ahead_ms.unsigned_abs() as f64 / 1000.0;
    match ahead_ms {
        -500..=500 => "same clock".into(),
        501.. => format!("its clock is {secs:.1} s ahead"),
        _ => format!("its clock is {secs:.1} s behind"),
    }
}

/// In `Hello::can`: two links to one computer may be open side by side, and a
/// transfer moves from one to the other (`LinkHeard`, `LinkUse`).
pub const CAN_MOVE: &str = "move";

/// In `Hello::can`: files can join a transfer that's under way (`Msg::Grown`),
/// and it can be told that more waits (`Msg::More`).
pub const CAN_GROW: &str = "grow";

/// In `Hello::can`: it's told when files are fetched from the cloud before anything can go
/// (`Msg::FromCloud`, Mission 12 §36).
pub const CAN_CLOUD: &str = "cloud";

/// In `Hello::can`: it's told what was added to a send, thing by thing (`Msg::Added`), and can take
/// it off again (`Msg::TakeOff`, Mission 12 §17).
pub const CAN_TAKE_OFF: &str = "take_off";

/// What both ends call one link between them, so that one can speak of another
/// (each numbers its own for itself). Made from the TLS session, never sent
/// but in `LinkHeard`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct LinkName(pub u32);

/// Why a computer said goodbye (Mission 11 §2.8).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ByeWhy {
    /// It is about to sleep.
    Asleep,
    /// Ithmo is closing there.
    Closed,
    /// A reason from a newer version: still a goodbye.
    #[serde(other)]
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    IncompatibleVersion,
    /// We don't (or no longer) trust you: pair again.
    NotPaired,
    /// You presented a different key than the one pinned for your id.
    KeyChanged,
    /// Too many pairing attempts.
    RateLimited,
    /// Malformed or out-of-order message.
    Protocol,
    /// Still paired, but the person on this side pressed Disconnect.
    Disconnected,
    #[serde(other)]
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemKind {
    File,
    Folder,
}

/// One top-level item of an offer (what the receiver's prompt lists).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OfferItem {
    pub name: String,
    pub kind: ItemKind,
    pub bytes: u64,
    pub files: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkipReason {
    Symlink,
    Junk,
    Unreadable,
    /// Sockets, devices, FIFOs.
    Special,
    /// Moved or deleted after it was chosen (Mission 08 §1.3).
    Gone,
}

/// Where files are that aren't on the computer that sends them (Mission 12 §36).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CloudPlace {
    Icloud,
    OneDrive,
    GoogleDrive,
    Dropbox,
    /// Another one, also one that only a newer version knows: "the cloud".
    #[serde(other)]
    Other,
}

/// More exactly why a file didn't go, so that both computers can say it in the same words
/// (Mission 12 §37). Beside `SkipReason`, which has to stay as it is: an older version can't read
/// a reason it doesn't know, but leaves out a field it doesn't know.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NotSent {
    /// It isn't allowed to read it there.
    NoAccess,
    /// Another program has it open and lets nobody else read it.
    InUse,
    /// The cloud's own program isn't running there.
    CloudClosed,
    /// Nobody is signed in to it there.
    CloudSignedOut,
    /// That computer isn't online.
    CloudOffline,
    /// It didn't answer in time.
    CloudSilent,
    /// No room for it on that computer.
    CloudNoRoom,
    /// Somebody took it off the send, here or there (`Msg::TakeOff`). Not a fault.
    TakenOff,
    /// A reason from a newer version.
    #[serde(other)]
    Other,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SkipNote {
    pub path: Vec<String>,
    pub reason: SkipReason,
    /// Absent before 0.6.0-beta.6, like `cloud`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<NotSent>,
    /// Which cloud it should have come from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cloud: Option<CloudPlace>,
}

impl SkipNote {
    pub fn new(path: Vec<String>, reason: SkipReason) -> Self {
        Self { path, reason, why: None, cloud: None }
    }
}

/// One thing that was added to a send that's under way (`Msg::Added`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AddedThing {
    /// The sender's number for it, the same for as long as the send lasts.
    pub id: u64,
    pub name: String,
    pub kind: ItemKind,
    pub bytes: u64,
    pub files: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Offer {
    pub tid: TransferId,
    pub items: Vec<OfferItem>,
    pub total_bytes: u64,
    pub file_count: u64,
    pub dir_count: u64,
    /// What the sender left out (symlinks, junk), so both sides can report it.
    pub skipped: Vec<SkipNote>,
    /// Always Both since Mission 02 (Mission 01 builds require the field).
    pub sender_role: Role,
    /// What was chosen, in the order it was chosen in: the places in `items` (Mission 12 §20). Absent before
    /// 0.6.0-beta.6, and when that's the order by name: without it, that's what both sides take. Only the first
    /// thousand; what isn't in it follows by name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chosen: Vec<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "why", rename_all = "snake_case")]
pub enum DeclineReason {
    /// The person said no.
    User,
    /// The receiver doesn't accept files from this sender ("Files from
    /// <device>: Never"). Named role_send on the wire: Mission 01 builds
    /// read it as "set to Send" and show their own blocked screen.
    #[serde(rename = "role_send")]
    NotAccepting,
    /// Another transfer is running on this link.
    Busy,
    NoSpace {
        needed: u64,
        available: u64,
    },
    NotPaired,
    #[serde(other)]
    Other,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "why", rename_all = "snake_case")]
pub enum CancelReason {
    User,
    Error { code: String, msg: String },
}

/// File modified time: seconds and nanoseconds since the Unix epoch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mtime {
    pub s: i64,
    pub ns: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DirEntry {
    pub path: Vec<String>,
    pub mtime: Option<Mtime>,
    /// A link inside the folder sent, Mac to Mac (Mission 08 §1.5): its
    /// relative target. None: a folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
}

/// Receiver's end-of-transfer report.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Summary {
    pub files: u64,
    pub bytes: u64,
    /// Names changed to be safe on the receiver's OS.
    pub renamed: u64,
    pub skipped: u64,
    /// Paths over 260 characters (Windows).
    pub long_paths: u64,
    /// The folder they were saved in, for the sender's done screen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub saved_in: Option<String>,
    /// Which names changed (the first 50), so the sender can say which.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub renames: Vec<RenameNote>,
    /// Files left out while sending, the first 50: those that somebody misses (couldn't be read, or gone) before the
    /// others.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skips: Vec<SkipNote>,
    /// Files that had arrived and weren't there any more when they were to be
    /// saved (Mission 11 §13). Not among `files`.
    #[serde(default, skip_serializing_if = "Named::is_empty")]
    pub missing: Named,
    /// Files that were still being changed while they were sent (`FileEnd`).
    #[serde(default, skip_serializing_if = "Named::is_empty")]
    pub changing: Named,
    /// What somebody took off the send again (Mission 12 §17): how many of the `skipped` files that was, and which
    /// things, by name. Absent before 0.6.0-beta.6.
    #[serde(default, skip_serializing_if = "Named::is_empty")]
    pub taken_off: Named,
}

/// Files there's something to say about: how many, and the first 50 of them, by
/// the path they were sent under.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Named {
    pub count: u64,
    pub paths: Vec<Vec<String>>,
}

impl Named {
    pub fn of(all: &[Vec<String>]) -> Self {
        Self { count: all.len() as u64, paths: all.iter().take(crate::transfer::LISTED).cloned().collect() }
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }
}

/// A name the receiver changed: the path as sent, as saved, and why.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RenameNote {
    pub from: Vec<String>,
    pub to: Vec<String>,
    pub reason: String,
}

/// Why a pairing was stopped, when the other side's words depend on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopWhy {
    /// The code ran out of time here.
    Expired,
    /// A person here pressed Cancel.
    Cancelled,
    /// A reason a newer version sent: read as a plain cancel.
    #[serde(other)]
    Other,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum Msg {
    Hello(Hello),
    Error {
        code: ErrorCode,
        msg: String,
    },
    Ping,
    Pong,
    /// Closing on purpose. `why` is new in Mission 11 §2.8: older versions,
    /// which don't know it, ignore it and see the connection close as before.
    Bye {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        why: Option<ByeWhy>,
    },
    /// "Keep the other link to me; this one is closing."
    Superseded,
    /// Mission 11 §2.5, from the computer with the larger id, on a link it can
    /// talk on: which link is in use here (`LinkInfo::name`: the one this comes
    /// on, or another), and how long nothing has been heard on that one.
    /// The computer with the smaller id decides from what both sides hear.
    LinkHeard {
        about: LinkName,
        ms: u64,
        /// The network is settling after an outage there: keep this one as the spare.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        spare: bool,
        /// Is the path of the link this comes on better than that one's, seen
        /// from there (a cable instead of Wi-Fi)? false: worse. Left out: the same.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        better: Option<bool>,
    },
    /// On the link in use: nothing heard from you on it for this long, longer
    /// than it ever takes here (one direction of a connection can die on its
    /// own). 0: heard again.
    LinkQuiet {
        ms: u64,
    },
    /// Mission 11 §2.5, from the computer with the smaller id: "from now on we
    /// talk here." It closes the others itself.
    /// (`quiet`: the one before had gone quiet.)
    LinkUse {
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        quiet: bool,
    },
    /// Mission 11 §2.4: the addresses this computer can be reached at now, as
    /// `address:port`. Sent after the hello and whenever they change.
    Addrs {
        addrs: Vec<String>,
        /// The port it answers UDP questions at.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        uport: Option<u16>,
    },
    Status {
        /// For Mission 01 builds: Send when we refuse their files, else Both.
        role: Role,
        name: String,
        /// What we do with files from the device we're telling. Absent from
        /// Mission 01 builds.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        accepts: Option<Incoming>,
        /// Laptop or desktop (Mission 09 §2.3). Absent before 0.6.0-beta.3.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kind: Option<DeviceKind>,
        /// The system it runs, "macOS 15.1 (24B83)": a report of a problem says
        /// both computers' (Mission 11 §11.2). Only ever told to a paired
        /// computer, like all of this. Absent before 0.6.0-beta.5.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        system: Option<String>,
        /// More than fifty loose things from the device we're telling go into one folder here
        /// (Mission 12 §15): only then may it say so. Absent before 0.6.0-beta.6.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        one_folder: Option<bool>,
    },
    /// Sent once after the hello exchange: do I trust you (are we paired)?
    Welcome {
        paired: bool,
    },

    /* Pairing by typed code (Mission 04 §2; `docs/PROTOCOL.md`). The asker
    is the computer where the person types; the shower shows the code. */
    /// Asker → shower: "pair with me?" (the shower asks its person first)
    PairAsk,
    /// Shower → asker: the code is on screen; type it
    PairReady,
    /// A SPAKE2 share: the asker's with each try, then the shower's answer
    PairKey {
        share: Share,
    },
    /// A key confirmation (HMAC-SHA256 over the transcript): the asker's,
    /// then the shower's
    PairCheck {
        mac: B32,
    },
    /// Shower → asker: that wasn't the code; `tries_left` more in this pairing
    PairWrong {
        tries_left: u32,
    },
    /// Asker → shower: the shower's confirmation checked out too
    PairDone,
    /// Either side: this pairing is over (cancelled, timed out, too many
    /// tries). `why` says whether the code ran out or a person cancelled, so
    /// the other side can say so in the same words (Mission 10 §1.5); it's
    /// left out when it's neither, and older versions, which don't know it,
    /// ignore it and read every stop as a cancel as before.
    PairStop {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        why: Option<StopWhy>,
    },

    Offer(Offer),
    Accept {
        tid: TransferId,
    },
    Decline {
        tid: TransferId,
        reason: DeclineReason,
    },
    Dirs {
        tid: TransferId,
        entries: Vec<DirEntry>,
    },
    File {
        tid: TransferId,
        idx: u64,
        path: Vec<String>,
        size: u64,
        mtime: Option<Mtime>,
        /// The data that follows starts at this byte (resuming a file).
        #[serde(default, skip_serializing_if = "is_zero")]
        from: u64,
        /// A bundle's stream (Mission 08 §1.5): unpacked on a Mac, kept as
        /// `<name>.tar` elsewhere.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        bundle: bool,
    },
    /// (`changing`, Mission 11 §13: it had changed when it was read to its end,
    /// also the second time. What's here is what was sent, but not what's there.)
    ///
    /// A file that has changed comes once more, before its end: the same `File`
    /// again, from byte 0. Only a version that says `CAN_GROW` hears that, or a
    /// `Skip` for the file that was coming.
    FileEnd {
        tid: TransferId,
        idx: u64,
        blake3: B32,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        changing: bool,
    },
    /// A file the sender couldn't read when its turn came (Mission 08
    /// §1.3): left out, in order, instead of ending the transfer.
    Skip {
        tid: TransferId,
        idx: u64,
        path: Vec<String>,
        size: u64,
        reason: SkipReason,
        /// As in `SkipNote`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        why: Option<NotSent>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cloud: Option<CloudPlace>,
    },
    /// Mission 11 §3.2, sender → receiver: files joined the transfer. The
    /// whole offer as it is from now on, with the new items at its end. Sent
    /// where everything offered so far has been, and again at the start of
    /// every later run (it may not have been heard). `Takes` answers it.
    Grown(Offer),
    /// Receiver → sender: this is how many files its offer has now. Fewer than
    /// `Grown` said: it can't take the last ones (no room for them, or files
    /// from there aren't taken without asking any more).
    Takes {
        tid: TransferId,
        files: u64,
    },
    /// Sender → receiver: this much more waits to join the transfer, or to
    /// follow it (all of it, each time). The window counts it in; and nothing
    /// says "Received" in between.
    More {
        tid: TransferId,
        items: u64,
        files: u64,
        bytes: u64,
    },
    /// Mission 12 §17, sender → receiver, with `CAN_TAKE_OFF`: what was added to this send, all of
    /// it, each time that changes, so that the receiver can list it and take it off. Beside `More`,
    /// which counts what waits. (`more`: this many after them aren't named, a message has its limit.)
    /// Not transfer traffic: it reaches the node at once.
    Added {
        tid: TransferId,
        things: Vec<AddedThing>,
        #[serde(default, skip_serializing_if = "is_zero")]
        more: u64,
    },
    /// Receiver → sender: a person there took these off what was added (None: all of it). The send
    /// that's under way goes on; the next `Added` answers it. Not transfer traffic.
    TakeOff {
        tid: TransferId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ids: Option<Vec<u64>>,
    },
    /// Mission 12 §36, sender → receiver, with `CAN_CLOUD`: files of this send are only in the cloud,
    /// and it gets them first, all of them. Said when that begins, every few seconds while it lasts
    /// (no other byte moves then), and once when it's over (`on: false`). An older version hears
    /// `Progress` instead, as before. Not transfer traffic.
    FromCloud {
        tid: TransferId,
        on: bool,
        place: CloudPlace,
        /// So many files of so many are there, and so many bytes of so many.
        files: u64,
        of: u64,
        bytes: u64,
        total: u64,
        /// One didn't come, and the person there is asked what to do.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        asks: bool,
        /// Only what was added: what's under way goes on meanwhile.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        added: bool,
    },
    Done {
        tid: TransferId,
    },
    Complete {
        tid: TransferId,
        summary: Summary,
    },
    /// Receiver → sender: bytes received so far. Also sender → receiver
    /// while it re-reads the part the receiver already has (which can take a
    /// while), so neither side takes the quiet for a stall; the receiver
    /// answers with its own.
    Progress {
        tid: TransferId,
        bytes: u64,
    },
    Cancel {
        tid: TransferId,
        reason: CancelReason,
    },
    /// Clipboard contents, in parts (`clip::parts`), on the control channel.
    /// `auto`: sent by automatic sync (nothing is said on arrival).
    Clip {
        id: u64,
        n: u32,
        of: u32,
        auto: bool,
        data: String,
        /// Sent as private on purpose (the Shelf's text box): the receiver
        /// marks it so clipboard history and managers leave it, and shows no
        /// preview of it.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        private: bool,
    },
    /// Sender → receiver when a trusted link comes back: "I still have this
    /// paused transfer for you."
    ResumeAsk {
        tid: TransferId,
    },
    /// Protocol 4 (Mission 05 §1.4): either side of a paused transfer. `on`:
    /// it stopped partway here (the app was quit or crashed) and waits for
    /// the person here to continue; the other side shows "Paused: waiting
    /// for <device> to continue" and doesn't ask. `on: false`: they pressed
    /// Continue, so resume now. Not transfer traffic: it always reaches the
    /// node, even while another transfer runs on the link.
    Hold {
        tid: TransferId,
        on: bool,
    },
    /// Protocol 5 (Mission 07 §4.4.1): a person paused (`on`) or resumed
    /// this transfer, on whichever side. `rev` counts the changes (each side
    /// takes one more than the highest it has seen), so after a reconnect the
    /// newer change wins without trusting either computer's clock. Sent by
    /// the pausing side once its own run has stopped, so nothing of that run
    /// follows it on the link; a receiver starts again only when the sender
    /// asks (`resume_ask`), after everything the old run sent. Not transfer
    /// traffic: it always reaches the node.
    Pause {
        tid: TransferId,
        on: bool,
        rev: u64,
    },
    /// Protocol 4 (Mission 05 §1.5): when the earliest of what this computer
    /// has waiting for you was queued (unix ms), or None. When the transfer
    /// between you ends, the one queued earliest goes first (the lower device
    /// id on a tie).
    /// (`after`, Mission 11 §2.5: "…and mine goes after yours of that time",
    /// said by the computer with the smaller id, which heard about both.)
    QueueHead {
        at: Option<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        after: Option<u64>,
    },
    /// Protocol 4 (Mission 05 §3.2): this computer agrees (or stops agreeing)
    /// to share the Shelf with you, as of `at` (ms; the newest change wins).
    /// Shared only while both agree.
    ShelfShare {
        on: bool,
        at: u64,
    },
    /// Protocol 4: Shelf records whose origin is the sender or you (never a
    /// third device's: no relaying). On link up, all of them; then each change.
    Shelf {
        items: Vec<crate::shelf::ShelfRecord>,
    },
    /// Protocol 4: receiver → sender, for a paused transfer: the bytes it has
    /// kept (checked and on disk), so a sender that crashed shows a
    /// percentage it knows for sure.
    Kept {
        tid: TransferId,
        bytes: u64,
    },
    /// Receiver → sender: what already arrived and checks out, so the sender
    /// continues from there: folder entries received, files done, bytes of
    /// the next file it already has, and all bytes so far (for progress).
    /// `prefix` is the BLAKE3 of those `offset` bytes: the sender compares
    /// it with its file and starts that file again if they differ.
    ResumeFrom {
        tid: TransferId,
        dirs: u64,
        file: u64,
        offset: u64,
        bytes: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        prefix: Option<B32>,
    },

    /// A message type from a newer version of the same protocol: ignored.
    #[serde(other)]
    Unknown,
}

impl Msg {
    /// Messages that belong to a running transfer's stream and must stay in
    /// order with its data frames.
    pub fn transfer_id(&self) -> Option<TransferId> {
        match self {
            Msg::Dirs { tid, .. }
            | Msg::File { tid, .. }
            | Msg::FileEnd { tid, .. }
            | Msg::Skip { tid, .. }
            | Msg::Grown(Offer { tid, .. })
            | Msg::Takes { tid, .. }
            | Msg::Done { tid }
            | Msg::Complete { tid, .. }
            | Msg::Progress { tid, .. }
            | Msg::Cancel { tid, .. } => Some(*tid),
            _ => None,
        }
    }
}

fn is_zero(n: &u64) -> bool {
    *n == 0
}

pub fn check_version(theirs: u32) -> std::result::Result<(), ErrorCode> {
    check_versions(theirs, PROTOCOL_VERSION)
}

/// Against the protocol this side speaks (tests can make a node speak another).
pub fn check_versions(theirs: u32, mine: u32) -> std::result::Result<(), ErrorCode> {
    if theirs == mine { Ok(()) } else { Err(ErrorCode::IncompatibleVersion) }
}

/// Is this short enough to be sent? (One that isn't closes the connection.)
pub fn fits(msg: &Msg) -> bool {
    serde_json::to_vec(msg).is_ok_and(|m| m.len() <= MAX_CONTROL_LEN as usize)
}

/// Serialises a frame into one buffer (header + payload).
pub fn encode(frame: &Frame) -> Result<Vec<u8>> {
    let (kind, payload): (u8, std::borrow::Cow<'_, [u8]>) = match frame {
        Frame::Control(msg) => (KIND_CONTROL, serde_json::to_vec(msg)?.into()),
        Frame::Data(bytes) => (KIND_DATA, bytes.as_slice().into()),
    };
    let max = if kind == KIND_CONTROL { MAX_CONTROL_LEN } else { MAX_DATA_LEN };
    let len = u32::try_from(payload.len())
        .ok()
        .filter(|l| *l <= max)
        .ok_or_else(|| Error::Protocol("frame too large".into()))?;
    let mut out = Vec::with_capacity(5 + payload.len());
    out.push(kind);
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(&payload);
    Ok(out)
}

pub async fn write_frame<W: AsyncWrite + Unpin>(w: &mut W, frame: &Frame) -> Result<()> {
    w.write_all(&encode(frame)?).await?;
    Ok(())
}

/// One frame of file data (at most `MAX_DATA_LEN` bytes), without copying it first.
pub async fn write_data<W: AsyncWrite + Unpin>(w: &mut W, bytes: &[u8]) -> Result<()> {
    debug_assert!(bytes.len() <= MAX_DATA_LEN as usize);
    let mut header = [KIND_DATA; 5];
    header[1..].copy_from_slice(&(bytes.len() as u32).to_be_bytes());
    w.write_all(&header).await?;
    w.write_all(bytes).await?;
    Ok(())
}

pub async fn read_frame<R: AsyncRead + Unpin>(r: &mut R) -> Result<Frame> {
    let mut header = [0u8; 5];
    r.read_exact(&mut header).await?;
    let len = u32::from_be_bytes([header[1], header[2], header[3], header[4]]);
    let max = match header[0] {
        KIND_CONTROL => MAX_CONTROL_LEN,
        KIND_DATA => MAX_DATA_LEN,
        other => return Err(Error::Protocol(format!("unknown frame kind {other}"))),
    };
    if len > max {
        return Err(Error::Protocol(format!("frame of {len} bytes exceeds {max}")));
    }
    let mut payload = vec![0u8; len as usize];
    r.read_exact(&mut payload).await?;
    Ok(match header[0] {
        KIND_CONTROL => Frame::Control(serde_json::from_slice(&payload)?),
        _ => Frame::Data(payload),
    })
}
