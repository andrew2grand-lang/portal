//! The node: one actor task that owns the app's state (peers, links, trust,
//! settings) and talks to the UI through commands and events.

mod attempts;
mod before;
mod cands;
mod clip;
mod cloud;
mod connect;
mod door;
mod effort;
mod flights;
mod join;
mod links;
mod netwatch;
mod next;
mod outage;
mod pair;
mod paths;
mod put_away;
mod reach;
mod resume;
mod shelf;
mod speedline;
mod system;
mod take_off;
mod trust;
mod who;
mod xfer;

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant, SystemTime};

use tokio::sync::{mpsc, oneshot};

pub use connect::parse_target;
pub use pair::PairAction;
pub use trust::SettingsPatch;

use crate::consts::{APP_NAME, DEFAULT_PORT};
use crate::draft::{self, Draft, Drafts};
use crate::events::{
    AddressView, Event, LinkKind, LogLine, Me, Outdated, PeerView, ReachState, Snapshot, Tone, WhyAway,
};
use crate::identity::Identity;
use crate::ids::{ClipId, HistoryId, NextId, ShelfId};
use crate::model::{DeviceId, DeviceKind, Fingerprint, FormFactor, Incoming, Os, Role};
use crate::net::discovery::{self, Discovery, DiscoveryConfig, Sighting, Via};
use crate::net::iface::{self, Iface};
use crate::net::link::{self, HandshakeError, Link, LinkEvent, LinkId};
use crate::net::networks::{NetId, Networks, Place};
use crate::net::{dial, listen};
use crate::proto::{ByeWhy, ErrorCode, Hello, Msg, PROTOCOL_VERSION, TransferId};
use crate::shelf::{Edited, Seen};
use crate::store::Store;
use crate::transfer::estimate::Amount;
use crate::util::now_ms;

/// At most this many messages wait for a link to be adopted, for this long.
const EARLY_MAX: usize = 256;
const EARLY_KEEP: Duration = Duration::from_secs(10);
const TICK: Duration = Duration::from_secs(1);
/// Closing takes at most this long (the app waits 4 s: `shell::quit`).
const QUIT_WITHIN: Duration = Duration::from_millis(3500);
/// While something is under way with a computer, its links get a look this often.
const LINK_TICK: Duration = Duration::from_millis(100);
/// History entries in every snapshot (Send's Recent, Mission 07 §4.4.2).
const RECENT: usize = 3;
const IFACE_EVERY: Duration = Duration::from_secs(3);
/// A path nobody has confirmed for this long is forgotten.
const PATH_TTL: Duration = Duration::from_secs(90);
const DIAL_TIMEOUT: Duration = Duration::from_secs(4);
/// More addresses of one computer than it can have, and more computers nearby
/// than anybody could choose from: beyond that nothing more is remembered.
const MOST_PATHS: usize = 24;
const MOST_PEERS: usize = 256;
/// The next address gets a try after this long even if earlier ones are
/// still connecting: a stale address mustn't hold up the right one.
const DIAL_STAGGER: Duration = Duration::from_millis(250);
/// Connections from devices we don't trust (yet) are only good for pairing:
/// at most this many per remote address, and this many in total.
pub const MAX_UNTRUSTED_PER_ADDR: usize = 4;
pub const MAX_UNTRUSTED: usize = 32;
/// An untrusted connection that isn't pairing is closed after this long.
const UNTRUSTED_IDLE: Duration = Duration::from_secs(120);

#[derive(Clone, Debug)]
pub struct Config {
    pub data_dir: PathBuf,
    /// Overrides the saved device name (tests).
    pub device_name: Option<String>,
    pub port: u16,
    pub udp_port: u16,
    pub loopback_only: bool,
    pub mdns: bool,
    pub broadcast: bool,
    pub extra_targets: Vec<SocketAddr>,
    pub app_version: String,
    /// Overrides the saved receive folder (tests).
    pub receive_dir: Option<PathBuf>,
    /// Fault injection for tests: pretend this much space is free.
    pub fault_free_space: Option<u64>,
    /// Fault injection for tests: writing past this many bytes fails as "disk full".
    pub fault_write_limit: Option<u64>,
    /// …and after so many bytes the drive stands still once, for so long.
    pub fault_write_pause: Option<(u64, Duration)>,
    /// Apply another OS's naming rules to received files (tests; default: this OS).
    pub name_rules: Option<crate::fsafe::Target>,
    /// How long a paused transfer waits for the other computer.
    pub resume_for: Duration,
    /// Fault injection for tests: the sender closes the link once, after
    /// sending this many bytes of a transfer.
    pub fault_cut_at: Option<u64>,
    /// Fault injection for tests: send at most this many bytes per second.
    pub fault_rate: Option<u64>,
    /// Fault injection for tests: re-read a resumed file's first part at
    /// most this many bytes per second.
    pub fault_hash_rate: Option<u64>,
    /// Fault injection for tests: these files are only in the cloud.
    pub fault_cloud: Option<Arc<crate::transfer::cloud::InCloud>>,
    /// …and when none of them has come for this long, it says so (`cloud::PATIENCE`).
    pub fault_cloud_slow: Option<Duration>,
    /// Fault injection for tests: the receiver's check of what already
    /// arrived (before it continues a paused transfer) takes this much
    /// longer, like a slow disk.
    pub fault_restore_delay: Option<Duration>,
    /// A running transfer that hears nothing for this long pauses.
    pub stall: Duration,
    /// A paired device shows as "isn't reachable" no sooner than this after
    /// connecting to it started (and only once real attempts failed).
    pub reach_grace: Duration,
    /// The clipboard to share (tests use one in memory).
    pub clipboard: Arc<dyn crate::clip::ClipboardIo>,
    /// Where the system asks somebody before an app reads their Desktop or Downloads
    /// (`clip::Places`; tests: any folder). None: it never does.
    pub guarded_home: Option<PathBuf>,
    /// Fault injection for tests: start listening this long after starting
    /// (needs a fixed `port`), like an app whose listener comes up late.
    pub fault_listen_after: Option<Duration>,
    /// Tests: speak this protocol number instead of PROTOCOL_VERSION (with
    /// `app_version`, a computer on another version of the app).
    pub fault_proto: Option<u32>,
    /// What sort of computer this is, found by the app at startup
    /// (`FormFactor::detect`); tests make one up. None: Ithmo guesses.
    pub form_factor: Option<FormFactor>,
    /// Fault injection for tests: ignore discovery, so this node only ever
    /// dials stored addresses (like a firewall that lets only the other
    /// side's connections through).
    pub fault_blind: bool,
    /// Fault injection for tests: setting up to receive (the folder, the
    /// staging area, the first saved state) takes this long, like a slow
    /// disk flush (Mission 08 §1.3).
    pub fault_setup_delay: Option<Duration>,
    /// Fault injection for tests: listing the files of a send takes this long,
    /// like a big folder on a slow drive.
    pub fault_plan_delay: Option<Duration>,
    /// A pairing that isn't finished in this time is abandoned (tests shorten it).
    pub pair_timeout: Duration,
    /// Pairing requests allowed per device key and per address in 10 minutes
    /// (tests raise it: every test computer is 127.0.0.1).
    pub pair_asks: usize,
    /// Tests: addresses that don't answer right now (a network that's gone).
    pub fault_no_answer: Option<NoAnswer>,
    /// Tests: the port to tell others to dial back at (the address in front
    /// of this node on the test's network), instead of the one it listens on.
    pub fault_told_port: Option<u16>,
    /// Tests: the addresses to tell others this node has (likewise).
    pub fault_told_addrs: Option<Vec<SocketAddr>>,
    /// Fault injection for tests: checking and saving what arrived, at the
    /// end of a transfer, takes this much longer; and moving each item into place.
    pub fault_finish_delay: Option<Duration>,
    pub fault_move_delay: Option<Duration>,
    /// The same for each thing that's put somewhere else after it has landed.
    pub fault_put_away_delay: Option<Duration>,
    /// Tests: it ends like a crash or End task, without a goodbye.
    pub fault_no_goodbye: bool,
    /// Tests: this computer's clock is this far ahead (for what goes next).
    pub fault_clock_ahead: Option<Duration>,
    /// Tests: speak like a version from before Mission 11, which keeps one
    /// link to a computer and can't move a transfer to another.
    pub fault_cannot_move: bool,
    /// …or can move and grow, but knows nothing of what beta.6 brought (`CAN_CLOUD`, `CAN_TAKE_OFF`).
    pub fault_cannot_take_off: bool,
    /// Tests: the network this computer is on, which the test can change.
    pub fault_place: Option<FaultPlace>,
    /// Tests: this computer has no network, as long as that's so.
    pub fault_offline: Option<Arc<std::sync::atomic::AtomicBool>>,
    /// Tests: this computer has slept for so many milliseconds in all (its
    /// clock is that much further on than the tests').
    pub fault_slept: Option<Arc<std::sync::atomic::AtomicU64>>,
    /// Tests: like macOS, the system tells of every real wake; one that only the
    /// clock knows of is a short one with the lid shut (Mission 12 §21).
    pub fault_hears_wakes: bool,
    /// Tests: this network's router.
    pub fault_router: Option<SocketAddr>,
    /// Fault injection for tests: whatever is saved takes this much longer to
    /// reach the drive, as while it's busy with a big file.
    pub fault_slow_saves: Option<Duration>,
}

/// Tests: where this computer is, instead of what the system says.
pub type FaultPlace = Arc<std::sync::Mutex<crate::net::networks::Place>>;

/// Tests: does this address give no answer at all right now? A dial there
/// waits its time out, as with the network gone.
#[derive(Clone)]
pub struct NoAnswer(pub Arc<dyn Fn(&SocketAddr) -> bool + Send + Sync>);

impl std::fmt::Debug for NoAnswer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("NoAnswer")
    }
}

impl Config {
    pub fn new(data_dir: impl Into<PathBuf>, app_version: &str) -> Self {
        Self {
            data_dir: data_dir.into(),
            device_name: None,
            port: DEFAULT_PORT,
            udp_port: DEFAULT_PORT,
            loopback_only: false,
            mdns: true,
            broadcast: true,
            extra_targets: vec![],
            app_version: app_version.to_owned(),
            receive_dir: None,
            fault_free_space: None,
            fault_write_limit: None,
            fault_write_pause: None,
            name_rules: None,
            resume_for: crate::transfer::journal::RESUME_FOR,
            fault_cut_at: None,
            fault_rate: None,
            fault_hash_rate: None,
            fault_cloud: None,
            fault_cloud_slow: None,
            fault_restore_delay: None,
            stall: crate::transfer::STALL,
            reach_grace: reach::GRACE,
            clipboard: Arc::new(crate::clip::SystemClipboard),
            guarded_home: crate::clip::guarded_home(),
            fault_listen_after: None,
            fault_proto: None,
            form_factor: None,
            fault_blind: false,
            fault_setup_delay: None,
            fault_plan_delay: None,
            pair_timeout: crate::pairing::TIMEOUT,
            pair_asks: crate::pairing::MAX_ATTEMPTS,
            fault_no_answer: None,
            fault_told_port: None,
            fault_told_addrs: None,
            fault_finish_delay: None,
            fault_move_delay: None,
            fault_put_away_delay: None,
            fault_no_goodbye: false,
            fault_clock_ahead: None,
            fault_cannot_move: false,
            fault_cannot_take_off: false,
            fault_place: None,
            fault_offline: None,
            fault_slept: None,
            fault_hears_wakes: false,
            fault_router: None,
            fault_slow_saves: None,
        }
    }

    /// Loopback only, random port, no discovery (tests switch parts on).
    pub fn for_tests(data_dir: &Path) -> Self {
        Self {
            port: 0,
            udp_port: 0,
            loopback_only: true,
            mdns: false,
            broadcast: false,
            clipboard: Arc::new(crate::clip::MemoryClipboard::default()),
            ..Self::new(data_dir, "test")
        }
    }
}

enum Cmd {
    Snapshot(oneshot::Sender<Snapshot>),
    /// For a report of a problem: answered from memory.
    Who(oneshot::Sender<crate::report::Who>),
    Connect(String, oneshot::Sender<Result<PeerView, String>>),
    RetryDiscovery,
    /// "Try again now" (Mission 12 §5).
    TryNow(DeviceId),
    NetworkChanged,
    /// The window was opened or closed.
    Showing(bool),
    /// A person is looking for computers to pair with, or not any more.
    Looking(bool),
    Pair(DeviceId, oneshot::Sender<Result<(), String>>),
    Pairing(pair::PairAction, oneshot::Sender<Result<(), String>>),
    RemovePeer(DeviceId),
    RenamePeer(DeviceId, String),
    SetIncoming(DeviceId, Incoming),
    SetConnected(DeviceId, bool),
    Settings(SettingsPatch),
    Send(DeviceId, Vec<PathBuf>, oneshot::Sender<Result<(), String>>),
    SendMany(Vec<DeviceId>, Vec<PathBuf>, oneshot::Sender<Vec<(DeviceId, Result<(), String>)>>),
    Accept(TransferId, bool),
    Decline(TransferId),
    Cancel(TransferId),
    Dismiss(TransferId),
    SendClipboard(Option<Vec<DeviceId>>, oneshot::Sender<Result<crate::clip::ClipSent, String>>),
    SendText(Option<Vec<DeviceId>>, String, bool, oneshot::Sender<Result<String, String>>),
    /// About what's on the clipboard, by its change count (Mission 11 §7.2).
    SendPrivate(u64, clip::Answer<crate::clip::ClipSent>),
    ClipToShelf(Option<u64>, clip::Answer<()>),
    CanGoOnShelf(oneshot::Sender<bool>),
    SetClipSync(DeviceId, bool),
    ClipSyncOffAll,
    ClipNotNow(DeviceId),
    CopyReceived(TransferId, oneshot::Sender<Result<Option<String>, String>>),
    WhereItIs(TransferId, oneshot::Sender<Option<PathBuf>>),
    PutAway(TransferId, crate::events::Place, oneshot::Sender<Result<(), String>>),
    PauseClipSync(Option<Duration>),
    ResumeClipSync,
    SetClipTo(DeviceId, crate::model::ClipTo),
    SendAgain(TransferId, oneshot::Sender<Result<(), String>>),
    CopyClip(ClipId, oneshot::Sender<Result<(), String>>),
    ClipRead(ClipId, clip::Answer<crate::clip::Whole>),
    CopyText(String, bool, oneshot::Sender<Result<(), String>>),
    ClearClips,
    RemoveClip(ClipId),
    Shutdown(crate::transfer::journal::Stopped, Duration, oneshot::Sender<bool>),
    Continue(TransferId, oneshot::Sender<Result<(), String>>),
    SendTheRest(TransferId, oneshot::Sender<Result<(), String>>),
    TakeOff(TransferId, Option<Vec<u64>>, oneshot::Sender<Result<(), String>>),
    ReceiveInto(PathBuf, Option<TransferId>),
    History(oneshot::Sender<Vec<crate::events::HistoryView>>),
    HistorySendAgain(HistoryId, oneshot::Sender<Result<(), String>>),
    HistoryRemove(Option<Vec<HistoryId>>),
    ClearHistory,
    Pause(TransferId),
    Resume(TransferId),
    UnqueueNext(NextId),
    ShelfAdd(String, String, bool, oneshot::Sender<Result<(), String>>),
    IsPrivateCopy(String, oneshot::Sender<bool>),
    ShelfEdit(
        ShelfId,
        Option<String>,
        Option<String>,
        Option<bool>,
        Option<Seen>,
        oneshot::Sender<Result<Edited, String>>,
    ),
    ShelfRemove(Option<Vec<ShelfId>>),
    ShelfUndo(oneshot::Sender<Result<(), String>>),
    ShelfCopy(ShelfId, oneshot::Sender<Result<(), String>>),
    ShelfReveal(ShelfId, oneshot::Sender<Option<String>>),
    SetShelfShare(DeviceId, bool),
    SetYours(DeviceId, bool),
    ShelfPutReceived(ClipId, oneshot::Sender<Result<(), String>>),
    SaveClipImage(ClipId, String, oneshot::Sender<Result<String, String>>),
    /// A name and a text: the file it can be sent as.
    TextFile(String, String, oneshot::Sender<Result<String, String>>),
    /// Tests: close every link now, as a network flap would.
    FaultDropLinks,
    FaultQuietClipboard(Duration),
    /// Tests: how many links and dial attempts there have been, per device.
    LinkStats(oneshot::Sender<LinkStats>),
    FaultBusy(Duration),
    Power(portal_sys::sleep::Power, oneshot::Sender<()>),
}

/// For tests (`Core::link_stats`): the links open right now to each device,
/// and every dial attempt made to each device since the node started.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LinkStats {
    pub links: BTreeMap<DeviceId, usize>,
    pub dials: BTreeMap<DeviceId, u64>,
    /// How often the link in use broke or went quiet.
    pub outages: BTreeMap<DeviceId, u64>,
    /// When the link in use now was taken into use.
    pub since: BTreeMap<DeviceId, Instant>,
    /// What went out to find other computers.
    pub sent: Sent,
    /// The computer is kept from sleeping by itself.
    pub awake: bool,
}

/// What went out to find other computers since the node started (`effort`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sent {
    /// Tries at a single address.
    pub tries: u64,
    /// UDP questions to a single address.
    pub questions: u64,
    /// Broadcasts.
    pub announces: u64,
    /// mDNS questions.
    pub asks: u64,
    pub sweeps: u64,
}

/// Handle to a running node. Cheap to clone.
#[derive(Clone)]
pub struct Core {
    tx: mpsc::Sender<Cmd>,
    drafts: Arc<Drafts>,
}

impl Core {
    /// Starts the node: identity, listener, discovery. Events go to the receiver.
    pub async fn start(cfg: Config) -> crate::Result<(Core, mpsc::UnboundedReceiver<Event>)> {
        let (events_tx, events_rx) = mpsc::unbounded_channel();
        let (cmd_tx, cmd_rx) = mpsc::channel(64);
        let drafts = Arc::new(Drafts::open(&cfg.data_dir, draft::PAUSE));
        let node = Node::new(cfg, events_tx, drafts.clone()).await?;
        tokio::spawn(node.run(cmd_rx));
        Ok((Core { tx: cmd_tx, drafts }, events_rx))
    }

    async fn call<T>(&self, make: impl FnOnce(oneshot::Sender<T>) -> Cmd) -> crate::Result<T> {
        let (tx, rx) = oneshot::channel();
        self.tx.send(make(tx)).await.map_err(|_| stopped())?;
        rx.await.map_err(|_| stopped())
    }

    pub async fn snapshot(&self) -> crate::Result<Snapshot> {
        self.call(Cmd::Snapshot).await
    }

    /// "Type its address". Returns the device that answered, or a sentence to show.
    pub async fn connect(&self, input: &str) -> Result<PeerView, String> {
        let input = input.to_owned();
        self.call(|tx| Cmd::Connect(input, tx)).await.map_err(|e| e.to_string())?
    }

    /// "Look again": everything starts over, as after a change of network.
    pub async fn retry_discovery(&self) {
        let _ = self.tx.send(Cmd::RetryDiscovery).await;
    }

    /// "Try again now": this one, whenever its next try would have been.
    pub async fn try_now(&self, id: &DeviceId) {
        let _ = self.tx.send(Cmd::TryNow(id.clone())).await;
    }

    /// The window is showing, or not any more. While it isn't, and nothing
    /// waits, a computer that's away is looked for far less often (`effort`).
    pub async fn set_showing(&self, on: bool) {
        let _ = self.tx.send(Cmd::Showing(on)).await;
    }

    /// A person is looking at "Looking for computers", or not any more.
    pub async fn set_looking(&self, on: bool) {
        let _ = self.tx.send(Cmd::Looking(on)).await;
    }

    /// The app noticed the network change (e.g. the computer woke up): check
    /// links and look again now. The core also notices on its own.
    pub async fn network_changed(&self) {
        let _ = self.tx.send(Cmd::NetworkChanged).await;
    }

    /// Asks a device that's been seen to pair. It asks its person first; the
    /// code is shown there and typed here (`pairing(PairAction::Code(…))`).
    pub async fn pair(&self, peer: &DeviceId) -> Result<(), String> {
        let peer = peer.clone();
        self.call(|tx| Cmd::Pair(peer, tx)).await.map_err(|e| e.to_string())?
    }

    /// What the person did about a pairing: Show code, Ignore, the typed
    /// code, Cancel, Dismiss, Allow pairing again. A typed code that isn't
    /// six digits says so.
    pub async fn pairing(&self, action: PairAction) -> Result<(), String> {
        self.call(|tx| Cmd::Pairing(action, tx)).await.map_err(|e| e.to_string())?
    }

    /// Stops trusting a device at once.
    pub async fn remove_peer(&self, id: &DeviceId) {
        let _ = self.tx.send(Cmd::RemovePeer(id.clone())).await;
    }

    pub async fn rename_peer(&self, id: &DeviceId, name: &str) {
        let _ = self.tx.send(Cmd::RenamePeer(id.clone(), name.to_owned())).await;
    }

    /// "Files from <device>": ask every time, always accept, or never.
    /// Saved, and told to that device so it can say so before sending.
    pub async fn set_incoming(&self, id: &DeviceId, value: Incoming) {
        let _ = self.tx.send(Cmd::SetIncoming(id.clone(), value)).await;
    }

    /// Disconnect from a paired device (false) or connect to it again (true).
    /// It stays paired either way; the choice survives restarts.
    pub async fn set_connected(&self, id: &DeviceId, connected: bool) {
        let _ = self.tx.send(Cmd::SetConnected(id.clone(), connected)).await;
    }

    pub async fn update_settings(&self, patch: SettingsPatch) {
        let _ = self.tx.send(Cmd::Settings(patch)).await;
    }

    /// Sends files and folders (absolute paths) to a paired device.
    pub async fn send(&self, peer: &DeviceId, paths: Vec<PathBuf>) -> Result<(), String> {
        let peer = peer.clone();
        self.call(|tx| Cmd::Send(peer, paths, tx)).await.map_err(|e| e.to_string())?
    }

    /// Sends the same files to several devices: one transfer each, running
    /// side by side. Says per device whether it started (and why not).
    pub async fn send_many(&self, peers: Vec<DeviceId>, paths: Vec<PathBuf>) -> Vec<(DeviceId, Result<(), String>)> {
        let fallback: Vec<_> = peers.iter().map(|p| (p.clone(), Err(stopped().to_string()))).collect();
        self.call(|tx| Cmd::SendMany(peers, paths, tx)).await.unwrap_or(fallback)
    }

    /// Accepts a waiting offer; `always` also turns on "Always accept from".
    pub async fn accept(&self, tid: TransferId, always: bool) {
        let _ = self.tx.send(Cmd::Accept(tid, always)).await;
    }

    pub async fn decline(&self, tid: TransferId) {
        let _ = self.tx.send(Cmd::Decline(tid)).await;
    }

    /// Cancels a transfer (or withdraws an offer).
    pub async fn cancel(&self, tid: TransferId) {
        let _ = self.tx.send(Cmd::Cancel(tid)).await;
    }

    /// Clears a finished, failed, declined or blocked transfer from the screen.
    pub async fn dismiss(&self, tid: TransferId) {
        let _ = self.tx.send(Cmd::Dismiss(tid)).await;
    }

    /// Send clipboard: to these devices, or (None) the remembered choice.
    /// The answer is a sentence to show either way ("Sent to Desk PC …");
    /// files on the clipboard come back as `files`, not sent.
    pub async fn send_clipboard(&self, to: Option<Vec<DeviceId>>) -> Result<crate::clip::ClipSent, String> {
        self.call(|tx| Cmd::SendClipboard(to, tx)).await.map_err(|e| e.to_string())?
    }

    /// The Shelf's text box: typed or pasted text, sent like a copy to these
    /// devices (None: the remembered choice). `private`: the other computer
    /// marks it private and shows no preview. The answer is a sentence.
    pub async fn send_text(&self, to: Option<Vec<DeviceId>>, text: String, private: bool) -> Result<String, String> {
        self.call(|tx| Cmd::SendText(to, text, private, tx)).await.map_err(|e| e.to_string())?
    }

    /// "Send anyway": the private copy with this change count, if it's still the
    /// one on the clipboard, to this person's own computers, marked private
    /// there too. A refusal is a sentence (Mission 11 §7.2).
    pub async fn send_private(&self, count: u64) -> Result<crate::clip::ClipSent, String> {
        self.call(|tx| Cmd::SendPrivate(count, tx)).await.map_err(|e| e.to_string())?
    }

    /// "Put on Shelf": the text that's on the clipboard now (with `count`: only
    /// if it's still that copy). One marked private is kept locked.
    pub async fn clip_to_shelf(&self, count: Option<u64>) -> Result<(), String> {
        self.call(|tx| Cmd::ClipToShelf(count, tx)).await.map_err(|e| e.to_string())?
    }

    /// Is there text on the clipboard that could wait on the Shelf?
    pub async fn can_go_on_shelf(&self) -> bool {
        self.call(Cmd::CanGoOnShelf).await.unwrap_or(false)
    }

    /// Agree (or stop agreeing) to sync the clipboard with one device. It
    /// runs once that device agrees too.
    pub async fn set_clip_sync(&self, id: &DeviceId, on: bool) {
        let _ = self.tx.send(Cmd::SetClipSync(id.clone(), on)).await;
    }

    /// "Turn off clipboard sync": with every device.
    pub async fn clip_sync_off(&self) {
        let _ = self.tx.send(Cmd::ClipSyncOffAll).await;
    }

    /// One of the pictures on Received (Mission 11 §4.5, §8.2): more than fifty
    /// at once loose or together; with the first delivery ever, where files go
    /// from now on. The delivery moves at once; what came of it is in the
    /// transfer's `put_away`.
    pub async fn put_away(&self, tid: TransferId, place: crate::events::Place) -> Result<(), String> {
        self.call(|tx| Cmd::PutAway(tid, place, tx)).await.map_err(|e| e.to_string())?
    }

    /// Copy on a delivery that just arrived (Mission 11 §4.2): what it saved
    /// goes on the clipboard, as files. A sentence comes back when some of it
    /// isn't there any more; an error when none of it is.
    pub async fn copy_received(&self, tid: TransferId) -> Result<Option<String>, String> {
        self.call(|tx| Cmd::CopyReceived(tid, tx)).await.map_err(|e| e.to_string())?
    }

    /// What to show of a delivery in Finder or File Explorer: its folder, or the first thing of it.
    pub async fn where_it_is(&self, tid: TransferId) -> Option<PathBuf> {
        self.call(|tx| Cmd::WhereItIs(tid, tx)).await.ok().flatten()
    }

    /// "Not now" to "Send your copies to <device>?" after pairing (Mission 08 §2.6).
    pub async fn clip_not_now(&self, id: &DeviceId) {
        let _ = self.tx.send(Cmd::ClipNotNow(id.clone())).await;
    }

    /// Pause sync here (local: consent stays). `None`: until Ithmo restarts.
    pub async fn pause_clip_sync(&self, wait: Option<Duration>) {
        let _ = self.tx.send(Cmd::PauseClipSync(wait)).await;
    }

    pub async fn resume_clip_sync(&self) {
        let _ = self.tx.send(Cmd::ResumeClipSync).await;
    }

    /// Where a device's clipboard items go here: the clipboard, or the Shelf only.
    pub async fn set_clip_to(&self, id: &DeviceId, to: crate::model::ClipTo) {
        let _ = self.tx.send(Cmd::SetClipTo(id.clone(), to)).await;
    }

    /// "Send again" after a send stopped or was cancelled: the same items.
    pub async fn send_again(&self, tid: TransferId) -> Result<(), String> {
        self.call(|tx| Cmd::SendAgain(tid, tx)).await.map_err(|e| e.to_string())?
    }

    /// All of an item in Recent, to look at.
    pub async fn clip_read(&self, id: ClipId) -> Result<crate::clip::Whole, String> {
        self.call(|tx| Cmd::ClipRead(id, tx)).await.map_err(|e| e.to_string())?
    }

    /// Copy again: puts a received item back on the clipboard.
    pub async fn copy_clip(&self, id: ClipId) -> Result<(), String> {
        self.call(|tx| Cmd::CopyClip(id, tx)).await.map_err(|e| e.to_string())?
    }

    /// Puts text of the app's own on the clipboard (Copy technical log);
    /// automatic sync doesn't send it on. `private`: words of a private note,
    /// with the marks that keep them out of clipboard history.
    pub async fn copy_text(&self, text: String, private: bool) -> Result<(), String> {
        self.call(|tx| Cmd::CopyText(text, private, tx)).await.map_err(|e| e.to_string())?
    }

    pub async fn clear_clips(&self) {
        let _ = self.tx.send(Cmd::ClearClips).await;
    }

    /// Takes one item off the Shelf (from memory; the clipboard stays as it is).
    pub async fn remove_clip(&self, id: ClipId) {
        let _ = self.tx.send(Cmd::RemoveClip(id)).await;
    }

    /// Quitting: a transfer under way stops, and asks at the next launch.
    pub async fn shutdown(&self) {
        self.shutdown_for(crate::transfer::journal::Stopped::Quit).await;
    }

    /// Stopping for `why` (what was under way goes on by itself at the next
    /// launch, whatever it is).
    pub async fn shutdown_for(&self, why: crate::transfer::journal::Stopped) {
        self.shutdown_within(why, QUIT_WITHIN).await;
    }

    /// …in this time: a computer that's being shut down gives nobody longer. Was it enough? The other computers
    /// have heard goodbye, and everything is saved.
    pub async fn shutdown_within(&self, why: crate::transfer::journal::Stopped, limit: Duration) -> bool {
        // (at the same time: what's typed is written down, whatever the rest of it waits for)
        let drafts = self.drafts.clone();
        let written = tokio::task::spawn_blocking(move || drafts.close(limit.min(Duration::from_secs(2))));
        let (done, _) = tokio::join!(self.call(|done| Cmd::Shutdown(why, limit, done)), written);
        done.unwrap_or(false)
    }

    /// History (Mission 07 §4.4.2): every kept entry, newest first, with
    /// whether its items are still where they were.
    pub async fn history(&self) -> Vec<crate::events::HistoryView> {
        self.call(Cmd::History).await.unwrap_or_default()
    }

    /// Send again: the same items to the same computer, only while every one
    /// is still where it was ("That was moved or deleted." otherwise).
    pub async fn history_send_again(&self, id: HistoryId) -> Result<(), String> {
        self.call(|tx| Cmd::HistorySendAgain(id, tx)).await.map_err(|e| e.to_string())?
    }

    /// History's ✕ (one entry) or Clear all (`None`): off the list, the
    /// files stay.
    pub async fn history_remove(&self, ids: Option<Vec<HistoryId>>) {
        let _ = self.tx.send(Cmd::HistoryRemove(ids)).await;
    }

    /// Settings → Advanced → Clear transfer history.
    pub async fn clear_history(&self) {
        let _ = self.tx.send(Cmd::ClearHistory).await;
    }

    /// Resume, or Send again, pressed on a transfer that asks (`events::Asks`).
    /// An error is for the person: what's gone still is.
    pub async fn continue_transfer(&self, tid: TransferId) -> Result<(), String> {
        self.call(|tx| Cmd::Continue(tid, tx)).await.map_err(|e| e.to_string())?
    }

    /// Send the rest, pressed on a send whose files didn't all come from the cloud (`Asks::Cloud`).
    pub async fn send_the_rest(&self, tid: TransferId) -> Result<(), String> {
        self.call(|tx| Cmd::SendTheRest(tid, tx)).await.map_err(|e| e.to_string())?
    }

    /// × on something that was added to a send under way, or on all of it (`None`), on either side (Mission 12 §17).
    pub async fn take_off(&self, tid: TransferId, ids: Option<Vec<u64>>) -> Result<(), String> {
        self.call(|tx| Cmd::TakeOff(tid, ids, tx)).await.map_err(|e| e.to_string())?
    }

    /// A folder was picked for received files: in Settings, or on Received, where the first delivery (`tid`) goes
    /// there, too. One that nothing can be saved in is turned down with the reason, and the old one stays
    /// (Mission 12 §16).
    pub async fn receive_into(&self, dir: PathBuf, tid: Option<TransferId>) -> Result<(), String> {
        let look = dir.clone();
        tokio::task::spawn_blocking(move || put_away::takes_files(&look)).await.map_err(|e| e.to_string())??;
        let _ = self.tx.send(Cmd::ReceiveInto(dir, tid)).await;
        Ok(())
    }

    /// Pause pressed on a transfer (either side; Mission 07 §4.4.1).
    pub async fn pause(&self, tid: TransferId) {
        let _ = self.tx.send(Cmd::Pause(tid)).await;
    }

    /// Resume pressed on a paused transfer (either side, whoever paused it).
    pub async fn resume(&self, tid: TransferId) {
        let _ = self.tx.send(Cmd::Resume(tid)).await;
    }

    /// Add to Shelf: kept here and on the devices it's shared with.
    pub async fn shelf_add(&self, name: &str, text: &str, private: bool) -> Result<(), String> {
        self.call(|tx| Cmd::ShelfAdd(name.into(), text.into(), private, tx)).await.map_err(|e| e.to_string())?
    }

    /// Is this what's on the clipboard as a private copy, or was a moment ago?
    /// Asked when something is pasted into a note, which is locked then:
    /// before a word of it is written down (`crate::draft`).
    pub async fn is_private_copy(&self, text: &str) -> bool {
        self.call(|tx| Cmd::IsPrivateCopy(text.into(), tx)).await.unwrap_or(false)
    }

    /// Renames or edits a Shelf item.
    pub async fn shelf_edit(&self, id: &ShelfId, name: Option<String>, text: Option<String>) -> Result<Edited, String> {
        self.shelf_edit_page(id, name, text, None, None).await
    }

    /// An item's page (Mission 11 §6): only what was changed on it, the text
    /// or the lock, and the version it was opened with. If another computer
    /// has changed the item since, neither text is lost.
    pub async fn shelf_edit_page(
        &self,
        id: &ShelfId,
        name: Option<String>,
        text: Option<String>,
        private: Option<bool>,
        seen: Option<Seen>,
    ) -> Result<Edited, String> {
        self.call(|tx| Cmd::ShelfEdit(id.clone(), name, text, private, seen, tx)).await.map_err(|e| e.to_string())?
    }

    /// ✕ on one item (Some) or Clear Shelf (None), on every device it's shared with.
    pub async fn shelf_remove(&self, ids: Option<Vec<ShelfId>>) {
        let _ = self.tx.send(Cmd::ShelfRemove(ids)).await;
    }

    /// Undo, a few seconds after a removal.
    pub async fn shelf_undo(&self) -> Result<(), String> {
        self.call(Cmd::ShelfUndo).await.map_err(|e| e.to_string())?
    }

    /// Copy: on the clipboard (with the private marks for a private item).
    pub async fn shelf_copy(&self, id: &ShelfId) -> Result<(), String> {
        self.call(|tx| Cmd::ShelfCopy(id.clone(), tx)).await.map_err(|e| e.to_string())?
    }

    /// Reveal: a private item's text, for a few seconds on screen.
    pub async fn shelf_reveal(&self, id: &ShelfId) -> Option<String> {
        self.call(|tx| Cmd::ShelfReveal(id.clone(), tx)).await.ok().flatten()
    }

    /// What was typed for the Shelf and isn't kept on it yet (`crate::draft`).
    pub fn draft(&self) -> Draft {
        self.drafts.now()
    }

    /// That's what's typed there by now, never anything private. False: the
    /// one before couldn't be written.
    pub fn keep_draft(&self, draft: Draft) -> bool {
        self.drafts.keep(draft)
    }

    /// For tests: waits until it's written, and says whether it is.
    #[doc(hidden)]
    pub fn draft_written(&self) -> bool {
        self.drafts.written(Duration::from_secs(10))
    }

    /// "Is this your computer?": yours (files, the clipboard and the Shelf)
    /// or someone else's (files, and the clipboard only by hand).
    pub async fn set_yours(&self, id: &DeviceId, yours: bool) {
        let _ = self.tx.send(Cmd::SetYours(id.clone(), yours)).await;
    }

    /// This computer agrees (or not) to share the Shelf with `id`.
    pub async fn set_shelf_share(&self, id: &DeviceId, on: bool) {
        let _ = self.tx.send(Cmd::SetShelfShare(id.clone(), on)).await;
    }

    /// Put on Shelf from Recently received (text).
    pub async fn shelf_put_received(&self, id: ClipId) -> Result<(), String> {
        self.call(|tx| Cmd::ShelfPutReceived(id, tx)).await.map_err(|e| e.to_string())?
    }

    /// Save as file, for a received image: its path in the received files folder.
    pub async fn save_clip_image(&self, id: ClipId, name: &str) -> Result<String, String> {
        self.call(|tx| Cmd::SaveClipImage(id, name.into(), tx)).await.map_err(|e| e.to_string())?
    }

    /// Text that's too long for the Shelf, as a file to be sent (never private
    /// text): its path. It stays for a week, to be sent again from History.
    pub async fn text_file(&self, name: &str, text: String) -> Result<String, String> {
        self.call(|tx| Cmd::TextFile(name.into(), text, tx)).await.map_err(|e| e.to_string())?
    }

    /// ✕ on something waiting to go next to a busy device.
    pub async fn unqueue_next(&self, id: NextId) {
        let _ = self.tx.send(Cmd::UnqueueNext(id)).await;
    }

    /// For tests: closes every link at once, as a network flap would.
    #[doc(hidden)]
    pub async fn fault_drop_links(&self) {
        let _ = self.tx.send(Cmd::FaultDropLinks).await;
    }

    /// As if nothing had been copied for this long (tests).
    pub async fn fault_quiet_clipboard(&self, since: Duration) {
        let _ = self.tx.send(Cmd::FaultQuietClipboard(since)).await;
    }

    /// For tests: stands still for this long, as on a busy computer. What
    /// comes in meanwhile waits together and is looked at in one go.
    #[doc(hidden)]
    pub async fn fault_busy(&self, d: Duration) {
        let _ = self.tx.send(Cmd::FaultBusy(d)).await;
    }

    /// For tests: links open now and dial attempts made, per device.
    #[doc(hidden)]
    pub async fn link_stats(&self) -> LinkStats {
        self.call(Cmd::LinkStats).await.unwrap_or_default()
    }

    /// The computer is about to sleep (Mission 11 §2.8; the node hears it from
    /// the system itself, tests say it here). Returns when the others know.
    pub async fn will_sleep(&self) {
        let _ = self.call(|tx| Cmd::Power(portal_sys::sleep::Power::WillSleep, tx)).await;
    }

    /// The computer woke (likewise).
    pub async fn woke(&self) {
        let _ = self.call(|tx| Cmd::Power(portal_sys::sleep::Power::Woke, tx)).await;
    }
}

fn stopped() -> crate::Error {
    crate::Error::Other(format!("{APP_NAME}'s core stopped"))
}

#[derive(Debug)]
struct PathEntry {
    addr: SocketAddr,
    via: Via,
    if_index: Option<u32>,
    seen: Instant,
}

#[derive(Debug)]
struct Peer {
    id: DeviceId,
    name: String,
    os: Os,
    /// What it does with our files, as it last told us.
    accepts: Option<Incoming>,
    /// More than fifty loose things from here go into one folder there, as it last told us.
    one_folder: bool,
    paths: Vec<PathEntry>,
    link: Option<LinkId>,
    incompatible: Option<u32>,
    /// Its app version, from its hello or its sighting.
    their_app: Option<String>,
    /// Laptop or desktop, as it last said (Mission 09 §2.3).
    kind: Option<DeviceKind>,
    /// The system it runs, as it last said (for a report of a problem).
    system: Option<String>,
    /// Where it answers UDP questions, when it said.
    uport: Option<u16>,
}

impl Peer {
    fn new(id: DeviceId, name: String, os: Os) -> Self {
        Self {
            id,
            name,
            os,
            accepts: None,
            one_folder: false,
            paths: Vec::new(),
            link: None,
            incompatible: None,
            their_app: None,
            kind: None,
            system: None,
            uport: None,
        }
    }

    fn saw(&mut self, addr: SocketAddr, via: Via, if_index: Option<u32>) {
        if self.paths.len() >= MOST_PATHS
            && !self.paths.iter().any(|p| p.addr == addr)
            && let Some(oldest) = self.paths.iter().enumerate().min_by_key(|(_, p)| p.seen).map(|(n, _)| n)
        {
            self.paths.swap_remove(oldest);
        }
        match self.paths.iter_mut().find(|p| p.addr == addr) {
            Some(p) => {
                p.seen = Instant::now();
                p.via = via;
                p.if_index = if_index.or(p.if_index);
            }
            None => self.paths.push(PathEntry { addr, via, if_index, seen: Instant::now() }),
        }
    }
}

/// How far a try had got when it failed (Mission 12 §2: "reset" of what?).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Got {
    /// Not even a connection.
    Nowhere,
    /// Connected: it broke while the two proved who they are (TLS)…
    Connected,
    /// …or after that, while they said hello.
    Sure,
}

/// Why a dial failed, kept apart so the doctor can reason about it.
#[derive(Debug)]
#[allow(dead_code, reason = "fields are read through Debug in the log and by the doctor")]
enum DialFailure {
    /// Connection refused, timed out, or no route, with the system's own error number, and how
    /// far it had got.
    NoAnswer(std::io::ErrorKind, Option<i32>, Got),
    Incompatible {
        theirs: u32,
        app: String,
        name: String,
        id: DeviceId,
    },
    Refused(ErrorCode),
    NotPortal(String),
}

impl DialFailure {
    fn no_answer(e: &std::io::Error, got: Got) -> Self {
        DialFailure::NoAnswer(e.kind(), e.raw_os_error(), got)
    }

    /// Nobody answered in time.
    fn timed_out() -> Self {
        DialFailure::NoAnswer(std::io::ErrorKind::TimedOut, None, Got::Nowhere)
    }
}

impl From<HandshakeError> for DialFailure {
    fn from(e: HandshakeError) -> Self {
        match e {
            HandshakeError::Incompatible { theirs, app, name, id } => {
                DialFailure::Incompatible { theirs, app, name, id }
            }
            HandshakeError::Remote(code, _) => DialFailure::Refused(code),
            HandshakeError::Io(e) => DialFailure::no_answer(&e, Got::Sure),
            other => DialFailure::NotPortal(other.to_string()),
        }
    }
}

enum Purpose {
    Manual(oneshot::Sender<Result<PeerView, String>>),
    Pair(DeviceId),
    /// A try at a paired device, and its number in `flights`.
    Reconnect(DeviceId, u64),
}

enum Internal {
    #[cfg_attr(not(windows), allow(dead_code, reason = "Windows probes only"))]
    WindowsFacts(crate::doctor::WindowsFacts),
    /// The connection went while a copy was on its way.
    ClipCut(Box<clip::Going>),
    /// The files of a send, listed (and saved: else why not).
    Planned(crate::proto::TransferId, Result<crate::transfer::plan::Planned, String>, Option<String>),
    Sent(crate::proto::TransferId, Result<crate::proto::Summary, crate::transfer::Failure>),
    /// What was added for a device with a send under way, listed (`join`).
    Listed(
        DeviceId,
        Vec<u64>,
        Result<crate::transfer::plan::Planned, String>,
        Option<crate::transfer::cloud::Fetching>,
    ),
    /// A send has put out everything it had.
    Ask(TransferId, crate::transfer::send::Ask),
    /// What joined it is saved with it (or why not).
    JoinedSaved(Vec<NextId>, Option<String>),
    /// Which one Sent or Received shows, and its picture is large enough for that.
    Covered(TransferId, crate::transfer::cover::Cover),
    /// The sender's offer grew: may it?
    MayGrow(TransferId, crate::proto::Offer, oneshot::Sender<bool>),
    /// (and, when the connection went, what the next run carries on from)
    Received(
        crate::proto::TransferId,
        Result<crate::transfer::recv::Received, crate::transfer::Failure>,
        Option<Box<crate::transfer::recv::Carried>>,
    ),
    Restored(crate::proto::TransferId, Box<Result<resume::Restored, resume::NotRestored>>),
    /// A delivery was put somewhere else, as asked on Received (`put_away`).
    PutAway(TransferId, Box<put_away::Outcome>),
    /// …one that was under way when Ithmo went down: its note, and what came of it.
    MoveFinished(PathBuf, crate::transfer::put_away::Finished),
    /// What's left of a send was looked at: something to ask the person?
    Looked(crate::proto::TransferId, resume::Look, Option<crate::events::Asks>),
    ClipRead(clip::Reader, clip::Found),
    /// A private copy, read because a key was pressed for it.
    SendPrivate(crate::clip::Contents, clip::Answer<crate::clip::ClipSent>),
    ClipWritten {
        from: String,
        from_id: DeviceId,
        contents: crate::clip::Contents,
        auto: bool,
        private: bool,
        written: Result<u64, String>,
    },
    /// Copy on this delivery put its picture there beside its file: at that change, by its fingerprint.
    PictureBeside(TransferId, u64, crate::clip::Print),
    /// Copy on a delivery is about to put these files there.
    PuttingFiles(crate::clip::Print),
    ClipCopied(Option<u64>, before::There),
    /// …a delivery, from Received: which one, and where its things were.
    DeliveryCopied(TransferId, Vec<PathBuf>, Option<u64>),
    /// The receiver's folder and first saved state (Mission 08 §1.3).
    SetUp {
        tid: crate::proto::TransferId,
        state: Box<crate::transfer::journal::InState>,
        made: Result<(), String>,
        saved: Option<String>,
    },
    ShelfAdd {
        name: String,
        text: String,
        private: bool,
        reply: oneshot::Sender<Result<(), String>>,
    },
    Accepted(Result<Link, HandshakeError>, SocketAddr),
    Dialed {
        addr: SocketAddr,
        purpose: Purpose,
        result: Result<Link, DialFailure>,
    },
    /// The interfaces, and when the look at them began.
    Ifaces(Instant, Vec<Iface>),
    /// The computer is about to sleep, or woke.
    Power(portal_sys::sleep::Power, system::Told),
    /// The router was asked: is it there?
    Router(bool),
    /// This couldn't be saved, and why.
    NotSaved(&'static str, String),
}

struct Node {
    cfg: Config,
    identity: Identity,
    store: Store,
    port: u16,
    hello: Arc<RwLock<Hello>>,
    events: mpsc::UnboundedSender<Event>,
    link_tx: mpsc::Sender<LinkEvent>,
    link_rx: Option<mpsc::Receiver<LinkEvent>>,
    internal_tx: mpsc::Sender<Internal>,
    internal_rx: Option<mpsc::Receiver<Internal>>,
    sight_rx: Option<mpsc::Receiver<Sighting>>,
    peers: BTreeMap<DeviceId, Peer>,
    links: HashMap<LinkId, Link>,
    discovery: Option<Discovery>,
    ifaces: Arc<Vec<Iface>>,
    /// Which network this computer is on (Mission 11 §2.4).
    networks: Networks,
    /// What the system tells by itself: a change of network, sleep (§2.2, §2.8).
    system: system::System,
    /// When the router was last asked whether it's there (`outage`).
    router_asked: Option<Instant>,
    /// The addresses known at the two ends of each link (`trust`).
    ends: HashMap<LinkId, trust::Ends>,
    search_started: Instant,
    /// Set while shutting down: why transfers stop now (else the network).
    stopping: Option<crate::transfer::journal::Stopped>,
    /// What goes next to busy devices (Mission 05 §1.5).
    next: next::Queue,
    /// The Shelf (Mission 05 §3.2).
    shelf: shelf::ShelfState,
    next_id: u64,
    last_ifaces: Instant,
    dirty: bool,
    accept_task: Option<tokio::task::JoinHandle<()>>,
    pairing: Option<pair::PairSession>,
    limiter: crate::pairing::Limiter,
    /// Wrong pairing codes from anyone (locks pairing past the cap)
    fail_cap: crate::pairing::FailCap,
    /// The last wrong pairing code: who typed it ("Desk PC (192.168.1.31)") and when
    last_wrong: Option<(String, u64)>,
    /// Read once at start (for a report, and told to paired computers)
    os_version: String,
    reach: reach::Reaches,
    /// Tries under way to each paired device, by address.
    tries: flights::Tries,
    /// How the links to each paired device have been doing (`links`).
    lanes: HashMap<DeviceId, links::Lane>,
    /// Offers turned down here lately (`xfer`).
    declined: std::collections::VecDeque<TransferId>,
    /// …and those that wait for the transfer before them to be over.
    held: Vec<xfer::HeldOffer>,
    /// Deliveries that were finished here without the sender (`say_owed`).
    owed: Vec<(DeviceId, TransferId)>,
    /// What to send to find computers that are away, and when.
    effort: effort::Effort,
    sent: Sent,
    /// What the technical log has said about dials (rate-limited).
    attempt_log: attempts::AttemptLog,
    hourly: attempts::Hourly,
    /// Dial attempts started to each paired device (tests read it).
    dial_counts: HashMap<DeviceId, u64>,
    /// When a better path to it was last tried, and how often since something changed.
    upgrade_tried: HashMap<DeviceId, (Instant, u32)>,
    /// Every transfer on screen: any number across devices, at most one
    /// active per device. Finished ones stay until dismissed.
    transfers: Vec<xfer::Transfer>,
    /// Deliveries that left the screen while they were being put somewhere else.
    leaving: HashMap<TransferId, put_away::PutAway>,
    /// Where the last deliveries are whose place on the list a newer one has taken, newest first: the pop-up
    /// can still speak of them.
    lately: VecDeque<(TransferId, Vec<PathBuf>)>,
    /// Transfers that nobody on the other computer knew any more, and since when they stood still:
    /// what there is of them is kept for a day (`resume::not_known_there`).
    kept_back: Vec<(TransferId, u64)>,
    /// Saved state of transfers, so a paused one survives a restart.
    journal: crate::transfer::journal::Journal,
    /// How everything else is saved: beside the core, which never waits.
    saves: crate::desk::Saves,
    /// What's typed for the Shelf and not kept yet
    drafts: Arc<Drafts>,
    /// Delivered transfers (Mission 07 §4.4.2)
    history: crate::history::History,
    /// Test fault: (cut after this many bytes, already cut).
    cut: Option<(u64, Arc<std::sync::atomic::AtomicBool>)>,
    /// Files that are only in the cloud, being fetched (Mission 12 §36).
    cloud: crate::transfer::cloud::Cloud,
    clip: clip::ClipState,
    facts: DoctorFacts,
    doctor: Vec<crate::doctor::Check>,
    last_doctor: Option<Instant>,
    /// When each link was adopted (idle unpaired links are closed).
    link_born: HashMap<LinkId, Instant>,
    /// Messages that arrived on a link before it was adopted, in order. A
    /// link's messages and the link itself reach the loop on different
    /// channels, and `select!` may take the messages first: they wait here
    /// and are handled once it's adopted (or dropped after a while).
    early: HashMap<LinkId, (Instant, Vec<Msg>)>,
    /// …and that a link has closed can be quicker than the link itself, too: it
    /// closes once it's taken in. (It would never close: nobody says it twice.)
    over_early: HashMap<LinkId, (Instant, String)>,
    /// Keys of paired devices disconnected here: turned away before the hellos.
    turned_away: Arc<RwLock<HashSet<Fingerprint>>>,
    /// About to sleep, asleep, or closing: nobody is let in.
    shut: door::Shut,
    /// How long this computer had slept in all when it was last looked at (`clock`).
    slept: Duration,
    /// Both clocks at the last tick (`netwatch::stood_still`).
    last_tick: (SystemTime, Instant),
}

/// What the node has noticed, for the connection doctor.
#[derive(Default)]
struct DoctorFacts {
    local_dial_ok: Option<Instant>,
    host_unreachable: Option<Instant>,
    known_silent: bool,
    write_denied: bool,
    /// A paired device that told us it's disconnected from us.
    remote_disconnected: Option<String>,
    /// Another copy of the app on this computer was last seen then.
    twin: Option<Instant>,
    windows: Option<crate::doctor::WindowsFacts>,
    #[cfg_attr(not(windows), allow(dead_code, reason = "Windows probes only"))]
    windows_probed: Option<Instant>,
}

impl Node {
    async fn new(cfg: Config, events: mpsc::UnboundedSender<Event>, drafts: Arc<Drafts>) -> crate::Result<Self> {
        let identity = Identity::load_or_create(&cfg.data_dir)?;
        let mut store = Store::open(&cfg.data_dir)?;
        // A test build always gets the next test builds (Mission 10 §8: the switch is hidden
        // while every release is a beta, so an install that had it off is turned on too);
        // a stable build starts with it off and keeps what was chosen
        if cfg.app_version.contains("-beta") && !store.settings().test_builds {
            store.update_settings(|s| s.test_builds = true)?;
        }
        if let Some(name) = &cfg.device_name {
            store.update_settings(|s| s.device_name = name.clone())?;
        }
        if let Some(dir) = &cfg.receive_dir {
            store.update_settings(|s| s.receive_dir = dir.clone())?;
        }
        let (listeners, port) = match cfg.fault_listen_after {
            Some(_) if cfg.port != 0 => (None, cfg.port),
            _ => {
                let l = listen::bind(cfg.port, cfg.loopback_only).await?;
                let port = l.port;
                (Some(l), port)
            }
        };
        let server_tls = crate::tls::server_config(&identity)?;
        let settings = store.settings().clone();
        let hello = Arc::new(RwLock::new(Hello {
            proto: cfg.fault_proto.unwrap_or(PROTOCOL_VERSION),
            id: identity.device_id.clone(),
            name: settings.device_name.clone(),
            os: Os::current(),
            role: Role::Both,
            app: cfg.app_version.clone(),
            port: cfg.fault_told_port.unwrap_or(port),
            can: if cfg.fault_cannot_move {
                Vec::new()
            } else {
                use crate::proto::{CAN_CLOUD, CAN_GROW, CAN_MOVE, CAN_TAKE_OFF};
                let new = [CAN_CLOUD, CAN_TAKE_OFF].into_iter().filter(|_| !cfg.fault_cannot_take_off);
                [CAN_MOVE, CAN_GROW].into_iter().chain(new).map(str::to_owned).collect()
            },
            now: None, // (said by the handshake)
        }));
        let (link_tx, link_rx) = mpsc::channel(256);
        let (internal_tx, internal_rx) = mpsc::channel(256);
        let (sight_tx, sight_rx) = mpsc::channel(256);

        let ifaces = Arc::new(if cfg.loopback_only { Vec::new() } else { iface::snapshot() });
        let now = Instant::now();
        let networks = match &cfg.fault_place {
            Some(place) => Networks::at(place.lock().unwrap_or_else(|e| e.into_inner()).clone(), now),
            None if cfg.loopback_only => Networks::at(Place::On(vec![(0, NetId::loopback())]), now),
            None => {
                let mut networks = Networks::new(now);
                networks.look(&ifaces, now);
                networks
            }
        };
        let discovery = if cfg.mdns || cfg.broadcast {
            let dcfg = DiscoveryConfig {
                id: identity.device_id.clone(),
                name: settings.device_name.clone(),
                os: Os::current(),
                proto: cfg.fault_proto.unwrap_or(PROTOCOL_VERSION),
                app: cfg.app_version.clone(),
                kind: Some(FormFactor::resolve(settings.device_kind, cfg.form_factor, Os::current()).kind),
                port,
                udp_port: cfg.udp_port,
                mdns: cfg.mdns,
                broadcast: cfg.broadcast,
                extra_targets: cfg.extra_targets.clone(),
                loopback: cfg.loopback_only,
            };
            Some(discovery::start(dcfg, sight_tx).await?)
        } else {
            None
        };

        // From here on nothing the core does waits for the drive (`desk`)
        let journal = crate::transfer::journal::Journal::new(&cfg.data_dir, cfg.fault_slow_saves);
        let saves = {
            let internal = internal_tx.clone();
            let failed = move |what, why: String| {
                tracing::warn!("couldn't save {what}: {why}");
                let _ = internal.try_send(Internal::NotSaved(what, why));
            };
            crate::desk::Saves::later(failed, cfg.fault_slow_saves)
        };
        clip::tidy_texts(&cfg.data_dir);
        let mut history = crate::history::History::open(&cfg.data_dir);
        history.save_with(saves.clone());
        store.save_with(saves.clone());
        let cloud = crate::transfer::cloud::Cloud::new(cfg.fault_cloud.clone());
        let cut = cfg.fault_cut_at.map(|at| (at, Arc::default()));
        let turned_away: Arc<RwLock<HashSet<Fingerprint>>> = Default::default();
        let shut = door::Shut::default();
        let accept_task = {
            let (hello, link_tx, internal_tx) = (hello.clone(), link_tx.clone(), internal_tx.clone());
            let door =
                door::Door { turned_away: turned_away.clone(), shut: shut.clone(), knocking: Default::default() };
            let (late, loopback) = (cfg.fault_listen_after, cfg.loopback_only);
            tokio::spawn(async move {
                let listeners = match listeners {
                    Some(l) => l,
                    None => {
                        tokio::time::sleep(late.unwrap_or_default()).await;
                        match listen::bind(port, loopback).await {
                            Ok(l) => l,
                            Err(e) => return tracing::error!("listening late on {port}: {e}"),
                        }
                    }
                };
                accept_loop(listeners, server_tls, hello, link_tx, internal_tx, door).await
            })
        };

        let cfg_grace = cfg.reach_grace;
        let clip = clip::ClipState::new(&cfg);
        let pair_asks = cfg.pair_asks;
        let mut node = Self {
            cfg,
            identity,
            store,
            port,
            hello,
            events,
            link_tx,
            link_rx: Some(link_rx),
            internal_tx,
            internal_rx: Some(internal_rx),
            sight_rx: Some(sight_rx),
            peers: BTreeMap::new(),
            links: HashMap::new(),
            discovery,
            ifaces,
            networks,
            system: Default::default(),
            router_asked: None,
            ends: HashMap::new(),
            search_started: Instant::now(),
            stopping: None,
            next: next::Queue::default(),
            shelf: shelf::ShelfState::default(),
            next_id: 0,
            last_ifaces: Instant::now(),
            dirty: true,
            accept_task: Some(accept_task),
            pairing: None,
            limiter: crate::pairing::Limiter::new(pair_asks),
            fail_cap: Default::default(),
            last_wrong: None,
            os_version: portal_sys::host::os_version(),
            reach: reach::Reaches::new(cfg_grace),
            effort: effort::Effort::new(Instant::now()),
            sent: Sent::default(),
            tries: Default::default(),
            lanes: HashMap::new(),
            declined: Default::default(),
            held: Vec::new(),
            owed: Vec::new(),
            attempt_log: Default::default(),
            hourly: Default::default(),
            dial_counts: HashMap::new(),
            upgrade_tried: HashMap::new(),
            transfers: Vec::new(),
            leaving: HashMap::new(),
            lately: VecDeque::new(),
            kept_back: Vec::new(),
            journal,
            saves,
            drafts,
            history,
            cut,
            cloud,
            clip,
            facts: DoctorFacts::default(),
            doctor: Vec::new(),
            last_doctor: None,
            link_born: HashMap::new(),
            early: HashMap::new(),
            over_early: HashMap::new(),
            turned_away,
            shut,
            slept: portal_sys::clock::asleep_so_far(),
            last_tick: (SystemTime::now(), Instant::now()),
        };
        let now = Instant::now();
        let known = node.store.peers().iter().filter(|t| t.trusted && !t.disconnected);
        for (id, went) in known.map(|t| (t.id.clone(), t.went)).collect::<Vec<_>>() {
            node.reach.start(&id, now);
            if let Some(why) = went {
                node.went_before(&id, why);
            }
        }
        node.load_paused();
        node.restore_clip_switch();
        node.load_next();
        node.load_shelf();
        node.clean_staging();
        node.finish_moves();
        node.sync_turned_away();
        node.say(
            "start",
            format!("{APP_NAME} started as {}", node.store.settings().device_name),
            Some(format!("port {port}, protocol {}, version {}", node.proto(), node.cfg.app_version)),
            Some(Tone::Dim),
        );
        Ok(node)
    }

    async fn run(mut self, mut cmd_rx: mpsc::Receiver<Cmd>) {
        let mut link_rx = self.link_rx.take().expect("link receiver");
        let mut internal_rx = self.internal_rx.take().expect("internal receiver");
        let mut sight_rx = self.sight_rx.take().expect("sighting receiver");
        let mut tick = tokio::time::interval(TICK);
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        let mut progress_tick = tokio::time::interval(Duration::from_millis(100));
        progress_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut link_tick = tokio::time::interval(LINK_TICK);
        link_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        let mut clip_tick = tokio::time::interval(clip::WATCH_EVERY);
        clip_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        self.listen_to_clipboard();
        let copied = self.clip.told.heard.clone();
        if !self.cfg.loopback_only {
            self.listen_to_system();
        }
        loop {
            tokio::select! {
                cmd = cmd_rx.recv() => match cmd {
                    Some(Cmd::Shutdown(why, limit, done)) => {
                        let by = Instant::now() + limit;
                        self.stopping = Some(why);
                        self.save_next(Some(why));
                        let links: Vec<Link> = self.links.values().cloned().collect();
                        let accept = self.stop();
                        self.wait_for_pause(&mut internal_rx, by).await;
                        let (closed, saved) = tokio::join!(sockets_closed(accept, links, by), self.save_all(by));
                        let saved = saved.unwrap_or(false);
                        if !saved {
                            self.tech("stop", "the drive was busy: not everything was saved before it closed");
                        }
                        let _ = done.send(closed && saved);
                        return;
                    }
                    Some(cmd) => self.on_cmd(cmd),
                    None => {
                        self.stop();
                        let _ = self.save_all(Instant::now() + QUIT_WITHIN).await;
                        return;
                    }
                },
                Some(ev) = link_rx.recv() => self.on_link_event(ev),
                Some(i) = internal_rx.recv() => self.on_internal(i),
                Some(s) = sight_rx.recv() => self.on_sighting(s),
                _ = tick.tick() => self.on_tick(),
                // Only while files move: an idle app shouldn't wake ten times a second.
                _ = progress_tick.tick(), if self.transfer_running() => self.emit_progress(),
                // Only while something is under way with someone.
                _ = link_tick.tick(), if self.links_need_watching() => {
                    self.watch_network(); // first: a sleep changes what's due
                    self.look_at_links();
                    self.reach_out();
                    self.look_at_shown();
                }
                // Windows says when something was copied.
                _ = copied.now.notified(), if self.clip_watching() => {
                    if let Some(wait) = self.clip_told() {
                        clip_tick.reset_after(wait);
                    }
                }
                _ = clip_tick.tick(), if self.clip_watching() || self.clip_noticing() => {
                    if self.clip_watching() { self.clip_watch() } else { self.clip_notice() }
                    clip_tick.reset_after(self.clip_next_look());
                }
            }
            if self.clip_look_now() {
                clip_tick.reset_immediately();
            }
            if self.dirty {
                self.gather_ended();
                self.dirty = false;
                self.mark_busy_links();
                let snapshot = self.snapshot();
                let _ = self.events.send(Event::Snapshot(Box::new(snapshot)));
            }
        }
    }

    /// Quitting mid-transfer: the links are closed, so the transfer pauses;
    /// wait (briefly) until it says where it got to.
    async fn wait_for_pause(&mut self, internal_rx: &mut mpsc::Receiver<Internal>, by: Instant) {
        let deadline = tokio::time::Instant::from_std(by - Duration::from_millis(500));
        while self.transfer_running() {
            match tokio::time::timeout_at(deadline, internal_rx.recv()).await {
                Ok(Some(i)) => self.on_internal(i),
                _ => break,
            }
        }
    }

    /// Quitting: what's still to be written is (true: all of it), and after
    /// that nothing more.
    fn save_all(&self, by: Instant) -> tokio::task::JoinHandle<bool> {
        let (journal, saves) = (self.journal.clone(), self.saves.clone());
        tokio::task::spawn_blocking(move || {
            let left = || by.saturating_duration_since(Instant::now());
            let all = [journal.settle(left()), saves.settle(left())] == [true, true];
            journal.close(left());
            saves.close(left());
            all
        })
    }

    /// Closes every link and stops listening. Returns the listening task,
    /// asked to end: it ends (and its socket closes) when a worker next gets
    /// to it, which can be after this returns.
    fn stop(&mut self) -> Option<tokio::task::JoinHandle<()>> {
        self.closing_during_outages();
        if !self.cfg.fault_no_goodbye {
            self.shut.set(Some(ByeWhy::Closed));
        }
        self.tries.network_changed(); // (nor does anybody hear from this one now)
        // The other side needn't look for this one: it was closed, not lost
        for link in self.links.values() {
            if self.cfg.fault_no_goodbye {
                link.cut();
            } else {
                link.close_saying(Some(ByeWhy::Closed));
            }
        }
        let accept = self.accept_task.take();
        if let Some(t) = &accept {
            t.abort();
        }
        self.discovery = None;
        accept
    }

    // ---- logging & snapshot ------------------------------------------------

    /// A line of the story Details tells (and of the technical log): plain
    /// words first, the technical part in `detail`. Tone: see [`Tone`].
    fn say(&self, tag: &str, text: impl Into<String>, detail: Option<String>, tone: Option<Tone>) {
        let line = LogLine { at_ms: now_ms(), tag: tag.into(), text: text.into(), detail, tone };
        match &line.detail {
            Some(d) => tracing::info!(target: "portal", "{} {} ({d})", line.tag, line.text),
            None => tracing::info!(target: "portal", "{} {}", line.tag, line.text),
        }
        let _ = self.events.send(Event::Log(line));
    }

    /// Only in the technical log (Copy technical log, the log file): what
    /// would be noise in the story.
    fn tech(&self, tag: &str, text: impl std::fmt::Display) {
        tracing::info!(target: "portal", "{tag} {text}");
    }

    /// What this computer shows as (Mission 09 §2.3): the person's pick, what
    /// the app found, or a guess
    pub(super) fn form(&self) -> FormFactor {
        FormFactor::resolve(self.store.settings().device_kind, self.cfg.form_factor, Os::current())
    }

    fn snapshot(&self) -> Snapshot {
        let s = self.store.settings();
        let form = self.form();
        Snapshot {
            me: Me {
                id: self.identity.device_id.clone(),
                name: s.device_name.clone(),
                os: Os::current(),
                port: self.port,
                proto: self.proto(),
                receive_dir: s.receive_dir.display().to_string(),
                skip_junk: s.skip_junk,
                auto_update: s.auto_update,
                test_builds: s.test_builds,
                clipboard_sync: self.store.peers().iter().any(|p| self.clip_sync_with(&p.id)),
                clipboard_paused: self.clip_pause_view(),
                send_to: self.send_to(),
                appearance: s.appearance,
                folder_per_device: s.folder_per_device,
                receive_mode: s.receive_mode.unwrap_or_default(),
                receive_chosen: put_away::is_chosen(s),
                many: s.many,
                keep_dates: s.keep_dates,
                bring_forward: s.bring_forward,
                show_popups: s.show_popups,
                say_not_shared: s.say_not_shared,
                edge_light: s.edge_light,
                receive_note: s.receive_note.clone(),
                pairing_locked: self.pairing_locked(),
                pairing_locked_by: self
                    .pairing_locked()
                    .then(|| self.last_wrong.as_ref().map(|w| w.0.clone()))
                    .flatten(),
                pairing_locked_at_ms: self.pairing_locked().then(|| self.last_wrong.as_ref().map(|w| w.1)).flatten(),
                app_version: self.cfg.app_version.clone(),
                first_run: s.first_run,
                kind: form.kind,
                kind_choice: s.device_kind,
                kind_reason: form.reason,
                os_version: self.os_version.clone(),
                clipboard_shortcut: s.clipboard_shortcut.clone(),
                addresses: self.addresses(),
            },
            peers: self.peer_views(),
            pairing: self.pairing.as_ref().map(|p| p.view(self.cfg.pair_timeout)),
            transfers: self.transfers.iter().map(|t| t.view()).collect(),
            doctor: self.doctor.clone(),
            search_ms: self.search_started.elapsed().as_millis() as u64,
            clips: self.clip_views(),
            next: self.next_views(),
            shelf: self.shelf_views(),
            history: self.history.entries().iter().take(RECENT).map(|e| self.history_view(e)).collect(),
            history_count: self.history.entries().len(),
        }
    }

    /// This computer's Wi-Fi and Ethernet IPv4 addresses: what to type into
    /// Type its address on the other computer.
    fn addresses(&self) -> Vec<AddressView> {
        lan_addresses(&self.ifaces)
            .into_iter()
            .map(|(label, ip)| AddressView { label: label.into(), address: ip.to_string() })
            .collect()
    }

    fn peer_views(&self) -> Vec<PeerView> {
        let mut views: Vec<PeerView> = self.peers.values().map(|p| self.peer_view(p)).collect();
        // Trusted peers the network hasn't shown us yet still appear (offline).
        for t in self.store.peers() {
            if !self.peers.contains_key(&t.id) {
                views.push(PeerView {
                    id: t.id.clone(),
                    name: t.name.clone(),
                    os: t.os,
                    paired: t.trusted,
                    online: false,
                    arriving: false,
                    link: None,
                    addr: t.addrs.first().cloned(),
                    via: None,
                    incoming: t.incoming,
                    accepts: None,
                    one_folder: false,
                    incompatible: None,
                    outdated: None,
                    their_app: None,
                    kind: t.kind,
                    revoked: !t.trusted,
                    disconnected: t.trusted && t.disconnected,
                    reach: self.reach_view(&t.id),
                    clip: self.clip_peer_view(&t.id),
                    shelf: self.shelf_peer_view(&t.id),
                    yours: t.trusted.then_some(t.yours).flatten(),
                });
            }
        }
        views
    }

    fn peer_view(&self, p: &Peer) -> PeerView {
        let trusted = self.store.peer(&p.id);
        let link = self.link_for(&p.id);
        let (addr, via, kind) = match &link {
            Some(l) => {
                let info = l.info();
                let remote = info.remote;
                let path_via = p.paths.iter().find(|x| x.addr.ip() == remote.ip()).map(|x| x.via);
                (Some(remote), path_via, Some(self.link_kind(&remote, Some(info.local.ip()), None).shown()))
            }
            None => match self.best_path(p) {
                Some(path) => {
                    (Some(path.addr), Some(path.via), Some(self.link_kind(&path.addr, None, path.if_index).shown()))
                }
                None => (None, None, None),
            },
        };
        PeerView {
            id: p.id.clone(),
            name: trusted.map(|t| t.name.clone()).unwrap_or_else(|| p.name.clone()),
            os: p.os,
            paired: trusted.is_some_and(|t| t.trusted),
            online: self.online(&p.id),
            arriving: self.arriving(&p.id),
            link: kind,
            addr: addr.map(|a| a.to_string()),
            via,
            incoming: trusted.map(|t| t.incoming).unwrap_or_default(),
            accepts: p.accepts,
            one_folder: p.one_folder,
            incompatible: p.incompatible,
            outdated: p.incompatible.map(|theirs| match self.behind(p.their_app.as_deref(), theirs) {
                Behind::Me => Outdated::ThisComputer,
                Behind::Them => Outdated::Peer,
                Behind::Neither => Outdated::Neither,
            }),
            their_app: p.their_app.clone(),
            kind: p.kind.or(trusted.and_then(|t| t.kind)),
            revoked: trusted.is_some_and(|t| !t.trusted),
            disconnected: trusted.is_some_and(|t| t.trusted && t.disconnected),
            reach: self.reach_view(&p.id),
            clip: self.clip_peer_view(&p.id),
            shelf: self.shelf_peer_view(&p.id),
            yours: trusted.filter(|t| t.trusted).and_then(|t| t.yours),
        }
    }

    /// A paired device we should be connected to (not disconnected here).
    fn wants_link(&self, id: &DeviceId) -> bool {
        self.store.peer(id).is_some_and(|t| t.trusted && !t.disconnected)
    }

    /// How connecting to a paired, unconnected device is going.
    fn reach_view(&self, id: &DeviceId) -> Option<crate::events::ReachView> {
        if !self.wants_link(id) || self.online(id) {
            return None;
        }
        let mut view = self.reach.view(id, self.effort.next_try(id))?;
        view.why = self.why_away(id);
        if matches!(view.why, WhyAway::OtherNetwork | WhyAway::Offline) {
            // (it has been looked for there; without a network nothing is tried at all)
            view.state = ReachState::Unreachable;
        }
        Some(view)
    }

    fn link_kind(&self, remote: &SocketAddr, local_ip: Option<IpAddr>, if_hint: Option<u32>) -> LinkKind {
        paths::classify(&self.ifaces, remote, local_ip, if_hint)
    }

    /// Links with anything under way (paused included, Mission 07) are watched
    /// more closely than the rest (Mission 08 §1.8); not the whole night for
    /// one that waits for a person (`Transfer::watched`).
    fn mark_busy_links(&mut self) {
        for t in &mut self.transfers {
            t.stands();
        }
        for link in self.links.values() {
            let peer = &link.info().hello.id;
            link.set_busy(self.transfers.iter().any(|t| &t.peer == peer && t.watched()));
        }
    }

    /// Unpaired connections exist only to pair; close them when idle.
    fn close_idle_untrusted(&mut self) {
        let pairing_link = self.pairing.as_ref().and_then(|p| p.link);
        let stale: Vec<Link> = self
            .links
            .values()
            .filter(|l| {
                Some(l.id()) != pairing_link
                    && !self.link_trusted(l)
                    && self.link_born.get(&l.id()).is_some_and(|t| t.elapsed() > UNTRUSTED_IDLE)
            })
            .cloned()
            .collect();
        for l in stale {
            l.close();
        }
    }

    /// Recomputes the doctor's checklist (and refreshes Windows probes now and then).
    fn refresh_doctor(&mut self) {
        self.last_doctor = Some(Instant::now());
        let recent = |t: Option<Instant>| t.is_some_and(|t| t.elapsed() < Duration::from_secs(120));
        #[cfg(windows)]
        if self.facts.windows_probed.is_none_or(|t| t.elapsed() > Duration::from_secs(15)) {
            self.facts.windows_probed = Some(Instant::now());
            let tx = self.internal_tx.clone();
            tokio::task::spawn_blocking(move || {
                let _ = tx.blocking_send(Internal::WindowsFacts(windows_facts()));
            });
        }
        let mut connected_names: Vec<String> = self
            .peers
            .values()
            .filter(|p| self.trusts(&p.id) && self.link_for(&p.id).is_some())
            .map(|p| self.store.peer(&p.id).map(|t| t.name.clone()).unwrap_or_else(|| p.name.clone()))
            .collect();
        connected_names.sort();
        let paired_online = !connected_names.is_empty();
        let known_addrs = self
            .store
            .peers()
            .iter()
            .filter(|p| p.trusted && !p.disconnected)
            .flat_map(|p| p.addrs.iter().filter_map(|a| a.parse().ok()))
            .collect();
        let facts = crate::doctor::Facts {
            os: Os::current(),
            ifaces: self.ifaces.to_vec(),
            searching: self.search_started.elapsed(),
            peers_seen: self.peers.len(),
            paired_online,
            connected_names,
            known_addrs,
            known_addrs_silent: self.facts.known_silent,
            host_unreachable: recent(self.facts.host_unreachable),
            // Once a local dial has worked, the permission was on: an asleep
            // computer's "no route to host" later isn't blamed on it (Review 04)
            local_dial_ok: self.facts.local_dial_ok.is_some(),
            windows: self.facts.windows.clone(),
            receive_dir: self.store.settings().receive_dir.clone(),
            write_denied: self.facts.write_denied,
            remote_disconnected: self.facts.remote_disconnected.clone(),
            twin: recent(self.facts.twin),
        };
        let checks = crate::doctor::diagnose(&facts);
        if checks != self.doctor {
            self.doctor = checks;
            self.dirty = true;
        }
    }

    /// A live link's kind and rank, as seen from this side.
    fn link_rank(&self, link: &Link) -> (LinkKind, u8) {
        let info = link.info();
        paths::rank(self.link_kind(&info.remote, Some(info.local.ip()), None), &info.remote)
    }

    /// Fastest-looking path first: cable (IPv6 link-local first) > Ethernet > Wi-Fi > other.
    fn path_rank(&self, path: &PathEntry) -> (LinkKind, u8, std::cmp::Reverse<Instant>) {
        let (kind, order) = paths::rank(self.link_kind(&path.addr, None, path.if_index), &path.addr);
        (kind, order, std::cmp::Reverse(path.seen))
    }

    fn best_path<'a>(&self, p: &'a Peer) -> Option<&'a PathEntry> {
        let here = p.paths.iter().filter(|path| path.seen >= self.networks.since());
        here.min_by_key(|path| self.path_rank(path))
    }

    /// The live link to a peer, if any.
    /// The live link to a peer. For a paired peer, only a link whose TLS
    /// certificate matches the pinned key counts (a device id alone proves
    /// nothing: anyone can claim one).
    fn link_for(&self, id: &DeviceId) -> Option<Link> {
        let pinned = self.store.peer(id).filter(|t| t.trusted).map(|t| t.fingerprint);
        let usable = |l: &Link| {
            !l.is_closed() && &l.info().hello.id == id && pinned.is_none_or(|fp| l.info().peer_fp.ct_eq(&fp))
        };
        let preferred = self.peers.get(id)?.link.and_then(|l| self.links.get(&l)).filter(|l| usable(l));
        let spoke_last = || self.links.values().filter(|l| usable(l)).min_by_key(|l| l.quiet_for());
        preferred.or_else(spoke_last).cloned()
    }

    fn trusts(&self, id: &DeviceId) -> bool {
        self.store.peer(id).is_some_and(|p| p.trusted)
    }

    /// Trust belongs to a key, not to a claimed id: this link's certificate
    /// must be the one pinned for the id it claims.
    fn link_trusted(&self, link: &Link) -> bool {
        let info = link.info();
        self.store.peer(&info.hello.id).filter(|t| t.trusted).is_some_and(|t| info.peer_fp.ct_eq(&t.fingerprint))
    }

    /// The protocol this computer speaks (PROTOCOL_VERSION; tests can change it).
    fn proto(&self) -> u32 {
        self.cfg.fault_proto.unwrap_or(PROTOCOL_VERSION)
    }

    /// Which of this computer and one on `theirs` (with app version `app`) is behind.
    fn behind(&self, app: Option<&str>, theirs: u32) -> Behind {
        behind(&self.cfg.app_version, self.proto(), app, theirs)
    }

    /// A device answered with another protocol version: the UI says which
    /// computer to update. Only known devices are marked (anyone can claim an id).
    fn mark_incompatible(&mut self, id: &DeviceId, theirs: u32, app: Option<String>) {
        if self.link_for(id).is_some() {
            return;
        }
        if !self.peers.contains_key(id) {
            let Some(t) = self.store.peer(id) else { return };
            self.peers.insert(id.clone(), Peer::new(id.clone(), t.name.clone(), t.os));
        }
        if let Some(p) = self.peers.get_mut(id)
            && (p.incompatible != Some(theirs) || (app.is_some() && p.their_app != app))
        {
            p.incompatible = Some(theirs);
            if app.is_some() {
                p.their_app = app;
            }
            self.dirty = true;
            // Both sides' versions, for "isn't compatible" above all (§9.2)
            let line = format!(
                "this computer {} protocol {}, {} {} protocol {theirs}",
                self.cfg.app_version,
                self.cfg.fault_proto.unwrap_or(PROTOCOL_VERSION),
                p.name,
                p.their_app.as_deref().unwrap_or("(no version)"),
            );
            self.tech("versions", line);
        }
    }

    /// After pairing (or on finding a mismatched link), cut every link that
    /// claims `id` but doesn't carry its pinned key.
    fn close_impostors(&mut self, id: &DeviceId) {
        let Some(pinned) = self.store.peer(id).filter(|t| t.trusted).map(|t| t.fingerprint) else { return };
        let impostors: Vec<Link> = self
            .links
            .values()
            .filter(|l| &l.info().hello.id == id && !l.info().peer_fp.ct_eq(&pinned))
            .cloned()
            .collect();
        for l in impostors {
            l.try_send(Msg::Error { code: ErrorCode::NotPaired, msg: "key does not match pairing".into() });
            l.close();
            self.say(
                "refuse",
                format!("Closed a connection that claimed to be {} but had another key", l.info().hello.name),
                Some(l.info().remote.to_string()),
                Some(Tone::Warn),
            );
        }
        if let Some(real) = self.link_for(id).map(|l| l.id())
            && let Some(peer) = self.peers.get_mut(id)
        {
            peer.link = Some(real);
        }
    }

    // ---- inputs ------------------------------------------------------------

    fn on_cmd(&mut self, cmd: Cmd) {
        // Somebody pressed something for these: they don't wait to be shown as there, and
        // this computer isn't awake only for a moment (Mission 12 §21)
        let meant: &[DeviceId] = match &cmd {
            Cmd::Send(id, ..) | Cmd::TryNow(id) | Cmd::Pair(id, _) | Cmd::SetConnected(id, _) => {
                std::slice::from_ref(id)
            }
            Cmd::SendMany(ids, ..) => ids,
            Cmd::SendClipboard(Some(ids), _) | Cmd::SendText(Some(ids), ..) => ids,
            Cmd::Settings(patch) => patch.send_to.as_deref().unwrap_or_default(),
            _ => &[],
        };
        let pressed = !meant.is_empty() || matches!(cmd, Cmd::Showing(true) | Cmd::Looking(true) | Cmd::RetryDiscovery);
        for id in meant {
            self.show_now(id);
        }
        if pressed && self.half_awake() {
            self.woke(Instant::now(), true);
        }
        match cmd {
            Cmd::Snapshot(reply) => {
                let _ = reply.send(self.snapshot());
            }
            Cmd::Who(reply) => drop(reply.send(self.who())),
            Cmd::Connect(input, reply) => match parse_target(&input, &self.ifaces) {
                Err(msg) => {
                    let _ = reply.send(Err(msg));
                }
                Ok(addr) => {
                    self.say("connect", format!("Connecting to {addr}"), Some("typed by hand".into()), None);
                    self.spawn_dial(vec![addr], Purpose::Manual(reply));
                }
            },
            Cmd::Pair(peer, reply) => {
                let _ = reply.send(self.cmd_pair(peer));
            }
            Cmd::Pairing(action, reply) => {
                let _ = reply.send(self.cmd_pairing(action));
            }
            Cmd::RemovePeer(id) => self.cmd_remove_peer(&id),
            Cmd::RenamePeer(id, name) => self.cmd_rename_peer(&id, &name),
            Cmd::SetIncoming(id, value) => self.cmd_set_incoming(&id, value),
            Cmd::SetConnected(id, value) => self.cmd_set_connected(&id, value),
            Cmd::Settings(patch) => self.cmd_settings(patch),
            Cmd::Send(peer, paths, reply) => {
                let _ = reply.send(self.cmd_send(peer, paths));
            }
            Cmd::SendMany(peers, paths, reply) => {
                let _ = reply.send(self.cmd_send_many(peers, paths));
            }
            Cmd::Accept(tid, always) => self.cmd_accept(tid, always),
            Cmd::Decline(tid) => self.cmd_decline(tid),
            Cmd::Cancel(tid) => self.cmd_cancel(tid),
            Cmd::Dismiss(tid) => self.cmd_dismiss(tid),
            Cmd::SendClipboard(to, reply) => self.cmd_send_clipboard(to, reply),
            Cmd::SendPrivate(count, reply) => self.cmd_send_private(count, reply),
            Cmd::ClipToShelf(count, reply) => self.cmd_clip_to_shelf(count, reply),
            Cmd::CanGoOnShelf(reply) => self.cmd_can_go_on_shelf(reply),
            Cmd::SendText(to, text, private, reply) => {
                let _ = reply.send(self.cmd_send_text(to, text, private));
            }
            Cmd::SetClipSync(id, on) => self.set_clip_sync(&id, on, crate::util::now_ms()),
            Cmd::ClipSyncOffAll => self.clip_sync_off_all(),
            Cmd::ClipNotNow(id) => self.clip_not_now(&id),
            Cmd::CopyReceived(tid, reply) => self.cmd_copy_received(tid, reply),
            Cmd::WhereItIs(tid, reply) => {
                let _ = reply.send(self.copies(tid).into_iter().next());
            }
            Cmd::PutAway(tid, place, reply) => {
                let _ = reply.send(self.cmd_put_away(tid, place));
            }
            Cmd::PauseClipSync(wait) => self.pause_clip_sync(wait),
            Cmd::ResumeClipSync => self.resume_clip_sync(),
            Cmd::SetClipTo(id, to) => {
                if let Ok(true) = self.store.set_clip_to(&id, to) {
                    self.dirty = true;
                }
            }
            Cmd::SendAgain(tid, reply) => {
                let _ = reply.send(self.cmd_send_again(tid));
            }
            Cmd::CopyClip(id, reply) => self.cmd_copy_clip(id, reply),
            Cmd::ClipRead(id, reply) => self.cmd_clip_read(id, reply),
            Cmd::CopyText(text, private, reply) => {
                self.copy_own(crate::clip::Contents { text: Some(text), ..Default::default() }, private, reply)
            }
            Cmd::ClearClips => self.cmd_clear_clips(),
            Cmd::RemoveClip(id) => self.cmd_remove_clip(id),
            Cmd::NetworkChanged => {
                self.on_network_change("The network changed", Some("reported by the app".into()), false)
            }
            Cmd::Showing(on) => {
                self.effort.show(on, Instant::now());
                self.reach_out();
            }
            Cmd::Looking(on) => {
                self.effort.look(on, Instant::now());
                self.reach_out();
            }
            Cmd::TryNow(id) => self.try_now(&id),
            Cmd::RetryDiscovery => {
                let now = Instant::now();
                if !self.effort.again(now, self.strangers()) {
                    return;
                }
                self.search_started = now;
                // Look at the firewall again too (after "Fix it", say).
                #[cfg(windows)]
                {
                    self.facts.windows_probed = None;
                }
                self.reach.start_all(now);
                self.say("search", "Looking again", None, Some(Tone::Dim));
                self.reach_out();
                self.dirty = true;
            }
            Cmd::Shutdown(..) => unreachable!("handled in run"),
            Cmd::Continue(tid, heard) => self.answer_asks(tid, Some(heard)),
            Cmd::SendTheRest(tid, heard) => {
                let _ = heard.send(self.send_the_rest(tid));
            }
            Cmd::ReceiveInto(dir, tid) => self.cmd_receive_into(dir, tid),
            Cmd::TakeOff(tid, ids, heard) => {
                let _ = heard.send(self.cmd_take_off(tid, ids));
            }
            Cmd::History(reply) => {
                let _ = reply.send(self.history.entries().iter().map(|e| self.history_view(e)).collect());
            }
            Cmd::HistorySendAgain(id, reply) => {
                let _ = reply.send(self.history_send_again(id));
            }
            Cmd::HistoryRemove(ids) => {
                // Ids the window had; one that isn't there any more changes nothing
                if let Err(e) = self.history.remove(ids.as_deref()) {
                    self.say("history", "Couldn’t change the history", Some(e.to_string()), Some(Tone::Warn));
                }
                self.dirty = true;
            }
            Cmd::ClearHistory => {
                if let Err(e) = self.history.clear() {
                    self.say("history", "Couldn’t clear the history", Some(e.to_string()), Some(Tone::Warn));
                }
                self.dirty = true;
            }
            Cmd::Pause(tid) => self.pause_here(tid),
            Cmd::Resume(tid) => self.resume_here(tid),
            Cmd::UnqueueNext(id) => self.cmd_unqueue_next(id),
            Cmd::ShelfAdd(name, text, private, reply) if private => {
                let _ = reply.send(self.shelf_add(name, text, private));
            }
            // Pasted while the clipboard holds a private copy of the same
            // text: kept locked (Mission 08 §1.9). The check asks the
            // clipboard, so not on this task; and it reads only a marked
            // one: a large picture there would keep the note waiting.
            Cmd::ShelfAdd(name, text, _, reply) => {
                let (tx, private_copy) = (self.internal_tx.clone(), self.private_copy());
                tokio::task::spawn_blocking(move || {
                    let private = private_copy(&text);
                    let _ = tx.blocking_send(Internal::ShelfAdd { name, text, private, reply });
                });
            }
            Cmd::IsPrivateCopy(text, reply) => {
                let private_copy = self.private_copy();
                tokio::task::spawn_blocking(move || reply.send(private_copy(&text)));
            }
            Cmd::ShelfEdit(id, name, text, private, seen, reply) => {
                let _ = reply.send(self.shelf_edit(&id, name, text, private, seen));
            }
            Cmd::ShelfRemove(ids) => self.shelf_remove(ids),
            Cmd::ShelfUndo(reply) => {
                let _ = reply.send(self.shelf_undo());
            }
            Cmd::ShelfCopy(id, reply) => self.shelf_copy(&id, reply),
            Cmd::ShelfReveal(id, reply) => {
                let _ = reply.send(self.shelf_text(&id).map(|(t, _)| t));
            }
            // Shelf sharing is the same answer as "your computer" now
            Cmd::SetShelfShare(id, on) | Cmd::SetYours(id, on) => self.set_yours(&id, on),
            Cmd::ShelfPutReceived(id, reply) => {
                let _ = reply.send(self.shelf_put_received(id));
            }
            Cmd::SaveClipImage(id, name, reply) => {
                let _ = reply.send(self.save_clip_image(id, &name));
            }
            Cmd::TextFile(name, text, reply) => {
                let _ = reply.send(self.text_file(&name, &text));
            }
            Cmd::FaultQuietClipboard(since) => self.clip_was_quiet(since),
            Cmd::FaultDropLinks => {
                for link in self.links.values() {
                    link.close();
                }
            }
            Cmd::Power(what, reply) => {
                let told = Box::new(move || {
                    let _ = reply.send(());
                });
                self.on_power(what, told);
            }
            Cmd::FaultBusy(d) => std::thread::sleep(d),
            Cmd::LinkStats(reply) => {
                let mut stats = LinkStats {
                    dials: self.dial_counts.iter().map(|(k, v)| (k.clone(), *v)).collect(),
                    outages: self.outages(),
                    since: self.in_use_since(),
                    sent: self.sent,
                    awake: self.transfers.iter().any(|t| t.awake.is_some()),
                    ..Default::default()
                };
                for link in self.links.values().filter(|l| !l.is_closed()) {
                    *stats.links.entry(link.info().hello.id.clone()).or_default() += 1;
                }
                let _ = reply.send(stats);
            }
        }
    }

    fn on_sighting(&mut self, s: Sighting) {
        if self.cfg.fault_blind {
            return;
        }
        if s.id == self.identity.device_id {
            // Discovery only passes our own id on when it's another copy of
            // the app on this computer (the old app still running).
            let first = self.facts.twin.is_none_or(|t| t.elapsed() > Duration::from_secs(60));
            self.facts.twin = Some(Instant::now());
            if first {
                let what = format!("port {}, protocol {}", s.addr.port(), s.proto);
                self.say(
                    "twin",
                    format!("Another copy of {APP_NAME} is open on this computer"),
                    Some(what),
                    Some(Tone::Warn),
                );
                self.refresh_doctor();
            }
            return;
        }
        let new = !self.peers.contains_key(&s.id);
        // (made-up computers, on a network somebody plays with)
        if new && self.peers.len() >= MOST_PEERS && self.store.peer(&s.id).is_none() {
            return;
        }
        let mine = self.proto();
        let peer = self.peers.entry(s.id.clone()).or_insert_with(|| Peer::new(s.id.clone(), s.name.clone(), s.os));
        peer.name = s.name.clone();
        peer.os = s.os;
        if s.kind.is_some() {
            peer.kind = s.kind;
        }
        // A live link proves the versions match; a stale sighting doesn't undo that.
        if peer.link.is_none() {
            peer.incompatible = (s.proto != 0 && s.proto != mine).then_some(s.proto);
            if s.app.is_some() {
                peer.their_app = s.app.clone();
            }
        }
        let known_path = peer.paths.iter().any(|p| p.addr == s.addr);
        peer.saw(s.addr, s.via, s.if_index);
        peer.uport = s.uport.or(peer.uport);
        self.on_sign(&s.id, s.addr, s.via != Via::Mdns);
        if new || !known_path {
            let via = match s.via {
                Via::Mdns => "mDNS",
                Via::Broadcast => "broadcast",
                Via::Known => "known address",
                Via::Manual => "typed address",
                Via::Inbound => "incoming",
            };
            let detail = format!("{} via {via}", s.addr);
            if new {
                self.say("found", format!("Found {} on this network", s.name), Some(detail), None);
            } else if self.hourly.worth(&format!("found {:?} {}", s.id, s.addr), self.clocks().0) {
                self.tech("found", format!("{} also at {detail}", s.name));
            }
            self.dirty = true;
        }
    }

    fn on_internal(&mut self, i: Internal) {
        match i {
            Internal::WindowsFacts(w) => {
                self.facts.windows = Some(w);
                self.refresh_doctor();
            }
            Internal::Planned(tid, result, saved) => self.on_planned(tid, result, saved),
            Internal::Sent(tid, outcome) => self.on_sent(tid, outcome),
            Internal::Covered(tid, cover) => self.on_covered(tid, cover),
            Internal::Listed(peer, things, plan, coming) => self.on_listed(peer, things, plan, coming),
            Internal::Ask(tid, ask) => self.on_ask(tid, ask),
            Internal::JoinedSaved(ids, failed) => self.on_joined_saved(ids, failed),
            Internal::MayGrow(tid, offer, reply) => self.on_may_grow(tid, offer, reply),
            Internal::Received(tid, outcome, carried) => self.on_received(tid, outcome, carried),
            Internal::Restored(tid, restored) => self.on_restored(tid, *restored),
            Internal::PutAway(tid, outcome) => self.on_put_away(tid, *outcome),
            Internal::MoveFinished(note, done) => self.on_move_finished(note, done),
            Internal::Looked(tid, look, asks) => self.on_looked(tid, look, asks),
            Internal::ClipRead(who, found) => self.on_clip_read(who, found),
            Internal::SendPrivate(contents, reply) => {
                let _ = reply.send(self.send_private(&contents));
            }
            Internal::ClipWritten { from, from_id, contents, auto, private, written } => {
                self.on_clip_written(from, from_id, contents, auto, private, written)
            }
            Internal::PuttingFiles(print) => self.putting_files(print),
            Internal::ClipCopied(count, there) => self.on_clip_copied(count, there),
            Internal::PictureBeside(tid, count, picture) => {
                let from = xfer::find(&self.transfers, tid).map(|t| t.peer_name.clone());
                self.on_picture_beside(count, picture, from);
            }
            Internal::DeliveryCopied(tid, copied, count) => {
                self.on_clip_copied(count, before::There::Copy(before::Parts::of_files(&copied)));
                self.clip.delivery = count.map(|c| (tid, copied, c));
                self.copy_follows(tid); // (moved while it was being copied)
            }
            Internal::SetUp { tid, state, made, saved } => self.on_set_up(tid, *state, made, saved),
            Internal::ShelfAdd { name, text, private, reply } => {
                let _ = reply.send(self.shelf_add(name, text, private));
            }
            Internal::Accepted(Ok(link), _) => {
                let _ = self.adopt(link, Via::Inbound, None);
            }
            Internal::Accepted(Err(HandshakeError::TurnedAway), from) => {
                tracing::debug!("turned away {from}: disconnected here");
            }
            Internal::Accepted(Err(HandshakeError::Incompatible { theirs, app, name, id }), from) => {
                let advice = update_advice(&name, self.behind(Some(&app), theirs));
                // (it knocks every few minutes for as long as it's there)
                if self.hourly.worth(&format!("refuse {id:?} {theirs} {app}"), self.clocks().0) {
                    let detail = format!("from {from}, protocol {theirs}, version {app}");
                    self.say("refuse", advice, Some(detail), Some(Tone::Warn));
                }
                self.mark_incompatible(&id, theirs, Some(app));
            }
            Internal::Accepted(Err(e), from) => {
                // (a computer that looks for another one at this address tries for as long as that's away)
                if self.hourly.worth(&format!("incoming {} {e}", from.ip()), self.clocks().0) {
                    self.tech("refuse", format!("incoming from {from}: {e}"));
                }
            }
            Internal::ClipCut(going) => self.on_clip_cut(*going),
            Internal::Dialed { addr, purpose, result } => self.on_dialed(addr, purpose, result),
            Internal::Ifaces(began, list) => self.on_look(began, list),
            Internal::Power(what, told) => self.on_power(what, told),
            Internal::Router(there) => self.on_router(there),
            Internal::NotSaved(what, why) => {
                self.say("error", format!("Couldn’t save {what}"), Some(why), Some(Tone::Err));
            }
        }
    }

    fn on_dialed(&mut self, addr: SocketAddr, purpose: Purpose, result: Result<Link, DialFailure>) {
        // Facts for the doctor: can we reach local addresses at all?
        if is_local(&addr.ip()) {
            match &result {
                Ok(_) => self.facts.local_dial_ok = Some(Instant::now()),
                Err(DialFailure::NoAnswer(
                    std::io::ErrorKind::HostUnreachable | std::io::ErrorKind::NetworkUnreachable,
                    ..,
                )) => self.facts.host_unreachable = Some(Instant::now()),
                Err(_) => {}
            }
        }
        match (purpose, result) {
            (Purpose::Pair(id), Ok(link)) => {
                let adopted = self.adopt(link.clone(), Via::Manual, Some(addr)).ok();
                self.pair_link_ready(&id, adopted.map(|_| link));
            }
            (Purpose::Pair(id), Err(failure)) => {
                self.say(
                    "pair",
                    format!("Couldn’t reach {} to pair", addr.ip()),
                    Some(format!("{addr}: {failure:?}")),
                    Some(Tone::Warn),
                );
                self.pair_link_ready(&id, None);
                if local_network_blocked(Os::current(), &addr, &failure)
                    && let Some(s) = self.pairing.as_mut().filter(|s| s.peer == id)
                {
                    s.failed = Some(format!(
                        "macOS is blocking {APP_NAME} from your network, so this Mac can’t reach {0}. Turn {APP_NAME} on in System Settings → Privacy & Security → Local Network, or start pairing from {0} instead.",
                        s.peer_name
                    ));
                }
            }
            (Purpose::Reconnect(id, number), Ok(link)) => {
                // Answered after its round was over (another link was faster,
                // or the network changed): only good for something without one
                if link.info().hello.id != id || (!self.tries.has(number) && self.link_for(&id).is_some()) {
                    link.close();
                    self.try_failed(number, "not needed any more", reach_failure(&addr, &DialFailure::timed_out()));
                    return;
                }
                self.tries.made(&id);
                self.facts.known_silent = false;
                let _ = self.adopt(link, Via::Known, Some(addr));
            }
            (Purpose::Reconnect(id, number), Err(failure)) => {
                tracing::debug!("try at {addr} for {id:?} failed: {failure:?}");
                self.try_failed(number, &why_failed(&failure), reach_failure(&addr, &failure));
                if let DialFailure::Incompatible { theirs, app, id: theirs_id, .. } = &failure
                    && theirs_id == &id
                {
                    self.mark_incompatible(&id, *theirs, Some(app.clone()));
                }
                if let DialFailure::Refused(ErrorCode::Disconnected) = failure {
                    let name = self.store.peer(&id).map(|p| p.name.clone()).unwrap_or_default();
                    self.on_remote_disconnected(&id, &name);
                }
            }
            (Purpose::Manual(reply), Ok(link)) => {
                let outcome = self.adopt(link, Via::Manual, Some(addr)).map(|id| {
                    let peer = self.peers.get(&id).expect("adopted peer exists");
                    self.peer_view(peer)
                });
                let _ = reply.send(outcome);
            }
            (Purpose::Manual(reply), Err(failure)) => {
                if let DialFailure::Incompatible { theirs, app, id, .. } = &failure {
                    self.mark_incompatible(id, *theirs, Some(app.clone()));
                }
                let text = match &failure {
                    _ if local_network_blocked(Os::current(), &addr, &failure) => format!(
                        "macOS is blocking {APP_NAME} from your network. Turn {APP_NAME} on in System Settings → Privacy & Security → Local Network, or press Type its address on the other computer to reach this Mac instead."
                    ),
                    DialFailure::NoAnswer(..) => format!(
                        "Nothing answered at {}. Check the address, and that {APP_NAME} is open on the other computer.",
                        addr.ip()
                    ),
                    DialFailure::Incompatible { theirs, app, name, .. } => {
                        update_advice(name, self.behind(Some(app), *theirs))
                    }
                    DialFailure::Refused(code) => format!("{} refused the connection ({code:?}).", addr.ip()),
                    DialFailure::NotPortal(_) => format!("Something answered at {}, but it isn’t {APP_NAME}.", addr),
                };
                // Both sides' versions when they can't talk (Mission 09 §9.2)
                let detail = match &failure {
                    DialFailure::Incompatible { theirs, app, .. } => format!(
                        "protocol {theirs}, version {app}; this computer protocol {}, version {}",
                        self.proto(),
                        self.cfg.app_version
                    ),
                    other => format!("{other:?}"),
                };
                self.say("connect", format!("Couldn’t connect to {addr}"), Some(detail), Some(Tone::Warn));
                let _ = reply.send(Err(text));
            }
        }
    }

    fn on_link_event(&mut self, ev: LinkEvent) {
        match ev {
            LinkEvent::Msg(id, msg) if !self.links.contains_key(&id) => {
                let (_, msgs) = self.early.entry(id).or_insert_with(|| (Instant::now(), Vec::new()));
                if msgs.len() < EARLY_MAX {
                    msgs.push(msg);
                }
            }
            LinkEvent::Msg(id, msg) => self.on_msg(id, msg),
            LinkEvent::Closed(id, reason) => {
                let Some(link) = self.links.remove(&id) else {
                    self.over_early.insert(id, (Instant::now(), reason));
                    return;
                };
                self.link_born.remove(&id);
                self.ends.remove(&id);
                self.forget_clip_link(id);
                let peer_id = link.info().hello.id.clone();
                let goodbye = self.link_trusted(&link) && self.note_closed(&peer_id, &link);
                let was_used = self.peers.get(&peer_id).is_some_and(|p| p.link == Some(id));
                if was_used && !goodbye {
                    self.note_outage(&peer_id);
                }
                let other = self.link_for(&peer_id);
                let replacement = other.as_ref().map(|l| l.id());
                if was_used {
                    if let Some(peer) = self.peers.get_mut(&peer_id) {
                        peer.link = replacement;
                    }
                    self.dirty = true;
                    // The spare takes over at once (Mission 11 §2.5)
                    if let Some(other) = &other
                        && self.link_trusted(other)
                    {
                        if other.info().can_move {
                            self.use_link(&peer_id, other, "the other one broke", false);
                        } else {
                            self.taken_up(&peer_id, other); // (it waited beside one that carried something)
                        }
                    }
                }
                // A paired device that's gone: connecting to it starts over
                // (the UI says "Connecting…", not "isn't reachable", at first).
                if replacement.is_none() && self.link_for(&peer_id).is_none() && self.wants_link(&peer_id) {
                    let unseen = self.went_unseen(&peer_id);
                    if !unseen {
                        self.reach.start(&peer_id, Instant::now());
                    }
                    self.effort.lost(&peer_id, Instant::now());
                    // Asleep, or closed there: no "Connecting…" for something
                    // that has just said it's going
                    if goodbye {
                        self.reach.gone(&peer_id);
                        // (a shut Mac that's awake for a moment: not over and over)
                        if unseen && self.said_goodbye(&peer_id) == Some(ByeWhy::Asleep) {
                            self.effort.hold(&peer_id, Instant::now(), effort::ASLEEP);
                        }
                    }
                    self.reach_out();
                }
                // A duplicate (both dialled at once) or a replaced path: the
                // other link carries on, so it's only in the technical log (§1.8).
                if replacement.is_some() {
                    self.tech("link", format!("A second connection to {} closed ({reason})", link.info().hello.name));
                } else {
                    self.say(
                        "link",
                        format!("The connection to {} closed", link.info().hello.name),
                        Some(reason.to_string()),
                        Some(Tone::Dim),
                    );
                }
            }
        }
    }

    fn on_msg(&mut self, link_id: LinkId, msg: Msg) {
        let Some(link) = self.links.get(&link_id).cloned() else { return };
        let peer_id = link.info().hello.id.clone();
        let name = link.info().hello.name.clone();
        match msg {
            Msg::Addrs { addrs, uport } => self.on_addrs(&peer_id, &link, addrs, uport),
            Msg::Status { role, name, accepts, kind, system, one_folder } => {
                if self.trusts(&peer_id) && !self.link_trusted(&link) {
                    return; // not the paired device's key: ignore its claims
                }
                // A Mission 01 build says Send when it won't take files
                let accepts = accepts.or((role == Role::Send).then_some(Incoming::Never));
                if let Some(p) = self.peers.get_mut(&peer_id) {
                    p.accepts = accepts;
                    p.one_folder = one_folder == Some(true);
                    p.name = name.clone();
                    if kind.is_some() {
                        p.kind = kind;
                    }
                    if system.is_some() {
                        p.system = system.clone();
                    }
                }
                // (its hello came before the two were paired, the first time)
                self.remember_versions(&link, Some(link.info().hello.app.clone()), system);
                // Kept, so a paired computer that's asleep keeps its icon
                if self.link_trusted(&link)
                    && let Some(k) = kind
                    && self.store.peer(&peer_id).is_some_and(|t| t.kind != Some(k))
                {
                    let _ = self.store.update_peer(&peer_id, |t| t.kind = Some(k));
                }
                if self.link_trusted(&link) && self.store.peer(&peer_id).is_some_and(|t| !t.renamed && t.name != name) {
                    let _ = self.store.update_peer(&peer_id, |t| t.name = name);
                }
                self.dirty = true;
                self.after_peer_accepts(&peer_id, accepts);
            }
            Msg::Welcome { paired } if self.link_trusted(&link) => self.on_welcome(&peer_id, &name, paired),
            Msg::Welcome { .. } => {}
            Msg::PairAsk
            | Msg::PairReady
            | Msg::PairKey { .. }
            | Msg::PairCheck { .. }
            | Msg::PairWrong { .. }
            | Msg::PairDone
            | Msg::PairStop { .. } => self.on_pair_msg(&link, msg),
            Msg::Error { code: ErrorCode::RateLimited, .. } => self.on_pair_msg(&link, msg),
            Msg::Error { code: ErrorCode::Disconnected, .. } if self.link_trusted(&link) => {
                let name = self.store.peer(&peer_id).map(|p| p.name.clone()).unwrap_or(name);
                self.on_remote_disconnected(&peer_id, &name);
            }
            Msg::Error { code, msg } => {
                self.say(
                    "error",
                    format!("{name} reported a problem"),
                    Some(format!("{code:?}: {msg}")),
                    Some(Tone::Dim),
                );
            }
            Msg::Superseded => {}
            Msg::LinkHeard { about, ms, spare, better } if self.link_trusted(&link) => {
                self.on_link_heard(&link, about, Duration::from_millis(ms), spare, better)
            }
            Msg::LinkUse { quiet } if self.link_trusted(&link) => self.on_link_use(&link, quiet),
            Msg::LinkQuiet { ms } if self.link_trusted(&link) => self.on_link_quiet(&link, ms),
            // (from one that hasn't heard yet that it isn't trusted any more)
            Msg::LinkHeard { .. } | Msg::LinkUse { .. } | Msg::LinkQuiet { .. } => {}
            other if !self.link_trusted(&link) => {
                if let Msg::Offer(o) = &other {
                    link.try_send(Msg::Decline { tid: o.tid, reason: crate::proto::DeclineReason::NotPaired });
                }
                // Brief §8: never accept anything else from an unpaired device.
                tracing::debug!("refusing {other:?} from unpaired {name}");
                link.try_send(Msg::Error { code: ErrorCode::NotPaired, msg: "pair first".into() });
            }
            Msg::Offer(offer) => self.on_offer(&link, offer),
            msg @ Msg::Clip { .. } => self.on_clip_part(&link, msg),
            msg @ (Msg::ResumeAsk { .. } | Msg::ResumeFrom { .. }) => self.on_resume_msg(&link, msg),
            Msg::Hold { tid, on } => self.on_hold(&link, tid, on),
            Msg::Pause { tid, on, rev } => self.on_pause(&link, tid, on, rev),
            Msg::QueueHead { at, after } => self.on_queue_head(link.info().hello.id.clone(), at, after),
            Msg::ShelfShare { on, .. } => self.on_shelf_share(&link, on),
            Msg::Shelf { items } => self.on_shelf(&link, items),
            Msg::Kept { tid, bytes } => self.on_kept(&link, tid, bytes),
            Msg::More { tid, items, files, bytes } => {
                self.on_more(&link, tid, join::More { items, amount: Amount { bytes, files } })
            }
            Msg::Added { tid, things, more } => self.on_added(&link, tid, things, more),
            Msg::TakeOff { tid, ids } => self.on_take_off(&link, tid, ids),
            Msg::FromCloud { tid, on, place, files, of, bytes, total, added, .. } => {
                let (slow, rest) = (false, 0); // (the computer that sends says that, and asks its own person)
                let now = crate::transfer::cloud::Coming { place, files, of, bytes, total, added, slow, rest };
                self.on_from_cloud(&link, tid, on, now)
            }
            msg @ (Msg::Cancel { tid, .. } | Msg::Complete { tid, .. })
                if xfer::find(&self.transfers, tid)
                    .is_some_and(|t| t.phase == crate::events::TransferPhase::Paused) =>
            {
                self.on_paused_msg(&link, msg)
            }
            msg @ (Msg::Accept { .. } | Msg::Decline { .. } | Msg::Cancel { .. }) => self.on_transfer_msg(&link, msg),
            other => {
                tracing::debug!("unhandled message from {name}: {other:?}");
            }
        }
    }

    fn on_tick(&mut self) {
        // Early messages for a link that was never adopted
        self.early.retain(|_, (since, _)| since.elapsed() < EARLY_KEEP);
        self.over_early.retain(|_, (since, _)| since.elapsed() < EARLY_KEEP);
        // A slot that came free: what's next goes (Mission 05 §1.5).
        self.tell_next_all();
        self.start_next();
        if !self.cfg.loopback_only && self.last_ifaces.elapsed() >= IFACE_EVERY {
            self.last_ifaces = Instant::now();
            self.look_at_ifaces();
        }
        self.watch_network();
        // What the window says ("isn't reachable"), Details says too, once
        for (id, why) in self.reach.newly_unreachable() {
            let Some(name) = self.store.peer(&id).filter(|p| p.trusted).map(|p| p.name.clone()) else { continue };
            // (once it's long gone, every wake would say it again)
            let now = self.clocks().0;
            if self.attempt_log.long_gone(&id, now) && !self.hourly.worth(&format!("away {id:?}"), now) {
                continue;
            }
            self.say("link", format!("{name} isn’t reachable; trying again by itself"), why, Some(Tone::Warn));
        }
        self.look_at_links();
        self.show_who_stays();
        self.send_away_while_half_awake();
        self.reach_out();
        self.upgrade_links();
        self.pairing_tick();
        self.close_idle_untrusted();
        self.resume_tick();
        self.nothing_followed();
        self.note_places();
        self.look_at_shown();
        self.look_at_why_away();
        self.let_sleep();
        self.mark_busy_links();
        self.let_go_of_dropped();
        self.ask_router();
        self.clip_tick();
        if self.last_doctor.is_none_or(|t| t.elapsed() >= Duration::from_secs(2)) {
            self.refresh_doctor();
        }
        // Forget stale paths, and nearby (untrusted) devices nobody has seen lately.
        let before: usize = self.peers.values().map(|p| p.paths.len()).sum();
        for p in self.peers.values_mut() {
            p.paths.retain(|path| path.seen.elapsed() < PATH_TTL);
        }
        let store = &self.store;
        self.peers.retain(|id, p| p.link.is_some() || !p.paths.is_empty() || store.peer(id).is_some());
        let after: usize = self.peers.values().map(|p| p.paths.len()).sum();
        if before != after {
            self.dirty = true;
        }
    }

    // ---- links -------------------------------------------------------------

    /// Tries the addresses in order, each one a moment after the last
    /// (without waiting for it to fail), and reports the first that answers,
    /// or the last failure. Extra connections that also made it are closed.
    /// For a person connecting or pairing: nothing is pinned yet. (A paired
    /// device's tries are `start_tries`.)
    fn spawn_dial(&self, candidates: Vec<SocketAddr>, purpose: Purpose) {
        let client = match crate::tls::client_config(&self.identity, None) {
            Ok(c) => c,
            Err(e) => {
                tracing::error!("client TLS config: {e}");
                return;
            }
        };
        let hello = self.hello.read().unwrap_or_else(|e| e.into_inner()).clone();
        let first = candidates.first().copied();
        let targets: Vec<_> = candidates.into_iter().map(|a| (a, local_bind_for(&self.ifaces, &a))).collect();
        let link_tx = self.link_tx.clone();
        let internal = self.internal_tx.clone();
        let no_answer = self.cfg.fault_no_answer.clone();
        tokio::spawn(async move {
            let attempt = |(addr, local): (SocketAddr, Option<dial::LocalBind>)| {
                let (client, hello, link_tx) = (client.clone(), hello.clone(), link_tx.clone());
                let silent = no_answer.as_ref().is_some_and(|n| (n.0)(&addr));
                async move {
                    if silent {
                        tokio::time::sleep(DIAL_TIMEOUT).await;
                        return (addr, Err(DialFailure::timed_out()));
                    }
                    (addr, dial_one(addr, local, client, hello, link_tx, &AtomicBool::new(false)).await)
                }
            };
            let mut queue = targets.into_iter();
            let mut running = tokio::task::JoinSet::new();
            let mut failures: Vec<(SocketAddr, DialFailure)> = Vec::new();
            loop {
                if running.is_empty() {
                    match queue.next() {
                        Some(t) => {
                            running.spawn(attempt(t));
                        }
                        None => break,
                    }
                }
                tokio::select! {
                    done = running.join_next() => match done {
                        Some(Ok((addr, Ok(link)))) => {
                            running.abort_all();
                            while let Some(extra) = running.join_next().await {
                                if let Ok((_, Ok(extra))) = extra {
                                    extra.close();
                                }
                            }
                            let _ = internal.send(Internal::Dialed { addr, purpose, result: Ok(link) }).await;
                            return;
                        }
                        Some(Ok((addr, Err(e)))) => failures.push((addr, e)),
                        Some(Err(_)) | None => {}
                    },
                    _ = tokio::time::sleep(DIAL_STAGGER), if queue.len() > 0 => {
                        if let Some(t) = queue.next() {
                            running.spawn(attempt(t));
                        }
                    }
                }
            }
            // Always say how it went: a dial whose tasks all died would
            // otherwise leave the device marked as being dialled.
            let (addr, e) = failures.pop().unwrap_or_else(|| {
                let addr = first.unwrap_or_else(|| SocketAddr::from(([0, 0, 0, 0], 0)));
                (addr, DialFailure::NoAnswer(std::io::ErrorKind::Other, None, Got::Nowhere))
            });
            let _ = internal.send(Internal::Dialed { addr, purpose, result: Err(e) }).await;
        });
    }

    /// Takes ownership of a fresh link. Returns the peer's id, or a sentence
    /// explaining why the link was refused.
    /// Takes a new link in, then handles what it said before it was taken in.
    fn adopt(&mut self, link: Link, via: Via, dialed: Option<SocketAddr>) -> Result<DeviceId, String> {
        let id = link.id();
        let adopted = self.adopt_link(link, via, dialed);
        if let Some((_, msgs)) = self.early.remove(&id)
            && self.links.contains_key(&id)
        {
            for msg in msgs {
                self.on_msg(id, msg);
            }
        }
        if let Some((_, reason)) = self.over_early.remove(&id)
            && let Some(name) = self.links.get(&id).map(|l| l.info().hello.name.clone())
        {
            self.on_link_event(LinkEvent::Closed(id, reason));
            return Err(format!("{name} closed the connection at once. Try again."));
        }
        adopted
    }

    fn adopt_link(&mut self, link: Link, via: Via, dialed: Option<SocketAddr>) -> Result<DeviceId, String> {
        let info = link.info().clone();
        let hello = &info.hello;
        if self.asleep() {
            link.close_saying(Some(ByeWhy::Asleep));
            return Err("This computer is going to sleep.".into());
        }
        if hello.id == self.identity.device_id {
            link.close();
            return Err("That’s this device’s own address. Type the other computer’s address.".into());
        }
        if let Some(trusted) = self.store.peer(&hello.id).filter(|t| t.trusted)
            && !info.peer_fp.ct_eq(&trusted.fingerprint)
        {
            link.try_send(Msg::Error { code: ErrorCode::KeyChanged, msg: "key does not match pairing".into() });
            link.close();
            self.say(
                "refuse",
                format!("{}’s security key changed since pairing, so it can’t connect. Remove it in Settings and pair again", hello.name),
                Some(format!("security key changed, from {}", info.remote)),
                Some(Tone::Err),
            );
            return Err(format!("{}’s security key has changed. Remove it in Settings and pair again.", hello.name));
        }
        // Disconnected here: stay paired, but no link (a dial or an incoming
        // connection that was already under way when Disconnect was pressed).
        if let Some(t) = self.store.peer(&hello.id).filter(|t| t.trusted && t.disconnected) {
            link.try_send(Msg::Error { code: ErrorCode::Disconnected, msg: "disconnected on the other side".into() });
            link.close();
            return Err(format!("You disconnected from {}. Press Connect first.", t.name));
        }
        // Unpaired devices may only pair: cap how many connections they hold.
        if !self.trusts(&hello.id) {
            let untrusted: Vec<&Link> =
                self.links.values().filter(|l| !l.is_closed() && !self.link_trusted(l)).collect();
            let same_addr = untrusted.iter().filter(|l| l.info().remote.ip() == info.remote.ip()).count();
            if same_addr >= MAX_UNTRUSTED_PER_ADDR || untrusted.len() >= MAX_UNTRUSTED {
                link.try_send(Msg::Error { code: ErrorCode::RateLimited, msg: "too many connections".into() });
                link.close();
                tracing::debug!("refused an unpaired connection from {}: too many", info.remote);
                return Err("Too many connections from that address. Try again in a moment.".into());
            }
        }
        let addr = dialed.unwrap_or_else(|| with_port(info.remote, hello.port));
        let if_index = match addr {
            SocketAddr::V6(v6) if v6.scope_id() != 0 => Some(v6.scope_id()),
            _ => None,
        };
        let is_leader = self.leads(&hello.id);
        let peer = self
            .peers
            .entry(hello.id.clone())
            .or_insert_with(|| Peer::new(hello.id.clone(), hello.name.clone(), hello.os));
        peer.name = hello.name.clone();
        peer.os = hello.os;
        peer.incompatible = None;
        peer.their_app = Some(hello.app.clone()).filter(|a| !a.is_empty());
        peer.saw(addr, via, if_index);
        // Duplicates are only links with the same key; a different key claiming
        // the same id is never allowed to replace (or be replaced by) another.
        let old = peer
            .link
            .and_then(|id| self.links.get(&id))
            .filter(|l| !l.is_closed() && l.info().peer_fp.ct_eq(&info.peer_fp))
            .cloned();
        let previous_kind = old.as_ref().map(|l| self.link_rank(l).0);
        let name = hello.name.clone();
        let id = hello.id.clone();
        let trusted = self.link_trusted(&link);
        self.remember_versions(&link, Some(hello.app.clone()), None);
        // Two links to one computer, and both sides can have two: which one
        // stays is settled between them (Mission 11 §2.5, `links`).
        if old.is_some() && trusted && info.can_move {
            link.try_send(Msg::Welcome { paired: true });
            self.link_born.insert(link.id(), Instant::now());
            self.links.insert(link.id(), link.clone());
            self.runs_over(&link, addr);
            self.tell_addrs(&link);
            self.attempt_log.forget(&id);
            self.on_second_link(&id, &link);
            return Ok(id);
        }
        if let Some(peer) = self.peers.get_mut(&id) {
            // Until it says more (`status`)
            peer.accepts = (hello.role == Role::Send).then_some(Incoming::Never);
        }
        let mut keep_new = true;
        if let Some(old) = old {
            // With an older version (both dialled, or an upgrade): the smaller
            // device id decides, keeping the better path (ties keep the
            // newest). First: is the old one alive? A silent link must never
            // turn away the one that works, whatever it carries.
            let busy = self.transfers.iter().any(|t| t.active() && t.link == Some(old.id()));
            let silent = old.quiet_for() >= old.alive_within();
            if is_leader {
                keep_new = silent || (!busy && paths::keep_new_link(self.link_rank(&old), self.link_rank(&link)));
                let loser = if keep_new { &old } else { &link };
                loser.try_send(Msg::Superseded);
                loser.close();
            } else {
                // The other side decides, and closes one of the two; but it may be another program
                // with the same key (Mission 12 §35): what runs on the old one stays there till then
                let runs = |t: &xfer::Transfer| t.phase == crate::events::TransferPhase::Running;
                let carried = self.transfers.iter().any(|t| runs(t) && t.link == Some(old.id()));
                keep_new = silent || !carried;
            }
        }
        let peer = self.peers.get_mut(&id).expect("peer inserted above");
        if keep_new {
            peer.link = Some(link.id());
        }
        link.try_send(Msg::Welcome { paired: trusted });
        self.link_born.insert(link.id(), Instant::now());
        self.links.insert(link.id(), link.clone());
        if trusted {
            if self.facts.remote_disconnected.as_deref() == self.store.peer(&id).map(|p| p.name.as_str()) {
                self.facts.remote_disconnected = None;
                self.refresh_doctor();
            }
            self.attempt_log.forget(&id);
            self.effort.connected(&id, Instant::now());
            self.runs_over(&link, addr);
            self.tell_addrs(&link);
            if self.store.peer(&id).is_some_and(|t| !t.renamed && t.name != name) {
                let _ = self.store.update_peer(&id, |t| t.name = name.clone());
            }
            if keep_new || is_leader {
                self.say_in_use(&id);
                self.taken_up(&id, &link);
            }
        }
        let kind = self.link_kind(&info.remote, Some(info.local.ip()), if_index);
        let over = match kind {
            LinkKind::Cable => "a direct cable",
            LinkKind::Ethernet => "Ethernet",
            LinkKind::Wifi => "Wi-Fi",
            LinkKind::Other => "the network",
        };
        // "Connected" only for a paired device: anyone else is just reachable
        let text = if trusted {
            format!("Connected to {name} over {over}")
        } else {
            format!("{name} can be reached over {over}; not paired")
        };
        let clock = info.clock.map(|ms| format!(", {}", crate::proto::clock_words(ms))).unwrap_or_default();
        let how = if info.dialer { "dialled" } else { "incoming" };
        self.say("link", text, Some(format!("{}, {how}{clock}", info.remote)), None);
        if keep_new && kind == LinkKind::Cable && previous_kind.is_some_and(|k| k != LinkKind::Cable) {
            self.say("link", format!("Switched to the direct cable to {name}"), None, None);
        }
        self.dirty = true;
        Ok(id)
    }
}

/// Of two computers that can't talk to each other, the one behind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Behind {
    Me,
    Them,
    /// The same version on both and still no common protocol (a test build):
    /// neither is told to update (Mission 09 §9.2)
    Neither,
}

/// Which side is behind: the app versions when both can be read ("0.6.0" is
/// newer than "0.6.0-beta.9", "0.10.0" than "0.9.3"), else the protocol
/// numbers (0: the oldest apps, which sent none). The app version is in every
/// hello and, from 0.6.0-beta.3, every sighting, so a future version that
/// turns this one away still says which computer to update.
pub fn behind(my_app: &str, my_proto: u32, their_app: Option<&str>, their_proto: u32) -> Behind {
    let version = |s: &str| semver::Version::parse(s.trim().trim_start_matches('v')).ok();
    // Mission 09 §9.2: a computer that sends no version is the older one
    // (every version since 0.6.0-beta.3 sends it)
    let Some(their_app) = their_app.filter(|a| !a.trim().is_empty()) else { return Behind::Them };
    match (version(my_app), version(their_app)) {
        (Some(mine), Some(theirs)) if mine < theirs => Behind::Me,
        (Some(mine), Some(theirs)) if mine > theirs => Behind::Them,
        (Some(_), Some(_)) => Behind::Neither,
        // A version that isn't one ("dev"): the protocol numbers decide
        _ if their_proto > my_proto => Behind::Me,
        _ => Behind::Them,
    }
}

/// What to do when a device can't talk to this one, said on each side (the
/// owner's words): the older one updates itself, the newer one says where.
pub fn update_advice(name: &str, behind: Behind) -> String {
    match behind {
        Behind::Them => format!("Update {APP_NAME} on {name}: Settings, then Check for updates."),
        Behind::Me => format!("Update this computer to use {APP_NAME} with {name}."),
        Behind::Neither => format!("{name} isn’t compatible with this version."),
    }
}

/// ("Wi-Fi" | "Ethernet", address) for each routable IPv4 address on a
/// Wi-Fi or wired interface (not 169.254: that's no use to type in).
pub(crate) fn lan_addresses(ifaces: &[Iface]) -> Vec<(&'static str, std::net::Ipv4Addr)> {
    let mut out = Vec::new();
    for i in ifaces {
        let label = match i.kind {
            iface::IfaceKind::Wifi => "Wi-Fi",
            iface::IfaceKind::Ethernet => "Ethernet",
            _ => continue,
        };
        out.extend(i.v4.iter().filter(|(ip, _)| !ip.is_link_local()).map(|(ip, _)| (label, *ip)));
    }
    out
}

/// Why a dial failed, in a word or two for the technical log.
fn why_failed(f: &DialFailure) -> String {
    use std::io::ErrorKind::*;
    match f {
        // The system's own number too: 60, 61, 64 and 65 tell different stories
        DialFailure::NoAnswer(kind, number, got) => {
            let words: String = match (kind, number) {
                (ConnectionRefused, _) => "refused".into(),
                (TimedOut, _) => "no answer".into(),
                (HostUnreachable | NetworkUnreachable, _) => "no route".into(),
                // Nobody said which hardware address it has, and for 20 s macOS doesn't ask again
                (_, Some(64)) if cfg!(target_os = "macos") => "no hardware address".into(),
                (ConnectionReset | ConnectionAborted | BrokenPipe | UnexpectedEof, _) => "reset".into(),
                // ("uncategorized error" hides what the system says itself)
                (_, Some(n)) => system_words(*n),
                (other, None) => other.to_string().to_lowercase(),
            };
            let when = match got {
                Got::Nowhere => "",
                Got::Connected => " in TLS",
                Got::Sure => " after TLS",
            };
            number.map_or(format!("{words}{when}"), |n| format!("{words}{when} ({n})"))
        }
        DialFailure::Incompatible { .. } => "other version".into(),
        DialFailure::Refused(code) => format!("turned down ({code:?})"),
        DialFailure::NotPortal(why) if why.contains("timed out") => "handshake timed out".into(),
        DialFailure::NotPortal(_) => "not Ithmo".into(),
    }
}

/// "host is down": what the system calls this error.
fn system_words(number: i32) -> String {
    let all = std::io::Error::from_raw_os_error(number).to_string();
    let words = all.split(" (os error").next().unwrap_or_default().trim_end_matches('.');
    let mut chars = words.chars();
    chars.next().map(|c| c.to_lowercase().collect::<String>() + chars.as_str()).unwrap_or_default()
}

/// Why a dial to a paired device failed, in plain words.
fn reach_failure(addr: &SocketAddr, f: &DialFailure) -> String {
    use std::io::ErrorKind::*;
    let ip = addr.ip();
    match f {
        DialFailure::NoAnswer(ConnectionRefused, ..) => format!("{APP_NAME} isn’t answering at {ip}"),
        DialFailure::NoAnswer(HostUnreachable | NetworkUnreachable, ..) => format!("{ip} can’t be reached from here"),
        DialFailure::NoAnswer(..) => format!("No answer from {ip}"),
        DialFailure::Incompatible { .. } => format!("It runs another version of {APP_NAME}"),
        DialFailure::Refused(_) => "It turned the connection down".into(),
        DialFailure::NotPortal(_) => format!("Something else answered at {ip}"),
    }
}

/// On macOS, "no route to host" to an address on the local network is how a
/// denied Local Network permission shows up (TN3179 has no API to ask).
fn local_network_blocked(os: Os, addr: &SocketAddr, failure: &DialFailure) -> bool {
    os == Os::Macos
        && is_local(&addr.ip())
        && !addr.ip().is_loopback()
        && matches!(failure, DialFailure::NoAnswer(std::io::ErrorKind::HostUnreachable, ..))
}

/// Private, link-local or unique-local: an address on "your network".
fn is_local(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_private() || v4.is_link_local() || v4.is_loopback(),
        IpAddr::V6(v6) => iface::is_link_local(ip) || (v6.segments()[0] & 0xfe00) == 0xfc00 || v6.is_loopback(),
    }
}

fn with_port(addr: SocketAddr, port: u16) -> SocketAddr {
    let mut a = addr;
    a.set_port(port);
    a
}

/// One outgoing connection: TCP (`reached` once that's there), TLS (pinned
/// when `client` says so), hellos.
async fn dial_one(
    addr: SocketAddr,
    local: Option<dial::LocalBind>,
    client: Arc<rustls::ClientConfig>,
    hello: Hello,
    link_tx: mpsc::Sender<LinkEvent>,
    reached: &AtomicBool,
) -> Result<Link, DialFailure> {
    let tcp = dial::dial(addr, local, DIAL_TIMEOUT).await.map_err(|e| DialFailure::no_answer(&e, Got::Nowhere))?;
    reached.store(true, Ordering::Relaxed);
    let tls = link::connect_tls(tcp, client).await.map_err(|e| match e {
        crate::Error::Io(io) => DialFailure::no_answer(&io, Got::Connected),
        other => DialFailure::NotPortal(other.to_string()),
    })?;
    link::handshake(tls, true, hello, link_tx).await.map_err(DialFailure::from)
}

/// IPv4 link-local dials leave through the interface that owns a 169.254
/// address (see `net::dial`).
fn local_bind_for(ifaces: &[Iface], addr: &SocketAddr) -> Option<dial::LocalBind> {
    let SocketAddr::V4(v4) = addr else { return None };
    if !v4.ip().is_link_local() {
        return None;
    }
    let iface = iface::iface_for(ifaces, addr, None)?;
    let (ip, _) = iface.v4.iter().find(|(a, _)| a.is_link_local())?;
    Some(dial::LocalBind { ip: IpAddr::V4(*ip), if_index: iface.index })
}

/// After `stop`, before shutdown says it's done: waits until the listening
/// task has ended and every link's socket is closed, so the port is free for
/// the next app at once (Mission 08 §7.2: the launch test's first app found
/// it still listening on Windows CI). At most 2 s: a peer that stopped
/// reading mustn't hold up quitting. True: they all are.
async fn sockets_closed(accept: Option<tokio::task::JoinHandle<()>>, links: Vec<Link>, by: Instant) -> bool {
    let all = async {
        if let Some(t) = accept {
            let _ = t.await;
        }
        for link in &links {
            link.socket_closed().await;
        }
    };
    let within = by.saturating_duration_since(Instant::now()).min(Duration::from_secs(2));
    tokio::time::timeout(within, all).await.is_ok()
}

async fn accept_loop(
    listeners: listen::Listeners,
    server_tls: Arc<rustls::ServerConfig>,
    hello: Arc<RwLock<Hello>>,
    link_tx: mpsc::Sender<LinkEvent>,
    internal: mpsc::Sender<Internal>,
    door: door::Door,
) {
    loop {
        let (tcp, from) = match listeners.accept().await {
            Ok(x) => x,
            Err(e) => {
                tracing::warn!("accept failed: {e}");
                tokio::time::sleep(Duration::from_millis(200)).await;
                continue;
            }
        };
        if door.shut.why().is_some() {
            continue; // a connection made now would only be gone in a moment
        }
        let Some(knock) = door.knocking.enter(from.ip()) else {
            tracing::debug!("too many at once from {from}, or altogether");
            continue;
        };
        let _ = dial::tune(&tcp);
        let (server_tls, link_tx, internal) = (server_tls.clone(), link_tx.clone(), internal.clone());
        let mine = hello.read().unwrap_or_else(|e| e.into_inner()).clone();
        let (turned_away, shut) = (door.turned_away.clone(), door.shut.clone());
        tokio::spawn(async move {
            let _knock = knock;
            let result = async {
                let tls = link::accept_tls(tcp, server_tls).await?;
                // A paired device disconnected here hears so before any hello.
                let blocked = link::peer_fingerprint(&tls)
                    .is_some_and(|fp| turned_away.read().unwrap_or_else(|e| e.into_inner()).contains(&fp));
                if blocked {
                    link::refuse(tls, ErrorCode::Disconnected, "disconnected on the other side").await;
                    return Err(HandshakeError::TurnedAway);
                }
                let link = link::handshake(tls, false, mine, link_tx).await?;
                if let Some(why) = shut.why() {
                    link.close_saying(Some(why)); // (in the doorway when it was shut)
                }
                Ok(link)
            }
            .await;
            let _ = internal.send(Internal::Accepted(result, from)).await;
        });
    }
}

/// Windows Firewall and network-profile facts (blocking COM calls).
#[cfg(windows)]
fn windows_facts() -> crate::doctor::WindowsFacts {
    use crate::doctor::Category;
    use portal_sys::windows::{self as win, NetCategory};
    let profiles = win::network_profiles()
        .map(|list| {
            list.into_iter()
                .map(|p| {
                    let c = match p.category {
                        NetCategory::Public => Category::Public,
                        NetCategory::Private => Category::Private,
                        NetCategory::Domain => Category::Domain,
                    };
                    (p.name, c)
                })
                .collect()
        })
        .unwrap_or_default();
    let rules = std::env::current_exe().ok().and_then(|exe| win::firewall_rules_for(&exe).ok());
    crate::doctor::WindowsFacts {
        profiles,
        allow_profiles: rules.as_ref().map(|r| r.allow_profiles),
        block_rules: rules.map(|r| r.block).unwrap_or_default(),
        cfa: win::controlled_folder_access(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::ErrorKind;

    /// 26 Dec: "reset (10053)" could have been anything. The log says how far a try had got.
    #[test]
    fn a_failed_try_says_how_far_it_got() {
        use std::io::ErrorKind::*;
        let said = |kind, number, got| why_failed(&DialFailure::NoAnswer(kind, number, got));
        assert_eq!(said(TimedOut, None, Got::Nowhere), "no answer");
        assert_eq!(said(ConnectionReset, Some(10054), Got::Nowhere), "reset (10054)");
        assert_eq!(said(ConnectionAborted, Some(10053), Got::Connected), "reset in TLS (10053)");
        assert_eq!(said(UnexpectedEof, None, Got::Sure), "reset after TLS");
        let down = std::io::Error::from_raw_os_error(64);
        if cfg!(target_os = "macos") {
            assert_eq!(why_failed(&DialFailure::no_answer(&down, Got::Nowhere)), "no hardware address (64)");
        }
    }

    #[test]
    fn only_no_route_to_a_local_address_on_a_mac_reads_as_the_local_network_permission() {
        let home: SocketAddr = "192.168.1.31:47920".parse().unwrap();
        let unreachable = DialFailure::NoAnswer(ErrorKind::HostUnreachable, Some(65), Got::Nowhere);
        assert!(local_network_blocked(Os::Macos, &home, &unreachable));
        assert!(!local_network_blocked(Os::Windows, &home, &unreachable), "Windows has no such permission");
        assert!(!local_network_blocked(Os::Macos, &home, &DialFailure::timed_out()));
        assert!(!local_network_blocked(Os::Macos, &"81.2.69.160:47920".parse().unwrap(), &unreachable));
        assert!(!local_network_blocked(Os::Macos, &"127.0.0.1:47920".parse().unwrap(), &unreachable));
    }
}
