//! The shared clipboard on the node (Mission 03 §4, Mission 04 §3–4).
//!
//! - **Send clipboard** reads this computer's clipboard and sends it to the
//!   chosen paired devices (the remembered choice when none is given). Each
//!   puts it on its Shelf and, unless it set that device to "Shelf only",
//!   on its clipboard (marked as arrived, so it's never sent back). Too big
//!   for a clipboard: sent as a file.
//! - **Automatic sync** is one switch per paired device on each computer,
//!   "Send my copies to <device>" (Mission 08 §2.6: pairing is the trust).
//!   It decides only what this computer sends; nothing waits for the other
//!   side, and receiving needs no switch. Pausing is local: nothing is sent
//!   or taken from here for a while, and no switch changes.
//! - Content an app marked private is never read, let alone sent. Only paired,
//!   trusted links carry it, over the same encrypted connection. The log says
//!   only the kind and size.
//! - The last 10 items received (the Shelf) are kept in memory only.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::before::{Before, FromApp, Parts, There};
use super::{Internal, Node};
use crate::clip::{self, Assembly, ClipSent, Contents, Print, PrivateCopy, Read, TooBig};
use crate::events::{ClipPeerView, ClipView, Tone};
use crate::ids::ClipId;
use crate::model::DeviceId;
use crate::net::link::{Link, LinkId};
use crate::news::News;
use crate::proto::Msg;
use crate::util::now_ms;
use portal_sys::clipboard::browser::{self, Made};

/// How often the clipboard is looked at (its change number, and nothing more until
/// that has changed). On a Mac always: once a second, after two quiet minutes, a
/// private copy of half a second came and went unseen, and the copy before it went
/// out again (Mission 12, item 3; it was Mission 11 §12.5's).
pub(super) const WATCH_EVERY: Duration = Duration::from_millis(500);
/// Windows says itself when it has changed, and then it's looked at this much later:
/// some apps copy in steps, and mustn't find the clipboard taken. A Mac's is read this
/// much later than its number was first seen: that goes up when an app begins to copy,
/// and nothing says whether it's done. (A password's mark may be written after its words,
/// and of two files the first is there for a moment alone.)
const LOOKS_AFTER: Duration = Duration::from_millis(100);
/// There a look every half second is only for what's left to do after a copy (one
/// that couldn't be read yet, a private one that stays), this long…
const STIRRED: Duration = Duration::from_secs(10);
/// …and then one a minute, should a word of the system's ever be lost.
const WATCH_CALMLY: Duration = Duration::from_secs(60);

/// The time to the next look, `since` the last copy (or since Ithmo started, or
/// was told to share: somebody is about to copy something). `told`: by the system.
fn next_look(told: bool, since: Duration) -> Duration {
    if told && since >= STIRRED { WATCH_CALMLY } else { WATCH_EVERY }
}

/// What the system says about the clipboard by itself.
#[derive(Default)]
pub(super) struct Told {
    /// It tells for as long as this is kept. None: it has to be asked.
    by: Option<Box<dyn std::any::Any + Send>>,
    pub(super) heard: std::sync::Arc<Changes>,
    /// So many changes it had told of when the clipboard was looked at last.
    looked_at: u64,
    /// A look is booked already.
    booked: bool,
}

#[derive(Default)]
pub(super) struct Changes {
    count: std::sync::atomic::AtomicU64,
    last: std::sync::Mutex<Option<Instant>>,
    pub(super) now: tokio::sync::Notify,
}

/// Changes that follow each other as closely as this are one copy, which an app makes in
/// steps. (What somebody dictates is there for half a second at least.)
const ONE_COPY: Duration = Duration::from_millis(60);

impl Changes {
    fn heard(&self) {
        let now = Instant::now();
        let last = self.last.lock().unwrap_or_else(|e| e.into_inner()).replace(now);
        if last.is_none_or(|last| now.saturating_duration_since(last) >= ONE_COPY) {
            self.count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
        self.now.notify_one();
    }
    fn count(&self) -> u64 {
        self.count.load(std::sync::atomic::Ordering::SeqCst)
    }
}

impl std::fmt::Debug for Told {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Told({})", self.by.is_some())
    }
}

/// Text that was sent as a file stays this long, so that History can send it
/// again.
const TEXTS_STAY: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// Where such files are: a folder of Ithmo's own that holds nothing else.
fn texts_out(data_dir: &Path) -> PathBuf {
    data_dir.join("texts-out")
}

/// Takes away those from longer ago than `stay`.
fn old_texts_go(dir: &Path, stay: Duration) {
    for file in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        // (one from the future isn't old: the clock was changed)
        let old = file.metadata().and_then(|m| m.modified()).is_ok_and(|at| at.elapsed().is_ok_and(|e| e > stay));
        if old {
            let _ = std::fs::remove_file(file.path());
        }
    }
}

/// …once when Ithmo starts, for whoever never sends another.
pub(super) fn tidy_texts(data_dir: &Path) {
    old_texts_go(&texts_out(data_dir), TEXTS_STAY);
}

/// Since when nothing has been copied, and whether to look right now.
#[derive(Debug)]
struct Stirred {
    at: Instant,
    now: bool,
    /// It was looked at last, and the last copy that was read was still there.
    looked: Instant,
    /// Something new was seen at the last look, and is read at the next, soon (`LOOKS_AFTER`).
    soon: bool,
}

impl Default for Stirred {
    fn default() -> Self {
        Self { at: Instant::now(), now: false, looked: Instant::now(), soon: false }
    }
}
/// A copy another app holds (Windows lets one app at a time open the
/// clipboard) is tried again this many times, a watch tick apart (about 4 s)
/// before automatic sync gives up on it, and says so (Mission 05 §1.9).
const BUSY_TRIES: u32 = 8;
/// Contents kept for Copy again, all items together; older ones let go first.
const KEEP_BYTES: usize = 64 * 1024 * 1024;
/// What arrived lately, remembered (as fingerprints) so it's never sent back.
const ARRIVED_KEPT: usize = 32;
/// Why a key about a private copy did nothing.
const COPIED_SINCE: &str = "Something else has been copied since.";
/// A write of Ithmo's own takes no longer than this.
const OWN: Duration = Duration::from_secs(3);

/// What Ithmo puts on the clipboard itself. It's known by its contents until
/// it's marked: a look in the middle finds it before that.
#[derive(Clone, Copy, Debug)]
struct Own {
    /// Of its words or its picture, or of the files.
    print: Print,
    since: Instant,
    /// The change it was, once it's there and marked.
    marked: Option<u64>,
}

/// How long a copy may be on its way before it counts as arrived all the same
/// (25 MB on a very slow network).
const ARRIVES_WITHIN: Duration = Duration::from_secs(120);

/// A copy that arrived, with the word of that lost along with the connection, is sent again
/// within this (`on_clip_cut`).
const COMES_AGAIN: Duration = Duration::from_secs(30);

/// A copy on its way to one computer.
#[derive(Debug)]
pub(super) struct Going {
    id: u64,
    to: DeviceId,
    name: String,
    msgs: Vec<Msg>,
    /// By itself: only while this clipboard is shared with it.
    auto: bool,
    /// How often it has set out, and how often another connection was waited for.
    sent: u32,
    waited: u32,
}

#[derive(Debug, Default)]
pub(super) struct ClipState {
    /// The newest copy that went to each computer.
    going: HashMap<DeviceId, u64>,
    history: VecDeque<Entry>,
    incoming: HashMap<LinkId, Assembly>,
    /// The last copy taken from each computer: its number there, what it was,
    /// and on which connection it came.
    took: HashMap<DeviceId, (u64, [u8; 16], LinkId, Instant)>,
    /// The change count last looked at, and the one our own write made.
    last_seen: u64,
    stirred: Stirred,
    /// The private copy somebody has asked to send and was told about, by its change count.
    answered: Option<u64>,
    /// The last copy that Ithmo saw come, by its change count: whoever was in front then made it.
    came: Option<u64>,
    /// The last one whose number was seen on a Mac, and the app in front then (`clip_notice`):
    /// a moment before it's read, or while sharing is paused, when it isn't.
    noticed: Option<(u64, Option<String>)>,
    /// Where a copied picture may be read without a question from macOS.
    places: std::sync::Arc<clip::Places>,
    pub(super) told: Told,
    ignore: Option<u64>,
    reading: bool,
    next_id: u64,
    /// The change the watcher found the clipboard busy for, and how often.
    busy: (u64, u32),
    /// Paused here (local only: consent stays as it is).
    pub(super) pause: Option<Pause>,
    /// Fingerprints of what arrived lately and who sent it: never sent back
    /// out, in any form (Mission 08 §1.1).
    arrived: VecDeque<([u8; 16], String)>,
    /// What was there before a private copy, and whether that one stays
    /// (Mission 11 §7.3).
    before: Before,
    /// The change that was there already when Ithmo began to look, at the start
    /// (true: it's in Recent) or after a pause: never sent by itself.
    found: Option<(u64, bool)>,
    /// What Ithmo itself put there last.
    own: Option<Own>,
    /// The delivery that Copy on Received put there last: where its things were
    /// then, and the change that made.
    pub(super) delivery: Option<(crate::ids::TransferId, Vec<std::path::PathBuf>, u64)>,
    /// The copy last decided on, to tell it from one the system reports
    /// again (Mission 10 §1.6). Shared with the reading task.
    repeats: std::sync::Arc<std::sync::Mutex<clip::RepeatGuard>>,
}

impl ClipState {
    pub(super) fn new(cfg: &super::Config) -> Self {
        let places = clip::Places::kept(cfg.guarded_home.clone(), cfg.data_dir.join("places.json"), &cfg.app_version);
        Self { places: std::sync::Arc::new(places), ..Default::default() }
    }

    /// Something that arrived was saved in this folder (`Places::saved_in`: that asks the system).
    pub(super) fn saved_in(&self, folder: PathBuf) {
        let places = self.places.clone();
        tokio::task::spawn_blocking(move || places.saved_in(&folder));
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Pause {
    /// Until this time (and unix ms, for the UI).
    Until(Instant, u64),
    /// Until Ithmo restarts.
    Restart,
}

#[derive(Debug)]
struct Entry {
    id: ClipId,
    from: String,
    from_id: Option<DeviceId>,
    at_ms: u64,
    contents: Option<Contents>,
    kind: &'static str,
    summary: String,
    preview: String,
    /// Put on the clipboard here too (not "Shelf only").
    pasted: bool,
    /// Sent as private on purpose: no preview, marked private when copied.
    private: bool,
    /// An image's small preview.
    thumb: Option<String>,
    /// What it holds, to move a copy made again to the top
    print: Option<[u8; 16]>,
}

/// Recent's rules (the owner's round): newest first, at most `HISTORY`,
/// none older than a day. True if anything went.
fn keep_recent(history: &mut VecDeque<Entry>, now: u64) -> bool {
    let before = history.len();
    history.retain(|e| e.at_ms + clip::HISTORY_MS > now);
    history.truncate(clip::HISTORY);
    history.len() != before
}

/// What a key gets back: how it went, or a sentence that says why not.
pub(super) type Answer<T> = tokio::sync::oneshot::Sender<Result<T, String>>;

/// Who asked for a read.
pub(super) enum Reader {
    /// Send clipboard, to these devices (None: the remembered choice). The
    /// reply is a sentence either way.
    Button(Option<Vec<DeviceId>>, Answer<ClipSent>),
    /// Automatic sync saw a change: its count, and how many the system had told of.
    Watch(u64, u64),
}

/// What Ithmo knows of who made the copy that's there, but for the app in front.
struct Seen {
    /// It saw this one come…
    came: Option<u64>,
    /// …or only its number, with this app in front.
    noticed: Option<(u64, Option<String>)>,
    /// The number at its last look, and when that was. It looks all the time: one that's newer is half a second old
    /// at most, and never from before Ithmo looked.
    looked: u64,
    since: Instant,
}

/// Which app a copy counts for that's newer than the last look: a password app or a browser that was in front at some
/// time since then, however short, else the one that's in front now. In doubt it stays: that's one press.
fn whose(io: &dyn clip::ClipboardIo, since: Instant) -> Option<String> {
    let fronts = io.fronts_since(since);
    let one = |is: fn(&str) -> bool| fronts.iter().find(|app| is(app)).cloned();
    one(clip::private_app).or_else(|| one(browser::is_one)).or_else(|| io.source_app())
}

impl Seen {
    /// The app to judge the copy by, asked now.
    fn app(&self, io: &dyn clip::ClipboardIo, count: u64) -> Option<String> {
        let new = !io.knows_whose() && self.came != Some(count) && self.looked != count;
        if new { whose(io, self.since) } else { io.source_app() }
    }

    fn made<'a>(&'a self, io: &dyn clip::ClipboardIo, count: u64, app: Option<&'a str>) -> Made<'a> {
        match &self.noticed {
            _ if io.knows_whose() => Made::In(app),
            _ if self.came == Some(count) => Made::Near(app),
            Some((at, whose)) if *at == count => Made::Near(whose.as_deref()),
            _ if self.looked != count => Made::Near(app),
            _ => Made::Before,
        }
    }
}

/// What a read found.
pub(super) struct Found {
    read: Read,
    /// What it says, as far as Ithmo could read it: also of one that's private only by Ithmo's own rules.
    parts: Option<Parts>,
    /// Of one picture file that was copied: the picture (Mission 12, item 19)…
    picture: Option<Contents>,
    /// …or why it isn't sent by itself (`Places::waits`).
    waits: Option<String>,
    /// It repeats the copy decided on before.
    repeat: bool,
    /// The clipboard's change count then.
    count: u64,
    /// Something was copied between the look that found the change and this
    /// read: what was read is that, and not what was there at the look.
    newer: bool,
    /// Of a private copy: whose it is.
    from: FromApp,
}

/// Paired devices a send goes to, and the chosen ones that aren't connected.
struct Targets {
    to: Vec<(DeviceId, String, Link)>,
    away: Vec<String>,
}

pub(super) use crate::util::and_list as names;

/// For the technical log: what a read found, by kind only.
fn read_kind(r: &Read) -> String {
    match r {
        Read::Empty => "empty".into(),
        Read::Busy => "busy".into(),
        Read::Files(f) => format!("{} files", f.len()),
        Read::Private { marker, .. } => format!("private ({marker})"),
        Read::Contents { contents, ours, .. } => {
            let kinds: Vec<&str> = [
                contents.text.as_ref().map(|_| "text"),
                contents.rtf.as_ref().map(|_| "rtf"),
                contents.html.as_ref().map(|_| "html"),
                contents.png.as_ref().map(|_| "png"),
            ]
            .into_iter()
            .flatten()
            .collect();
            format!("{}{}", kinds.join("+"), if *ours { ", Ithmo's own" } else { "" })
        }
    }
}

impl Node {
    pub(super) fn clip_views(&self) -> Vec<ClipView> {
        self.clip
            .history
            .iter()
            .map(|e| ClipView {
                id: e.id,
                from: e.from.clone(),
                from_id: e.from_id.clone(),
                at_ms: e.at_ms,
                kind: e.kind.into(),
                summary: e.summary.clone(),
                preview: e.preview.clone(),
                copyable: e.contents.is_some(),
                pasted: e.pasted,
                private: e.private,
                thumb: e.thumb.clone(),
                shelf: e.contents.as_ref().and_then(|c| c.text.as_deref()).and_then(|t| self.kept_as(t)),
            })
            .collect()
    }

    /// The remembered choice: the devices ticked last time that are still
    /// paired, or every paired device until a choice is made.
    pub(super) fn send_to(&self) -> Vec<DeviceId> {
        let paired: Vec<DeviceId> =
            self.store.peers().iter().filter(|p| p.trusted && !p.disconnected).map(|p| p.id.clone()).collect();
        let chosen: Vec<DeviceId> =
            self.store.settings().send_to.iter().filter(|id| paired.contains(id)).cloned().collect();
        if chosen.is_empty() { paired } else { chosen }
    }

    /// Where a send goes: the devices asked for (or the remembered choice),
    /// connected ones only.
    fn clip_targets(&self, wanted: Option<Vec<DeviceId>>) -> Result<Targets, String> {
        let wanted = wanted.filter(|w| !w.is_empty()).unwrap_or_else(|| self.send_to());
        if wanted.is_empty() {
            return Err("Pair with your other computer first.".into());
        }
        let mut targets = Targets { to: Vec::new(), away: Vec::new() };
        for id in wanted {
            let Some(p) = self.store.peer(&id).filter(|p| p.trusted) else { continue };
            match self.link_for(&id) {
                Some(link) => targets.to.push((id, p.name.clone(), link)),
                None => targets.away.push(p.name.clone()),
            }
        }
        if targets.to.is_empty() {
            return Err(match targets.away.as_slice() {
                [] => "Pair with your other computer first.".into(),
                [one] => format!("{one} isn’t connected right now."),
                many => format!("None of them is connected right now: {}.", names(many)),
            });
        }
        Ok(targets)
    }

    /// Send clipboard (the window, the tray, the shortcut).
    pub(super) fn cmd_send_clipboard(
        &mut self,
        to: Option<Vec<DeviceId>>,
        reply: tokio::sync::oneshot::Sender<Result<ClipSent, String>>,
    ) {
        if let Err(e) = self.clip_targets(to.clone()) {
            let _ = reply.send(Err(e));
            return;
        }
        self.read_clipboard(Reader::Button(to, reply));
    }

    /// Every read that could be sent goes through the gate here, off the
    /// node's task (a pasteboard call can be slow).
    fn read_clipboard(&mut self, who: Reader) {
        let (io, tx) = (self.cfg.clipboard.clone(), self.internal_tx.clone());
        let (repeats, places) = (self.clip.repeats.clone(), self.clip.places.clone());
        let seen = match &who {
            // (what's found when Ithmo begins to look was made at any time, or it was seen before the pause)
            // (by whoever was in front when its number was first seen, where that's known)
            Reader::Watch(count, _) if self.clip.found.is_none_or(|(was, _)| was != *count) => {
                let noticed = self.clip.noticed.clone().filter(|(at, _)| at == count);
                Seen { came: noticed.is_none().then_some(*count), noticed, ..self.seen_of_it() }
            }
            _ => self.seen_of_it(),
        };
        // (by itself only while somebody's there it's shared with: a photo takes a moment to read)
        let goes = matches!(who, Reader::Button(..)) || self.clip_syncing();
        tokio::task::spawn_blocking(move || {
            let count = io.change_count();
            let read = io.read();
            let newer = matches!(&who, Reader::Watch(seen, _) if *seen != io.change_count());
            let app = if matches!(read, Read::Contents { .. }) { seen.app(&*io, count) } else { None };
            // What it was before the gate: which copies carry no private mark.
            let found =
                matches!(read, Read::Contents { ours: false, .. } | Read::Private { .. }).then(|| read_kind(&read));
            // (and the kind of page a browser says it's from: never the page)
            let page = if let Read::Contents { beside, .. } = &read { beside.page.clone() } else { None };
            let parts = Parts::read(&read);
            let signature = clip::signature(&read);
            let made = seen.made(&*io, count, app.as_deref());
            let read = clip::gate(read, made);
            // Whose it is, for a note about it: asked now, while that app is still in front
            let from = match &read {
                Read::Private { source, .. } if made != Made::Before || source.is_some() => {
                    FromApp { front: io.source_app(), called: io.app_called(source.as_deref()) }
                }
                _ => FromApp::default(),
            };
            // The same copy reported again (some apps change the clipboard in
            // steps): decided once, and logged once (Mission 10 §1.6).
            let repeat = match &who {
                Reader::Watch(count, _) => {
                    repeats.lock().unwrap_or_else(|e| e.into_inner()).repeat(*count, signature, Instant::now())
                }
                Reader::Button(..) => false,
            };
            let picture = match &read {
                Read::Files(paths) if goes && !repeat && paths.len() == 1 => {
                    places.picture_file(&paths[0], matches!(who, Reader::Button(..)))
                }
                _ => None,
            };
            let waits = match &read {
                Read::Files(paths) if goes && !repeat && picture.is_none() && paths.len() == 1 => {
                    places.waits(&paths[0]).filter(|_| matches!(who, Reader::Watch(..)))
                }
                _ => None,
            };
            // The type names and the app, never the content: what the next
            // test round needs to see which copies carry no private mark.
            if let Some(kind) = found.filter(|_| !repeat) {
                tracing::info!(
                    target: "portal",
                    "clipread {kind}; app {}{}; types {}",
                    app.as_deref().unwrap_or("unknown"),
                    page.map(|p| format!("; page {p}")).unwrap_or_default(),
                    io.type_names().join(", ")
                );
            }
            let _ = tx.blocking_send(Internal::ClipRead(
                who,
                Found { read, parts, picture, waits, repeat, count, newer, from },
            ));
        });
    }

    pub(super) fn on_clip_read(&mut self, who: Reader, found: Found) {
        let Found { read, parts, picture, waits, repeat, count: read_at, newer, from } = found;
        let print = parts.and_then(|p| p.print());
        // The only change since the last look? (Windows' own number goes up several times for one copy; what it
        // tells of are whole ones. A Mac's number is all there is: two changes there are an app that makes them
        // for one copy, or a dictation that nobody saw. In doubt it's the dictation: an old copy that goes
        // again by itself is worse than one that somebody has to copy once more)
        let alone = match &who {
            Reader::Watch(_, told) if self.clip.told.by.is_some() => told.saturating_sub(self.clip.told.looked_at) <= 1,
            Reader::Watch(count, _) => count.wrapping_sub(self.clip.last_seen) <= 1,
            Reader::Button(..) => false,
        } && !newer;
        if alone {
            self.clip.before.copied_anew(print, Instant::now());
        }
        let read = self.clip.before.still_held(read, parts);
        let (auto, wanted) = match &who {
            Reader::Watch(..) => (true, None),
            Reader::Button(to, _) => (false, to.clone()),
        };
        if auto {
            self.clip.reading = false;
        }
        // The copy this one repeats was decided on already.
        if repeat && let Reader::Watch(count, told) = who {
            (self.clip.last_seen, self.clip.told.looked_at) = (count, told);
            self.clip.came = self.clip.came.map(|_| count);
            self.clip.before.again(&read, from, Instant::now());
            return;
        }
        if let Reader::Watch(count, told) = who {
            // (A copy made in the moment the switch was turned on is one to send. Its own look
            // comes too, and finds that it was decided on here.)
            let found = self.clip.found.filter(|(was, _)| *was == count && !newer).map(|(_, recent)| recent);
            if read == Read::Busy {
                let tries = if self.clip.busy.0 == count { self.clip.busy.1 + 1 } else { 1 };
                self.clip.busy = (count, tries);
                if tries < BUSY_TRIES {
                    return; // still unseen: read again on the next tick
                }
                (self.clip.last_seen, self.clip.told.looked_at) = (count, told);
                if self.clip_syncing() && found.is_none() {
                    self.say(
                        "clipboard",
                        "Couldn’t read that copy: another app kept the clipboard busy. Try Send clipboard",
                        Some(format!("busy for {tries} tries")),
                        Some(Tone::Warn),
                    );
                    let why = "Another app kept the clipboard busy".into();
                    self.news(News::NotSynced { why, file: false });
                }
                return;
            }
            (self.clip.last_seen, self.clip.told.looked_at) = (count, told);
            if self.is_own(parts, count) {
                return;
            }
            if let Some(recent) = found {
                self.clip.before.found(&read, parts);
                if let Read::Contents { contents, ours: false, .. } = &read
                    && recent
                    && !contents.is_empty()
                {
                    self.remember_copy(contents, print);
                }
                return;
            }
            // Not a copy that anybody made (§7.3): nothing is sent, in Recent or said
            if self.clip.before.went_back(&read, parts, from.clone(), alone, Instant::now()) {
                // (it was seen when it came first)
                self.clip.came = Some(count);
                return self.tech("clipboard", "back to what was there before a private copy: not a new copy");
            }
            self.clip.came = Some(count);
        }
        // A picture that would go by itself, were it elsewhere: said each time, until its place is open. "Send it now"
        // opens it, as Send clipboard does
        if let Some(why) = waits {
            self.say("clipboard", "A copied picture wasn’t sent by itself", Some(why.clone()), Some(Tone::Dim));
            if self.store.settings().say_not_shared {
                self.news(News::NotSynced { why, file: false });
            }
        }
        // One picture file goes as the picture it is; other files stay for Send clipboard
        let (read, print) = match picture {
            Some(contents) => {
                let print = clip::fingerprint(&contents);
                (Read::Contents { contents, ours: false, beside: browser::Beside::default() }, print)
            }
            None => (read, print),
        };
        let answer = |who: Reader, r: Result<ClipSent, String>| {
            if let Reader::Button(_, reply) = who {
                let _ = reply.send(r);
            }
        };
        let contents = match read {
            Read::Private { marker, source } => {
                // (automatic sync says so once it has stayed: `private_stayed`)
                if auto {
                    return;
                }
                self.clip.answered = Some(read_at);
                let app = from.name(source.as_deref());
                self.say_private(&marker, source.as_deref(), app.as_deref(), None);
                let guessed = clip::Guess::of(&marker);
                let said = match guessed {
                    None => clip::PRIVATE_SAID,
                    Some(clip::Guess::Picture) => clip::PICTURE_SAID,
                    Some(_) => clip::MAYBE_SAID,
                }
                .into();
                let private = Some(PrivateCopy { app, count: read_at, guessed });
                return answer(who, Ok(ClipSent { said, private, ..Default::default() }));
            }
            // Offered as a transfer; automatic sync leaves them alone
            Read::Files(files) => {
                if let Reader::Button(_, reply) = who {
                    let said = match files.len() {
                        0 => "Files are on the clipboard, but they couldn’t be read. Drop them on the window instead."
                            .into(),
                        1 => "1 file on the clipboard".into(),
                        n => format!("{n} files on the clipboard"),
                    };
                    let sent = ClipSent { said: said.clone(), files, ..Default::default() };
                    let _ = reply.send(if sent.files.is_empty() { Err(said) } else { Ok(sent) });
                }
                return;
            }
            Read::Busy => {
                return answer(who, Err("Another app is using the clipboard right now. Try again in a moment.".into()));
            }
            Read::Empty => return answer(who, Err("The clipboard is empty. Copy something first.".into())),
            // Automatic sync never sends back what just arrived.
            Read::Contents { ours: true, .. } if auto => return,
            Read::Contents { contents, .. } if contents.is_empty() => {
                return answer(who, Err("The clipboard is empty. Copy something first.".into()));
            }
            Read::Contents { contents, .. } => contents,
        };
        if auto && let Some(print) = print {
            // Whatever arrived is never sent back out, in any form (§1.1).
            if let Some(from) = self.clip.arrived.iter().find(|(p, _)| *p == print).map(|(_, f)| f.clone()) {
                self.say(
                    "clipboard",
                    format!("Not sent back: it came from {from}"),
                    Some(clip::summary(&contents)),
                    Some(Tone::Dim),
                );
                return;
            }
        }
        // Copied here: in Recent (the owner's round), whether or not it goes anywhere
        if auto {
            self.remember_copy(&contents, print);
        }
        let targets = if auto {
            let to: Vec<_> = self
                .store
                .peers()
                .iter()
                .filter(|p| self.clip_sync_with(&p.id))
                .filter_map(|p| self.link_for(&p.id).map(|l| (p.id.clone(), p.name.clone(), l)))
                .collect();
            if to.is_empty() {
                return;
            }
            Targets { to, away: Vec::new() }
        } else {
            match self.clip_targets(wanted) {
                Ok(t) => t,
                Err(e) => return answer(who, Err(e)),
            }
        };
        if auto && clip::check(&contents).is_err() {
            self.say(
                "clipboard",
                "A copy was too big to sync by itself; Send clipboard sends it as a file",
                Some(clip::summary(&contents)),
                Some(Tone::Dim),
            );
            if matches!(who, Reader::Watch(..)) {
                self.news(News::NotSynced { why: "Too big for the clipboard".into(), file: true });
            }
            return;
        }
        answer(who, self.send_contents(&contents, &targets, auto, false, "Clipboard"))
    }

    /// Details: a private copy that wasn't sent (its app and mark, never what
    /// it holds).
    fn say_private(&mut self, marker: &str, source: Option<&str>, app: Option<&str>, tone: Option<Tone>) {
        let detail = source.map_or_else(|| marker.to_owned(), |s| format!("{marker}, from {s}"));
        if let Some(guess) = clip::Guess::of(marker) {
            return self.say("clipboard", clip::maybe_words(app, guess), Some(detail), tone);
        }
        self.say("clipboard", clip::private_words(app), Some(detail), tone);
    }

    /// A private copy that's still there was made by a person (§7.3). When
    /// copies go somewhere they're told that this one doesn't: a line in
    /// Details (Mission 07 §4.1), and "Not shared" with the app's name and
    /// "Send anyway", every time (Mission 12, item 23).
    fn private_stayed(&mut self, until: Instant) {
        let Some(copy) = self.clip.before.stayed(until) else { return };
        // (Send clipboard was pressed on it: the answer has said so already, and has more ways out)
        if !self.clip_syncing() || self.clip.answered == Some(self.clip.last_seen) {
            return;
        }
        let source = copy.source.as_deref();
        let (app, key) = (copy.from.name(source), copy.from.key(source));
        self.say_private(&copy.marker, source, app.as_deref(), Some(Tone::Dim));
        if !self.store.settings().say_not_shared || clip::in_the_background(key) {
            return;
        }
        let count = self.clip.last_seen;
        self.news(News::NotShared { app, count, guessed: clip::Guess::of(&copy.marker) });
    }

    /// This person's own computers that are there: a private copy goes to no others.
    fn own_targets(&self) -> Result<Targets, String> {
        let own: Vec<DeviceId> =
            self.store.peers().iter().filter(|p| p.trusted && p.yours == Some(true)).map(|p| p.id.clone()).collect();
        if own.is_empty() {
            return Err(
                "A private copy only goes to your own computers. Settings → Devices says which are yours.".into()
            );
        }
        self.clip_targets(Some(own))
    }

    /// Send anyway (Mission 11 §7.2): the private copy with this change count, if
    /// it's still the one that's there, to this person's own computers, marked
    /// private there too. It's read now, at the press; Ithmo never keeps one.
    pub(super) fn cmd_send_private(&mut self, count: u64, reply: Answer<ClipSent>) {
        if let Err(e) = self.own_targets() {
            let _ = reply.send(Err(e));
            return;
        }
        let (io, tx) = (self.cfg.clipboard.clone(), self.internal_tx.clone());
        tokio::task::spawn_blocking(move || {
            let refused = match io.read_marked().filter(|(_, at)| *at == count) {
                Some((Read::Contents { contents, .. }, _)) if !contents.is_empty() => {
                    let _ = tx.blocking_send(Internal::SendPrivate(contents, reply));
                    return;
                }
                Some((Read::Files(_), _)) => "Files go another way: drop them on the window.",
                Some(_) => "There’s nothing left on the clipboard to send.",
                None => COPIED_SINCE,
            };
            let _ = reply.send(Err(refused.into()));
        });
    }

    pub(super) fn send_private(&mut self, contents: &Contents) -> Result<ClipSent, String> {
        let targets = self.own_targets()?;
        self.send_contents(contents, &targets, false, true, "Private copy")
    }

    /// Put on Shelf, for what's on the clipboard now: with `count` only if it's
    /// still that copy. One that was marked private is kept locked.
    pub(super) fn cmd_clip_to_shelf(&mut self, count: Option<u64>, reply: Answer<()>) {
        let (io, tx, held) = (self.cfg.clipboard.clone(), self.internal_tx.clone(), self.held_text());
        let seen = self.seen_of_it();
        tokio::task::spawn_blocking(move || {
            let there = io.change_count();
            let app = seen.app(&*io, there);
            let made = seen.made(&*io, there, app.as_deref());
            let private = matches!(clip::gate(io.read(), made), Read::Private { .. });
            let refused = match io.read_marked().filter(|(_, at)| count.is_none_or(|c| c == *at)) {
                Some((Read::Contents { contents: Contents { text: Some(text), .. }, .. }, _)) if !text.is_empty() => {
                    let private = private || held(&text);
                    let _ = tx.blocking_send(Internal::ShelfAdd { name: String::new(), text, private, reply });
                    return;
                }
                Some(_) => "Only text goes on the Shelf.",
                None => COPIED_SINCE,
            };
            let _ = reply.send(Err(refused.into()));
        });
    }

    /// Would Put on Shelf help? There's text on the clipboard, and a computer to share it with.
    pub(super) fn cmd_can_go_on_shelf(&self, reply: tokio::sync::oneshot::Sender<bool>) {
        let (io, paired) = (self.cfg.clipboard.clone(), self.store.peers().iter().any(|p| p.trusted));
        tokio::task::spawn_blocking(move || {
            let text = |r: Read| matches!(r, Read::Contents { contents, .. } if contents.text.as_deref().is_some_and(|t| !t.is_empty()));
            let _ = reply.send(paired && text(io.read()));
        });
    }

    /// Is this text one that Ithmo held back itself? Nothing on the clipboard
    /// says so (Mission 12, item 24).
    pub(super) fn held_text(&self) -> impl Fn(&str) -> bool + Send + 'static {
        let held = self.clip.before.held();
        move |text| {
            let print = clip::fingerprint(&Contents { text: Some(text.to_owned()), ..Default::default() });
            print.is_some_and(|p| held.contains(&p))
        }
    }

    /// For a look that somebody asked for: what's known of the copy that's there.
    fn seen_of_it(&self) -> Seen {
        let (looked, since) = (self.clip_number(), self.clip.stirred.looked);
        Seen { came: self.clip.came, noticed: self.clip.noticed.clone(), looked, since }
    }

    /// The clipboard's change number at the last look, or when Ithmo began to look.
    fn clip_number(&self) -> u64 {
        let seen = Some(self.clip.last_seen).filter(|seen| *seen != u64::MAX);
        let others = [seen, self.clip.found.map(|f| f.0), self.clip.noticed.as_ref().map(|n| n.0)];
        others.into_iter().flatten().max().unwrap_or_default()
    }

    /// Is this text a private copy that's on the clipboard, or was there a
    /// moment ago? Asks the clipboard: never on the core's task.
    pub(super) fn private_copy(&self) -> impl Fn(&str) -> bool + Send + 'static {
        let (io, held) = (self.cfg.clipboard.clone(), self.held_text());
        move |text| {
            let same = |t: &str| t.split_whitespace().eq(text.split_whitespace());
            let marked = || match io.read_marked() {
                Some((clip::Read::Contents { contents, .. }, _)) => contents.text.as_deref().is_some_and(same),
                _ => false,
            };
            held(text) || io.is_marked() && marked()
        }
    }

    /// Ithmo's own copy, found before it was marked as that? (The same words
    /// copied after that are somebody's copy.)
    fn is_own(&self, parts: Option<Parts>, count: u64) -> bool {
        let Some(own) = self.clip.own else { return false };
        let unmarked = own.marked.map_or(own.since.elapsed() < OWN, |marked| count <= marked);
        unmarked && parts.is_some_and(|p| p.print().or(p.files()) == Some(own.print))
    }

    /// Copy on a delivery puts these files there now (it says so before it does).
    pub(super) fn putting_files(&mut self, print: Print) {
        self.clip.own = Some(Own { print, since: Instant::now(), marked: None });
    }

    /// About to put this on the clipboard.
    fn putting(&mut self, contents: &Contents) {
        self.clip.own = clip::fingerprint(contents).map(|print| Own { print, since: Instant::now(), marked: None });
    }

    /// The Shelf's text box (Mission 04 §4.1): typed or pasted text, sent like
    /// a copy to these devices (None: the remembered choice). Never read from
    /// the clipboard, so a private mark there doesn't apply.
    pub(super) fn cmd_send_text(
        &mut self,
        to: Option<Vec<DeviceId>>,
        text: String,
        private: bool,
    ) -> Result<String, String> {
        if text.trim().is_empty() {
            return Err("Type something to send first.".into());
        }
        let targets = self.clip_targets(to)?;
        let contents = Contents { text: Some(text), ..Default::default() };
        let what = if private { "Private text" } else { "Text" };
        self.send_contents(&contents, &targets, false, private, what).map(|sent| sent.said)
    }

    /// Sends contents to the targets (as a file when over the clipboard
    /// limits); the sentence to show. `what` starts the Details line.
    fn send_contents(
        &mut self,
        contents: &Contents,
        targets: &Targets,
        auto: bool,
        private: bool,
        what: &str,
    ) -> Result<ClipSent, String> {
        if private && clip::check(contents).is_err() {
            // A file would arrive unmarked: never for something private
            return Err("That’s too long to send marked as private.".into());
        }
        if let Err(big) = clip::check(contents) {
            return self.send_clip_as_file(targets, contents, big);
        }
        let summary = if private { format!("private {}", clip::summary(contents)) } else { clip::summary(contents) };
        for (to, name, link) in &targets.to {
            self.clip.next_id += 1;
            let mut msgs = clip::parts(self.clip.next_id, contents, auto);
            for m in &mut msgs {
                if let Msg::Clip { private: p, .. } = m {
                    *p = private;
                }
            }
            let (id, to, name) = (self.clip.next_id, to.clone(), name.clone());
            self.clip_goes(Going { id, to, name, msgs, auto, sent: 0, waited: 0 }, link);
        }
        let to_names: Vec<String> = targets.to.iter().map(|t| t.1.clone()).collect();
        let how = if auto { "synced to" } else { "sent to" };
        self.say("clipboard", format!("{what} {how} {}", names(&to_names)), Some(summary.clone()), None);
        let paste = match targets.to.as_slice() {
            [(id, _, _)] => match self.store.peer(id).map(|p| p.os) {
                Some(crate::model::Os::Windows) => "Paste it there with Ctrl+V.",
                Some(crate::model::Os::Macos) => "Paste it there with ⌘V.",
                _ => "Paste it there as usual.",
            },
            _ => "Paste it there as usual.",
        };
        let away = match targets.away.as_slice() {
            [] => String::new(),
            [one] => format!(" {one} isn’t connected, so it didn’t go there."),
            many => format!(" {} aren’t connected, so it didn’t go there.", names(many)),
        };
        let kept = if private { " It’s marked private there, so clipboard history leaves it." } else { "" };
        let said = format!("Sent to {} ({summary}). {paste}{kept}{away}", names(&to_names));
        Ok(ClipSent { said, to: to_names, ..Default::default() })
    }

    /// Puts a copy on its way, and looks after it until it has arrived.
    fn clip_goes(&mut self, mut going: Going, link: &Link) {
        going.sent += 1;
        self.clip.going.insert(going.to.clone(), going.id);
        let (link, internal) = (link.clone(), self.internal_tx.clone());
        tokio::spawn(async move {
            for m in &going.msgs {
                if link.send(m.clone()).await.is_err() {
                    let _ = internal.send(Internal::ClipCut(Box::new(going))).await;
                    return;
                }
            }
            if !link.delivered(ARRIVES_WITHIN).await {
                let _ = internal.send(Internal::ClipCut(Box::new(going))).await;
            }
        });
    }

    /// The connection closed before a copy had arrived. It goes again, once, if
    /// there's another within a few seconds and nothing newer went there; else
    /// that it didn't arrive is said: whoever copied it was told that it's sent.
    pub(super) fn on_clip_cut(&mut self, mut going: Going) {
        let wanted = self.trusts(&going.to) && (!going.auto || self.clip_sync_with(&going.to));
        if self.clip.going.get(&going.to) != Some(&going.id) || !wanted {
            return;
        }
        if going.sent < 2 {
            if let Some(link) = self.link_for(&going.to) {
                self.tech("clipboard", format!("the connection to {} went under a copy: sent again", going.name));
                return self.clip_goes(going, &link);
            }
            if going.waited < 10 {
                going.waited += 1;
                let internal = self.internal_tx.clone();
                tokio::spawn(async move {
                    tokio::time::sleep(Duration::from_secs(1)).await;
                    let _ = internal.send(Internal::ClipCut(Box::new(going))).await;
                });
                return;
            }
        }
        self.clip.going.remove(&going.to);
        let why = format!("The connection to {} went while it was on its way", going.name);
        self.say("clipboard", format!("A copy didn’t arrive on {}", going.name), Some(why.clone()), Some(Tone::Warn));
        self.news(News::NotSynced { why, file: false });
    }

    /// Over the clipboard limits: the same contents as a file transfer.
    fn send_clip_as_file(&mut self, targets: &Targets, c: &Contents, big: TooBig) -> Result<ClipSent, String> {
        let (file, bytes, what, size) = match big {
            TooBig::Image(n) => ("Clipboard image.png", c.png.clone().unwrap_or_default(), "image", n),
            TooBig::Text(n) => ("Clipboard text.txt", c.text.clone().unwrap_or_default().into_bytes(), "text", n),
        };
        let dir: PathBuf = self.cfg.data_dir.join("clipboard-out");
        let path = dir.join(file);
        std::fs::create_dir_all(&dir)
            .and_then(|_| std::fs::write(&path, &bytes))
            .map_err(|e| format!("Couldn’t prepare the file to send: {e}"))?;
        let peers: Vec<DeviceId> = targets.to.iter().map(|t| t.0.clone()).collect();
        let results = self.cmd_send_many(peers, vec![path]);
        let started: Vec<String> = results
            .iter()
            .filter(|(_, r)| r.is_ok())
            .filter_map(|(id, _)| self.store.peer(id).map(|p| p.name.clone()))
            .collect();
        if started.is_empty() {
            return Err(results.into_iter().find_map(|(_, r)| r.err()).unwrap_or_default());
        }
        self.say(
            "clipboard",
            format!("The {what} was too big for a clipboard, so it’s going as a file"),
            Some(clip::size(size)),
            None,
        );
        let said = format!(
            "The {what} is {}, too big for a clipboard, so it’s being sent to {} as a file instead ({file}).",
            clip::size(size),
            names(&started)
        );
        Ok(ClipSent { said, to: started, as_file: true, ..Default::default() })
    }

    /// A clipboard part from a trusted link.
    pub(super) fn on_clip_part(&mut self, link: &Link, msg: Msg) {
        let Msg::Clip { id, n, of, auto, data, private } = msg else { return };
        let lid = link.id();
        if n == 0 {
            match Assembly::new(id, of, auto) {
                Ok(a) => {
                    self.clip.incoming.insert(lid, a);
                }
                Err(e) => {
                    return self.say(
                        "clipboard",
                        "Refused an incoming clipboard",
                        Some(e.to_string()),
                        Some(Tone::Warn),
                    );
                }
            }
        }
        let Some(a) = self.clip.incoming.get_mut(&lid) else { return };
        match a.push(id, n, &data) {
            Ok(None) => {}
            Ok(Some(contents)) => {
                self.clip.incoming.remove(&lid);
                let peer = link.info().hello.id.clone();
                let from =
                    self.store.peer(&peer).map(|p| p.name.clone()).unwrap_or_else(|| link.info().hello.name.clone());
                // An automatic copy only from a computer marked as yours: someone
                // else's copies don't land on this clipboard by themselves
                // (sent by hand, they do)
                if auto && !self.store.peer(&peer).is_some_and(|p| p.trusted && p.yours == Some(true)) {
                    self.say(
                        "clipboard",
                        format!("Didn’t take the clipboard {from} shared by itself: it’s someone else’s computer"),
                        Some(clip::summary(&contents)),
                        Some(Tone::Dim),
                    );
                    return;
                }
                // Receiving needs no switch (§2.6); a pause here still holds it.
                if auto && self.clip_paused() {
                    self.say(
                        "clipboard",
                        format!("Didn’t take the clipboard {from} shared by itself: sharing is paused here"),
                        Some(clip::summary(&contents)),
                        Some(Tone::Dim),
                    );
                    return;
                }
                // The same copy once more, on another connection: it's here already, and
                // something newer may have been copied since
                if let Some(print) = clip::fingerprint(&contents) {
                    let again = |&(was, what, on, at): &(u64, [u8; 16], LinkId, Instant)| {
                        (was, what) == (id, print) && on != lid && at.elapsed() < COMES_AGAIN
                    };
                    if self.clip.took.get(&peer).is_some_and(again) {
                        return self.tech("clipboard", format!("{from} sent the same copy again: it was here already"));
                    }
                    self.clip.took.insert(peer.clone(), (id, print, lid, Instant::now()));
                }
                // Incoming always goes to the clipboard (Mission 05 §3.1: the
                // old "Shelf only" choice is gone; the Shelf is only what you
                // put there).
                self.putting(&contents);
                let (io, tx) = (self.cfg.clipboard.clone(), self.internal_tx.clone());
                tokio::task::spawn_blocking(move || {
                    let written = if private { io.write_private(&contents) } else { io.write(&contents) };
                    let written = written.map_err(|e| e.to_string());
                    let _ = tx.blocking_send(Internal::ClipWritten {
                        from,
                        from_id: peer,
                        contents,
                        auto,
                        private,
                        written,
                    });
                });
            }
            Err(e) => {
                self.clip.incoming.remove(&lid);
                self.say("clipboard", "Refused an incoming clipboard", Some(e.to_string()), Some(Tone::Warn));
            }
        }
    }

    pub(super) fn on_clip_written(
        &mut self,
        from: String,
        from_id: DeviceId,
        contents: Contents,
        auto: bool,
        private: bool,
        written: Result<u64, String>,
    ) {
        let count = match written {
            Ok(c) => c,
            Err(e) => {
                self.on_clip_copied(None, There::Unknown);
                self.say(
                    "clipboard",
                    format!("Couldn’t put what {from} sent on the clipboard. Send it again"),
                    Some(e.to_string()),
                    Some(Tone::Err),
                );
                return;
            }
        };
        // Our own write: automatic sync must not send it back, and neither
        // anything with the same words copied from it later (§1.1).
        self.on_clip_copied(Some(count), There::of(&contents, private));
        if let Some(print) = clip::fingerprint(&contents) {
            self.arrived(print, from.clone());
        }
        self.shelve(from, Some(from_id), contents, auto, true, private);
    }

    /// Puts an arrived item on the Shelf (and says so). Private text shows no
    /// preview, here or in the pop-up.
    fn shelve(
        &mut self,
        from: String,
        from_id: Option<DeviceId>,
        contents: Contents,
        // Sent by automatic sync (it used to decide whether to notify)
        _auto: bool,
        pasted: bool,
        private: bool,
    ) {
        let (summary, preview) = if private {
            (format!("private {}", clip::summary(&contents)), "Private text".to_owned())
        } else {
            (clip::summary(&contents), clip::preview(&contents))
        };
        let where_ = if pasted { "ready to paste" } else { "on the Shelf" };
        let what = if private { "Private text" } else { "Clipboard" };
        self.say("clipboard", format!("{what} from {from}, {where_}"), Some(summary.clone()), None);
        // Ready to paste is expected: a line in Details, no notice (Mission 07 §4.6)
        // A private copy is never in Recent (the owner's round)
        if private {
            self.dirty = true;
            return;
        }
        self.clip.next_id += 1;
        let thumb = contents.png.as_deref().and_then(clip::thumbnail);
        let print = clip::fingerprint(&contents);
        let entry = Entry {
            id: ClipId(self.clip.next_id),
            from,
            from_id,
            at_ms: now_ms(),
            kind: clip::kind(&contents),
            summary,
            preview,
            contents: Some(contents),
            pasted,
            private,
            thumb,
            print,
        };
        self.push_recent(entry);
    }

    /// Copied on this computer: at the top of Recent ("From this Mac"),
    /// moved up if it was there already. Kept in memory only.
    fn remember_copy(&mut self, contents: &Contents, print: Option<[u8; 16]>) {
        self.clip.next_id += 1;
        let entry = Entry {
            id: ClipId(self.clip.next_id),
            from: self.store.settings().device_name.clone(),
            from_id: Some(self.identity.device_id.clone()),
            at_ms: now_ms(),
            kind: clip::kind(contents),
            summary: clip::summary(contents),
            preview: clip::preview(contents),
            contents: Some(contents.clone()),
            pasted: true,
            private: false,
            thumb: contents.png.as_deref().and_then(clip::thumbnail),
            print,
        };
        self.push_recent(entry);
    }

    /// At the top of Recent: the same contents further down go (it moved up),
    /// then Recent's rules, and the memory budget.
    fn push_recent(&mut self, entry: Entry) {
        if let Some(print) = entry.print {
            self.clip.history.retain(|e| e.print != Some(print));
        }
        self.clip.history.push_front(entry);
        keep_recent(&mut self.clip.history, now_ms());
        // Big items are let go (oldest first) beyond the memory budget.
        let mut kept = 0usize;
        for e in self.clip.history.iter_mut() {
            let size = e.contents.as_ref().map_or(0, |c| clip::text_bytes(c) + c.png.as_ref().map_or(0, Vec::len));
            kept += size;
            if kept > KEEP_BYTES {
                e.contents = None;
            }
        }
        self.dirty = true;
    }

    /// Put on Shelf from Recently received (text only).
    pub(super) fn shelf_put_received(&mut self, id: ClipId) -> Result<(), String> {
        let Some((text, private)) = self
            .clip
            .history
            .iter()
            .find(|e| e.id == id)
            .and_then(|e| e.contents.as_ref().and_then(|c| c.text.clone()).map(|t| (t, e.private)))
        else {
            return Err("Only text goes on the Shelf, and that item isn’t kept any more.".into());
        };
        self.shelf_add_as(String::new(), text, private, true)
    }

    /// Save as file, for an image in Recently received: into the received
    /// files folder, so nobody digs through screenshot folders.
    pub(super) fn save_clip_image(&mut self, id: ClipId, name: &str) -> Result<String, String> {
        let Some(png) = self.clip.history.iter().find(|e| e.id == id).and_then(|e| e.contents.as_ref()?.png.clone())
        else {
            return Err("That image isn’t kept any more.".into());
        };
        let dir = self.store.settings().receive_dir.clone();
        std::fs::create_dir_all(&dir).map_err(|e| format!("Couldn’t open {}: {e}", dir.display()))?;
        // The window names it in local time ("Clipboard image 2026-11-21
        // 17.20"); made safe here, a .png, never a path.
        let target = crate::fsafe::Target::current();
        let base = name.rsplit(['/', '\\']).next().unwrap_or("").trim().trim_end_matches(".png");
        let base = if base.is_empty() { "Clipboard image" } else { base };
        let file = crate::fsafe::sanitize(&format!("{base}.png"), target).name;
        let mut path = dir.join(&file);
        let mut n = 2;
        while path.exists() {
            path = dir.join(crate::fsafe::numbered_fitting(&file, n, false, target));
            n += 1;
        }
        std::fs::write(&path, png).map_err(|e| format!("Couldn’t save it: {e}"))?;
        self.say("clipboard", "Saved a clipboard image as a file", Some(path.display().to_string()), None);
        Ok(path.display().to_string())
    }

    /// "Send as a file", for text that's too long for the Shelf: a file made
    /// here, to be sent from here. Its path. (Private text never comes this
    /// way: the window has no such key for it.)
    pub(super) fn text_file(&self, name: &str, text: &str) -> Result<String, String> {
        let dir = texts_out(&self.cfg.data_dir);
        old_texts_go(&dir, TEXTS_STAY);
        // The window names it in local time ("Note 2026-12-24 07.15.00"); made
        // safe here, a .txt, never a path.
        let target = crate::fsafe::Target::current();
        let base = name.rsplit(['/', '\\']).next().unwrap_or("").trim().trim_end_matches(".txt");
        let file = crate::fsafe::sanitize(&format!("{}.txt", if base.is_empty() { "Note" } else { base }), target).name;
        let mut path = dir.join(&file);
        let mut n = 2;
        while path.exists() {
            path = dir.join(crate::fsafe::numbered_fitting(&file, n, false, target));
            n += 1;
        }
        let made = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, text));
        match made {
            Ok(()) => Ok(path.display().to_string()),
            Err(e) if crate::transfer::is_disk_full(&e) => Err("There’s no room left on this disk.".into()),
            Err(e) => Err(e.to_string()),
        }
    }

    /// All of an item in Recent, to look at. One that's private is never shown.
    pub(super) fn cmd_clip_read(&self, id: ClipId, reply: Answer<clip::Whole>) {
        let Some(contents) =
            self.clip.history.iter().find(|e| e.id == id && !e.private).and_then(|e| e.contents.clone())
        else {
            let _ = reply.send(Err("That item isn’t kept any more.".into()));
            return;
        };
        // (a large picture takes a moment)
        tokio::task::spawn_blocking(move || {
            let _ = reply.send(Ok(clip::Whole::of(&contents)));
        });
    }

    /// Copy again (from the history).
    pub(super) fn cmd_copy_clip(&mut self, id: ClipId, reply: tokio::sync::oneshot::Sender<Result<(), String>>) {
        let Some((contents, private)) =
            self.clip.history.iter().find(|e| e.id == id).and_then(|e| e.contents.clone().map(|c| (c, e.private)))
        else {
            let _ = reply.send(Err("That item isn’t kept any more.".into()));
            return;
        };
        self.copy_own(contents, private, reply);
    }

    /// Writes the clipboard on this computer's own behalf (Copy on the Shelf,
    /// Copy technical log): automatic sync must not send it on.
    pub(super) fn copy_own(
        &mut self,
        contents: Contents,
        private: bool,
        reply: tokio::sync::oneshot::Sender<Result<(), String>>,
    ) {
        self.putting(&contents);
        let io = self.cfg.clipboard.clone();
        let tx = self.internal_tx.clone();
        tokio::task::spawn_blocking(move || {
            let written = if private { io.write_private(&contents) } else { io.write(&contents) };
            let written = written.map_err(|e| format!("Couldn’t put it on the clipboard: {e}"));
            let there = There::of(&contents, private);
            let _ = tx.blocking_send(Internal::ClipCopied(written.as_ref().ok().copied(), there));
            let _ = reply.send(written.map(|_| ()));
        });
    }

    /// Ithmo's own write is there and marked (or it failed): automatic sync
    /// doesn't send it on.
    pub(super) fn on_clip_copied(&mut self, count: Option<u64>, there: There) {
        let Some(c) = count else { return self.clip.own = None };
        self.clip.ignore = Some(c);
        self.clip.last_seen = c;
        self.clip.told.looked_at = self.clip.told.heard.count();
        self.clip.before.wrote(there);
        if let Some(own) = &mut self.clip.own {
            own.marked = Some(c);
        }
    }

    /// Copy on a delivery put this picture there, beside its file: a part of what's Ithmo's
    /// own. It came from another computer, so it never goes back either, however late a
    /// dictation app puts it there again (Mission 12, item 3).
    pub(super) fn on_picture_beside(&mut self, count: u64, picture: Print, from: Option<String>) {
        if self.clip.ignore == Some(count) {
            self.clip.before.wrote_beside(picture);
        }
        if let Some(from) = from {
            self.arrived(picture, from);
        }
    }

    /// Never sent back out (§1.1).
    fn arrived(&mut self, print: Print, from: String) {
        self.clip.arrived.retain(|(p, _)| *p != print);
        self.clip.arrived.push_front((print, from));
        self.clip.arrived.truncate(ARRIVED_KEPT);
    }

    pub(super) fn cmd_remove_clip(&mut self, id: ClipId) {
        let before = self.clip.history.len();
        self.clip.history.retain(|e| e.id != id);
        if self.clip.history.len() < before {
            self.say("clipboard", "Took an item off the Shelf", None, Some(Tone::Dim));
            self.dirty = true;
        }
    }

    /// No longer paired: what the device sent leaves the Shelf too.
    pub(super) fn forget_clips_from(&mut self, id: &DeviceId, name: &str) {
        let before = self.clip.history.len();
        self.clip.history.retain(|e| e.from_id.as_ref() != Some(id));
        let gone = before - self.clip.history.len();
        if gone > 0 {
            let items = if gone == 1 { "1 item".to_owned() } else { format!("{gone} items") };
            self.say("clipboard", format!("Cleared {items} from {name} off the Shelf"), None, Some(Tone::Dim));
            self.dirty = true;
        }
    }

    pub(super) fn cmd_clear_clips(&mut self) {
        self.clip.history.clear();
        self.say("clipboard", "Cleared the Shelf", None, Some(Tone::Dim));
        self.dirty = true;
    }

    // ---- automatic sync ------------------------------------------------------

    /// This computer agreed to sync with `id`.
    /// Only to a computer marked as yours (the owner's round): someone
    /// else's gets the clipboard only by hand.
    fn clip_mine(&self, id: &DeviceId) -> bool {
        self.store.peer(id).is_some_and(|p| p.trusted && p.clip_sync && p.yours == Some(true))
    }

    /// This computer's copies go to `id` by themselves: its switch is on,
    /// and it isn't paused here.
    pub(super) fn clip_sync_with(&self, id: &DeviceId) -> bool {
        self.clip_mine(id) && !self.clip_paused()
    }

    fn clip_paused(&self) -> bool {
        match self.clip.pause {
            Some(Pause::Until(until, _)) => Instant::now() < until,
            Some(Pause::Restart) => true,
            None => false,
        }
    }

    /// Watching while sync runs with someone who's connected.
    /// From now on: what's on the clipboard at this moment isn't sent. It's
    /// looked at once all the same: a dictation may go back to it.
    fn clip_from_now_on(&mut self) {
        self.clip.stirred = Stirred { now: true, ..Default::default() };
        let count = self.cfg.clipboard.change_count();
        self.clip.found = Some((count, false));
        self.clip.came = self.clip.came.filter(|came| *came == count);
        self.clip.last_seen = u64::MAX;
    }

    /// The clipboard is looked at whenever it isn't paused here: Recent
    /// shows what was copied here too (the owner's round), and copies go to
    /// the computers that share it.
    pub(super) fn clip_watching(&self) -> bool {
        !self.clip_paused()
    }

    /// While it's paused a Mac's clipboard isn't read, but its number is watched as ever: nothing there
    /// says afterwards which app a copy is from, and Send clipboard has to know (`browser::Made`).
    /// Windows says so itself.
    pub(super) fn clip_noticing(&self) -> bool {
        self.clip_paused() && !self.cfg.clipboard.knows_whose()
    }

    pub(super) fn clip_notice(&mut self) {
        self.clip.stirred.soon = false;
        let count = self.cfg.clipboard.change_count();
        let since = std::mem::replace(&mut self.clip.stirred.looked, Instant::now());
        if count != self.clip_number() {
            self.clip.noticed = Some((count, whose(&*self.cfg.clipboard, since)));
        }
    }

    /// Copies go somewhere by themselves right now: a connected computer
    /// shares this clipboard. The "not synced" notices are only for then.
    fn clip_syncing(&self) -> bool {
        self.store.peers().iter().any(|p| self.clip_sync_with(&p.id) && self.link_for(&p.id).is_some())
    }

    /// Every second: a pause that's over ends, and Recent lets go of what's
    /// older than a day.
    pub(super) fn clip_tick(&mut self) {
        if keep_recent(&mut self.clip.history, now_ms()) {
            self.dirty = true;
        }
        if let Some(Pause::Until(until, _)) = self.clip.pause
            && Instant::now() >= until
        {
            self.clip.pause = None;
            self.clip_from_now_on();
            self.say("clipboard", "Clipboard sync is running again after the pause", None, None);
            self.dirty = true;
        }
    }

    /// (tests)
    pub(super) fn clip_was_quiet(&mut self, since: Duration) {
        let long_ago = Instant::now().checked_sub(since);
        self.clip.stirred.at = long_ago.unwrap_or(self.clip.stirred.at);
    }

    /// How long until the next look at the clipboard.
    pub(super) fn clip_next_look(&self) -> Duration {
        if self.clip.stirred.soon {
            return LOOKS_AFTER;
        }
        next_look(self.clip.told.by.is_some(), self.clip.stirred.at.elapsed())
    }

    /// Asks the system to say when the clipboard changes, where it can.
    pub(super) fn listen_to_clipboard(&mut self) {
        // (a Mac: from here on the system tells which app comes to the front)
        let _ = self.cfg.clipboard.fronts_since(Instant::now());
        let heard = self.clip.told.heard.clone();
        let told = self.cfg.clipboard.tell(Box::new(move || heard.heard()));
        match told {
            Some(Ok(by)) => self.clip.told.by = Some(by),
            Some(Err(e)) => self.tech("clipboard", format!("the system doesn't tell of its changes: {e}")),
            None => {}
        }
    }

    /// The system told of a change: when to look, if that isn't booked yet.
    pub(super) fn clip_told(&mut self) -> Option<Duration> {
        (!std::mem::replace(&mut self.clip.told.booked, true)).then_some(LOOKS_AFTER)
    }

    /// The next look was booked before this: it's due now (asked once).
    pub(super) fn clip_look_now(&mut self) -> bool {
        std::mem::take(&mut self.clip.stirred.now)
    }

    pub(super) fn clip_watch(&mut self) {
        self.clip.told.booked = false;
        if self.clip.reading {
            return;
        }
        let told = self.clip.told.heard.count();
        let count = self.cfg.clipboard.change_count();
        let now = Instant::now();
        let seen_already = std::mem::take(&mut self.clip.stirred.soon);
        let before = self.clip.stirred.looked;
        if count == self.clip.last_seen {
            self.clip.stirred.looked = now;
        }
        // A private copy that has stayed long enough is said, though another one is there by now. So
        // long it was there for certain: Windows says at once when it goes, a Mac was looked at before
        let gone = if self.clip.told.by.is_some() { now.checked_sub(LOOKS_AFTER) } else { Some(before) };
        self.private_stayed(if count == self.clip.last_seen { now } else { gone.unwrap_or(before) });
        if count == self.clip.last_seen {
            return;
        }
        self.clip.stirred.at = Instant::now();
        if self.clip.ignore == Some(count) {
            (self.clip.last_seen, self.clip.told.looked_at) = (count, told);
            return;
        }
        // On a Mac: whose it is, now; and what it is, once it's all there
        let new = self.clip.found.is_none_or(|(was, _)| was != count);
        if new && !self.cfg.clipboard.knows_whose() {
            if self.clip.noticed.as_ref().is_none_or(|(at, _)| *at != count) {
                self.clip.noticed = Some((count, whose(&*self.cfg.clipboard, before)));
            }
            if !seen_already {
                self.clip.stirred.soon = true;
                return;
            }
        }
        // Not seen until it's read (or given up on): a busy clipboard is
        // tried again on the next ticks (Mission 05 §1.9).
        self.clip.reading = true;
        self.read_clipboard(Reader::Watch(count, told));
    }

    /// "Send my copies to <device>" on or off (Mission 08 §2.6). Answers the
    /// pairing question too. Nothing is sent to the other computer about it.
    pub(super) fn set_clip_sync(&mut self, id: &DeviceId, on: bool, now: u64) {
        let Some(p) = self.store.peer(id).filter(|p| p.trusted).cloned() else { return };
        let at = now.max(p.clip_sync_at + 1);
        if let Err(e) =
            self.store.set_clip_sync(id, on, at).and_then(|_| self.store.update_peer(id, |t| t.clip_asked = true))
        {
            self.say("error", "Couldn’t save the settings", Some(e.to_string()), Some(Tone::Err));
            return;
        }
        if on {
            self.clip_from_now_on();
        }
        let state = if on {
            format!("Sharing your clipboard with {}", p.name)
        } else {
            format!("Not sharing your clipboard with {}", p.name)
        };
        self.say("clipboard", state, None, None);
        self.dirty = true;
    }

    /// "Not now" to the pairing question: asked once, the switch stays off.
    pub(super) fn clip_not_now(&mut self, id: &DeviceId) {
        if let Err(e) = self.store.update_peer(id, |t| t.clip_asked = true) {
            self.say("error", "Couldn’t save the settings", Some(e.to_string()), Some(Tone::Err));
        }
        self.dirty = true;
    }

    /// "Turn off clipboard sync": this computer stops sending to every device.
    pub(super) fn clip_sync_off_all(&mut self) {
        let ids: Vec<DeviceId> =
            self.store.peers().iter().filter(|p| p.trusted && p.clip_sync).map(|p| p.id.clone()).collect();
        for id in ids {
            self.set_clip_sync(&id, false, now_ms());
        }
        self.dirty = true;
    }

    /// At start: the switch was left off (Mission 10 §3.1), so it still is.
    /// What's on the clipboard was copied before Ithmo was opened.
    pub(super) fn restore_clip_switch(&mut self) {
        self.clip.found = Some((self.cfg.clipboard.change_count(), true));
        if self.store.settings().clipboard_off {
            self.clip.pause = Some(Pause::Restart);
        }
    }

    /// Pause here: `None` is the switch turned off, with no end (kept across
    /// restarts since Mission 10 §3.1; it used to end when Ithmo restarted).
    pub(super) fn pause_clip_sync(&mut self, wait: Option<Duration>) {
        // a timed pause over a switch that is off would end by itself and leave it off in the
        // file only: it stays off, as it is
        if wait.is_some() && self.store.settings().clipboard_off {
            return;
        }
        if wait.is_none()
            && let Err(e) = self.store.update_settings(|s| s.clipboard_off = true)
        {
            // privacy-relevant: said, not only logged (it would be on again after a restart)
            self.say(
                "clipboard",
                "Couldn’t save the clipboard switch",
                Some(format!("{e}; it will be on again after a restart")),
                Some(Tone::Warn),
            );
        }
        self.clip.pause = Some(match wait {
            Some(d) => Pause::Until(Instant::now() + d, now_ms() + d.as_millis() as u64),
            None => Pause::Restart,
        });
        let until = match wait {
            Some(d) => format!("for {} minutes", d.as_secs().div_ceil(60)),
            None => "(switched off)".to_owned(),
        };
        self.say(
            "clipboard",
            format!("Clipboard sync paused {until}"),
            Some("only on this computer; nobody’s choice changes".into()),
            None,
        );
        self.dirty = true;
    }

    pub(super) fn resume_clip_sync(&mut self) {
        if self.store.settings().clipboard_off
            && let Err(e) = self.store.update_settings(|s| s.clipboard_off = false)
        {
            self.say("clipboard", "Couldn’t save the clipboard switch", Some(e.to_string()), Some(Tone::Warn));
        }
        if self.clip.pause.take().is_some() {
            self.clip_from_now_on();
            self.say("clipboard", "Clipboard sync is running again", None, None);
            self.dirty = true;
        }
    }

    /// A paired device's clipboard state, for its row in the window.
    pub(super) fn clip_peer_view(&self, id: &DeviceId) -> Option<ClipPeerView> {
        let p = self.store.peer(id).filter(|p| p.trusted)?;
        let yours = p.yours == Some(true);
        Some(ClipPeerView { mine: p.clip_sync && yours, ask: !p.clip_asked && yours, to: p.clip_to })
    }

    /// When the pause ends (unix ms), or 0 for "until Ithmo restarts".
    pub(super) fn clip_pause_view(&self) -> Option<u64> {
        match self.clip.pause {
            Some(Pause::Until(until, ms)) if Instant::now() < until => Some(ms),
            Some(Pause::Restart) => Some(0),
            _ => None,
        }
    }

    pub(super) fn forget_clip_link(&mut self, id: LinkId) {
        self.clip.incoming.remove(&id);
    }
}

#[cfg(test)]
mod recent_tests {
    use super::*;

    /// What was sent as a file doesn't lie around for ever, and it isn't gone
    /// while History can still send it again.
    #[test]
    fn a_text_sent_as_a_file_goes_after_a_week() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Note.txt");
        std::fs::write(&file, "a long note").unwrap();
        old_texts_go(dir.path(), TEXTS_STAY);
        assert!(file.exists(), "it was sent a moment ago");
        std::thread::sleep(Duration::from_millis(50));
        old_texts_go(dir.path(), Duration::from_millis(10));
        assert!(!file.exists(), "its time is over");
        // (nothing was ever sent so: there's no folder, and that's fine)
        old_texts_go(&dir.path().join("not there"), TEXTS_STAY);
    }

    #[test]
    fn a_mac_is_asked_twice_a_second_always_and_windows_says_it_itself() {
        // (Mission 12, item 3. It was once a second after two quiet minutes, Mission 11 §12.5)
        for quiet in [0, 119, 120, 100_000].map(Duration::from_secs) {
            assert_eq!(next_look(false, quiet), WATCH_EVERY);
        }
        assert_eq!(next_look(true, Duration::from_secs(9)), WATCH_EVERY, "a private one may still have to be said");
        assert_eq!(next_look(true, STIRRED), Duration::from_secs(60));
    }

    fn entry(id: u64, at_ms: u64) -> Entry {
        Entry {
            id: ClipId(id),
            from: "Desk PC".into(),
            from_id: None,
            at_ms,
            contents: None,
            kind: "text",
            summary: String::new(),
            preview: format!("item {id}"),
            pasted: true,
            private: false,
            thumb: None,
            print: None,
        }
    }

    #[test]
    fn recent_keeps_seven_and_lets_go_after_a_day() {
        let now = 10 * clip::HISTORY_MS;
        let mut h: VecDeque<Entry> = (0..9).map(|i| entry(i, now - i * 1000)).collect();
        assert!(keep_recent(&mut h, now), "the 8th and 9th go");
        assert_eq!(h.len(), clip::HISTORY);
        assert_eq!(h.front().map(|e| e.id), Some(ClipId(0)), "newest first");
        // A day later than the newest, everything has gone
        assert!(keep_recent(&mut h, now + clip::HISTORY_MS));
        assert!(h.is_empty());
        // Just under a day: it stays
        let mut h: VecDeque<Entry> = [entry(1, now)].into();
        assert!(!keep_recent(&mut h, now + clip::HISTORY_MS - 1));
        assert_eq!(h.len(), 1);
    }
}
