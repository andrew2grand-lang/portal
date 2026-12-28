//! Settings and trusted devices, persisted as JSON in the app-data folder.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::Result;
use crate::desk::Saves;
use crate::model::{Appearance, ClipTo, DeviceId, DeviceKind, Fingerprint, FirstRun, Incoming, KindChoice, Os};
use crate::net::networks::NetId;
use crate::util::now_ms;

pub const SETTINGS_FILE: &str = "settings.json";
const PEERS_FILE: &str = "peers.json";
/// Last-known addresses kept per peer.
pub const MAX_ADDRS: usize = 8;

/// How received files are put away (Mission 05 §4).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReceiveMode {
    /// Straight into the folder: files and folders arrive loose (Downloads).
    #[default]
    Loose,
    /// In an Ithmo folder (`Downloads/Ithmo`), optionally one folder
    /// per device inside it.
    AppFolder,
    /// A new numbered folder for each delivery: "Ithmo 012 – from Desk PC".
    Numbered,
}

/// More than fifty things at once, straight into the folder (Mission 12 §15).
/// Received offers the other way, whichever it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Many {
    /// Into one folder, named after the computer and the day. ("Ask me", the
    /// default until 0.6.0-beta.5, is this now.)
    #[default]
    #[serde(alias = "ask")]
    Folder,
    Loose,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub device_name: String,
    pub receive_dir: PathBuf,
    /// The folder somebody chose for what arrives (Mission 12 §16): the Ithmo folder is made in it, and `receive_dir` is
    /// one of the two. None: it's Downloads; or it was chosen before 0.6.0-beta.6, and `receive_dir` is all there is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen_dir: Option<PathBuf>,
    /// Skip .DS_Store, Thumbs.db and other OS junk (on by default).
    pub skip_junk: bool,
    /// Download updates by themselves and offer a restart (on by default).
    pub auto_update: bool,
    /// "Get test builds" (Mission 05 §8.2): also check the beta feed, off by default.
    pub test_builds: bool,
    /// Mission 03's one switch for the pair. Since Mission 04 sync is per
    /// pair of devices (`TrustedPeer::clip_sync`); a saved `true` moves to
    /// every paired device once, then this stays false.
    pub clipboard_sync: bool,
    pub clipboard_sync_at: u64,
    /// The clipboard switch on every tab (Mission 10 §3.1) is off: sync is paused
    /// with no end, nobody's own choice changed, and it stays off after a restart.
    pub clipboard_off: bool,
    /// The Send clipboard shortcut, if changed from the default.
    pub clipboard_shortcut: Option<String>,
    /// Where files and the clipboard go: the devices ticked last time (the
    /// shortcut and the tray use it). Empty until a choice is made.
    pub send_to: Vec<DeviceId>,
    /// System, Light or Dark (Settings and the tray)
    pub appearance: Appearance,
    /// "A folder for each device": `Ithmo/From MacBook Pro/…` (off by default)
    pub folder_per_device: bool,
    /// Received is still to ask where files go from now on (Mission 11 §8.2):
    /// once, and only somebody new. In settings from a version before this
    /// (0.6.0-beta.6) it isn't there, and that's a no: an update never asks what's
    /// already set up (Mission 12 §7). (Theirs was `place_asked`, and false for
    /// everybody who hadn't had a delivery since.)
    #[serde(default)]
    pub ask_place: bool,
    /// How received files are put away; None in settings saved before
    /// Mission 05 (they're moved over once, `Store::open`).
    pub receive_mode: Option<ReceiveMode>,
    /// More than fifty at once: one folder, or loose
    pub many: Many,
    /// Keep the sender's file and folder dates (off: dated when they arrive,
    /// so they're the newest in the folder). On for new installs (the
    /// owner's round); a saved choice stays.
    pub keep_dates: bool,
    /// What changed about received files with the update, said once.
    pub receive_note: Option<String>,
    /// "Bring Ithmo forward when something arrives" (Mission 08 §2.4, on by default).
    pub bring_forward: bool,
    /// Ithmo's own pop-ups, for what happens while its window isn't in front
    /// (Mission 11 §7.1; off, only the two questions still show)…
    pub show_popups: bool,
    /// …and the one that says when a copy marked private stayed here.
    pub say_not_shared: bool,
    /// The window-edge light while files move (Mission 08 §2.5, on by default).
    pub edge_light: bool,
    /// "Show it as": Ithmo's choice (the default), Laptop or Desktop (Mission 09 §2.3)
    pub device_kind: KindChoice,
    /// The welcome and the tour (Mission 09): a new install starts on the
    /// welcome; settings saved before Mission 09 read as done
    pub first_run: FirstRun,
}

impl Default for Settings {
    fn default() -> Self {
        let fallback_name = match Os::current() {
            Os::Macos => "This Mac",
            Os::Windows => "This PC",
            _ => "This computer",
        };
        Self {
            device_name: portal_sys::host::computer_name().unwrap_or_else(|| fallback_name.into()),
            // New installs: straight into Downloads (Mission 05 §4)
            receive_dir: downloads_dir(),
            chosen_dir: None,
            skip_junk: true,
            auto_update: true,
            test_builds: false,
            clipboard_sync: false,
            clipboard_sync_at: 0,
            clipboard_off: false,
            clipboard_shortcut: None,
            send_to: Vec::new(),
            appearance: Appearance::System,
            folder_per_device: false,
            ask_place: true,
            receive_mode: Some(ReceiveMode::Loose),
            many: Many::Folder,
            keep_dates: true,
            receive_note: None,
            bring_forward: true,
            show_popups: true,
            say_not_shared: true,
            edge_light: true,
            device_kind: KindChoice::Auto,
            first_run: FirstRun::Welcome,
        }
    }
}

/// `Downloads/Ithmo`: the default before Mission 05, and the "In a
/// Ithmo folder" choice's folder.
pub fn default_receive_dir() -> PathBuf {
    downloads_dir().join(crate::consts::APP_NAME)
}

pub fn downloads_dir() -> PathBuf {
    dirs::download_dir().or_else(|| dirs::home_dir().map(|h| h.join("Downloads"))).unwrap_or_else(std::env::temp_dir)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TrustedPeer {
    pub id: DeviceId,
    pub name: String,
    pub os: Os,
    /// Pinned certificate fingerprint.
    pub fingerprint: Fingerprint,
    /// The addresses a connection ran over, most recent first: what versions
    /// before Mission 11 read (`known` has them too, with their networks).
    pub addrs: Vec<String>,
    /// Every address known for it, and the network each belongs to
    /// (Mission 11 §2.4).
    #[serde(default)]
    pub known: Vec<KnownAddr>,
    /// False once the other side revoked us; kept so the UI can say so.
    pub trusted: bool,
    /// "Files from <device>": ask every time (default), always accept, never.
    #[serde(default)]
    pub incoming: Incoming,
    /// Unix seconds.
    pub paired_at: u64,
    /// The user renamed it here, so the peer's own name changes don't apply.
    #[serde(default)]
    pub renamed: bool,
    /// Laptop or desktop, as it last said over a trusted link (Mission 09 §2.3)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<DeviceKind>,
    /// Which Ithmo and which system it ran when it was last connected: for a
    /// report of a problem, when it can't be reached (Mission 11 §11.2)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system: Option<String>,
    /// The user pressed Disconnect: stay paired, but don't connect (either
    /// way) until they press Connect.
    #[serde(default)]
    pub disconnected: bool,
    /// "Send my copies to <device>" (Mission 08 §2.6: one-way, pairing is the
    /// trust; before, both had to agree), and when it last changed (unix ms).
    /// A pair that had agreed keeps sending both ways: each side kept its own.
    #[serde(default)]
    pub clip_sync: bool,
    #[serde(default)]
    pub clip_sync_at: u64,
    /// "Send your copies to <device>?" was answered (asked once, right after
    /// pairing). Pairings from before Mission 08 aren't asked.
    #[serde(default = "answered")]
    pub clip_asked: bool,
    /// Where its clipboard items go here.
    #[serde(default)]
    pub clip_to: ClipTo,
    /// This computer agreed to share the Shelf with it (Mission 05 §3.2), and
    /// when that last changed (unix ms). Shared only while both agree.
    #[serde(default)]
    pub shelf_share: bool,
    #[serde(default)]
    pub shelf_share_at: u64,
    /// The person here answered "Share the Shelf with it?" (asked once: at
    /// pairing, or after the update for pairings made before).
    #[serde(default)]
    pub shelf_answered: bool,
    /// "Is this your computer?" (the owner's round: people pair other
    /// people's computers too): yours gets files, the clipboard and the
    /// Shelf; someone else's gets files and only what's sent by hand. None
    /// until it's answered, and until then it counts as someone else's.
    #[serde(default)]
    pub yours: Option<bool>,
    /// Its folder when "A folder for each device" is on ("From MacBook Pro"),
    /// chosen the first time and kept, whatever it's renamed to later.
    #[serde(default)]
    pub folder: Option<String>,
    /// Its last word was goodbye, and why (Mission 12 §12): kept until it's seen
    /// again, also after this Ithmo was closed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub went: Option<crate::proto::ByeWhy>,
}

/// An address of a paired computer (Mission 11 §2.4).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnownAddr {
    /// `address:port` (an IPv6 link-local one without the interface: that's
    /// this computer's own, and may have another number next time).
    pub addr: String,
    /// The network it's on. None: it couldn't be told (no router).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub net: Option<NetId>,
    /// When it last worked or was last told (unix ms).
    pub seen: u64,
    /// When a connection last ran over it (unix ms).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worked: Option<u64>,
}

/// An address nobody has heard of for this long is forgotten.
const ADDRS_FOR_MS: u64 = 30 * 24 * 3600 * 1000;
/// Heard of again this soon isn't worth writing down.
const ADDRS_FRESH_MS: u64 = 24 * 3600 * 1000;

/// Notes that a computer has these addresses on `net` (and that a connection
/// ran over them: `worked`), keeping the last `MAX_ADDRS`: those that worked
/// before those it only told of. False: nothing worth saving changed.
fn note_addrs(known: &mut Vec<KnownAddr>, addrs: &[SocketAddr], net: Option<&NetId>, worked: bool, now: u64) -> bool {
    let last = known.iter().max_by_key(|a| a.worked).cloned();
    let mut news = false;
    if worked {
        // Now it's known where one belongs: the ones from before Mission 11 go
        let before = NetId::from_before();
        known.retain(|a| a.net.as_ref() != Some(&before));
    }
    for addr in addrs.iter().map(plain) {
        if net.is_some() {
            // Filed before it was clear which network this is
            known.retain(|a| a.net.is_some() || a.addr != addr);
        }
        let found = known.iter_mut().find(|a| a.addr == addr && a.net.as_ref() == net);
        match found {
            Some(a) => {
                news |= now.saturating_sub(a.seen) > ADDRS_FRESH_MS;
                if worked {
                    news |= last.as_ref() != Some(&*a);
                    a.worked = Some(now);
                }
                a.seen = now;
            }
            None => {
                news = true;
                known.push(KnownAddr { addr, net: net.cloned(), seen: now, worked: worked.then_some(now) });
            }
        }
    }
    known.retain(|a| now.saturating_sub(a.seen) <= ADDRS_FOR_MS);
    known.sort_by_key(|a| std::cmp::Reverse((a.worked.is_some(), a.seen)));
    known.truncate(MAX_ADDRS);
    news
}

/// An address without the interface it was seen on.
pub(crate) fn plain(addr: &SocketAddr) -> String {
    SocketAddr::new(addr.ip().to_canonical(), addr.port()).to_string()
}

/// Saved by a version before Mission 11: nothing says which network these are
/// on (this computer's own are, in tests).
fn known_from_before(addrs: &[String], now: u64) -> Vec<KnownAddr> {
    let addrs = addrs.iter().take(MAX_ADDRS).filter_map(|a| a.parse::<SocketAddr>().ok());
    let known = addrs.enumerate().map(|(n, a)| KnownAddr {
        addr: plain(&a),
        net: Some(if a.ip().is_loopback() { NetId::loopback() } else { NetId::from_before() }),
        seen: now,
        worked: Some(now.saturating_sub(n as u64)), // most recent first
    });
    known.collect()
}

fn answered() -> bool {
    true
}

#[derive(Debug)]
pub struct Store {
    dir: PathBuf,
    settings: Settings,
    peers: Vec<TrustedPeer>,
    saves: Saves,
}

impl Store {
    pub fn open(dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(dir)?;
        let mut settings: Option<serde_json::Value> = read_json(&dir.join(SETTINGS_FILE));
        let mut peers: Option<serde_json::Value> = read_json(&dir.join(PEERS_FILE));
        // Saved before Mission 05 §4: no way of receiving recorded yet (a
        // missing field would otherwise take the new-install default).
        let before_05 = settings.as_ref().is_some_and(|v| v.get("receive_mode").is_none());
        // Saved before Mission 09: an install that's been used, so the welcome
        // doesn't come up by itself (Help → Show the tour again brings it)
        // (a settings file there that can't be read is an existing install too)
        let before_09 = match &settings {
            Some(v) => v.get("first_run").is_none(),
            None => dir.join(SETTINGS_FILE).exists(),
        };
        let (settings_changed, peers_changed) = migrate_mission_01(settings.as_mut(), peers.as_mut());
        let mut store = Self {
            dir: dir.to_owned(),
            settings: settings.and_then(|v| from_value(v, dir, SETTINGS_FILE)).unwrap_or_default(),
            peers: peers.and_then(|v| from_value(v, dir, PEERS_FILE)).unwrap_or_default(),
            saves: Saves::default(),
        };
        for p in store.peers.iter_mut().filter(|p| p.known.is_empty() && !p.addrs.is_empty()) {
            p.known = known_from_before(&p.addrs, now_ms());
        }
        // Mission 03 → 04: clipboard sync was one switch for the pair; it's
        // per pair of devices now (the other device still has to agree).
        let (settings_changed, peers_changed) = if store.settings.clipboard_sync {
            let at = store.settings.clipboard_sync_at;
            for p in store.peers.iter_mut().filter(|p| p.trusted) {
                p.clip_sync = true;
                p.clip_sync_at = at;
            }
            store.settings.clipboard_sync = false;
            (true, true)
        } else {
            (settings_changed, peers_changed)
        };
        // Mission 04 → 05: received files have three ways to go (§4). The old
        // default folder becomes "straight into Downloads"; a folder someone
        // chose stays, loose; "a folder for each device" becomes the Ithmo
        // folder with a folder per device. Said once if anything visible changed.
        let settings_changed = if before_05 || store.settings.receive_mode.is_none() {
            let s = &mut store.settings;
            if s.folder_per_device {
                s.receive_mode = Some(ReceiveMode::AppFolder);
            } else if s.receive_dir == default_receive_dir() {
                s.receive_mode = Some(ReceiveMode::Loose);
                s.receive_dir = downloads_dir();
                s.receive_note = Some(
                    "Received files now go straight into Downloads, so new ones are easy to find. Settings → Received files has the other choices.".into(),
                );
            } else {
                s.receive_mode = Some(ReceiveMode::Loose);
            }
            true
        } else {
            settings_changed
        };
        let settings_changed = if before_09 {
            store.settings.first_run = FirstRun::Done;
            store.settings.ask_place = false; // (also when they couldn't be read)
            true
        } else {
            settings_changed
        };
        // Saving the migration is best effort: the app starts with it either way
        if settings_changed && let Err(e) = store.save_settings() {
            tracing::warn!("couldn't save migrated settings: {e}");
        }
        if peers_changed && let Err(e) = store.save_peers() {
            tracing::warn!("couldn't save migrated devices: {e}");
        }
        Ok(store)
    }

    /// From here on it's written this way (the running core: later).
    pub(crate) fn save_with(&mut self, saves: Saves) {
        self.saves = saves;
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn update_settings(&mut self, f: impl FnOnce(&mut Settings)) -> Result<()> {
        f(&mut self.settings);
        self.save_settings()
    }

    fn save_settings(&self) -> Result<()> {
        let bytes = serde_json::to_vec_pretty(&self.settings)?;
        Ok(self.saves.write("the settings", &self.dir.join(SETTINGS_FILE), bytes)?)
    }

    pub fn peers(&self) -> &[TrustedPeer] {
        &self.peers
    }

    pub fn peer(&self, id: &DeviceId) -> Option<&TrustedPeer> {
        self.peers.iter().find(|p| &p.id == id)
    }

    /// A pairing: once this returns it's saved, or there is none.
    pub fn upsert_peer(&mut self, peer: TrustedPeer) -> Result<()> {
        let before = self.peers.clone();
        match self.peers.iter_mut().find(|p| p.id == peer.id) {
            Some(existing) => *existing = peer,
            None => self.peers.push(peer),
        }
        self.save_trust().inspect_err(|_| self.peers = before)
    }

    /// Applies `f` to a known peer and saves. Returns false if it's unknown.
    pub fn update_peer(&mut self, id: &DeviceId, f: impl FnOnce(&mut TrustedPeer)) -> Result<bool> {
        let Some(peer) = self.peers.iter_mut().find(|p| &p.id == id) else {
            return Ok(false);
        };
        f(peer);
        self.save_peers()?;
        Ok(true)
    }

    pub fn rename_peer(&mut self, id: &DeviceId, name: &str) -> Result<bool> {
        let name = name.trim().to_owned();
        self.update_peer(id, |p| {
            p.name = name;
            p.renamed = true;
        })
    }

    pub fn set_incoming(&mut self, id: &DeviceId, value: Incoming) -> Result<bool> {
        self.update_peer(id, |p| p.incoming = value)
    }

    /// Its last word (None: it's been seen since). Saved only if that's new.
    pub fn set_went(&mut self, id: &DeviceId, why: Option<crate::proto::ByeWhy>) {
        if self.peer(id).is_some_and(|p| p.went != why) {
            let _ = self.update_peer(id, |p| p.went = why);
        }
    }

    pub fn set_disconnected(&mut self, id: &DeviceId, value: bool) -> Result<bool> {
        self.update_peer(id, |p| p.disconnected = value)
    }

    pub fn set_clip_sync(&mut self, id: &DeviceId, on: bool, at: u64) -> Result<bool> {
        self.update_peer(id, |p| {
            p.clip_sync = on;
            p.clip_sync_at = at;
        })
    }

    pub fn set_shelf_share(&mut self, id: &DeviceId, on: bool, at: u64) -> Result<bool> {
        self.update_peer(id, |p| {
            p.shelf_share = on;
            p.shelf_share_at = at;
            p.shelf_answered = true;
        })
    }

    /// "Your computer" or "Someone else's": the Shelf follows it; someone
    /// else's gets no automatic clipboard (its switch goes off), yours is
    /// asked "Share your clipboard?" unless it's on already.
    pub fn set_yours(&mut self, id: &DeviceId, yours: bool, at: u64) -> Result<bool> {
        self.update_peer(id, |p| {
            p.yours = Some(yours);
            p.shelf_share = yours;
            p.shelf_share_at = at;
            p.shelf_answered = true;
            if yours {
                p.clip_asked = p.clip_sync;
            } else {
                p.clip_sync = false;
                p.clip_sync_at = at;
                p.clip_asked = true;
            }
        })
    }

    pub fn set_clip_to(&mut self, id: &DeviceId, to: ClipTo) -> Result<bool> {
        self.update_peer(id, |p| p.clip_to = to)
    }

    /// A connection runs over `addr`, on this network (None: it can't be told).
    pub fn addr_worked(&mut self, id: &DeviceId, addr: &SocketAddr, net: Option<&NetId>, now: u64) -> Result<bool> {
        let Some(peer) = self.peers.iter_mut().find(|p| &p.id == id) else { return Ok(false) };
        let text = plain(addr);
        if note_addrs(&mut peer.known, std::slice::from_ref(addr), net, true, now) || peer.addrs.first() != Some(&text)
        {
            peer.addrs.retain(|a| a != &text);
            peer.addrs.insert(0, text);
            peer.addrs.truncate(MAX_ADDRS);
            self.save_peers()?;
        }
        Ok(true)
    }

    /// It said it can be reached at these, on the network the two are on.
    pub fn addrs_told(&mut self, id: &DeviceId, addrs: &[SocketAddr], net: &NetId, now: u64) -> Result<bool> {
        let Some(peer) = self.peers.iter_mut().find(|p| &p.id == id) else { return Ok(false) };
        if note_addrs(&mut peer.known, addrs, Some(net), false, now) {
            self.save_peers()?;
        }
        Ok(true)
    }

    pub fn remove_peer(&mut self, id: &DeviceId) -> Result<bool> {
        let before = self.peers.len();
        self.peers.retain(|p| &p.id != id);
        let removed = self.peers.len() != before;
        if removed {
            self.save_trust()?;
        }
        Ok(removed)
    }

    fn save_peers(&self) -> Result<()> {
        Ok(self.saves.write("your computers", &self.dir.join(PEERS_FILE), self.peers_saved()?)?)
    }

    /// The same, and waits for it: who may send files here.
    fn save_trust(&self) -> Result<()> {
        Ok(self.saves.write_now("your computers", &self.dir.join(PEERS_FILE), self.peers_saved()?)?)
    }

    /// Also has `always_accept` (Always accept or not) for each device:
    /// Mission 01 builds need the field, so going back keeps the pairings.
    fn peers_saved(&self) -> Result<Vec<u8>> {
        let mut value = serde_json::to_value(&self.peers)?;
        for (v, p) in value.as_array_mut().into_iter().flatten().zip(&self.peers) {
            if let Some(obj) = v.as_object_mut() {
                obj.insert("always_accept".into(), (p.incoming == Incoming::Always).into());
            }
        }
        Ok(serde_json::to_vec_pretty(&value)?)
    }
}

/// Mission 01 → 02, on the saved JSON: "Always accept" becomes Always
/// accept (only for devices saved before `incoming` existed); a computer set
/// to Send never received, so it now refuses files from every device
/// (Receive only limited sending, which needs no setting). The old role is
/// dropped, so this happens once. Returns which file changed.
fn migrate_mission_01(settings: Option<&mut serde_json::Value>, peers: Option<&mut serde_json::Value>) -> (bool, bool) {
    let role = settings.and_then(|s| s.as_object_mut()).and_then(|s| s.remove("role"));
    let refuse_all = role.as_ref().and_then(|r| r.as_str()) == Some("send");
    let mut peers_changed = false;
    for p in peers.and_then(|p| p.as_array_mut()).into_iter().flatten() {
        let Some(p) = p.as_object_mut() else { continue };
        if !p.contains_key("incoming") {
            let always = p.get("always_accept") == Some(&serde_json::Value::Bool(true));
            p.insert("incoming".into(), if always { "always" } else { "ask" }.into());
            peers_changed = true;
        }
        if refuse_all {
            p.insert("incoming".into(), "never".into());
            peers_changed = true;
        }
    }
    (role.is_some(), peers_changed)
}

/// A file that can't be read is set aside as `<name>.unreadable` (Mission 10 §10b): the
/// defaults are used so Ithmo starts, and the next save would write over it. One
/// copy is kept; a later unreadable file replaces it.
fn keep_unreadable(path: &Path) {
    let mut kept = path.as_os_str().to_owned();
    kept.push(".unreadable");
    let _ = std::fs::copy(path, kept);
}

fn from_value<T: for<'de> Deserialize<'de>>(value: serde_json::Value, dir: &Path, file: &str) -> Option<T> {
    serde_json::from_value(value)
        .map_err(|e| {
            tracing::warn!("ignoring unreadable {file}: {e}");
            keep_unreadable(&dir.join(file));
        })
        .ok()
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Option<T> {
    let bytes = std::fs::read(path).ok()?;
    match serde_json::from_slice(&bytes) {
        Ok(v) => Some(v),
        Err(e) => {
            tracing::warn!("ignoring unreadable {}: {e}", path.display());
            keep_unreadable(path);
            None
        }
    }
}

/// The saved Settings → Appearance, read straight from the settings file
/// before the core (and so the store) starts, so the window can be built in
/// that theme and nothing has to change it while the app opens (Mission 10
/// §1.0). A missing, old or unreadable file, or a value this version doesn't
/// know, is System: a saved setting never keeps Ithmo from opening.
pub fn peek_appearance(dir: &Path) -> Appearance {
    std::fs::read(dir.join(SETTINGS_FILE))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .and_then(|v| v.get("appearance").cloned())
        .and_then(|a| serde_json::from_value(a).ok())
        .unwrap_or_default()
}
