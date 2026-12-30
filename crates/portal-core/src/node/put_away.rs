//! Where a delivery is, once it has landed (Mission 11 §4.5, §8.2). Received
//! asks two things at most, never both: whether more than fifty at once stay
//! as Settings has put them, in one folder or loose (Mission 12 §15), and, with
//! the first delivery ever, where files go from now on. What's pressed happens at once, the last press counts, and
//! everything that speaks of the delivery follows: "saved in …", Show, Copy
//! (what's on the clipboard already, too), Recent and History.
//!
//! Nothing waits for an answer: they are where Settings says until somebody
//! presses, and what was chosen is carried out also when the screen is gone.
//! The moving itself is `transfer/put_away.rs`; one move of a delivery begins
//! when the one before it is over and saved.

use std::path::{Path, PathBuf};

use tokio::sync::oneshot;
use tokio::task::JoinHandle;

use super::trust::default_dir;
use super::xfer::{Transfer, find, find_mut, numbered_folder, plural};
use super::{Internal, Node, SettingsPatch};
use crate::events::{Direction, Place, PutAwayView, TakenName, Tone, TransferPhase};
use crate::ids::HistoryId;
use crate::model::DeviceId;
use crate::proto::TransferId;
use crate::store::{Many, ReceiveMode, Settings};
use crate::transfer::LISTED;
use crate::transfer::put_away::{self, Finished, MANY, Moved, Thing};

/// Of so many deliveries that have left the list it's known where they are (`Node::lately`).
const LATELY: usize = 8;

/// The answer to Copy: what couldn't be copied, or why nothing was.
type Copied = oneshot::Sender<Result<Option<String>, String>>;

pub struct PutAway {
    /// Who it came from: the device, and what it's called.
    peer: DeviceId,
    from: String,
    /// All there is, of every part of the send, and its lines in History.
    things: Vec<Thing>,
    lines: Vec<HistoryId>,
    /// What's asked on Received (None: Settings has decided).
    asks: Option<Asks>,
    /// Somebody has pressed one of the pictures…
    answered: bool,
    /// …and ticked that it's to be so every time.
    ticked: bool,
    /// The folder they're loose in, and the Ithmo folder.
    base: PathBuf,
    app: PathBuf,
    /// What a folder of their own is called, or would be.
    name: String,
    /// Where they are…
    place: Place,
    dir: PathBuf,
    /// …and where they were pressed to. (They may be on their way.)
    wanted: Place,
    moving: Option<Place>,
    /// The last move is still being saved; then its note goes.
    saving: Option<JoinHandle<()>>,
    /// The folders made for this delivery, which go when they're empty…
    made: Vec<(Place, PathBuf)>,
    /// …and those in a folder that was the one until another was chosen here (Mission 12 §16).
    left: Vec<PathBuf>,
    /// Another one was chosen: it isn't in the right place yet, whatever that's called.
    elsewhere: bool,
    /// More than fifty at once, with "Loose": they're in one folder, unless Settings or somebody here has said that they
    /// stay loose.
    many: bool,
    /// With the first delivery ever: the picture that's chosen, for all from now on.
    way: Place,
    /// These had to get a number where they are now.
    numbered: Vec<TakenName>,
    note: Option<String>,
    /// Copy was pressed while they move: answered once they're there.
    copy: Vec<Copied>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Asks {
    /// More than fifty at once: these, this time.
    Many,
    /// The first delivery ever: all from now on.
    First,
}

/// Where they're to go: worked out where nothing waits for the drive.
enum Goal {
    Folder(PathBuf),
    /// A new one of their own in here, by this name.
    Own(PathBuf, String),
    /// The next numbered one in here, for things from this computer.
    Numbered(PathBuf, String),
}

impl Goal {
    /// The folder, and whether it was made for them.
    fn reach(self) -> std::io::Result<(PathBuf, bool)> {
        match self {
            Goal::Folder(dir) => {
                let made = !dir.is_dir();
                std::fs::create_dir_all(&dir).map(|()| (dir, made))
            }
            Goal::Own(base, name) => put_away::make_folder(&base, &name).map(|dir| (dir, true)),
            Goal::Numbered(base, from) => {
                numbered_folder(&base, &from).map(|dir| (dir, true)).ok_or_else(|| std::io::ErrorKind::Other.into())
            }
        }
    }
}

/// What came of a move, and its note.
pub(super) struct Outcome {
    things: Vec<Thing>,
    note: PathBuf,
    /// The folder they went to, whether it was made for them, and what moved.
    went: Result<(PathBuf, bool, Moved), String>,
}

/// "Downloads", of the whole path.
fn name_of(dir: &Path) -> String {
    dir.file_name().unwrap_or(dir.as_os_str()).to_string_lossy().into_owned()
}

impl From<ReceiveMode> for Place {
    fn from(m: ReceiveMode) -> Self {
        match m {
            ReceiveMode::Loose => Place::Loose,
            ReceiveMode::AppFolder => Place::AppFolder,
            ReceiveMode::Numbered => Place::Numbered,
        }
    }
}

impl PutAway {
    pub fn view(&self) -> Option<PutAwayView> {
        self.asks.map(|asks| PutAwayView {
            many: asks == Asks::Many,
            chosen: if asks == Asks::First { self.way } else { self.wanted },
            answered: self.answered,
            ticked: self.ticked,
            folder: self.name.clone(),
            loose: name_of(&self.base),
            moving: self.moving.is_some(),
            note: self.note.clone(),
            together: (asks == Asks::First && self.many).then(|| self.together()),
        })
    }

    /// The first delivery's answer: from now on it's this way, and these go along. (So many at once stay as they are,
    /// in their folder or loose: only the key in the line about them is about them.)
    fn answer(&mut self, way: Place) {
        (self.way, self.answered) = (way, true);
        if !self.many {
            self.wanted = way;
        }
    }

    /// Many at once, in one folder of their own (or on their way there).
    pub fn together(&self) -> bool {
        self.wanted == Place::Together
    }

    pub fn is_moving(&self) -> bool {
        self.moving.is_some()
    }

    /// All of it is where it's wanted. (One that stayed is tried again when that's pressed again.)
    fn there(&self) -> bool {
        !self.elsewhere && self.place == self.wanted && self.things.iter().all(|t| t.at.parent() == Some(&self.dir))
    }

    /// For Copy: many together are copied as their folder, and what isn't in it beside it.
    pub fn whole(&self) -> Vec<PathBuf> {
        let folder = (self.place == Place::Together).then_some(&self.dir);
        let outside = |t: &&Thing| folder.is_none_or(|f| t.at.parent() != Some(f));
        folder.cloned().into_iter().chain(self.things.iter().filter(outside).map(|t| t.at.clone())).collect()
    }

    /// Where the thing is now that landed here.
    pub fn now_at(&self, landed: &Path) -> Option<PathBuf> {
        let name = landed.file_name()?.to_string_lossy();
        self.things.iter().find(|t| t.landed_as() == name).map(|t| t.at.clone())
    }

    /// Copy has to wait: they're on their way.
    pub fn copy_later(&mut self, reply: Copied) -> Option<Copied> {
        if self.moving.is_none() {
            return Some(reply);
        }
        self.copy.push(reply);
        None
    }

    /// The receive folder for this way of receiving, chosen on Received.
    fn dir_for(&self, mode: ReceiveMode) -> &PathBuf {
        if mode == ReceiveMode::AppFolder { &self.app } else { &self.base }
    }

    /// What didn't go along, if anything: "2 files stayed in Downloads."
    fn left_behind(&self, stayed: &[PathBuf], gone: usize) -> Option<String> {
        if gone == self.things.len() {
            return Some(crate::open::not_there_words(&self.things.iter().map(|t| t.at.clone()).collect::<Vec<_>>()));
        }
        let folders = self.things.iter().any(Thing::is_folder);
        let some =
            |n: usize| plural(n as u64, if folders { "item" } else { "file" }, if folders { "items" } else { "files" });
        let stayed = stayed.first().map(|first| {
            let place = name_of(first.parent().unwrap_or(first));
            format!("{} stayed in {place}.", some(stayed.len()))
        });
        let gone = (gone > 0).then(|| match gone {
            1 => format!("{} wasn’t there any more.", some(1)),
            n => format!("{} weren’t there any more.", some(n)),
        });
        let said: Vec<_> = [stayed, gone].into_iter().flatten().collect();
        (!said.is_empty()).then(|| said.join(" "))
    }
}

/// What Settings says to do with many at once when that's where they're put.
fn every_time(place: Place) -> Many {
    if place == Place::Together { Many::Folder } else { Many::Loose }
}

/// Where things lie loose with these settings, and where the Ithmo folder is, or
/// would be. (Until Mission 12 a folder that somebody chose while they had the
/// Ithmo folder was that itself: it stays both.)
fn loose_and_app(s: &Settings) -> (PathBuf, PathBuf) {
    let mode = s.receive_mode.unwrap_or_default();
    match &s.chosen_dir {
        Some(base) => in_there(base),
        None if s.receive_dir == default_dir(mode) => in_there(&default_dir(ReceiveMode::Loose)),
        None if mode == ReceiveMode::AppFolder => (s.receive_dir.clone(), s.receive_dir.clone()),
        None => in_there(&s.receive_dir),
    }
}

/// The two for a folder that was chosen: the Ithmo folder is one inside it. (One that's called so already gets no
/// second one.)
fn in_there(base: &Path) -> (PathBuf, PathBuf) {
    let is_one = base.file_name().is_some_and(|n| n == crate::consts::APP_NAME);
    (base.to_owned(), if is_one { base.to_owned() } else { base.join(crate::consts::APP_NAME) })
}

/// As it's saved: Downloads is nobody's choice.
fn chosen(base: &Path) -> Option<PathBuf> {
    Some(base.to_owned()).filter(|base| *base != default_dir(ReceiveMode::Loose))
}

/// The receive folder for another way of receiving, in the same folder, and that one (Mission 12 §16).
pub(super) fn receive_dir_as(s: &Settings, mode: ReceiveMode) -> (PathBuf, Option<PathBuf>) {
    let (base, app) = loose_and_app(s);
    let chosen = chosen(&base);
    (if mode == ReceiveMode::AppFolder { app } else { base }, chosen)
}

/// Did somebody choose a folder of their own?
pub(super) fn is_chosen(s: &Settings) -> bool {
    loose_and_app(s).0 != default_dir(ReceiveMode::Loose)
}

/// Can files be saved in there? If not, why, in a sentence. (Asks the drive.)
pub fn takes_files(dir: &Path) -> Result<(), String> {
    let name = name_of(dir);
    if !dir.is_dir() {
        return Err(format!("“{name}” isn’t there any more."));
    }
    let probe = dir.join(format!("{}-{}", crate::consts::INCOMING_DIR, TransferId::random()));
    match std::fs::OpenOptions::new().write(true).create_new(true).open(&probe) {
        Ok(_) => {
            let _ = std::fs::remove_file(&probe);
            Ok(())
        }
        Err(e) if e.kind() == std::io::ErrorKind::ReadOnlyFilesystem => Err(format!("“{name}” can only be read.")),
        Err(e) if crate::transfer::is_disk_full(&e) => Err(format!("There’s no room left in “{name}”.")),
        Err(e) => {
            tracing::info!("nothing can be saved in the folder that was picked: {e}");
            Err(format!("{} isn’t allowed to save in “{name}”.", crate::consts::APP_NAME))
        }
    }
}

impl Transfer {
    /// It asks where files go from now on, and nobody has said yet.
    fn asks_first(&self) -> bool {
        self.put_away.as_ref().is_some_and(|p| p.asks == Some(Asks::First) && !p.answered)
    }
}

impl Node {
    /// More than fifty loose things from another computer are together in one folder here: with
    /// "One folder", or because every delivery has one of its own.
    pub(super) fn keeps_many_together(&self) -> bool {
        let s = self.store.settings();
        match s.receive_mode.unwrap_or_default() {
            ReceiveMode::Loose => s.many == Many::Folder,
            ReceiveMode::Numbered => true,
            ReceiveMode::AppFolder => false,
        }
    }

    /// A send is over, all parts of it: is there something to ask about where it is?
    pub(super) fn ask_where(&mut self, tid: TransferId) {
        let over = |t: &&Transfer| {
            t.dir == Direction::In && t.phase == TransferPhase::Done && !t.goes_on() && t.put_away.is_none()
        };
        let Some(t) = find(&self.transfers, tid).filter(over) else { return };
        let (things, lines, mut own) = (t.things_in_all(), t.lines_in_all(), t.own_folders_in_all());
        own.dedup(); // (a later part goes into the first one's)
        let (peer, from, name) = (t.peer.clone(), t.peer_name.clone(), t.folder_name.clone());
        let Some(dir) = things.first().and_then(|t| t.at.parent()).map(Path::to_owned) else { return };
        let s = self.store.settings();
        let mode = s.receive_mode.unwrap_or_default();
        let (base, app) = loose_and_app(s);
        // (somebody may have chosen another folder while it came)
        let within = |t: &Thing| t.at.parent().is_some_and(|p| p == base || own.iter().any(|o| p == o));
        // (so many were to come, and they're in a folder of their own: also when some of them stayed behind)
        let many = mode == ReceiveMode::Loose && (things.len() > MANY || !own.is_empty()) && things.iter().all(within);
        // One such question at a time, also when two deliveries came at once
        let first = s.ask_place && !self.transfers.iter().any(Transfer::asks_first);
        let asks = match () {
            // (with the first delivery ever: one line under that question says it, and has the way back)
            _ if first && (many || own.is_empty()) => Some(Asks::First),
            _ if many => Some(Asks::Many),
            // (a big first part in its folder, and no more than that to say)
            _ if own.is_empty() => return,
            _ => None,
        };
        let place = if own.is_empty() { mode.into() } else { Place::Together };
        // (with "One folder", a send that was many only in all its parts isn't in it yet)
        let wanted = if many && s.many == Many::Folder { Place::Together } else { place };
        let mut made: Vec<_> = own.iter().map(|f| (Place::Together, f.clone())).collect();
        if place == Place::Numbered {
            made.push((place, dir.clone()));
        }
        let name = own.first().map_or(name, |f| name_of(f));
        let Some(t) = find_mut(&mut self.transfers, tid) else { return };
        t.put_away = Some(PutAway {
            peer,
            from,
            things,
            lines,
            asks,
            answered: false,
            ticked: false,
            left: Vec::new(),
            elsewhere: false,
            many,
            way: mode.into(),
            base,
            app,
            name,
            place,
            dir: own.into_iter().next().unwrap_or(dir),
            wanted,
            moving: None,
            saving: None,
            made,
            numbered: Vec::new(),
            note: None,
            copy: Vec::new(),
        });
        self.dirty = true;
        if wanted == Place::Together || asks.is_none() {
            self.put_there(tid);
        }
    }

    /// One of the pictures on Received was pressed.
    pub(super) fn cmd_put_away(&mut self, tid: TransferId, place: Place) -> Result<(), String> {
        let put = find_mut(&mut self.transfers, tid).and_then(|t| t.put_away.as_mut());
        let Some(put) = put else { return Err("That isn’t here any more.".into()) };
        // With the first question: the key in the line about so many at once. It's about these, and answers nothing
        let these = put.asks == Some(Asks::First) && put.many && matches!(place, Place::Together | Place::Apart);
        let mode = match (put.asks, place) {
            _ if these => None,
            (Some(Asks::Many), Place::Loose | Place::Together) => None,
            (Some(Asks::First), Place::Loose) => Some(ReceiveMode::Loose),
            (Some(Asks::First), Place::AppFolder) => Some(ReceiveMode::AppFolder),
            (Some(Asks::First), Place::Numbered) => Some(ReceiveMode::Numbered),
            _ => return Err("That can’t be chosen here.".into()),
        };
        // "Do this whenever more than 50 arrive" was ticked here: it means what's chosen last
        let many = (mode.is_none() && put.ticked).then(|| every_time(place));
        if mode.is_some() {
            put.answer(place);
        } else {
            put.wanted = if place == Place::Apart { Place::Loose } else { place };
            put.answered |= !these;
        }
        // The first delivery ever: this is how it's done from now on
        let receive_dir = mode.map(|m| put.dir_for(m).clone());
        let chosen_dir = chosen(&put.base);
        if mode.is_some() || many.is_some() {
            self.cmd_settings(SettingsPatch {
                receive_mode: mode,
                receive_dir,
                chosen_dir,
                many,
                ..Default::default()
            });
        }
        self.dirty = true;
        self.put_there(tid);
        Ok(())
    }

    /// A folder was picked, and files can be saved in it (`takes_files`): from now on they go there. In Settings, or
    /// (`tid`) where Received asks about the first delivery: that one goes there, too, as with the pictures.
    pub(super) fn cmd_receive_into(&mut self, dir: PathBuf, tid: Option<TransferId>) {
        let mode = self.store.settings().receive_mode.unwrap_or_default();
        let (base, app) = in_there(&dir);
        let receive_dir = Some(if mode == ReceiveMode::AppFolder { app.clone() } else { base.clone() });
        let asked = tid.and_then(|tid| self.put_away_of(tid)).filter(|p| p.asks == Some(Asks::First));
        if let Some(p) = asked {
            (p.base, p.app) = (base, app);
            p.left.extend(std::mem::take(&mut p.made).into_iter().map(|(_, folder)| folder));
            p.answer(mode.into());
            p.elsewhere = true;
        }
        let place_asked = Some(true);
        self.cmd_settings(SettingsPatch { receive_dir, chosen_dir: chosen(&dir), place_asked, ..Default::default() });
        self.dirty = true;
        if let Some(tid) = tid {
            self.put_there(tid);
        }
    }

    /// "Do this whenever more than 50 arrive", or Settings: which deliveries on screen it was ticked for.
    pub(super) fn every_time_is(&mut self, many: Many) {
        for p in self.transfers.iter_mut().filter_map(|t| t.put_away.as_mut()) {
            p.ticked = p.asks == Some(Asks::Many) && p.answered && every_time(p.wanted) == many;
        }
    }

    /// Where files go was chosen in Settings: Received doesn't ask about it any
    /// more. (What's pressed on Received is the setting. More than fifty at once
    /// is about these: that's still asked.)
    pub(super) fn answered_in_settings(&mut self) {
        let s = self.store.settings();
        let (mode, dir) = (s.receive_mode.unwrap_or_default(), s.receive_dir.clone());
        for p in self.transfers.iter_mut().filter_map(|t| t.put_away.as_mut()) {
            if p.asks == Some(Asks::First) && (p.way != mode.into() || *p.dir_for(mode) != dir) {
                p.asks = p.many.then_some(Asks::Many);
                self.dirty = true;
            }
        }
    }

    /// Of a delivery on screen, or of one that has left it while it was still moving.
    pub(super) fn put_away_of(&mut self, tid: TransferId) -> Option<&mut PutAway> {
        match find_mut(&mut self.transfers, tid).and_then(|t| t.put_away.as_mut()) {
            Some(p) => Some(p),
            None => self.leaving.get_mut(&tid),
        }
    }

    /// A newer one takes the place of this on the list. Nobody has put it away, and the pop-up can still speak of it.
    pub(super) fn made_way(&mut self, t: Transfer) {
        if t.dir == Direction::In && t.phase == TransferPhase::Done {
            self.lately.push_front((t.tid, t.saved_in_all()));
            self.lately.truncate(LATELY);
        }
        self.left_screen(t);
    }

    /// Its screen is gone. If its things are on their way somewhere, they still
    /// end where they were pressed to last.
    pub(super) fn left_screen(&mut self, t: Transfer) {
        self.done_with(&t);
        if let Some(p) = t.put_away.filter(|p| p.moving.is_some()) {
            self.leaving.insert(t.tid, p);
        }
    }

    /// Brings them to where they're wanted, unless they're there or on their way.
    fn put_there(&mut self, tid: TransferId) {
        let slow = self.cfg.fault_put_away_delay;
        let Some(p) = self.put_away_of(tid).filter(|p| p.moving.is_none() && !p.there()) else { return };
        (p.moving, p.note, p.elsewhere) = (Some(p.wanted), None, false);
        // (so many are loose in the folder that's said there, whatever was chosen for those that follow)
        let in_base = p.many || p.asks != Some(Asks::First);
        let (wanted, saving) = (p.wanted, p.saving.take());
        let (peer, from, base, name) = (p.peer.clone(), p.from.clone(), p.base.clone(), p.name.clone());
        let (mut things, lines) = (p.things.clone(), p.lines.clone());
        let before = p.made.iter().find(|(place, _)| *place == wanted).map(|(_, dir)| dir.clone());
        let made: Vec<PathBuf> = p.made.iter().map(|(_, dir)| dir.clone()).chain(p.left.clone()).collect();
        let goal = match wanted {
            Place::Loose | Place::Apart if in_base => Goal::Folder(base),
            Place::Loose | Place::Apart | Place::AppFolder => Goal::Folder(self.receive_dir_for(Some(peer))),
            Place::Together => Goal::Own(base, name),
            Place::Numbered => Goal::Numbered(self.store.settings().receive_dir.clone(), from),
        };
        let (note, internal) = (self.journal.moving_note(tid), self.internal_tx.clone());
        let work = move || {
            // (the one they were in a moment ago may still hold something)
            let there = before.filter(|dir| dir.is_dir()).map(|dir| (dir, false));
            let went = there.map_or_else(|| goal.reach(), Ok).and_then(|(dir, new)| {
                let mut made = made;
                made.extend(new.then(|| dir.clone()));
                let moved = put_away::bring(&mut things, &dir, &made, &lines, &note, slow)?;
                Ok((dir, new, moved))
            });
            let outcome = Outcome { things, note, went: went.map_err(|e| e.to_string()) };
            let _ = internal.blocking_send(Internal::PutAway(tid, Box::new(outcome)));
        };
        tokio::spawn(async move {
            // (its note says what the one before it said, until History is on the drive)
            if let Some(saving) = saving {
                let _ = saving.await;
            }
            let _ = tokio::task::spawn_blocking(work).await;
        });
    }

    pub(super) fn on_put_away(&mut self, tid: TransferId, outcome: Outcome) {
        let Outcome { things, note, went } = outcome;
        let Some(p) = self.put_away_of(tid) else { return };
        let (goal, lines) = (p.moving.take().unwrap_or(p.wanted), p.lines.clone());
        let before = p.numbered.clone();
        // (nobody pressed anything: Settings says so)
        let by_itself = goal == Place::Together && !p.answered;
        let (moved, what, why, tone) = match went {
            Err(e) => {
                p.note = Some(match p.things.len() {
                    _ if by_itself => {
                        format!("They couldn’t be kept in one folder: they’re loose in {}.", name_of(&p.base))
                    }
                    1 => "It couldn’t be moved. It’s where it was.".into(),
                    _ => "They couldn’t be moved. They’re where they were.".into(),
                });
                (Vec::new(), "Couldn’t move a delivery".to_owned(), Some(e), Some(Tone::Warn))
            }
            Ok((dir, new, Moved { moved, stayed, gone })) => {
                p.things = things;
                p.note = p.left_behind(&stayed, gone);
                // Nothing of it is there any more: that's said once, and there's nothing left to choose
                if gone == p.things.len() {
                    p.asks = p.asks.filter(|asks| *asks == Asks::First);
                    p.many = false;
                }
                if new {
                    p.made.retain(|(place, _)| *place != goal);
                    p.made.push((goal, dir.clone()));
                }
                if !moved.is_empty() {
                    (p.place, p.dir) = (goal, dir);
                }
                let numbered = p.things.iter().filter_map(Thing::numbered);
                p.numbered = numbered.map(|(name, saved_as)| TakenName { name, saved_as }).collect();
                if p.place == Place::Together {
                    p.name = name_of(&p.dir);
                }
                let n = plural(moved.len() as u64, "item", "items");
                // (always said: a folder's own brackets would be taken for it, in a report)
                let left = Some(format!("{} stayed", stayed.len()));
                (moved, format!("Moved {n} of a delivery to {}", name_of(&p.dir)), left, None)
            }
        };
        // Pressed again meanwhile? Else it's where it could be brought to
        let again = p.wanted != goal || p.elsewhere;
        let these =
            p.many && matches!((goal, p.place), (Place::Loose | Place::Together, Place::Loose | Place::Together));
        if !again && (p.asks != Some(Asks::First) || these) {
            p.wanted = p.place;
        }
        let copies = std::mem::take(&mut p.copy);
        let (dir, together, numbered) = (p.dir.display().to_string(), p.place == Place::Together, p.numbered.clone());
        let unasked = p.asks.is_none().then(|| p.note.clone()).flatten();
        if let Some(r) = find_mut(&mut self.transfers, tid).and_then(|t| t.result.as_mut()) {
            let now = |was: Option<String>| {
                let to = moved.iter().find(|(from, _)| was.as_deref().is_some_and(|w| from == Path::new(w)));
                to.map(|(_, to)| to.display().to_string()).or(was)
            };
            (r.open, r.first) = (now(r.open.take()), now(r.first.take()));
            r.reveal = if together { Some(dir.clone()) } else { r.first.clone() };
            r.saved_to = Some(dir);
            r.taken = r.taken.saturating_sub(before.len() as u64) + numbered.len() as u64;
            r.taken_names.retain(|n| !before.contains(n));
            r.taken_names.extend(numbered.into_iter().take(LISTED));
            r.notes.extend(unasked.filter(|n| !r.notes.contains(n)));
        }
        let saving = self.tell_history(&moved, &lines, move || put_away::settle(&note, None));
        if let Some(p) = self.put_away_of(tid) {
            p.saving = Some(saving);
        }
        self.say("saved", what, why, tone);
        self.dirty = true;
        if again {
            self.put_there(tid);
            // (Copy waits for where they end)
            if let Some(p) = self.put_away_of(tid) {
                p.copy.extend(copies);
            }
            return;
        }
        for reply in copies {
            self.cmd_copy_received(tid, reply);
        }
        // What was copied before is on the clipboard by where it was: put there again
        self.copy_follows(tid);
        if let Some(put) = self.leaving.remove(&tid)
            && let Some((_, at)) = self.lately.iter_mut().find(|(id, _)| *id == tid)
        {
            *at = put.whole();
        }
    }

    /// Where a delivery's things are now, in its own lines of History; `then`,
    /// once that's on the drive.
    fn tell_history(
        &mut self,
        moved: &[(PathBuf, PathBuf)],
        lines: &[HistoryId],
        then: impl FnOnce() + Send + 'static,
    ) -> JoinHandle<()> {
        if !moved.is_empty()
            && let Err(e) = self.history.moved(lines, moved)
        {
            self.say("history", "Couldn’t save where a delivery is now", Some(e.to_string()), Some(Tone::Dim));
        }
        let (saves, history) = (self.saves.clone(), self.history.path().to_owned());
        tokio::task::spawn_blocking(move || {
            saves.written(&history);
            then();
        })
    }

    /// At the start: a move that was under way when Ithmo went down is finished.
    pub(super) fn finish_moves(&self) {
        let (journal, internal) = (self.journal.clone(), self.internal_tx.clone());
        tokio::task::spawn_blocking(move || {
            for note in journal.moving_left() {
                let done = put_away::finish(&note);
                let _ = internal.blocking_send(Internal::MoveFinished(note, done));
            }
        });
    }

    pub(super) fn on_move_finished(&mut self, note: PathBuf, done: Finished) {
        let Finished { moved, lines, left } = done;
        if !moved.is_empty() {
            let n = plural(moved.len() as u64, "item", "items");
            self.say("saved", format!("Finished moving {n} of a delivery"), None, Some(Tone::Dim));
        }
        if left.is_some() {
            // (its drive isn't there, or something has one of them open)
            self.tech("saved", "some of a delivery is still to be put in its place: the next start tries again");
        }
        self.tell_history(&moved, &lines, move || put_away::settle(&note, left.as_ref()));
        self.dirty = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With this way of receiving, into this folder; `chosen`: the one it was made in.
    fn settings(mode: ReceiveMode, dir: &Path, chosen: Option<&Path>) -> Settings {
        let (receive_mode, receive_dir, chosen_dir) = (Some(mode), dir.to_owned(), chosen.map(Path::to_owned));
        Settings { receive_mode, receive_dir, chosen_dir, ..Settings::default() }
    }

    #[test]
    fn where_things_lie_loose_and_where_the_ithmo_folder_is() {
        use ReceiveMode::{AppFolder, Loose, Numbered};
        let (downloads, apart) = (default_dir(Loose), default_dir(AppFolder));
        for (mode, now) in [(Loose, &downloads), (AppFolder, &apart), (Numbered, &downloads)] {
            let s = settings(mode, now, None);
            assert_eq!(loose_and_app(&s), (downloads.clone(), apart.clone()), "{mode:?}");
            assert!(!is_chosen(&s), "{mode:?}: Downloads is nobody's choice");
        }
        // One of the person's own, from before Mission 12: also when it's called Ithmo
        for own in ["/Users/sam/Desktop/From the PC", "/Users/sam/Desktop/Ithmo"].map(Path::new) {
            for mode in [Loose, Numbered] {
                assert_eq!(loose_and_app(&settings(mode, own, None)), in_there(own));
            }
            let s = settings(AppFolder, own, None);
            assert_eq!(loose_and_app(&s), (own.to_owned(), own.to_owned()), "it's all in one place already");
            assert_eq!(receive_dir_as(&s, Loose), (own.to_owned(), Some(own.to_owned())), "never the one it's in");
        }
    }

    /// Mission 12 §16: there's one folder, and three ways to receive in it. Whatever it's called: one named Ithmo gets no
    /// second one inside it, and never leads to the folder it's in.
    #[test]
    fn another_way_or_another_folder_leads_where_the_bar_says() {
        use ReceiveMode::{AppFolder, Loose, Numbered};
        for (own, app) in [("Desktop/New arrivals", "Desktop/New arrivals/Ithmo"), ("Desktop/Ithmo", "Desktop/Ithmo")] {
            let [own, app] = [own, app].map(|p| Path::new("/Users/sam").join(p));
            let dir = |mode| if mode == AppFolder { &app } else { &own };
            for mode in [Loose, AppFolder, Numbered] {
                let s = settings(mode, dir(mode), chosen(&own).as_deref());
                assert!(is_chosen(&s), "{mode:?}");
                for next in [Loose, AppFolder, Numbered] {
                    let there = (dir(next).clone(), Some(own.clone()));
                    assert_eq!(receive_dir_as(&s, next), there, "{mode:?} to {next:?}");
                }
            }
        }
    }

    #[test]
    fn a_folder_nothing_can_be_saved_in_is_told_from_one_that_takes_files() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(takes_files(dir.path()), Ok(()));
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0, "it leaves nothing there");
        let gone = takes_files(&dir.path().join("Backups")).unwrap_err();
        assert_eq!(gone, "“Backups” isn’t there any more.");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let locked = dir.path().join("Shared");
            std::fs::create_dir(&locked).unwrap();
            std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o555)).unwrap();
            assert_eq!(takes_files(&locked).unwrap_err(), "Ithmo isn’t allowed to save in “Shared”.");
        }
    }
}
