//! Transfers on the node: offer → accept → stream → done. Any number at
//! once across devices, at most one active (preparing, offered, running or
//! paused) per device (Mission 04 §3). Every command names its transfer.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::watch;

use super::{Internal, Node};
use crate::consts::{APP_NAME, INCOMING_DIR};
use crate::events::{
    Asks, Block, Direction, Event, ItemView, LinkKind, ListedItem, PausedBy, ProgressView, ResultView, TakenName, Tone,
    TransferPhase, TransferView,
};
use crate::ids::HistoryId;
use crate::model::{DeviceId, DeviceKind, Incoming, Os};
use crate::news::News;
use crate::proto::{self, CancelReason, DeclineReason, ItemKind, Msg, Offer, Summary, TransferId};
use crate::transfer::cover::{self, Cover};
use crate::transfer::estimate::{Amount, Estimator, usual};
use crate::transfer::journal::{Began, Ending, InState, OutState, Saved};
use crate::transfer::left_out::{self, Left, Missed, Seen};
use crate::transfer::plan::{self, Planned};
use crate::transfer::shown::Shown;
use crate::transfer::{Failure, LISTED, Progress, ProgressState, SPACE_MARGIN, changing_words, recv};

pub(super) struct Transfer {
    pub tid: TransferId,
    pub dir: Direction,
    pub peer: DeviceId,
    pub peer_name: String,
    pub link: Option<crate::net::link::LinkId>,
    pub offer: Option<Offer>,
    pub planned: Option<Arc<Planned>>,
    /// Sender: what was dropped, so a blocked send can start again.
    pub paths: Vec<PathBuf>,
    pub phase: TransferPhase,
    pub block: Option<Block>,
    pub auto_accepted: bool,
    started: Instant,
    elapsed: Option<Duration>,
    pub cancel: Option<watch::Sender<bool>>,
    cancelled_here: bool,
    pub progress: Progress,
    pub(super) result: Option<ResultView>,
    /// What of it should have gone and didn't (Mission 12 §37).
    pub missed: Missed,
    pub failure: Option<String>,
    pub link_kind: Option<LinkKind>,
    /// Speed and time left. It starts measuring again with every run, so a
    /// resume's jump never counts as speed.
    estimate: Option<Estimator>,
    /// The time base for `estimate`.
    created: Instant,
    /// The phase, whether a person paused it, and since when both are so.
    stood: ((TransferPhase, bool), Instant),
    /// When 10 % and 90 % of the bytes had moved (speed over the middle 80 %,
    /// the way the brief measures it).
    marks: (Option<Instant>, Option<Instant>),
    /// Keeps the computer from idle sleep while it runs, and for a while when
    /// its connection has gone (`let_sleep`).
    pub awake: Option<portal_sys::power::KeepAwake>,
    /// Unix seconds when it paused (it continues when the device is back).
    pub paused_at: Option<u64>,
    /// Time spent paused, left out of the elapsed time.
    paused_for: Duration,
    /// Receiver: checking what already arrived before continuing.
    pub resuming: bool,
    /// When this side last asked to continue (asked again until answered).
    pub asked: Option<Instant>,
    /// Receiver: the sender asked what already arrived while bytes were coming (`resume::out_of_step`).
    pub asked_amid: Option<super::resume::Amid>,
    /// Receiver: the `resume_from` it sent, repeated if the sender asks again.
    pub resume_from: Option<Msg>,
    /// Sender: the receiver asked to continue on a new link while the run
    /// on the old one was still ending: (link, where to start, bytes it has).
    pub pending: Option<(crate::net::link::LinkId, crate::transfer::send::Start, u64)>,
    /// Sentences for the done screen (a file sent again, say).
    pub notes: Vec<String>,
    /// Bytes that had already arrived when it last continued after a pause.
    pub kept: Option<u64>,
    /// Receiver: the folder its files are saved in (said before they arrive)
    pub save_to: Option<PathBuf>,
    /// Receiver, done: what it saved, by path (Copy, Mission 11 §4.2).
    pub things: Vec<crate::transfer::put_away::Thing>,
    /// …and what of the offer it couldn't, by name: it was gone before that.
    pub unsaved: Vec<String>,
    /// Its line in History.
    pub line: Option<HistoryId>,
    /// Many at once, straight into one folder of their own (Mission 11 §4.5).
    pub own_folder: Option<PathBuf>,
    /// Receiver: more than fifty loose things, and they go into one folder (Mission 12 §15). Said while they come.
    pub one_folder: bool,
    /// What a folder of their own is called, or would be.
    pub folder_name: String,
    /// What Received asks about where it is (§4.5, §8.2).
    pub put_away: Option<super::put_away::PutAway>,
    /// It can't go on by itself: what it asks the person here (Mission 11
    /// §2.7). When what's left to send is gone: where to look again.
    pub asks: Option<Asks>,
    pub gone_from: Option<crate::transfer::send::Start>,
    /// The other computer asks the person there (an older version: it was quit
    /// or crashed, and waits for its Continue).
    pub waiting_there: bool,
    /// …said on a connection that has gone since: asked once more on this one.
    pub ask_anyway: bool,
    /// Somebody looks whether what it waits for is back, and hasn't said so yet.
    pub looking: bool,
    /// The file it waits for here, because it's only in the cloud.
    pub cloud: crate::transfer::shown::FromCloud,
    /// Files that are only there come first, all of them (Mission 12 §36): what's shown of that, what this
    /// send waits for, and what didn't come while its person is asked.
    pub from_cloud: super::cloud::Shows,
    pub coming: crate::transfer::send::Waiting,
    pub not_here: Vec<(usize, plan::Behind)>,
    /// What was added to it, and what somebody took off again (Mission 12 §17).
    pub added: super::take_off::Added,
    pub off: crate::transfer::send::Off,
    /// Loaded at the start and not run since; its last run ended in a crash.
    pub from_before: bool,
    pub crashed: bool,
    /// It hasn't run yet since Ithmo was opened: that it does is on the drive
    /// before it begins (`journal::Began`).
    pub fresh: bool,
    /// Where the last run began, and when this send's place was last noted.
    pub began: Option<Began>,
    pub noted: Option<(Instant, u64)>,
    /// False while the bytes kept are a guess (a sender after a crash).
    pub percent_known: bool,
    /// Started from what was next for this device: refused as busy, it
    /// goes back to the front.
    pub from_next: Option<super::next::NextUp>,
    /// An offer from the same computer was turned away because of this one.
    pub crossed: bool,
    /// Paused by a person, here or there (Mission 07 §4.4.1)
    pub manual: Option<PausedBy>,
    /// How many pause and resume changes this side knows of (`Msg::Pause`)
    pub manual_rev: u64,
    /// The last of them was made here (it's what this side tells the other
    /// when they meet again; a change heard from there isn't repeated back)
    pub manual_mine: bool,
    /// This side paused: it tells the other side once its own run has
    /// stopped (so nothing of the old run follows the message)
    pub tell_pause: bool,
    /// …and Resume was pressed before it had: that follows then.
    pub resume_then: bool,
    /// Receiver, resumed on this link: it starts again when the sender asks
    /// (the question comes after everything the old run sent), not before
    pub wait_ask: Option<crate::net::link::LinkId>,
    /// Receiver: accepted, and making its folder and first saved state off
    /// the node's task (Mission 08 §1.3); still `Offered` until that's done,
    /// shown as receiving.
    pub setting_up: bool,
    /// The last per-transfer speed line (Mission 08 §1.4): when, at what bytes.
    pub speed: super::speedline::SpeedLine,
    pub pace: super::speedline::Pace,
    /// When the first byte moved (for the final speed line's phases).
    pub first_byte: Option<Instant>,
    /// Mission 08 §2.2: this side's pause (only this side lifts it), the
    /// other side's as last heard, and its count of changes there.
    pub pause_here: bool,
    pub pause_there: bool,
    pub rev_there: u64,
    /// Cancelled by a person there: their name (Mission 08 §2.3).
    pub cancelled_by: Option<String>,
    /// The other side ended it while the run here was stopping for something else.
    pub ended_there: Option<CancelReason>,
    /// Whoever answers there doesn't know it (Mission 12 §35).
    pub unknown: Option<super::resume::Unknown>,
    /// Receiver, unanswered offer: the connection changed since it came. The
    /// sender makes its open offers again, so one that isn't was withdrawn
    /// (Mission 11 §2.5). On the sender: offered to an older version on a
    /// connection that has gone since; it takes no answer on another one.
    pub unsure: Option<Instant>,
    /// Receiver: it's an older version's offer, and the connection it came on
    /// has gone. A plain yes on another one isn't heard there.
    pub elsewhere: bool,
    /// What stands here (a pause, a question) was said on this connection, for
    /// this count of changes, so many times.
    pub stands_said: (Option<(crate::net::link::LinkId, u64)>, u8),
    /// How it's going, as shown (Mission 11 §2.8), and that "Try again now" was just pressed.
    pub showing: crate::transfer::shown::Showing,
    pub trying: bool,
    /// What the last run knew when its connection went, so the next one reads
    /// nothing back (Mission 11 §2.6): on the receiver, and on the sender.
    pub carried: Option<Box<recv::Carried>>,
    pub trail: crate::transfer::send::Trail,
    /// Mission 11 §3.2 (`join`): the files that joined it last; what waits to
    /// join it or to follow it, and whether the person there is asked first;
    /// its run, waiting to hear whether there's more; and, when it has ended
    /// before its time, that what waited is in `paths`.
    pub joined: Option<crate::transfer::journal::Joined>,
    pub more: super::join::More,
    pub asks_there: bool,
    pub asked_more: Option<super::join::AsksForMore>,
    pub gathered: bool,
    /// That it ended before its time has been said (`say_stopped`).
    pub told: bool,
    /// Sent to several computers in one go, these are one round; and that it's there has been
    /// said for all of it (`say_sent`).
    pub round: Option<TransferId>,
    pub said_sent: bool,
    /// What couldn't join follows it as a transfer of its own: it's one send
    /// all the same. So the first says nothing at its end (`followed`: since
    /// when), and the last counts them all.
    pub followed: Option<Instant>,
    pub earlier: Option<Box<Transfer>>,
    /// Sender: since when it's offered, and that nobody has answered by now.
    pub offered: Option<Instant>,
    pub unanswered: bool,
}

/// A connection that has gone keeps the computer awake for this long at most.
const AWAKE_FOR: Duration = Duration::from_secs(600);

/// Should a transfer that ran keep the computer from going to sleep by itself?
/// While it runs, and while its connection is being looked for; not for a
/// person's pause, a question, or a computer that has said it's asleep.
fn keeps_awake(runs: bool, shown: Shown, silent: Duration) -> bool {
    let looks = matches!(shown, Shown::Moving | Shown::Waiting | Shown::Reconnecting | Shown::Looking | Shown::Offline);
    runs || (looks && silent < AWAKE_FOR)
}

impl Node {
    /// Lets the computer sleep again once there's no point in waiting for it.
    pub(super) fn let_sleep(&mut self) {
        let over: Vec<TransferId> = self
            .transfers
            .iter()
            .filter(|t| t.awake.is_some())
            .filter(|t| {
                let silent = self.silent_for(&t.peer).unwrap_or(Duration::MAX);
                !keeps_awake(t.phase == TransferPhase::Running, t.showing.shown(), silent)
            })
            .map(|t| t.tid)
            .collect();
        for tid in over {
            if let Some(t) = find_mut(&mut self.transfers, tid) {
                t.awake = None;
            }
        }
    }
}

/// A transfer that waits for a person is watched closely for this long.
const WAITS_CLOSELY: Duration = Duration::from_secs(600);
/// How often a pause or a question is said on one connection without being asked for it.
const SAID_ENOUGH: u8 = 3;

fn is_watched((phase, for_a_person): (TransferPhase, bool), since: Duration) -> bool {
    !(phase == TransferPhase::Offered || for_a_person) || since < WAITS_CLOSELY
}

impl Transfer {
    pub(super) fn new(tid: TransferId, dir: Direction, peer: DeviceId, peer_name: String) -> Self {
        Self {
            tid,
            dir,
            peer,
            peer_name,
            link: None,
            offer: None,
            planned: None,
            paths: Vec::new(),
            phase: TransferPhase::Preparing,
            block: None,
            auto_accepted: false,
            started: Instant::now(),
            elapsed: None,
            cancel: None,
            cancelled_here: false,
            progress: Arc::new(ProgressState::default()),
            result: None,
            missed: Default::default(),
            failure: None,
            link_kind: None,
            estimate: None,
            created: Instant::now(),
            stood: ((TransferPhase::Preparing, false), Instant::now()),
            marks: (None, None),
            awake: None,
            paused_at: None,
            paused_for: Duration::ZERO,
            resuming: false,
            asked_amid: None,
            asked: None,
            resume_from: None,
            pending: None,
            notes: Vec::new(),
            kept: None,
            save_to: None,
            things: Vec::new(),
            unsaved: Vec::new(),
            line: None,
            own_folder: None,
            one_folder: false,
            folder_name: String::new(),
            put_away: None,
            asks: None,
            gone_from: None,
            waiting_there: false,
            ask_anyway: false,
            looking: false,
            cloud: Default::default(),
            from_cloud: Default::default(),
            coming: Default::default(),
            added: Default::default(),
            off: Default::default(),
            not_here: Vec::new(),
            from_before: false,
            crashed: false,
            fresh: true,
            began: None,
            noted: None,
            percent_known: true,
            from_next: None,
            crossed: false,
            manual: None,
            manual_rev: 0,
            manual_mine: false,
            tell_pause: false,
            resume_then: false,
            wait_ask: None,
            setting_up: false,
            speed: Default::default(),
            pace: Default::default(),
            first_byte: None,
            pause_here: false,
            pause_there: false,
            rev_there: 0,
            cancelled_by: None,
            ended_there: None,
            unknown: None,
            unsure: None,
            elsewhere: false,
            stands_said: (None, 0),
            showing: Default::default(),
            trying: false,
            carried: None,
            trail: Default::default(),
            joined: None,
            more: Default::default(),
            asks_there: false,
            asked_more: None,
            gathered: false,
            told: false,
            round: None,
            said_sent: false,
            followed: None,
            earlier: None,
            offered: None,
            unanswered: false,
        }
    }

    /// Who holds it paused, from the two sides' own pauses (§2.2).
    pub(super) fn sync_manual(&mut self) {
        self.manual = match (self.pause_here, self.pause_there) {
            (true, true) => Some(PausedBy::Both),
            (true, false) => Some(PausedBy::Here),
            (false, true) => Some(PausedBy::There),
            (false, false) => None,
        };
    }

    pub(super) fn pauses(&self) -> crate::transfer::journal::Pauses {
        crate::transfer::journal::Pauses { here: self.pause_here, there: self.pause_there, rev_there: self.rev_there }
    }

    /// Running from now on: keep the computer awake until it ends.
    pub(super) fn run(&mut self) {
        match self.paused_at {
            Some(at) if self.phase == TransferPhase::Paused => {
                self.paused_for += Duration::from_secs(crate::transfer::journal::now_secs().saturating_sub(at));
            }
            _ => self.started = Instant::now(),
        }
        self.phase = TransferPhase::Running;
        self.paused_at = None;
        self.resuming = false;
        self.cloud_anew();
        (self.asked, self.asked_amid) = (None, None);
        (self.asks, self.gone_from) = (None, None);
        // (whoever had to look at it there has)
        self.waiting_there = false;
        (self.from_before, self.crashed) = (false, false);
        self.speed.restart(self.moved_bytes());
        self.pace.restart();
        let (at, there) = (self.created.elapsed(), self.there());
        match &mut self.estimate {
            Some(e) => e.again(at, there),
            None => self.estimate = Some(Estimator::new(self.whole(), at, there, usual(self.link_kind))),
        }
        let verb = if self.dir == Direction::Out { "Sending files to" } else { "Receiving files from" };
        self.awake =
            portal_sys::power::KeepAwake::new(&format!("{}: {verb} {}", crate::consts::APP_NAME, self.peer_name));
    }

    /// Until now it only got ready (Mission 12 §36), for so long: that isn't part of how fast it goes.
    pub(super) fn goes_from_here(&mut self, took: Duration) {
        self.paused_for += took;
        let (at, there) = (self.created.elapsed(), self.there());
        if let Some(e) = &mut self.estimate {
            e.again(at, there);
        }
    }

    pub(super) fn cancelled_here(&mut self) {
        self.cancelled_here = true;
    }

    /// Whole percent moved so far ("dropped at 42%").
    pub(super) fn percent(&self) -> u64 {
        self.moved_bytes().saturating_mul(100).checked_div(self.total()).unwrap_or(0).min(100)
    }

    /// Bytes that have arrived: on the sender, what the receiver says it
    /// has; on the receiver, what came in.
    pub(super) fn moved_bytes(&self) -> u64 {
        match self.dir {
            Direction::Out => self.progress.acked(),
            Direction::In => self.progress.bytes(),
        }
    }

    pub(super) fn total(&self) -> u64 {
        self.whole().bytes
    }

    /// All there is to move, with what waits to join it, and what of it has
    /// arrived: whole files count as well, for the time left.
    fn whole(&self) -> Amount {
        let more = if self.active() { self.more.amount } else { Amount::default() };
        let offered =
            self.offer.as_ref().map_or(Amount::default(), |o| Amount { bytes: o.total_bytes, files: o.file_count });
        // (numbers from the other computer: they never wrap round)
        Amount { bytes: offered.bytes.saturating_add(more.bytes), files: offered.files.saturating_add(more.files) }
    }

    pub(super) fn set_more(&mut self, more: super::join::More) {
        self.more = more;
        let (at, whole) = (self.created.elapsed(), self.whole());
        if let Some(e) = &mut self.estimate
            && e.total() != whole
        {
            e.set_total(at, whole);
        }
    }

    fn there(&self) -> Amount {
        let bytes = self.moved_bytes();
        let files = match self.dir {
            Direction::Out => self.planned.as_ref().map_or(0, |p| p.files_within(bytes)),
            Direction::In => self.progress.files(),
        };
        Amount { bytes, files }
    }

    /// How long ago it was begun here.
    pub(super) fn age(&self) -> Duration {
        self.created.elapsed()
    }

    /// Holds the one transfer slot (a paused transfer does too).
    /// Notes since when it has been as it is now, for `watched`.
    pub fn stands(&mut self) {
        let now = (self.phase, self.manual.is_some() || self.asks.is_some() || self.waiting_there);
        if self.stood.0 != now {
            self.stood = (now, Instant::now());
        }
    }

    /// Is its connection watched closely? Not for hours while it waits for a
    /// person: paused by one, or it asks one something (here or there), or an
    /// offer nobody answers (Mission 11 §12.5).
    /// Whatever they press, the connection is asked at once.
    pub fn watched(&self) -> bool {
        self.active() && is_watched(self.stood.0, self.stood.1.elapsed())
    }

    /// Shall what stands here (a pause, a question) be said on this connection,
    /// once more? A few times, in case the other side was in the middle of
    /// something; not every five seconds until the morning.
    pub(super) fn says_again(&mut self, link: crate::net::link::LinkId) -> bool {
        let what = Some((link, self.manual_rev));
        if self.stands_said.0 != what {
            self.stands_said = (what, 0);
        }
        self.stands_said.1 = self.stands_said.1.saturating_add(1);
        self.stands_said.1 <= SAID_ENOUGH
    }

    pub fn active(&self) -> bool {
        matches!(
            self.phase,
            TransferPhase::Preparing | TransferPhase::Offered | TransferPhase::Running | TransferPhase::Paused
        )
    }

    /// Somebody has said yes to it, and it isn't over.
    pub(super) fn has_begun(&self) -> bool {
        matches!(self.phase, TransferPhase::Running | TransferPhase::Paused)
    }

    /// Sender: all that stayed here, with the reasons this side knows, whatever the other one's report says of it: that
    /// names the first ones only, and an older version hands no reason back.
    fn stayed(&self, s: &Summary) -> Left {
        let mut own = self.planned.as_ref().map(|p| p.behind()).unwrap_or_default();
        own.extend(self.progress.stayed());
        let known: HashSet<&[String]> = own.values().map(|n| &*n.path).collect();
        let theirs: Vec<_> = s.skips.iter().filter(|n| !known.contains(&*n.path)).cloned().collect();
        let notes = own.into_values().chain(theirs).collect();
        Left { notes, gone: s.missing.paths.clone(), off: self.off.things() }
    }

    /// What was left out of it on purpose, before it was offered and while it went. (What should have gone
    /// is in `missed`.)
    fn skips_with(&self, left: &Left) -> Vec<proto::SkipNote> {
        let offered = self.offer.iter().flat_map(|o| &o.skipped);
        let here = |n: &&proto::SkipNote| !left_out::wanted(n) && n.why != Some(proto::NotSent::TakenOff);
        offered.chain(&left.notes).filter(here).cloned().collect()
    }

    /// "27 files", or "25 of 27 files": what went, for the log.
    fn count_words(&self, files: u64) -> String {
        match self.missed.files {
            0 => plural(files, "file", "files"),
            missed => format!("{files} of {}", plural(files.saturating_add(missed), "file", "files")),
        }
    }

    pub fn view(&self) -> TransferView {
        let offer = self.offer.as_ref();
        let off = if self.active() { self.added.items_off() } else { HashSet::new() };
        // (over, but the rest of the same send is about to begin)
        let goes_on = self.goes_on();
        TransferView {
            id: self.tid,
            direction: self.dir,
            peer_id: self.peer.clone(),
            peer_name: self.peer_name.clone(),
            phase: if goes_on { TransferPhase::Running } else { self.phase },
            accepting: self.setting_up,
            unanswered: self.unanswered && self.phase == TransferPhase::Offered,
            cancelled_by: self.cancelled_by.clone(),
            block: self.block,
            items: offer
                .map(|o| {
                    o.items
                        .iter()
                        .enumerate()
                        // (while it goes they keep their place, which says where the others are)
                        .filter(|(_, i)| self.active() || !self.missed.taken_off(&i.name))
                        .map(|(at, i)| ItemView {
                            name: i.name.clone(),
                            folder: i.kind == ItemKind::Folder,
                            bytes: i.bytes,
                            files: i.files,
                            off: off.contains(&at),
                        })
                        .collect()
                })
                .unwrap_or_default(),
            total_bytes: self.whole().bytes,
            file_count: self.whole().files,
            added: self.added.view(self.more, self.asks_there, self.moved_bytes()).filter(|_| self.active()),
            taken_off: self.added.taken_off().filter(|_| self.active()),
            earlier: self.earlier.as_ref().map(|e| e.with_earlier()),
            auto_accepted: self.auto_accepted,
            bytes: self.moved_bytes(),
            elapsed_ms: self.elapsed.map(|d| d.as_millis() as u64),
            link: self.link_kind.map(LinkKind::shown),
            trying: self.trying && self.active(),
            shown: (self.active() || goes_on).then(|| match self.manual {
                _ if goes_on => Shown::Moving,
                Some(who) => who.into(),
                None if self.asks.is_some() => crate::transfer::shown::Shown::Asks,
                None => self.showing.shown(),
            }),
            result: self.result_in_all().filter(|_| !goes_on),
            missed: self.missed_view().filter(|_| !goes_on),
            put_away: self.put_away.as_ref().and_then(|p| p.view()),
            one_folder: self.one_folder && self.active(),
            failure: self.failure.clone(),
            save_to: match &self.result {
                Some(r) => r.saved_to.clone(),
                None => self.save_to.as_ref().map(|p| p.display().to_string()),
            },
            paused_since_ms: self.paused_at.filter(|_| self.phase == TransferPhase::Paused).map(|s| s * 1000),
            asks: self.asks.clone().filter(|_| self.phase == TransferPhase::Paused),
            cloud: self.cloud.name().filter(|_| self.phase == TransferPhase::Running).map(str::to_owned),
            from_cloud: self.from_cloud.view.filter(|_| self.active() && self.asks.is_none()),
            percent_known: self.percent_known,
            paused_by: self.manual.filter(|_| self.phase == TransferPhase::Paused),
            can_send_again: self.dir == Direction::Out
                && matches!(self.phase, TransferPhase::Failed | TransferPhase::Cancelled)
                && !self.paths.is_empty(),
        }
    }
}

fn os_word(os: Os) -> &'static str {
    match os {
        Os::Macos => "macOS",
        Os::Windows => "Windows",
        Os::Linux => "Linux",
        Os::Other => "this computer",
    }
}

pub(super) fn plural(n: u64, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

pub(super) fn size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["bytes", "KB", "MB", "GB", "TB"];
    let mut v = bytes as f64;
    let mut u = 0;
    while v >= 1000.0 && u < UNITS.len() - 1 {
        v /= 1000.0;
        u += 1;
    }
    if u == 0 { format!("{bytes} bytes") } else { format!("{v:.1} {}", UNITS[u]) }
}

/// The transfer with this id (borrows only the list, so other fields stay usable).
pub(super) fn find(list: &[Transfer], tid: TransferId) -> Option<&Transfer> {
    list.iter().find(|t| t.tid == tid)
}

pub(super) fn find_mut(list: &mut [Transfer], tid: TransferId) -> Option<&mut Transfer> {
    list.iter_mut().find(|t| t.tid == tid)
}

/// An offer names every item in one message, and that can only be so long
/// (`proto::fits`): some tens of thousands of them.
pub(super) const TOO_MANY: &str = "That’s too many separate items for one send. Put them in a folder and send that.";
/// Finished transfers kept on screen until dismissed, at most.
const KEEP_FINISHED: usize = 12;
/// Offers turned down here, remembered in case the answer didn't arrive.
const DECLINED_KEPT: usize = 32;
/// An offer that came while another transfer from there was still under way here
/// is answered within this at the latest.
const HELD_FOR: Duration = Duration::from_secs(5);

/// …until then.
pub(super) struct HeldOffer {
    since: Instant,
    link: crate::net::link::LinkId,
    offer: Offer,
}
/// On a new connection the sender makes its open offers again within this.
const OFFER_AGAIN: Duration = Duration::from_secs(3);
/// An older version can't answer an offer any more once its connection has gone. If somebody there had just
/// said yes, it asks for the files on the next one within this; else the offer is over.
const OLDER_ASKS: Duration = Duration::from_secs(10);

impl Node {
    pub(super) fn this_computer(&self) -> &'static str {
        Os::current().this_computer()
    }

    /// The transfer holding a device's one slot: preparing, offered, running
    /// or paused, in either direction.
    pub(super) fn active_with(&self, peer: &DeviceId) -> Option<&Transfer> {
        self.transfers.iter().find(|t| &t.peer == peer && t.active())
    }

    /// Bytes are (supposed to be) moving in some transfer.
    pub(super) fn transfer_running(&self) -> bool {
        self.transfers.iter().any(|t| t.phase == TransferPhase::Running)
    }

    /// Adds a transfer, clearing finished ones with the same device (a new
    /// transfer replaces their done screen) and keeping the list short.
    fn add_transfer(&mut self, mut t: Transfer) {
        let peer = t.peer.clone();
        self.show_now(&peer); // (whoever has something under way is there)
        if let Some(i) = self.transfers.iter().position(|x| x.peer == peer && x.dir == t.dir && x.goes_on()) {
            t.earlier = Some(Box::new(self.transfers.remove(i)));
        }
        while let Some(i) = self.transfers.iter().position(|x| !x.active() && x.peer == peer) {
            let replaced = self.transfers.remove(i);
            self.made_way(replaced);
        }
        while self.transfers.iter().filter(|x| !x.active()).count() >= KEEP_FINISHED {
            let Some(i) = self.transfers.iter().position(|x| !x.active()) else { break };
            let oldest = self.transfers.remove(i);
            self.made_way(oldest);
        }
        self.transfers.push(t);
    }

    pub(super) fn remove_transfer(&mut self, tid: TransferId) {
        let Some(i) = self.transfers.iter().position(|t| t.tid == tid) else { return };
        let mut gone = self.transfers.remove(i);
        // It came to nothing (a no, a cancel, a failure): what arrived before it has its say after all
        let first = gone.earlier.take().filter(|_| gone.phase != TransferPhase::Done);
        self.left_screen(gone);
        if let Some(mut first) = first {
            first.followed = None;
            let first_tid = first.tid;
            self.transfers.push(*first);
            self.ask_where(first_tid);
        }
    }

    /// What the window says when a device's one transfer slot is taken.
    fn busy_text(&self, name: &str, t: &Transfer) -> String {
        match t.phase {
            TransferPhase::Paused => format!(
                "A paused transfer with {name} is waiting to continue. It goes first; send this when it’s done, or cancel the paused one."
            ),
            TransferPhase::Offered if t.dir == Direction::In => {
                format!("{name} is offering files to this computer. Answer that first, then send.")
            }
            _ => format!("{name} is busy with another transfer. Send this when it’s done (one at a time per device)."),
        }
    }

    /// Send to several devices: one transfer each. Says per device what
    /// didn't start.
    /// A device that's busy with a transfer gets them next (Mission 05 §1.5):
    /// they wait, and start when that transfer ends.
    pub(super) fn cmd_send_many(
        &mut self,
        peers: Vec<DeviceId>,
        paths: Vec<PathBuf>,
    ) -> Vec<(DeviceId, Result<(), String>)> {
        let round = (peers.len() > 1).then(TransferId::random);
        peers
            .into_iter()
            .map(|p| {
                let busy = self.active_with(&p).is_some() && self.trusts(&p);
                let r = if busy && !paths.is_empty() {
                    self.queue_next(p.clone(), paths.clone(), round);
                    Ok(())
                } else {
                    self.cmd_send(p.clone(), paths.clone())
                };
                let begun = |t: &&mut Transfer| t.peer == p && t.dir == Direction::Out && t.active();
                if let Some(t) = self.transfers.iter_mut().rev().find(begun).filter(|_| r.is_ok() && !busy) {
                    t.round = round;
                }
                (p, r)
            })
            .collect()
    }

    /// Links inside folders mean the same only Mac to Mac (Mission 08 §1.5).
    pub(super) fn links_mean_the_same(&self, peer: &DeviceId) -> bool {
        cfg!(target_os = "macos") && self.store.peer(peer).is_some_and(|p| p.os == Os::Macos)
    }

    /// Drop on the window / "Choose a folder": start a send to one device.
    pub(super) fn cmd_send(&mut self, peer: DeviceId, paths: Vec<PathBuf>) -> Result<(), String> {
        self.start_send(peer, paths, None)
    }

    /// The same; `next`: it was what's next for that device.
    pub(super) fn start_send(
        &mut self,
        peer: DeviceId,
        paths: Vec<PathBuf>,
        next: Option<super::next::NextUp>,
    ) -> Result<(), String> {
        if paths.is_empty() {
            return Err("Nothing to send.".into());
        }
        let name = self.store.peer(&peer).map(|p| p.name.clone()).unwrap_or_else(|| "that computer".into());
        if !self.trusts(&peer) {
            return Err(format!("Pair with {name} first. Unpaired devices can’t receive files."));
        }
        if self.store.peer(&peer).is_some_and(|p| p.disconnected) {
            return Err(format!("Disconnected from {name}. Press Connect to send to it again."));
        }
        if let Some(t) = self.active_with(&peer) {
            return Err(self.busy_text(&name, t));
        }
        let mut t = Transfer::new(TransferId::random(), Direction::Out, peer.clone(), name.clone());
        let Some(link) = self.link_for(&peer) else {
            return Err(format!("{name} isn’t connected right now."));
        };
        // (it refuses a few names: `fsafe::for_an_older_version`)
        let older = !link.info().can_grow;
        // What waits until that computer takes files from here isn't forgotten for this: they go together
        let mut paths = paths;
        for blocked in self.transfers.iter_mut().filter(|t| t.peer == peer && t.phase == TransferPhase::Blocked) {
            let mut all = std::mem::take(&mut blocked.paths);
            all.extend(paths.into_iter().filter(|p| !all.contains(p)).collect::<Vec<_>>());
            paths = all;
        }
        t.paths = paths.clone();
        let (tid, skip_junk) = (t.tid, self.store.settings().skip_junk);
        let links = self.links_mean_the_same(&peer);
        // (that it's being listed is on the drive first: `Saved` in `next`)
        let noted = next.is_some().then(|| (self.saves.clone(), self.next_path()));
        t.round = next.as_ref().and_then(|n| n.round);
        t.from_next = next;
        self.sent_again(&peer, &paths);
        self.add_transfer(t);
        if noted.is_some() {
            self.save_next(None);
        }
        self.dirty = true;
        let (journal, delay, internal) = (self.journal.clone(), self.cfg.fault_plan_delay, self.internal_tx.clone());
        tokio::task::spawn_blocking(move || {
            if let Some((saves, next)) = noted {
                saves.written(&next);
            }
            if let Some(d) = delay {
                std::thread::sleep(d);
            }
            let result = plan::plan_with(tid, &paths, skip_junk, links).map_err(|e| e.to_string());
            let result = result.map(|p| if older { p.for_an_older_version() } else { p });
            let result = result
                .and_then(|p| if proto::fits(&Msg::Offer(p.offer.clone())) { Ok(p) } else { Err(TOO_MANY.to_owned()) });
            // Saved before it's offered: the other side may say yes while this
            // app is closed, and it's offered again when it opens (Mission 11 §2.7)
            let saved = match &result {
                Ok(p) if !p.is_empty() => {
                    let state = OutState::offered(p, peer, name, paths);
                    journal.save(Saved::Out(Box::new(state))).err().map(|e| e.to_string())
                }
                _ => None,
            };
            let _ = internal.blocking_send(Internal::Planned(tid, result, saved));
        });
        Ok(())
    }

    pub(super) fn on_planned(&mut self, tid: TransferId, result: Result<Planned, String>, saved: Option<String>) {
        let Some(t) = find_mut(&mut self.transfers, tid).filter(|t| t.phase == TransferPhase::Preparing) else {
            // Cancelled meanwhile
            return self.journal.remove(tid);
        };
        let planned = match result {
            Ok(p) => p,
            Err(e) => {
                let why = if e == TOO_MANY { e } else { format!("Couldn’t read what you dropped: {e}") };
                return self.not_offered(tid, why);
            }
        };
        // (nothing in it but what can't be read, or is gone: an empty folder isn't worth a word then)
        let missed = Missed::before(&planned.skipped);
        // …and when it was added to a send that's there: not all of that went, which is no failure of it
        if planned.files.is_empty() && !missed.is_empty() && t.earlier.is_some() {
            let (name, notes, from_next) = (t.peer_name.clone(), planned.skipped.clone(), t.from_next.is_some());
            (t.offer, t.planned) = (Some(planned.offer.clone()), Some(Arc::new(planned)));
            self.say_left_out(&notes, &name);
            self.on_sent(tid, Ok(Summary::default()));
            // (it isn't in what's next any more: after a restart it would come up again)
            if from_next {
                self.save_next(None);
            }
            return;
        }
        if planned.files.is_empty() && !missed.is_empty() {
            return self.nothing_went(tid, missed, Direction::Out);
        }
        if planned.is_empty() {
            return self.not_offered(tid, "Nothing to send: links and system files are skipped.".into());
        }
        // The receiver told us it never takes our files: say so before offering
        // (it would refuse anyway; the receiving core decides).
        let peer = t.peer.clone();
        if self.peers.get(&peer).and_then(|p| p.accepts) == Some(Incoming::Never) {
            let t = find_mut(&mut self.transfers, tid).expect("transfer");
            t.offer = Some(planned.offer);
            t.phase = TransferPhase::Blocked;
            t.block = Some(Block::NotAccepted);
            let name = t.peer_name.clone();
            self.journal.remove(tid);
            self.say(
                "block",
                format!("{name} doesn’t accept files from this computer, so nothing was sent"),
                None,
                Some(Tone::Warn),
            );
            self.dirty = true;
            return;
        }
        // The connection may have gone while the files were being listed: the
        // offer goes out when it's back (`offers_on_link`).
        let link = self.link_for(&peer);
        let offer = planned.offer.clone();
        let skipped = planned.skipped.len() as u64;
        let t = find_mut(&mut self.transfers, tid).expect("transfer");
        t.link = link.as_ref().map(|l| l.id());
        t.offer = Some(offer.clone());
        t.planned = Some(Arc::new(planned));
        (t.phase, t.offered) = (TransferPhase::Offered, Some(Instant::now()));
        let what = describe(&offer);
        let name = t.peer_name.clone();
        if let Some(link) = link {
            link.try_send(Msg::Offer(offer.clone()));
        }
        let from_next = t.from_next.is_some();
        if let Some(e) = saved {
            self.say("pause", SAVE_FAILED, Some(e), Some(Tone::Warn));
        }
        // From the queue: now that the offer is out (and saved), say what's
        // next after it.
        if from_next {
            self.save_next(None);
            self.tell_next(&peer);
        }
        self.say("offer", format!("Offered {what} to {name}"), Some(size(offer.total_bytes)), None);
        // Every skip is listed in Details (brief §6.5), up to a sensible cap.
        let notes =
            find(&self.transfers, tid).and_then(|t| t.planned.as_ref()).map(|p| p.skipped.clone()).unwrap_or_default();
        self.say_left_out(&notes, &name);
        if skipped > LISTED as u64 {
            self.say("skip", format!("…and {} more left out", skipped - LISTED as u64), None, Some(Tone::Dim));
        }
        self.dirty = true;
    }

    /// Sender: what stays here, by name, for Details. (What somebody took off was said when it was.)
    pub(super) fn say_left_out(&self, notes: &[proto::SkipNote], to: &str) {
        let here = self.this_computer();
        for n in notes.iter().filter(|n| n.why != Some(proto::NotSent::TakenOff)).take(LISTED) {
            let path = n.path.join("/");
            if left_out::wanted(n) {
                let why = left_out::reason(n, Seen::There { here, to });
                let what = format!("Couldn’t read {path} on {here}, so it was left out");
                self.say("skip", what, Some(why), Some(Tone::Warn));
            } else {
                self.say("skip", format!("Left out {path}"), Some(skip_reason(n.reason).into()), Some(Tone::Dim));
            }
        }
    }

    /// Nothing of it can be sent, and here's why. (It isn't in what's next any more either.)
    fn not_offered(&mut self, tid: TransferId, why: String) {
        let Some(t) = find_mut(&mut self.transfers, tid) else { return };
        (t.phase, t.failure) = (TransferPhase::Failed, Some(why));
        if t.from_next.is_some() {
            self.save_next(None);
        }
        self.dirty = true;
    }

    /// Offer from a trusted device.
    pub(super) fn on_offer(&mut self, link: &crate::net::link::Link, offer: Offer) {
        let info = link.info();
        let (peer, name) = (
            info.hello.id.clone(),
            self.store.peer(&info.hello.id).map(|p| p.name.clone()).unwrap_or_else(|| info.hello.name.clone()),
        );
        let decline = |reason| {
            link.try_send(Msg::Decline { tid: offer.tid, reason });
        };
        // The same offer again, on a new connection: the answer may have been
        // lost with the old one (Mission 11 §2.5).
        if let Some(t) = find_mut(&mut self.transfers, offer.tid).filter(|t| t.peer == peer && t.active()) {
            if t.phase == TransferPhase::Offered {
                t.link = Some(link.id());
                t.unsure = None;
            }
            // (accepted already: `peer_back` says what's here, which is the accept)
            return;
        }
        if self.declined.contains(&offer.tid) {
            return decline(DeclineReason::User);
        }
        if self.journal.ending(offer.tid).is_some() {
            return self.tell_ending(link, offer.tid, true);
        }
        // A new offer from the device a transfer is paused with: it gave up on
        // that one (cancelled while we were apart), so this one replaces it.
        let paused: Vec<TransferId> = self
            .transfers
            .iter()
            .filter(|t| t.phase == TransferPhase::Paused && t.peer == peer)
            .map(|t| t.tid)
            .collect();
        for tid in paused {
            self.cancel_paused(tid);
        }
        // …and one that nobody has answered here yet was taken back: the word of
        // it can go with a connection, and an older version doesn't say it again.
        let unanswered: Vec<TransferId> = self
            .transfers
            .iter()
            .filter(|t| t.peer == peer && t.dir == Direction::In && t.phase == TransferPhase::Offered && !t.setting_up)
            .map(|t| t.tid)
            .collect();
        for tid in unanswered {
            self.say("cancel", format!("{name} withdrew the offer"), None, None);
            self.remove_transfer(tid);
            self.dirty = true;
        }
        // The same one again, on another connection than the one it waits on here
        if let Some(h) = self.held.iter_mut().find(|h| h.offer.tid == offer.tid && h.link != link.id()) {
            h.link = link.id();
            return;
        }
        // …and one that's still under way here has ended over there too (a computer
        // sends another one thing at a time): word of it comes behind the data.
        // This one is answered once that's over (`answer_held`).
        // The same while files for it are being listed here: both pressed Send.
        // Once ours is offered, the two know of each other and one of them waits.
        let still = |t: &Transfer| match t.dir {
            Direction::In => t.phase == TransferPhase::Running,
            Direction::Out => t.phase == TransferPhase::Preparing,
        };
        if self.active_with(&peer).is_some_and(still) && !self.held.iter().any(|h| h.offer.tid == offer.tid) {
            self.held.push(HeldOffer { since: Instant::now(), link: link.id(), offer });
            return;
        }
        // One transfer at a time per device (any number across devices).
        if let Some(t) = self.transfers.iter_mut().find(|t| t.peer == peer && t.active()) {
            // (ours is on its way to being turned away for the same reason: `Decline`)
            t.crossed = t.dir == Direction::Out && t.phase == TransferPhase::Offered;
            decline(DeclineReason::Busy);
            self.say("busy", format!("{name} tried to send during another transfer with it"), None, None);
            return;
        }
        let what = describe(&offer);
        let incoming = self.store.peer(&peer).map(|p| p.incoming).unwrap_or_default();
        // "Files from <device>: Never": refused here, whatever the sender knew.
        if incoming == Incoming::Never {
            decline(DeclineReason::NotAccepting);
            self.say("refuse", format!("Refused {what} from {name}: files from {name} are set to Never"), None, None);
            return;
        }
        let mut t = Transfer::new(offer.tid, Direction::In, peer.clone(), name.clone());
        t.save_to = Some(self.receive_dir_for(Some(peer.clone())));
        t.link = Some(link.id());
        t.offer = Some(offer.clone());
        let needed = offer.total_bytes.saturating_add(SPACE_MARGIN);
        // Space is reserved across every incoming transfer: what the others
        // still need isn't free for this one.
        let reserved = self.reserved_incoming();
        let mut available = self.free_space().map(|free| free.saturating_sub(reserved));
        if let Some(a) = available.as_mut().filter(|a| **a < needed) {
            // (what's only kept goes once this is accepted: `make_room`)
            *a = a.saturating_add(self.kept_in_all());
        }
        if let Some(available) = available.filter(|a| *a < needed) {
            decline(DeclineReason::NoSpace { needed, available });
            t.phase = TransferPhase::Failed;
            t.failure = Some(format!(
                "Not enough space for {what} from {name}: it needs {} and {} free. Free up space or choose another folder in Settings.",
                size(needed),
                size(available)
            ));
            self.say(
                "space",
                format!("Refused {what} from {name}: not enough free space"),
                Some(format!("needs {}, {} free", size(needed), size(available))),
                Some(Tone::Warn),
            );
            self.add_transfer(t);
            self.dirty = true;
            return;
        }
        t.phase = TransferPhase::Offered;
        let always = incoming == Incoming::Always;
        let tid = t.tid;
        self.add_transfer(t);
        self.say("offer", format!("{name} offers {what}"), Some(size(offer.total_bytes)), None);
        self.dirty = true;
        if always {
            self.say("accept", format!("Accepted: files from {name} are always accepted"), None, None);
            self.accept_offer(tid, true);
        } else {
            let laptop = self.is_laptop(&peer);
            let what = format!("{what}, {}", size(offer.total_bytes));
            self.news(News::WantsToSend { transfer: tid, from: name.clone(), laptop, what });
        }
    }

    /// Where files from `peer` are saved (Mission 05 §4): straight into the
    /// folder; in the Ithmo folder, with "A folder for each device" its
    /// own folder inside it (Mission 04 §1.8); or a new numbered folder for
    /// each delivery, made (so its number is taken) only when `reserve`.
    pub(super) fn receive_dir_for(&mut self, peer: Option<DeviceId>) -> PathBuf {
        self.receive_dir_reserving(peer, false)
    }

    pub(super) fn receive_dir_reserving(&mut self, peer: Option<DeviceId>, reserve: bool) -> PathBuf {
        let base = self.store.settings().receive_dir.clone();
        match self.store.settings().receive_mode.unwrap_or_default() {
            crate::store::ReceiveMode::Loose => base,
            crate::store::ReceiveMode::AppFolder => {
                match peer.filter(|_| self.store.settings().folder_per_device).and_then(|p| self.device_folder(&p)) {
                    Some(folder) => base.join(folder),
                    None => base,
                }
            }
            crate::store::ReceiveMode::Numbered if !reserve => base,
            crate::store::ReceiveMode::Numbered => {
                let name = peer.and_then(|p| self.store.peer(&p).map(|t| t.name.clone())).unwrap_or_default();
                numbered_folder(&base, &name).unwrap_or(base)
            }
        }
    }

    /// "From MacBook Pro": named after what this computer calls the device,
    /// safe on every OS, unique among the devices here, chosen once and kept.
    fn device_folder(&mut self, peer: &DeviceId) -> Option<String> {
        let p = self.store.peer(peer)?.clone();
        if let Some(f) = p.folder {
            return Some(f);
        }
        let safe = crate::fsafe::sanitize(&format!("From {}", p.name), crate::fsafe::Target::Windows).name;
        let name = match safe.trim_start_matches('.') {
            "" => "From a device".to_owned(),
            s => s.to_owned(),
        };
        let taken: std::collections::HashSet<String> = self
            .store
            .peers()
            .iter()
            .filter(|o| &o.id != peer)
            .filter_map(|o| o.folder.as_deref().map(crate::fsafe::fold))
            .collect();
        let mut chosen = name.clone();
        let mut n = 1;
        while taken.contains(&crate::fsafe::fold(&chosen)) {
            n += 1;
            chosen = format!("{name} ({n})");
        }
        if let Err(e) = self.store.update_peer(peer, |t| t.folder = Some(chosen.clone())) {
            self.say("error", "Couldn’t save the settings", Some(e.to_string()), Some(Tone::Err));
        }
        Some(chosen)
    }

    /// What incoming transfers (offered, running, paused) still need.
    pub(super) fn reserved_incoming(&self) -> u64 {
        self.transfers
            .iter()
            .filter(|t| t.dir == Direction::In && t.active())
            .filter_map(|t| Some((t, t.offer.as_ref()?.total_bytes)))
            .map(|(t, offered)| offered.saturating_sub(t.moved_bytes()).saturating_add(SPACE_MARGIN))
            .fold(0, u64::saturating_add)
    }

    pub(super) fn free_space(&self) -> Option<u64> {
        if let Some(v) = self.cfg.fault_free_space {
            return Some(v);
        }
        let mut dir = self.store.settings().receive_dir.clone();
        loop {
            if dir.exists() {
                return fs4::available_space(&dir).ok();
            }
            if !dir.pop() {
                return None;
            }
        }
    }

    pub(super) fn cmd_accept(&mut self, tid: TransferId, always: bool) {
        let Some(t) = find(&self.transfers, tid)
            .filter(|t| t.dir == Direction::In && t.phase == TransferPhase::Offered && !t.setting_up)
        else {
            return;
        };
        if always {
            let peer = t.peer.clone();
            self.cmd_set_incoming(&peer, Incoming::Always);
        }
        self.accept_offer(tid, false);
    }

    /// Accepted: the folder, the staging area and the first saved state are
    /// made off the node's task (a numbered folder lists the folder; the
    /// saved state is flushed to disk, which can take seconds on a busy
    /// Mac), then the receive starts and the sender is told (Mission 08 §1.3).
    fn accept_offer(&mut self, tid: TransferId, auto: bool) {
        // (this one is among what's reserved)
        let missing = self.free_space().map_or(0, |free| self.reserved_incoming().saturating_sub(free));
        self.make_room(missing);
        let peer = find(&self.transfers, tid).map(|t| t.peer.clone());
        let numbered = self.store.settings().receive_mode.unwrap_or_default() == crate::store::ReceiveMode::Numbered;
        let base = self.store.settings().receive_dir.clone();
        let fixed = self.receive_dir_for(peer.clone());
        let from = peer.and_then(|p| self.store.peer(&p).map(|t| t.name.clone())).unwrap_or_default();
        let keep_dates = self.store.settings().keep_dates;
        let link = find(&self.transfers, tid).and_then(|t| t.link).and_then(|id| self.links.get(&id).cloned());
        let kind = link.as_ref().map(|l| self.link_kind(&l.info().remote, Some(l.info().local.ip()), None));
        let target = self.name_rules();
        // (without a connection this moment it's set up all the same, and
        // begins when the sender is back: `on_set_up`)
        let Some(t) = find_mut(&mut self.transfers, tid) else { return };
        // Unfinished files wait in the one folder's hidden staging area,
        // wherever they're saved in the end (one place to tidy up).
        let staging = base.join(INCOMING_DIR).join(t.tid.to_string());
        t.save_to = Some(fixed.clone());
        t.auto_accepted = auto;
        t.link_kind = kind;
        t.setting_up = true;
        let state = InState {
            tid: t.tid,
            peer: t.peer.clone(),
            peer_name: t.peer_name.clone(),
            offer: t.offer.clone().expect("offer"),
            auto_accepted: auto,
            receive_dir: fixed.clone(),
            staging,
            target,
            namer: crate::fsafe::Namer::new(target),
            dir_times: Vec::new(),
            dirs: 0,
            done: 0,
            bytes_done: 0,
            partial: None,
            paused_at: None,
            stopped: None,
            pause_rev: 0,
            pauses: None,
            keep_dates,
            made_dir: false,
            own_folder: false,
            bundles: Vec::new(),
            began: None,
            late: Default::default(),
            missing: Vec::new(),
            changing: Vec::new(),
        };
        let (journal, delay, internal) = (self.journal.clone(), self.cfg.fault_setup_delay, self.internal_tx.clone());
        tokio::task::spawn_blocking(move || {
            if let Some(d) = delay {
                std::thread::sleep(d);
            }
            let mut state = state;
            if numbered && let Some(dir) = numbered_folder(&base, &from) {
                state.receive_dir = dir;
                state.made_dir = true;
            }
            let made = recv::make_staging(&state.staging)
                .and_then(|()| std::fs::create_dir_all(&state.receive_dir))
                .map_err(|e| e.to_string());
            if made.is_ok()
                && let Some(area) = state.staging.parent()
            {
                portal_sys::fs::hide(area);
            }
            // Saved before anything arrives, so even a crash in the first second resumes.
            let saved = match &made {
                Ok(()) => journal.save(Saved::In(Box::new(state.clone()))).err().map(|e| e.to_string()),
                Err(_) => None,
            };
            let _ = internal.blocking_send(super::Internal::SetUp { tid, state: Box::new(state), made, saved });
        });
        self.dirty = true;
    }

    /// The folder and first saved state are ready (or couldn't be made).
    pub(super) fn on_set_up(
        &mut self,
        tid: TransferId,
        state: InState,
        made: Result<(), String>,
        saved: Option<String>,
    ) {
        let still = find(&self.transfers, tid)
            .filter(|t| t.dir == Direction::In && t.phase == TransferPhase::Offered && t.setting_up)
            .map(|t| t.link);
        let Some(link_id) = still else {
            // Cancelled (here or there) or gone meanwhile: what was made goes.
            recv::cleanup(&state.staging);
            if state.made_dir {
                let _ = std::fs::remove_dir(&state.receive_dir);
            }
            if let Some(ending) = self.journal.ending(tid) {
                self.journal.end(tid, &state.peer, ending);
            } else if matches!(self.journal.load(tid), Some(Saved::In(_))) {
                self.journal.remove(tid);
            }
            return;
        };
        let link = link_id.and_then(|id| self.links.get(&id).cloned());
        let Some(t) = find_mut(&mut self.transfers, tid) else { return };
        t.setting_up = false;
        if let Err(e) = made {
            if let Some(l) = &link {
                l.try_send(Msg::Decline { tid, reason: DeclineReason::Other });
            }
            let msg = format!("{} couldn’t write to {}: {e}", crate::consts::APP_NAME, state.receive_dir.display());
            t.phase = TransferPhase::Failed;
            t.failure = Some(msg.clone());
            if state.made_dir {
                let _ = std::fs::remove_dir(&state.receive_dir);
            }
            self.journal.end(tid, &state.peer, Ending::Stopped);
            self.say("stop", msg, Some(e), Some(Tone::Err));
            self.dirty = true;
            return;
        }
        t.save_to = Some(state.receive_dir.clone());
        if let Some(e) = saved {
            self.say("pause", SAVE_FAILED, Some(e), Some(Tone::Warn));
        }
        match link.filter(|l| !l.is_closed()) {
            Some(link) => {
                // To a version that wouldn't hear a yes here: "I have nothing of it yet, go on from
                // there". It takes that as the yes, on any connection.
                let nothing_yet = Msg::ResumeFrom {
                    tid,
                    dirs: state.dirs,
                    file: state.done,
                    offset: state.offset(),
                    bytes: state.bytes(),
                    prefix: None,
                };
                self.spawn_recv(tid, &link, recv::Carried::from_disk(state, None));
                match find_mut(&mut self.transfers, tid).filter(|t| t.elsewhere) {
                    Some(t) => {
                        t.resume_from = Some(nothing_yet.clone());
                        link.try_send(nothing_yet);
                    }
                    None => {
                        link.try_send(Msg::Accept { tid });
                    }
                }
                self.tech("stream", "receiving, 1 MiB chunks, BLAKE3 per file");
            }
            // The link went while it was being set up: paused, like any
            // transfer that loses its link; it continues when the sender is
            // back (its offer takes our resume as the accept it missed).
            None => {
                if let Some(t) = find_mut(&mut self.transfers, tid) {
                    t.run();
                }
                self.pause(tid);
            }
        }
        self.dirty = true;
    }

    pub(super) fn cmd_decline(&mut self, tid: TransferId) {
        let Some(t) =
            find(&self.transfers, tid).filter(|t| t.dir == Direction::In && t.phase == TransferPhase::Offered)
        else {
            return;
        };
        if let Some(link) = self.link_for(&t.peer) {
            link.try_send(Msg::Decline { tid: t.tid, reason: DeclineReason::User });
        }
        // Said again if it's offered again: that one may not have arrived
        self.declined.push_back(tid);
        while self.declined.len() > DECLINED_KEPT {
            self.declined.pop_front();
        }
        self.say(
            "decline",
            format!("Declined {} from {}", t.offer.as_ref().map(describe).unwrap_or_default(), t.peer_name),
            None,
            None,
        );
        self.remove_transfer(tid);
        self.dirty = true;
    }

    pub(super) fn cmd_cancel(&mut self, tid: TransferId) {
        let Some(t) = find_mut(&mut self.transfers, tid) else { return };
        match t.phase {
            // Its files are still being listed, and nobody has heard of it: it goes, with what waited to go
            // along (`on_planned` finds it gone), and isn't in what's next any more
            TransferPhase::Preparing => {
                let peer = t.peer.clone();
                self.say("cancel", "Cancelled before anything was offered", None, None);
                self.remove_transfer(tid);
                self.forget_waiting(&peer);
                self.save_next(None);
            }
            TransferPhase::Paused => return self.cancel_paused(tid),
            TransferPhase::Running => {
                t.cancelled_here = true;
                if let Some(c) = &t.cancel {
                    c.send_replace(true);
                }
            }
            // Accepted and still setting up: a cancel, which the sender hears at once.
            TransferPhase::Offered if t.dir == Direction::In && t.setting_up => {
                let (peer, name) = (t.peer.clone(), t.peer_name.clone());
                let text = self.cancelled_text(Direction::In, &name);
                let Some(t) = find_mut(&mut self.transfers, tid) else { return };
                t.cancelled_here = true;
                t.setting_up = false;
                t.phase = TransferPhase::Cancelled;
                t.failure = Some(text);
                if let Some(link) = self.link_for(&peer) {
                    link.try_send(Msg::Cancel { tid, reason: CancelReason::User });
                }
                self.journal.end(tid, &peer, Ending::Cancelled);
                self.say("cancel", "Cancelled; nothing was kept", None, None);
            }
            TransferPhase::Offered if t.dir == Direction::In => return self.cmd_decline(tid),
            TransferPhase::Offered => {
                let peer = t.peer.clone();
                if let Some(link) = self.link_for(&peer) {
                    link.try_send(Msg::Cancel { tid, reason: CancelReason::User });
                }
                // (an accept that's on its way, or was given while the two
                // couldn't talk, hears it from this note)
                self.journal.end(tid, &peer, Ending::Cancelled);
                self.say("cancel", "Withdrew the offer", None, None);
                self.remove_transfer(tid);
                self.forget_waiting(&peer);
            }
            // It waits until that computer takes files from here: they're taken back
            TransferPhase::Blocked => {
                let peer = t.peer.clone();
                self.say("cancel", "Took back what was waiting", None, None);
                self.remove_transfer(tid);
                self.forget_waiting(&peer);
            }
            // It ended just before: how is on the screen, and stays there
            _ => return,
        }
        self.dirty = true;
    }

    pub(super) fn cmd_dismiss(&mut self, tid: TransferId) {
        if find(&self.transfers, tid).is_some_and(|t| !t.active()) {
            self.remove_transfer(tid);
            self.dirty = true;
        }
    }

    /// Offers that came while another transfer from there was still under way
    /// here: it's over now, or it isn't and they've waited long enough.
    pub(super) fn answer_held(&mut self) {
        let mut at = 0;
        while let Some(h) = self.held.get(at) {
            let link = self.links.get(&h.link).filter(|l| !l.is_closed()).cloned();
            let ours = |link: &crate::net::link::Link| self.active_with(&link.info().hello.id);
            let waits = |t: &Transfer| h.since.elapsed() < HELD_FOR || t.phase == TransferPhase::Preparing;
            if link.as_ref().and_then(ours).is_some_and(waits) {
                at += 1;
                continue;
            }
            // (still among them while it's looked at: a second time it isn't held)
            let offer = h.offer.clone();
            if let Some(link) = link {
                self.on_offer(&link, offer);
            }
            self.held.remove(at);
        }
    }

    /// accept / decline / cancel-before-start from the other side.
    pub(super) fn on_transfer_msg(&mut self, link: &crate::net::link::Link, msg: Msg) {
        let tid = match &msg {
            Msg::Accept { tid } | Msg::Decline { tid, .. } | Msg::Cancel { tid, .. } => *tid,
            _ => return,
        };
        self.held.retain(|h| h.offer.tid != tid);
        // Only that computer may answer it, on whichever link it's using.
        let peer = link.info().hello.id.clone();
        let Some(t) = find_mut(&mut self.transfers, tid).filter(|t| t.peer == peer && t.active()) else {
            // Withdrawn here while the two couldn't talk: the accept comes too late
            if matches!(msg, Msg::Accept { .. }) {
                self.tell_ending(link, tid, false);
            }
            return;
        };
        match msg {
            Msg::Accept { tid } if tid == t.tid && t.dir == Direction::Out && t.phase == TransferPhase::Offered => {
                self.say(
                    "accept",
                    format!("{} accepted; sending", link.info().hello.name),
                    Some("1 MiB chunks".into()),
                    None,
                );
                let look = super::resume::Look::GoOn { link: link.id(), start: Default::default(), have: 0 };
                self.look_at_source(tid, look);
            }
            // Ours crossed theirs, because both pressed Send in the same moment
            // or both had something next: ours waits, quietly. Which of the two
            // goes first is settled as for everything that waits (`next.rs`).
            Msg::Decline { tid, reason: DeclineReason::Busy }
                if tid == t.tid
                    && t.dir == Direction::Out
                    && (t.from_next.is_some() || t.crossed || self.held.iter().any(|h| h.link == link.id())) =>
            {
                let (n, paths, age, round) = (t.from_next.take(), t.paths.clone(), t.age(), t.round);
                self.remove_transfer(tid);
                // (an older version may be asking about one that's over: it says busy until that's closed)
                if !link.info().can_move {
                    self.next.busy_there.insert(peer.clone(), Instant::now());
                }
                // (with whatever joined it since)
                let n = match n {
                    Some(n) => n.with(paths),
                    None => super::next::NextUp { round, ..self.next_up(peer, paths, age) },
                };
                self.requeue_next(n);
                self.journal.remove(tid);
                self.answer_held();
            }
            Msg::Decline { tid, reason } if tid == t.tid && t.dir == Direction::Out => {
                let name = t.peer_name.clone();
                self.journal.remove(tid);
                match reason {
                    DeclineReason::User => {
                        t.phase = TransferPhase::Declined;
                        self.say("decline", format!("{name} declined, so nothing was sent"), None, None);
                    }
                    DeclineReason::NotAccepting => {
                        t.phase = TransferPhase::Blocked;
                        t.block = Some(Block::NotAccepted);
                        t.planned = None;
                        self.say(
                            "refuse",
                            format!("{name} doesn’t accept files from this computer"),
                            None,
                            Some(Tone::Warn),
                        );
                    }
                    other => {
                        t.phase = TransferPhase::Failed;
                        t.failure = Some(match other {
                            DeclineReason::Busy => {
                                format!("{name} is busy with another transfer. Try again when it’s done.")
                            }
                            DeclineReason::NoSpace { needed, available } => format!(
                                "{name} doesn’t have enough free space: it needs {} and has {}.",
                                size(needed),
                                size(available)
                            ),
                            DeclineReason::NotPaired => {
                                format!("{name} doesn’t trust this device any more. Pair again.")
                            }
                            _ => format!("{name} couldn’t take it."),
                        });
                        self.say(
                            "refuse",
                            format!("{name} couldn’t take it"),
                            Some(format!("{other:?}")),
                            Some(Tone::Warn),
                        );
                    }
                }
                self.dirty = true;
            }
            // Accepted there, then cancelled while it was setting up (§1.3, §2.3).
            Msg::Cancel { tid, reason }
                if tid == t.tid && t.dir == Direction::Out && t.phase == TransferPhase::Offered =>
            {
                t.planned = None;
                self.journal.remove(tid);
                self.ended_there_early(tid, reason);
            }
            Msg::Cancel { tid, reason }
                if tid == t.tid && t.dir == Direction::In && t.phase == TransferPhase::Offered =>
            {
                let name = t.peer_name.clone();
                if t.setting_up {
                    // Accepted here, still setting up: cancelled there (the
                    // set-up tidies what it made when it finishes).
                    t.setting_up = false;
                    let (peer, person) = (t.peer.clone(), reason == CancelReason::User);
                    self.journal.end(tid, &peer, if person { Ending::Cancelled } else { Ending::Stopped });
                    self.ended_there_early(tid, reason);
                } else {
                    self.say("cancel", format!("{name} withdrew the offer"), None, None);
                    self.remove_transfer(tid);
                }
                self.dirty = true;
            }
            // That one doesn't know it, and it runs with one that does (Mission 12 §35)
            Msg::Cancel { reason, .. }
                if t.phase == TransferPhase::Running
                    && t.link.is_some_and(|l| l != link.id())
                    && Failure::there(reason.clone()) == Failure::Unknown => {}
            // Its run is stopping already (paused, or its link has gone), so it can't
            // hear this: `pause` does, when it has stopped
            Msg::Cancel { reason, .. } if t.phase == TransferPhase::Running => {
                t.ended_there = Some(reason);
                // …or it goes on, on another connection than the one this came on (both sides had just
                // found each other again, twice): it stops for this
                let runs_on = t.link.filter(|l| *l != link.id());
                self.end_run_on(runs_on);
            }
            _ => {}
        }
    }

    /// The other side ended one that hadn't begun. "Cancelled by" is only said after a person's press.
    fn ended_there_early(&mut self, tid: TransferId, reason: CancelReason) {
        let Some(t) = find(&self.transfers, tid) else { return };
        let (name, dir) = (t.peer_name.clone(), t.dir);
        let person = reason == CancelReason::User;
        let f = Failure::there(reason);
        let text = self.failure_text(&f, dir, &name, 0);
        if person {
            self.say("cancel", format!("{name} cancelled the transfer"), None, None);
        } else {
            self.say("stop", text.clone(), Some(format!("{} {}", f.code(), f.detail())), Some(Tone::Err));
        }
        let Some(t) = find_mut(&mut self.transfers, tid) else { return };
        t.phase = if person { TransferPhase::Cancelled } else { TransferPhase::Failed };
        (t.failure, t.cancelled_by) = (Some(text), person.then_some(name));
        self.dirty = true;
    }

    /// `link` is the one in use from now on: offers made here that have no
    /// answer yet are made again on it (the offer or its answer may have been
    /// lost), and those from there are taken as open until they are, or not.
    pub(super) fn offers_on_link(&mut self, id: &DeviceId, link: &crate::net::link::Link) {
        let again = link.info().can_move;
        for t in self.transfers.iter_mut() {
            if &t.peer != id || t.phase != TransferPhase::Offered || t.link == Some(link.id()) {
                continue;
            }
            match t.dir {
                // (an older version would turn down an offer it already shows: `drop_gone_offers`)
                Direction::Out if again || t.link.is_none() => {
                    if let Some(p) = &t.planned {
                        link.try_send(Msg::Offer(p.offer.clone()));
                        t.link = Some(link.id());
                    }
                }
                Direction::Out => {
                    t.unsure.get_or_insert_with(Instant::now);
                }
                Direction::In => {
                    t.link = Some(link.id());
                    t.elsewhere = !again;
                    if again && !t.setting_up {
                        t.unsure = Some(Instant::now());
                    }
                }
            }
        }
    }

    /// Every second: an offer the sender didn't make again on the new
    /// connection was withdrawn, or its app was closed.
    pub(super) fn drop_gone_offers(&mut self) {
        let gone: Vec<(TransferId, String)> = self
            .transfers
            .iter()
            .filter(|t| t.dir == Direction::In && t.phase == TransferPhase::Offered && !t.setting_up)
            .filter(|t| t.unsure.is_some_and(|since| since.elapsed() >= OFFER_AGAIN))
            .filter(|t| self.link_for(&t.peer).is_some_and(|l| t.link == Some(l.id())))
            .map(|t| (t.tid, t.peer_name.clone()))
            .collect();
        for (tid, name) in gone {
            self.say("cancel", format!("{name} withdrew the offer"), None, None);
            self.remove_transfer(tid);
            self.dirty = true;
        }
        // One to an older version whose connection went before anybody there
        // answered: they can't any more, and here it would wait for ever, with
        // all that comes after it.
        let deaf: Vec<(TransferId, String)> = self
            .transfers
            .iter()
            .filter(|t| t.dir == Direction::Out && t.phase == TransferPhase::Offered)
            .filter(|t| t.unsure.is_some_and(|since| since.elapsed() >= OLDER_ASKS))
            .filter(|t| self.link_for(&t.peer).is_some_and(|l| t.link != Some(l.id())))
            .map(|t| (t.tid, t.peer_name.clone()))
            .collect();
        for (tid, name) in deaf {
            self.say("cancel", format!("The connection to {name} was lost before anybody there answered"), None, None);
            self.end_offer(tid, format!("The connection to {name} was lost before anybody there answered, so nothing was sent. If {name} still asks about it, close that first. Then send it again."));
        }
        // Its computer has been away for as long as anything waits for one:
        // it asks again if it comes back. One of ours is over, too: it would
        // be looked for every minute, for as long as Ithmo is open.
        let limit = self.cfg.resume_for;
        let old: Vec<(TransferId, Direction, String)> = self
            .transfers
            .iter()
            .filter(|t| t.phase == TransferPhase::Offered && !t.setting_up)
            .filter(|t| self.link_for(&t.peer).is_none() && self.away_for(t) >= limit)
            .map(|t| (t.tid, t.dir, t.peer_name.clone()))
            .collect();
        for (tid, dir, name) in old {
            if dir == Direction::In {
                self.remove_transfer(tid);
                self.dirty = true;
                continue;
            }
            let how_long = super::resume::human(limit);
            self.say(
                "expire",
                format!("No answer from {name} for more than {how_long}: nothing was sent"),
                None,
                Some(Tone::Warn),
            );
            self.end_offer(tid, format!("{name} has been away for more than {how_long}, so {} stopped waiting for an answer. Nothing was sent. Send it again.", crate::consts::APP_NAME));
        }
    }

    /// An offer made here that nobody there can answer any more. (An answer
    /// that comes all the same hears that it's over.)
    fn end_offer(&mut self, tid: TransferId, text: String) {
        let Some(t) = find_mut(&mut self.transfers, tid) else { return };
        (t.phase, t.failure, t.planned) = (TransferPhase::Failed, Some(text), None);
        let peer = t.peer.clone();
        self.journal.end(tid, &peer, Ending::Stopped);
        self.dirty = true;
    }

    /// `cancel` / `complete` about a paused transfer (no run is listening).
    pub(super) fn on_paused_msg(&mut self, link: &crate::net::link::Link, msg: Msg) {
        let peer = link.info().hello.id.clone();
        let tid = match &msg {
            Msg::Cancel { tid, .. } | Msg::Complete { tid, .. } => *tid,
            _ => return,
        };
        let Some(t) = find(&self.transfers, tid).filter(|t| t.peer == peer && t.phase == TransferPhase::Paused) else {
            return;
        };
        match msg {
            Msg::Cancel { tid, reason } if tid == t.tid => self.paused_ended_there(tid, reason),
            // The receiver had finished; only the report went missing.
            Msg::Complete { tid, summary } if tid == t.tid && t.dir == Direction::Out => self.on_sent(tid, Ok(summary)),
            _ => {}
        }
    }

    pub(super) fn on_sent(&mut self, tid: TransferId, outcome: Result<Summary, Failure>) {
        let Some(t) = find_mut(&mut self.transfers, tid) else { return };
        if let Some(l) = t.link.and_then(|id| self.links.get(&id)) {
            l.set_sink(None);
        }
        let notes = t.progress.take_notes();
        for n in &notes {
            self.say("resume", n.clone(), None, None);
        }
        self.look_at_cloud(tid);
        let Some(t) = find_mut(&mut self.transfers, tid) else { return };
        t.notes.extend(notes);
        if matches!(outcome, Err(Failure::Lost | Failure::Unknown)) && !t.cancelled_here {
            return self.stands_still(tid, outcome.is_err_and(|f| f == Failure::Unknown));
        }
        if let Err(Failure::NotHere(behind)) = &outcome
            && !t.cancelled_here
        {
            return self.not_here(tid, behind.clone());
        }
        let name = t.peer_name.clone();
        let peer_id = t.peer.clone();
        let peer_os = self.store.peer(&t.peer).map(|p| p.os).unwrap_or(Os::Other);
        t.elapsed = Some(t.started.elapsed().saturating_sub(t.paused_for));
        t.awake = None;
        let percent = t.percent();
        match outcome {
            Ok(summary) => {
                // Left out while sending (Mission 08 §1.3): said by name.
                let left = t.stayed(&summary);
                self.say_left_out(&left.notes, &name);
                let Some(t) = find_mut(&mut self.transfers, tid) else { return };
                self.journal.remove(tid);
                let all_skips = t.skips_with(&left);
                let offer = t.offer.as_ref();
                let before = t.planned.as_ref().map(|p| &p.skipped).or(offer.map(|o| &o.skipped));
                let missed = offer.zip(before).map(|(o, before)| Missed::of(o, before, &summary, &left));
                let missed = missed.unwrap_or_default();
                // None of it went (Mission 12 §37). (Unless a part before this one did: then not all of it.)
                if summary.files == 0 && !missed.is_empty() && t.earlier.is_none() {
                    self.nothing_went(tid, missed, Direction::Out);
                    return self.after_sent(tid, &peer_id);
                }
                // (of a later part none did: what stayed is named, and "Sent 0 of 1" is said nowhere)
                let none = summary.files == 0 && !missed.is_empty();
                // What was left out on purpose, before the offer and while it was sent
                let skipped = missed.on_purpose;
                let mut notes = t.notes.clone();
                if let Some(kept) = t.kept.filter(|k| *k > 0) {
                    notes.insert(
                        0,
                        format!(
                            "Continued after the connection dropped: the {} already on {name} wasn’t sent again.",
                            size(kept)
                        ),
                    );
                }
                if summary.renamed > 0 {
                    notes.push(format!("{} on {}.", renamed_words(summary.renamed), os_word(peer_os)));
                }
                if skipped > 0 {
                    let words = skip_words(&all_skips);
                    notes.push(format!("{} left out: {words}.", plural(skipped, "item", "items")));
                }
                // (an older version knows of none that was changing: this side does)
                let theirs = Some(&summary.changing).filter(|c| !c.is_empty()).cloned();
                let changing = changing_words(&theirs.unwrap_or_else(|| t.progress.changing()));
                notes.extend(changing.iter().cloned());
                let kept = t.kept.unwrap_or(0);
                let renamed_list = renamed_items(&summary.renames);
                // (both computers show the same one of them: Mission 12 §20)
                let sources = t.planned.as_ref().map(|p| p.sources()).unwrap_or_default();
                // (an empty folder has no file to tell it by)
                let picked = |name: &str| t.paths.iter().find(|p| p.file_name().is_some_and(|n| n == name));
                let source = |name: &str| sources.get(name).copied().or_else(|| picked(name).map(PathBuf::as_path));
                let things = cover::things(offer, |name| source(name).filter(|_| !missed.has(name)));
                t.result = Some(ResultView {
                    saved_to: summary.saved_in.clone(),
                    // What went, on this computer: the success screen's picture
                    reveal: t.paths.first().map(|p| p.display().to_string()),
                    cover: things.first().map(|(name, _)| name.clone()),
                    first: things.first().map(|(_, at)| at.display().to_string()),
                    open: None,
                    files: summary.files,
                    bytes: summary.bytes,
                    renamed: summary.renamed,
                    skipped,
                    long_paths: summary.long_paths,
                    kept_bytes: kept,
                    skipped_items: skipped_items(&all_skips),
                    renamed_items: renamed_list,
                    notes,
                    ..Default::default()
                });
                let all = missed.files == 0;
                t.missed = missed;
                t.phase = TransferPhase::Done;
                let secs = t.elapsed.map(|d| d.as_secs_f64()).unwrap_or(0.0).max(0.001);
                // The sender's Details names what changed on the other side too
                for rn in summary.renames.iter() {
                    self.say(
                        "rename",
                        format!("Renamed on {name}: {} to {}", rn.from.join("/"), rn.to.join("/")),
                        Some(rn.reason.clone()),
                        None,
                    );
                }
                self.look_for_cover(tid, things);
                if !none {
                    self.record_history(tid, None);
                }
                let checked = checked_words(summary.files, all, &changing, Some(&name));
                let sent = find(&self.transfers, tid).map(|t| t.count_words(summary.files)).unwrap_or_default();
                self.say_apart(changing);
                if let Some(words) = checked {
                    self.say("verify", words, Some("BLAKE3".into()), None);
                }
                if !none {
                    self.say(
                        "sent",
                        format!("Sent {sent} ({}) to {name}", size(summary.bytes)),
                        Some(moved_words(summary.bytes, kept, secs)),
                        None,
                    );
                }
            }
            Err(why) if t.cancelled_here => {
                self.journal.end(tid, &t.peer, Ending::Cancelled);
                self.tell_cancel(tid, &why);
                self.say("cancel", format!("Cancelled; the partial files on {name} were removed"), None, None);
                let text = self.cancelled_text(Direction::Out, &name);
                let t = find_mut(&mut self.transfers, tid).expect("transfer");
                t.phase = TransferPhase::Cancelled;
                t.failure = Some(text);
            }
            // Cancelled by a person there (§2.3): said plainly, not as a failure.
            Err(f @ Failure::CancelledThere { code: None, .. }) => {
                self.journal.end(tid, &t.peer, Ending::Cancelled);
                let msg = self.failure_text(&f, Direction::Out, &name, percent);
                self.say("cancel", format!("Cancelled by {name}"), None, None);
                let t = find_mut(&mut self.transfers, tid).expect("transfer");
                t.phase = TransferPhase::Cancelled;
                t.failure = Some(msg);
                t.cancelled_by = Some(name);
            }
            Err(f) => {
                self.journal.remove(tid);
                let msg = self.failure_text(&f, Direction::Out, &name, percent);
                self.say("stop", msg.clone(), Some(format!("{} {}", f.code(), f.detail())), Some(Tone::Err));
                let t = find_mut(&mut self.transfers, tid).expect("transfer");
                t.phase = TransferPhase::Failed;
                t.failure = Some(msg);
            }
        }
        self.after_sent(tid, &peer_id);
    }

    /// Is the picture of the first one large enough to stand there? Its drawing does until that's known.
    fn look_for_cover(&self, tid: TransferId, things: Vec<(String, PathBuf)>) {
        let internal = self.internal_tx.clone();
        tokio::task::spawn_blocking(move || {
            if let Some(cover) = cover::of(things).filter(|c| c.picture) {
                let _ = internal.blocking_send(Internal::Covered(tid, cover));
            }
        });
    }

    pub(super) fn on_covered(&mut self, tid: TransferId, cover: Cover) {
        // (it may have been put somewhere else meanwhile)
        let now = self.put_away_of(tid).and_then(|p| p.now_at(&cover.at));
        let Some(r) = find_mut(&mut self.transfers, tid).and_then(|t| t.result.as_mut()) else { return };
        if r.cover.as_ref() != Some(&cover.name) {
            let at = Some(now.unwrap_or(cover.at).display().to_string());
            // (Show marks the one that stands there, unless they're in a folder of their own)
            if r.reveal == r.first {
                r.reveal.clone_from(&at);
            }
            (r.first, r.cover) = (at, Some(cover.name));
        }
        r.picture = true;
        self.dirty = true;
    }

    /// It's over on this side, however it ended.
    fn after_sent(&mut self, tid: TransferId, peer: &DeviceId) {
        // The other side had asked meanwhile, on another connection, to go on
        // (`answered_elsewhere`): it's over, and nobody asks a second time
        let asked = find_mut(&mut self.transfers, tid).and_then(|t| t.pending.take());
        if let Some(link) = asked.and_then(|(link, ..)| self.links.get(&link)) {
            self.tell_ending(link, tid, false);
        }
        self.log_middle_speed(tid);
        self.dirty = true;
        // The device's slot is free: a transfer paused with it goes next, or
        // what couldn't join this one.
        self.peer_back(peer);
        self.note_followed(tid);
        self.start_next();
    }

    fn iface_of(&self, ip: std::net::IpAddr) -> Option<&crate::net::iface::Iface> {
        self.ifaces.iter().find(|i| match ip {
            std::net::IpAddr::V4(v4) => i.v4.iter().any(|(a, _)| *a == v4),
            std::net::IpAddr::V6(v6) => i.v6.contains(&v6),
        })
    }

    /// One technical line: what the network card says of its connection now, when a
    /// run begins and when its speed has doubled or halved (Mission 12 §43). Both
    /// sides write their own. (The system is asked beside the core.)
    pub(super) fn tell_link_speed(&self, tid: TransferId, what: String) {
        let Some(t) = find(&self.transfers, tid) else { return };
        let ip = t.link.and_then(|id| self.links.get(&id)).map(|l| l.info().local.ip());
        let card = ip.and_then(|ip| self.iface_of(ip)).map(|i| (i.name.clone(), i.index));
        let (name, over) = (t.peer_name.clone(), over_words(t.link_kind));
        tokio::task::spawn_blocking(move || {
            let speed = card.and_then(|(name, index)| portal_sys::linkspeed::link_speed(&name, index));
            let says = speed.map_or_else(|| "its speed isn't told".to_owned(), |s| s.to_string());
            tracing::info!(target: "portal", "speed {name}: {what}, over {over} ({says})");
        });
    }

    /// None of it went (Mission 12 §37): that's said, with the reason, and nothing is called sent,
    /// saved or checked. It isn't in History either: there's nothing that arrived.
    fn nothing_went(&mut self, tid: TransferId, missed: Missed, dir: Direction) {
        let here = self.this_computer();
        let Some(t) = find_mut(&mut self.transfers, tid) else { return };
        let (name, from_next) = (t.peer_name.clone(), t.from_next.is_some());
        let (seen, what) = match dir {
            Direction::Out => (Seen::There { here, to: &name }, format!("Nothing was sent to {name}")),
            Direction::In => (Seen::Here { from: &name }, format!("Nothing arrived from {name}")),
        };
        let why = missed.nothing(seen);
        (t.phase, t.failure, t.missed) = (TransferPhase::Failed, Some(why.clone()), missed);
        if from_next {
            self.save_next(None);
        }
        self.say("stop", what, Some(why), Some(Tone::Warn));
        self.dirty = true;
    }

    /// "middle 80 %: 112.4 MB/s" in Details, for transfers long enough to
    /// measure; and for every transfer one technical line (§1.4, §3): how
    /// long each phase took, and over which connection and interface.
    fn log_middle_speed(&self, tid: TransferId) {
        let Some(t) = find(&self.transfers, tid).filter(|t| t.phase == TransferPhase::Done) else { return };
        let ms = |d: Duration| format!("{} ms", d.as_millis());
        let (to_first, moving) = match t.first_byte {
            Some(f) => (ms(f.saturating_duration_since(t.started)), ms(f.elapsed())),
            None => ("none".into(), "none".into()),
        };
        let via = t.link.and_then(|id| self.links.get(&id)).map_or("unknown".to_owned(), |l| {
            let ip = l.info().local.ip();
            let iface = self.iface_of(ip).map_or("?".to_owned(), |i| i.name.clone());
            format!("{} ({iface}, {})", over_words(t.link_kind), if ip.is_ipv6() { "IPv6" } else { "IPv4" })
        });
        self.tech(
            "speed",
            format!(
                "done with {}: {} in {:.2} s; first byte {to_first} after it started, then {moving} until done; over {via}",
                t.peer_name,
                size(t.total()),
                t.started.elapsed().as_secs_f64(),
            ),
        );
        // The 90 % point was passed by the end at the latest: when the last
        // progress report before Done was under 90 % (fast receivers report
        // in big steps; Windows CI, Mission 08), the end stands in for it
        let (Some(a), b) = t.marks else { return };
        let b = b.unwrap_or_else(Instant::now);
        let total = t.offer.as_ref().map(|o| o.total_bytes).unwrap_or(0);
        let secs = b.duration_since(a).as_secs_f64();
        if total >= 100 * 1024 * 1024 && secs > 0.0 {
            let rate = (total as f64 * 0.8) / secs / 1e6;
            self.say(
                "speed",
                format!("Average speed {rate:.1} MB/s"),
                Some(format!("middle 80 %, over {secs:.1} s")),
                Some(Tone::Dim),
            );
        }
    }

    pub(super) fn on_received(
        &mut self,
        tid: TransferId,
        outcome: Result<recv::Received, Failure>,
        carried: Option<Box<recv::Carried>>,
    ) {
        let rules_os = match self.name_rules() {
            crate::fsafe::Target::Windows => "Windows",
            crate::fsafe::Target::Mac => "macOS",
            crate::fsafe::Target::Other => "this computer",
        };
        let Some(t) = find_mut(&mut self.transfers, tid) else { return };
        if let Some(l) = t.link.and_then(|id| self.links.get(&id)) {
            l.set_sink(None);
        }
        if matches!(outcome, Err(Failure::Lost | Failure::Unknown)) && !t.cancelled_here {
            t.carried = carried;
            return self.stands_still(tid, outcome.is_err_and(|f| f == Failure::Unknown));
        }
        if let Err(Failure::Away(folder)) = &outcome
            && !t.cancelled_here
        {
            return self.folder_away(tid, folder.clone());
        }
        // Ended without saving anything: a numbered folder made for it goes too (§1.3).
        if outcome.is_err()
            && let Some(Saved::In(state)) = self.journal.load(tid)
            && state.made_dir
        {
            let _ = std::fs::remove_dir(&state.receive_dir);
        }
        let Some(t) = find_mut(&mut self.transfers, tid) else { return };
        let name = t.peer_name.clone();
        let peer_id = t.peer.clone();
        t.elapsed = Some(t.started.elapsed().saturating_sub(t.paused_for));
        t.awake = None;
        let percent = t.percent();
        match outcome {
            Ok(r) => {
                self.journal.end(tid, &t.peer, Ending::Done { summary: Box::new(r.summary.clone()) });
                self.facts.write_denied = false;
                let s = &r.summary;
                let missed = t.offer.as_ref().map(|o| Missed::of(o, &o.skipped, s, &r.left)).unwrap_or_default();
                if s.files == 0 && !missed.is_empty() && t.earlier.is_none() {
                    self.nothing_went(tid, missed, Direction::In);
                    return self.after_received(tid, &peer_id);
                }
                // (as in `on_sent`: of a later part none came)
                let none = s.files == 0 && !missed.is_empty();
                let all_skips = t.skips_with(&r.left);
                let skipped = missed.on_purpose;
                let mut notes = Vec::new();
                if s.renamed > 0 {
                    notes.push(format!("{} on {rules_os}.", renamed_words(s.renamed)));
                }
                if skipped > 0 {
                    let words = skip_words(&all_skips);
                    notes.push(format!("{} left out on {name}: {words}.", plural(skipped, "item", "items")));
                }
                let changing = changing_words(&s.changing);
                notes.extend(changing.iter().cloned());
                notes.extend(t.notes.iter().cloned());
                if let Some(kept) = t.kept.filter(|k| *k > 0) {
                    notes.insert(
                        0,
                        format!(
                            "Continued after the connection dropped: the {} already here was kept and checked.",
                            size(kept)
                        ),
                    );
                }
                for a in &r.archived {
                    let (name, kept) = (a.at.last().map(String::as_str).unwrap_or_default(), &a.kept);
                    notes.push(if cfg!(target_os = "macos") {
                        format!("{name} can’t be unpacked on this drive, so it was saved as an archive ({kept}).")
                    } else {
                        format!("{name} is for a Mac, so it was saved as an archive ({kept}).")
                    });
                }
                if s.long_paths > 0 {
                    notes.push(format!(
                        "{} longer than 260 characters. Some Windows apps may not open them.",
                        plural(s.long_paths, "path is", "paths are")
                    ));
                }
                self.clip.saved_in(r.saved_in.clone());
                let receive_dir = r.saved_in.display().to_string();
                let renames = r.renames.clone();
                let things = {
                    let places = r.places();
                    cover::things(t.offer.as_ref(), |name| places.of(name).filter(|_| !missed.has(name)))
                };
                t.result = Some(ResultView {
                    saved_to: Some(receive_dir.clone()),
                    reveal: (r.own_folder.as_ref().or(things.first().map(|(_, at)| at)))
                        .map(|p| p.display().to_string()),
                    cover: things.first().map(|(name, _)| name.clone()),
                    first: things.first().map(|(_, at)| at.display().to_string()),
                    picture: false, // (`look_for_cover`)
                    open: match (r.saved.as_slice(), s.files) {
                        ([one], 1) if one.is_file() && crate::open::safe_to_open(&one.to_string_lossy()) => {
                            Some(one.display().to_string())
                        }
                        _ => None,
                    },
                    files: s.files,
                    bytes: s.bytes,
                    renamed: s.renamed,
                    skipped,
                    long_paths: s.long_paths,
                    kept_bytes: t.kept.unwrap_or(0),
                    skipped_items: skipped_items(&all_skips),
                    renamed_items: renamed_items(&s.renames),
                    taken: r.numbered.len() as u64,
                    taken_names: taken_names(&r.numbered),
                    notes,
                });
                let all = missed.files == 0;
                t.missed = missed;
                t.phase = TransferPhase::Done;
                (t.things, t.own_folder, t.folder_name) =
                    (r.things.clone(), r.own_folder.clone(), r.folder_name.clone());
                if !s.missing.is_empty() {
                    let (places, items) = (r.places(), t.offer.iter().flat_map(|o| &o.items));
                    t.unsaved = items.filter(|i| places.of(&i.name).is_none()).map(|i| i.name.clone()).collect();
                }
                self.look_for_cover(tid, things);
                let line = (!none).then(|| self.record_history(tid, Some(&r))).flatten();
                let t = find_mut(&mut self.transfers, tid).expect("transfer");
                t.line = line;
                let (files, bytes) = (s.files, s.bytes);
                let what = t.offer.as_ref().filter(|_| all).map(describe).unwrap_or_else(|| t.count_words(files));
                for p in r.long.iter().take(20) {
                    self.say(
                        "long",
                        format!("{} is longer than Windows allows by default", p.display()),
                        Some("over 260 characters".into()),
                        Some(Tone::Warn),
                    );
                }
                for rn in renames.iter().take(LISTED) {
                    self.say(
                        "rename",
                        format!("Renamed {} to {}", rn.from.join("/"), rn.to.join("/")),
                        Some(rn.reason.to_string()),
                        None,
                    );
                }
                // What the sender left out, named here too (brief §6.5)
                for n in all_skips.iter().chain(s.skips.iter().filter(|n| left_out::wanted(n))).take(LISTED) {
                    let why = if left_out::wanted(n) {
                        left_out::reason(n, Seen::Here { from: &name })
                    } else {
                        skip_reason(n.reason).into()
                    };
                    self.say("skip", format!("{name} left out {}", n.path.join("/")), Some(why), Some(Tone::Dim));
                }
                let checked = checked_words(files, all, &changing, None);
                self.say_apart(changing);
                if let Some(words) = checked {
                    self.say("verify", words, Some(format!("BLAKE3, {}", plural(files, "file", "files"))), None);
                }
                if !none {
                    self.say(
                        "saved",
                        format!("Saved {what} in {}", short_dir(&r.saved_in)),
                        Some(format!("{}, {receive_dir}", size(bytes))),
                        None,
                    );
                }
            }
            Err(why) if t.cancelled_here => {
                // The connection may have dropped just before Cancel took
                // effect, which keeps the partial files for a resume.
                let peer = t.peer.clone();
                self.tell_cancel(tid, &why);
                self.drop_partial(tid);
                self.journal.end(tid, &peer, Ending::Cancelled);
                self.say("cancel", "Cancelled; the partial files were removed", None, None);
                let text = self.cancelled_text(Direction::In, &name);
                let t = find_mut(&mut self.transfers, tid).expect("transfer");
                t.phase = TransferPhase::Cancelled;
                t.failure = Some(text);
            }
            Err(f @ Failure::CancelledThere { code: None, .. }) => {
                let peer = t.peer.clone();
                self.drop_partial(tid);
                self.journal.end(tid, &peer, Ending::Cancelled);
                let msg = self.failure_text(&f, Direction::In, &name, percent);
                self.say("cancel", format!("Cancelled by {name}; the partial files were removed"), None, None);
                let t = find_mut(&mut self.transfers, tid).expect("transfer");
                t.phase = TransferPhase::Cancelled;
                t.failure = Some(msg);
                t.cancelled_by = Some(name);
            }
            Err(f) => {
                self.journal.remove(tid);
                self.facts.write_denied = matches!(f, Failure::AccessDenied(_));
                let msg = self.failure_text(&f, Direction::In, &name, percent);
                self.say("stop", msg.clone(), Some(format!("{} {}", f.code(), f.detail())), Some(Tone::Err));
                let t = find_mut(&mut self.transfers, tid).expect("transfer");
                t.phase = TransferPhase::Failed;
                t.failure = Some(msg);
            }
        }
        self.after_received(tid, &peer_id);
    }

    /// It's over on this side, however it ended.
    fn after_received(&mut self, tid: TransferId, peer: &DeviceId) {
        self.log_middle_speed(tid);
        self.dirty = true;
        self.say_owed(peer);
        // The device's slot is free: what it has offered meanwhile, or a transfer
        // paused with it, goes next.
        self.answer_held();
        self.peer_back(peer);
        self.note_followed(tid);
        self.ask_where(tid);
        self.say_arrived(tid);
        self.start_next();
    }

    /// Its run has ended, and it hasn't: the connection went, or whoever answered
    /// there didn't know it (`unknown`).
    fn stands_still(&mut self, tid: TransferId, unknown: bool) {
        let over = unknown && self.isnt_known(tid);
        self.pause(tid);
        if over && find(&self.transfers, tid).is_some_and(|t| t.phase == TransferPhase::Paused) {
            self.not_known_there(tid);
        }
    }

    /// Its run had stopped for something else (Pause, a moment before) when Cancel
    /// was pressed, so it told nobody; or it said so on a connection that isn't
    /// the one in use any more, and may never have got there. (Told twice does no
    /// harm.)
    fn tell_cancel(&self, tid: TransferId, why: &Failure) {
        let Some(t) = find(&self.transfers, tid) else { return };
        let told = !matches!(why, Failure::Lost | Failure::NotHere(_));
        let link = self.link_for(&t.peer).filter(|l| !told || t.link != Some(l.id()));
        if let Some(link) = link {
            link.try_send(Msg::Cancel { tid, reason: CancelReason::User });
        }
    }

    /// What isn't as it should be with some of the files, in Details too.
    fn say_apart(&self, words: Option<String>) {
        if let Some(words) = words {
            self.say("file", words, None, Some(Tone::Warn));
        }
    }

    /// What the screen says after Cancel was pressed here.
    pub(super) fn cancelled_text(&self, dir: Direction, name: &str) -> String {
        match dir {
            Direction::Out => {
                format!(
                    "You cancelled it. Your files are still on {}; nothing was saved on {name}.",
                    self.this_computer()
                )
            }
            Direction::In => format!("You cancelled it. What had arrived was removed. The files are still on {name}."),
        }
    }

    /// "Send again" after a send that stopped or was cancelled: the same items.
    pub(super) fn cmd_send_again(&mut self, tid: TransferId) -> Result<(), String> {
        let Some(t) =
            find(&self.transfers, tid).filter(|t| t.dir == Direction::Out && !t.active() && !t.paths.is_empty())
        else {
            return Err("There’s nothing to send again.".into());
        };
        let (peer, paths) = (t.peer.clone(), t.paths.clone());
        self.remove_transfer(tid);
        self.cmd_send(peer, paths)
    }

    /// What the failed screen says. `percent`: how far it got.
    pub(super) fn failure_text(&self, f: &Failure, dir: Direction, name: &str, percent: u64) -> String {
        let me = self.this_computer();
        let nothing = if dir == Direction::Out {
            format!("Your files are still on {me}; nothing was saved on {name}.")
        } else {
            "Nothing was saved.".to_owned()
        };
        match f {
            Failure::CancelledHere => format!("Cancelled. {nothing}"),
            Failure::CancelledThere { code: None, .. } => format!("Cancelled by {name}. {nothing}"),
            Failure::CancelledThere { code: Some(code), msg } => match code.as_str() {
                "disk_full" => format!("{name} ran out of space. {nothing}"),
                "access_denied" => format!("{name} couldn’t save the files ({msg}). {nothing}"),
                "corrupt" => format!("A file arrived damaged on {name} and was discarded ({msg}). Try again."),
                "read_failed" => format!("{name} couldn’t read {msg}. {nothing}"),
                "cancelled" => format!("{name} cancelled. {nothing}"),
                "expired" => format!("It was paused for too long, so {name} removed what had arrived. Send it again."),
                "vanished" => {
                    format!(
                        "What had arrived on {name} went missing before it could be saved. {nothing} Send it again."
                    )
                }
                _ => format!("{name} stopped the transfer ({code}). {nothing}"),
            },
            Failure::Unknown => format!("{name} no longer has this transfer. {nothing} Send it again."),
            Failure::Lost => {
                let again = if dir == Direction::Out {
                    format!("Send it again once {name} shows as connected.")
                } else {
                    format!("Send it again from {name} once it shows as connected.")
                };
                format!("The connection to {name} dropped at {percent}%. {nothing} {again}")
            }
            Failure::DiskFull => {
                format!(
                    "{} ran out of space. {nothing} Free up space or choose another folder in Settings.",
                    capitalise(me)
                )
            }
            Failure::AccessDenied(what) => {
                format!("{APP_NAME} isn’t allowed to write to the receive folder ({what}). {nothing}")
            }
            Failure::Corrupt(file) => format!("“{file}” arrived damaged and was discarded. {nothing} Try again."),
            Failure::ReadFailed(msg) => format!("Couldn’t read {msg}. Nothing was sent."),
            Failure::Protocol(msg) | Failure::Io(msg) => format!("The transfer stopped: {msg}. {nothing}"),
            Failure::Vanished => {
                format!("What had arrived from {name} went missing before it could be saved. {nothing} Send it again.")
            }
            // (it asks: `not_here`)
            Failure::NotHere(_) => nothing,
            // (it waits for it, so nobody should ever read this: `folder_away`)
            Failure::Away(folder) => format!("“{folder}” isn’t there any more. {nothing}"),
        }
    }

    // ---- History (Mission 07 §4.4.2) ----------------------------------------

    /// A delivered transfer goes into History: its top-level items with where
    /// they are (sent: where they were sent from; received: where they were
    /// saved, as `got` says), the computer, the size. Names and paths only.
    /// Its line there.
    pub(super) fn record_history(&mut self, tid: TransferId, got: Option<&recv::Received>) -> Option<HistoryId> {
        let t = find(&self.transfers, tid)?;
        let offer = t.offer.as_ref()?;
        let places = got.map(recv::Received::places);
        let sources = t.planned.as_ref().map(|p| p.sources()).unwrap_or_default();
        let place = |name: &str| match &places {
            Some(saved) => saved.of(name),
            // (an empty folder has no file to say where it is)
            None => sources.get(name).copied().or_else(|| {
                t.paths
                    .iter()
                    .map(PathBuf::as_path)
                    .find(|p| p.file_name().is_some_and(|n| n.to_string_lossy() == name))
            }),
        };
        let items = offer
            .items
            .iter()
            .filter(|item| !t.unsaved.contains(&item.name) && !t.missed.has(&item.name))
            .map(|item| crate::history::Item {
                name: item.name.clone(),
                folder: item.kind == ItemKind::Folder,
                path: place(&item.name).map(PathBuf::from).unwrap_or_default(),
            })
            .collect();
        let entry = crate::history::Entry {
            id: HistoryId::random(),
            at_ms: crate::util::now_ms(),
            direction: t.dir,
            peer: t.peer.clone(),
            peer_name: t.peer_name.clone(),
            items,
            files: t.result.as_ref().map_or(offer.file_count, |r| r.files),
            missed: t.missed.files,
            bytes: t.result.as_ref().map_or(offer.total_bytes, |r| r.bytes),
        };
        let line = entry.id;
        if let Err(e) = self.history.add(entry) {
            self.say("history", "Couldn’t add this to History", Some(e.to_string()), Some(Tone::Dim));
        }
        Some(line)
    }

    pub(super) fn history_view(&self, e: &crate::history::Entry) -> crate::events::HistoryView {
        let available = e.available();
        crate::events::HistoryView {
            id: e.id,
            at_ms: e.at_ms,
            direction: e.direction,
            peer_id: e.peer.clone(),
            // What this computer calls it now (renamed since, say)
            peer_name: self.store.peer(&e.peer).map_or_else(|| e.peer_name.clone(), |p| p.name.clone()),
            items: e
                .items
                .iter()
                .map(|i| crate::events::HistoryItemView { name: i.name.clone(), folder: i.folder })
                .collect(),
            files: e.files,
            missed: e.missed,
            bytes: e.bytes,
            available,
            can_send_again: e.direction == Direction::Out && available && self.trusts(&e.peer),
            reveal: e.reveal().map(|p| p.display().to_string()),
        }
    }

    /// Copy on a delivery (Mission 11 §4.2): what it saved goes on the
    /// clipboard as files. From the transfer itself, by its own paths:
    /// History may be cleared, and has ids of its own.
    pub(super) fn cmd_copy_received(
        &mut self,
        tid: TransferId,
        reply: tokio::sync::oneshot::Sender<Result<Option<String>, String>>,
    ) {
        // On their way to another folder: it's done once they're there
        let reply = match self.put_away_of(tid) {
            Some(put) => match put.copy_later(reply) {
                Some(reply) => reply,
                None => return,
            },
            None => reply,
        };
        self.copy_delivery(tid, None, reply);
    }

    /// Where its things are, for Copy: on screen, or it has just left it.
    pub(super) fn copies(&self, tid: TransferId) -> Vec<PathBuf> {
        let on_screen = find(&self.transfers, tid).map(|t| t.saved_in_all());
        let leaving = || self.leaving.get(&tid).map(|put| put.whole());
        let lately = || self.lately.iter().find(|(id, _)| *id == tid).map(|(_, at)| at.clone());
        on_screen.or_else(leaving).or_else(lately).unwrap_or_default()
    }

    /// A delivery that's on the clipboard has moved since it was copied: a paste
    /// is to find it where it is now. Not once somebody has copied something else.
    pub(super) fn copy_follows(&mut self, tid: TransferId) {
        let Some((_, copied, count)) = self.clip.delivery.clone().filter(|(of, ..)| *of == tid) else { return };
        let moving = self.put_away_of(tid).is_some_and(|put| put.is_moving());
        let now = self.copies(tid);
        if !moving && !now.is_empty() && now != copied {
            self.copy_delivery(tid, Some(count), tokio::sync::oneshot::channel().0);
        }
    }

    /// `only_at`: only if that's still the clipboard's last change.
    fn copy_delivery(
        &mut self,
        tid: TransferId,
        only_at: Option<u64>,
        reply: tokio::sync::oneshot::Sender<Result<Option<String>, String>>,
    ) {
        let saved = self.copies(tid);
        if saved.is_empty() {
            let _ = reply.send(Err("That isn’t here to copy any more.".into()));
            return;
        }
        let (io, tx) = (self.cfg.clipboard.clone(), self.internal_tx.clone());
        // Off the node's task: the disk is asked, and the clipboard may be busy
        tokio::task::spawn_blocking(move || {
            let copied = saved.clone();
            let (there, gone): (Vec<PathBuf>, Vec<PathBuf>) = saved.into_iter().partition(|p| p.exists());
            if there.is_empty() {
                let _ = reply.send(Err(crate::open::not_there_words(&gone)));
                return;
            }
            // One picture, and nothing missing: as the picture too
            let picture = (there.len() == 1 && gone.is_empty()).then(|| crate::clip::picture_of(&there[0])).flatten();
            if only_at.is_some_and(|at| io.change_count() != at) {
                return;
            }
            // (Ithmo may look before it hears that it's done)
            let _ = tx.blocking_send(Internal::PuttingFiles(crate::clip::files_print(&there)));
            let written = io.write_files(&there, picture.as_ref()).map_err(|e| format!("Couldn’t copy: {e}"));
            // Ours: it isn't sent on to the other computers
            let _ = tx.blocking_send(Internal::DeliveryCopied(tid, copied, written.as_ref().ok().copied()));
            let note = (!gone.is_empty()).then(|| left_out_words(&gone));
            let at = written.as_ref().ok().copied();
            let _ = reply.send(written.map(|_| note));
            // The picture as it'd be read if somebody put it back alone (whoever pressed Copy
            // has their answer: a large one takes a moment)
            if let Some(at) = at.filter(|_| picture.is_some())
                && let Some(png) = io.picture_there()
                && io.change_count() == at
            {
                let _ = tx.blocking_send(Internal::PictureBeside(tid, at, crate::clip::picture_print(&png)));
            }
        });
    }

    /// Send again from History: the same items to the same computer.
    pub(super) fn history_send_again(&mut self, id: HistoryId) -> Result<(), String> {
        let Some(e) = self.history.get(id).cloned() else { return Err("That isn’t in History any more.".into()) };
        if e.direction != Direction::Out {
            return Err("Only what was sent from here can be sent again.".into());
        }
        if !e.available() {
            return Err("That was moved or deleted.".into());
        }
        if !self.trusts(&e.peer) {
            return Err(format!("{} isn’t paired any more.", e.peer_name));
        }
        self.cmd_send(e.peer.clone(), e.items.iter().map(|i| i.path.clone()).collect())
    }

    fn name_rules(&self) -> crate::fsafe::Target {
        self.cfg.name_rules.unwrap_or_else(crate::fsafe::Target::current)
    }

    /// Said outside the window, or in it when it's in front (Mission 11 §7).
    pub(super) fn news(&self, news: News) {
        let _ = self.events.send(Event::News(Box::new(news)));
    }

    pub(super) fn is_laptop(&self, id: &DeviceId) -> bool {
        let here = self.peers.get(id).and_then(|p| p.kind);
        here.or_else(|| self.store.peer(id)?.kind) == Some(DeviceKind::Laptop)
    }

    /// Called every 100 ms while a transfer runs: progress events. (That nothing
    /// moves, and why, is `look_at_shown`'s.)
    pub(super) fn emit_progress(&mut self) {
        let running: Vec<TransferId> =
            self.transfers.iter().filter(|t| t.phase == TransferPhase::Running).map(|t| t.tid).collect();
        for tid in running {
            self.emit_progress_of(tid);
        }
    }

    fn emit_progress_of(&mut self, tid: TransferId) {
        if self.look_at_cloud(tid) {
            return;
        }
        let notes = find(&self.transfers, tid).map(|t| t.progress.take_notes()).unwrap_or_default();
        for n in &notes {
            self.say("resume", n.clone(), None, None);
        }
        let Some(t) = find_mut(&mut self.transfers, tid) else { return };
        t.notes.extend(notes);
        let bytes = t.moved_bytes();
        let now = Instant::now();
        let total = t.total();
        // One short line per transfer every 10 s while it moves (§1.4): what
        // each receiver really got, for the next test round.
        if bytes > 0 && t.first_byte.is_none() {
            t.first_byte = Some(now);
        }
        // Only bytes that moved since this run began count (Mission 10 §1.8).
        let changed = t.pace.sample(now, bytes);
        let speed_line = t
            .speed
            .sample(now, bytes)
            .map(|rate| format!("{}: {rate:.1} MB/s over the last 10 s, at {} %", t.peer_name, t.percent()));
        if total > 0 && t.marks.0.is_none() && bytes.saturating_mul(10) >= total {
            t.marks.0 = Some(now);
        }
        if total > 0 && t.marks.1.is_none() && bytes.saturating_mul(10) >= total.saturating_mul(9) {
            t.marks.1 = Some(now);
        }
        let at = t.created.elapsed();
        let there = t.there();
        let shown = t.estimate.as_mut().map(|e| e.sample(at, there));
        let file = t.progress.current();
        if let Some(line) = speed_line {
            self.tech("speed", line);
        }
        if let Some((from, to)) = changed {
            self.tell_link_speed(tid, format!("from {from:.1} to {to:.1} MB/s"));
        }
        let Some(shown) = shown else { return };
        let view = ProgressView { id: tid, bytes, total, rate: shown.rate, speed: shown.speed, eta: shown.eta, file };
        let _ = self.events.send(Event::Progress(view));
    }

    /// The peer now takes our files: a send it refused is offered again.
    pub(super) fn after_peer_accepts(&mut self, peer: &DeviceId, accepts: Option<Incoming>) {
        let retry = self
            .transfers
            .iter()
            .find(|t| t.dir == Direction::Out && t.block == Some(Block::NotAccepted) && &t.peer == peer)
            .map(|t| (t.tid, t.paths.clone()));
        if let (Some((tid, paths)), true) = (retry, accepts != Some(Incoming::Never)) {
            self.say(
                "resume",
                format!(
                    "{} accepts files from this computer now; sending",
                    self.store.peer(peer).map(|p| p.name.clone()).unwrap_or_default()
                ),
                None,
                None,
            );
            self.remove_transfer(tid);
            if let Err(e) = self.cmd_send(peer.clone(), paths) {
                self.say("send", e, None, Some(Tone::Warn));
            }
        }
    }

    /// Leftovers from a crash: partial files never stay around.
    /// Leftovers that can't be resumed (a crash, an old build) are removed;
    /// a paused transfer's staging folder is kept.
    pub(super) fn clean_staging(&self) {
        let receive = &self.store.settings().receive_dir;
        let mut removed = false;
        let keep = self.kept_staging();
        let staging = receive.join(INCOMING_DIR);
        for e in std::fs::read_dir(&staging).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if !keep.contains(&name) && !self.journal.needs(&name) {
                let path = e.path();
                let gone = if path.is_dir() { std::fs::remove_dir_all(&path) } else { std::fs::remove_file(&path) };
                removed |= gone.is_ok();
            }
        }
        if keep.is_empty() {
            recv::drop_area(&staging);
        }
        if removed {
            self.say("clean", "Removed unfinished files from an earlier run", None, Some(Tone::Dim));
        }
    }
}

/// "over Wi-Fi"
fn over_words(kind: Option<LinkKind>) -> &'static str {
    match kind {
        Some(LinkKind::Cable) => "a direct cable",
        Some(LinkKind::Ethernet) => "Ethernet",
        Some(LinkKind::Wifi) => "Wi-Fi",
        _ => "the network",
    }
}

/// "1 name changed so it works" / "7 names changed so they work"
fn renamed_words(n: u64) -> String {
    if n == 1 { "1 name changed so it works".into() } else { format!("{n} names changed so they work") }
}

/// What Details says when a transfer's progress can't be saved
pub(super) const SAVE_FAILED: &str = "Couldn’t save this transfer’s progress, so it can’t continue after a restart";

/// Some of it isn't: the rest was copied.
fn left_out_words(gone: &[PathBuf]) -> String {
    let dir = crate::open::folder_of(gone);
    match gone.len() {
        1 => format!("1 of them isn’t in {dir} any more, so it wasn’t copied."),
        n => format!("{n} of them aren’t in {dir} any more, so they weren’t copied."),
    }
}

/// "Downloads/Ithmo": the last two parts of a folder, for a story line
fn short_dir(p: &std::path::Path) -> String {
    let parts: Vec<_> = p.components().rev().take(2).map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    parts.into_iter().rev().collect::<Vec<_>>().join("/")
}

/// What a done screen names: "Docs/link.txt", "a link (shortcut): links aren’t sent"
fn skipped_items(notes: &[crate::proto::SkipNote]) -> Vec<ListedItem> {
    use crate::proto::SkipReason::*;
    let why = |r| match r {
        Symlink => "a link (shortcut): links aren’t sent",
        Junk => "a system file the other computer makes for itself",
        Special => "not a regular file",
        // (what should have gone is on a list of its own: `left_out`)
        Unreadable | Gone => "couldn’t be read on the sending computer",
    };
    notes.iter().take(LISTED).map(|n| ListedItem { path: n.path.join("/"), why: why(n.reason).into() }).collect()
}

/// The first of the names that were taken here: (as it was sent, as it's saved).
fn taken_names(numbered: &[(String, String)]) -> Vec<TakenName> {
    let taken = |(name, saved_as): &(String, String)| TakenName { name: name.clone(), saved_as: saved_as.clone() };
    numbered.iter().take(LISTED).map(taken).collect()
}

/// "Nasty/Résumé: Q3?.pdf", "saved as “Résumé_ Q3_.pdf”: ‘:’ and ‘?’ aren’t allowed in Windows names"
fn renamed_items(renames: &[crate::proto::RenameNote]) -> Vec<ListedItem> {
    renames
        .iter()
        .take(LISTED)
        .map(|r| ListedItem {
            path: r.from.join("/"),
            why: format!("saved as “{}”: {}", r.to.last().map(String::as_str).unwrap_or_default(), r.reason),
        })
        .collect()
}

/// "353 MB in 3.0 s, 118 MB/s; 280 MB was already there": only what
/// crossed the wire this time counts towards the speed.
fn moved_words(bytes: u64, kept: u64, secs: f64) -> String {
    let moved = bytes.saturating_sub(kept);
    let rate = format!("{}/s", size((moved as f64 / secs.max(0.001)) as u64));
    if kept > 0 {
        format!("{} in {secs:.1} s, {rate}; {} was already there", size(moved), size(kept))
    } else {
        format!("in {secs:.1} s, {rate}")
    }
}

/// That they were checked. It's never said of a file that isn't there, or that
/// isn't what it is on the other computer, nor when there was none (Mission 12
/// §37). `all`: none is missing. (`on`: said where they came from.)
fn checked_words(files: u64, all: bool, changing: &Option<String>, on: Option<&str>) -> Option<String> {
    // (the only one there is may be the one that was changing)
    if files == 0 || changing.is_some() && files <= 1 {
        return None;
    }
    Some(match (all && changing.is_none(), on) {
        (true, Some(name)) => format!("Every file checked on {name} ✓"),
        (true, None) => "Every file checked ✓".to_owned(),
        (false, Some(name)) => format!("Every other file checked on {name} ✓"),
        (false, None) => "Every other file checked ✓".to_owned(),
    })
}

fn skip_reason(r: crate::proto::SkipReason) -> &'static str {
    use crate::proto::SkipReason::*;
    match r {
        Symlink => "link (shortcut), skipped",
        Junk => "system file, skipped",
        Unreadable => "couldn’t be read, skipped",
        Special => "not a regular file, skipped",
        Gone => "moved or deleted before its turn, skipped",
    }
}

/// "2 links and 3 system files"
fn skip_words(notes: &[crate::proto::SkipNote]) -> String {
    use crate::proto::SkipReason::*;
    let count = |r| notes.iter().filter(|n| n.reason == r).count() as u64;
    let parts: Vec<String> = [
        (count(Symlink), "link", "links"),
        (count(Junk), "system file", "system files"),
        (count(Special), "special file", "special files"),
    ]
    .into_iter()
    .filter(|(n, _, _)| *n > 0)
    .map(|(n, one, many)| plural(n, one, many))
    .collect();
    match parts.as_slice() {
        [] => "nothing".into(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

pub(super) fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// "3 items", "Photos", "report.pdf"
pub(super) fn describe(offer: &Offer) -> String {
    match offer.items.as_slice() {
        [one] => one.name.clone(),
        many => format!("{} items", many.len()),
    }
}

/// "Ithmo 012 – from Desk PC": the next number after the highest already
/// in `base` (so they sort in order of arrival), made now so two deliveries
/// can't take the same one. The device name is made safe on every system.
pub(super) fn numbered_folder(base: &std::path::Path, from: &str) -> Option<PathBuf> {
    let prefix = format!("{} ", crate::consts::APP_NAME);
    let highest = std::fs::read_dir(base)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            n.strip_prefix(&prefix)?.split(' ').next()?.parse::<u32>().ok()
        })
        .max()
        .unwrap_or(0);
    std::fs::create_dir_all(base).ok()?;
    let who = crate::fsafe::sanitize(from.trim(), crate::fsafe::Target::Windows).name;
    for n in highest + 1..highest + 1000 {
        let name = if who.is_empty() { format!("{prefix}{n:03}") } else { format!("{prefix}{n:03} – from {who}") };
        let dir = base.join(name);
        match std::fs::create_dir(&dir) {
            Ok(()) => return Some(dir),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(_) => return None,
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two computers left overnight with a paused send, or an offer nobody answered, woke ten
    /// times a second until the morning (review of Mission 11 §12.5).
    #[test]
    fn a_transfer_that_waits_for_a_person_isnt_watched_all_night() {
        let night = Duration::from_secs(8 * 3600);
        for (phase, by_person) in [(TransferPhase::Offered, false), (TransferPhase::Paused, true)] {
            assert!(is_watched((phase, by_person), Duration::from_secs(60)));
            assert!(!is_watched((phase, by_person), night));
        }
        for phase in [TransferPhase::Running, TransferPhase::Preparing, TransferPhase::Paused] {
            assert!(is_watched((phase, false), night), "{phase:?}: it goes on by itself");
        }
    }

    /// The same for one that asks somebody something, here or there: both computers asked each
    /// other twice a second for as long as nobody pressed anything.
    #[test]
    fn a_question_to_somebody_there_isnt_watched_all_night_either() {
        let mut t = Transfer::new(TransferId::from_number(1), Direction::Out, DeviceId::random(), "Desk PC".into());
        t.phase = TransferPhase::Paused;
        t.stands();
        let night = Duration::from_secs(8 * 3600);
        assert!(is_watched(t.stood.0, night), "it goes on by itself once that computer is back");
        t.waiting_there = true;
        t.stands();
        assert!(!is_watched(t.stood.0, night));
    }

    #[test]
    fn what_stands_is_said_a_few_times_on_each_connection() {
        let mut t = Transfer::new(TransferId::from_number(1), Direction::In, DeviceId::random(), "Desk PC".into());
        let times = |t: &mut Transfer, link| (0..20).filter(|_| t.says_again(link)).count();
        assert_eq!(times(&mut t, 1), 3);
        assert_eq!(times(&mut t, 2), 3, "on the next one again");
        t.manual_rev += 1;
        assert_eq!(times(&mut t, 2), 3, "and when it has changed");
    }

    /// Thousands of added files: the window hears of them many times a second, and the core does nothing else meanwhile.
    #[test]
    fn many_that_joined_are_told_in_no_time() {
        let (n, at_once) = (30_000, 1000);
        let tid = TransferId::from_number(1);
        let mut offer = Offer {
            tid,
            items: Vec::new(),
            total_bytes: n as u64,
            file_count: n as u64,
            dir_count: 0,
            skipped: Vec::new(),
            sender_role: crate::model::Role::Both,
            chosen: vec![],
        };
        let mut t = Transfer::new(tid, Direction::In, DeviceId::random(), "Desk PC".into());
        for from in (0..n).step_by(at_once) {
            let (kind, name) = (ItemKind::File, |i: usize| format!("{i}"));
            let new = from..from + at_once;
            offer.items.extend(new.clone().map(|i| proto::OfferItem { name: name(i), kind, bytes: 1, files: 1 }));
            let things = new.map(|i| proto::AddedThing { id: i as u64, name: name(i), kind, bytes: 1, files: 1 });
            t.added.join(things.collect(), &offer, (from, from as u64));
        }
        (t.offer, t.phase) = (Some(offer), TransferPhase::Running);
        let one = |_| {
            let began = Instant::now();
            assert_eq!(t.view().items.len(), n);
            began.elapsed()
        };
        let took = (0..3).map(one).min().unwrap();
        assert!(took < Duration::from_millis(250), "{took:?}");
    }

    /// Whole files count as well as bytes: on the sender those the other side
    /// has confirmed to the end, on the receiver those that are here.
    #[test]
    fn whole_files_that_arrived_are_counted_on_both_sides() {
        let file = |name: &str, size| plan::PlannedFile {
            src: name.into(),
            rel: vec![name.into()],
            size,
            mtime: None,
            bundle: None,
            behind: None,
        };
        let tid = TransferId::from_number(1);
        let files = vec![file("empty", 0), file("a", 10), file("b", 10), file("film", 1000)];
        let offer = Offer {
            tid,
            items: Vec::new(),
            total_bytes: 1020,
            file_count: 4,
            dir_count: 0,
            skipped: Vec::new(),
            sender_role: crate::model::Role::Both,
            chosen: vec![],
        };
        let there = |t: &Transfer| (t.there().bytes, t.there().files);
        let mut out = Transfer::new(tid, Direction::Out, DeviceId::random(), "Desk PC".into());
        out.planned = Some(Arc::new(Planned::new(offer.clone(), Vec::new(), files, Vec::new())));
        for (acked, whole) in [(9, 1), (10, 2), (19, 2), (20, 3), (1019, 3), (1020, 4)] {
            out.progress.set_acked(acked);
            assert_eq!(there(&out), (acked, whole));
        }
        let mut inn = Transfer::new(tid, Direction::In, DeviceId::random(), "Desk PC".into());
        inn.offer = Some(offer);
        inn.progress.set(15);
        inn.progress.set_files(1);
        inn.progress.add_file();
        assert_eq!(there(&inn), (15, 2));
        assert_eq!(inn.whole(), Amount { bytes: 1020, files: 4 });
    }

    #[test]
    fn the_computer_stays_awake_for_ten_minutes_of_looking_and_not_for_a_pause() {
        let (just_now, long) = (Duration::from_secs(3), Duration::from_secs(601));
        assert!(keeps_awake(true, Shown::Moving, just_now));
        for looks in [Shown::Moving, Shown::Reconnecting, Shown::Looking, Shown::Offline] {
            assert!(keeps_awake(false, looks, just_now), "{looks:?}");
            assert!(!keeps_awake(false, looks, long), "{looks:?} for more than ten minutes");
        }
        for waits in [Shown::PausedHere, Shown::PausedThere, Shown::PausedBoth, Shown::Asks, Shown::Asleep] {
            assert!(!keeps_awake(false, waits, just_now), "{waits:?}");
        }
    }
}
