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
use crate::store::{Many, ReceiveMode};
use crate::transfer::LISTED;
use crate::transfer::put_away::{self, Finished, MANY, Moved, Thing};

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
            chosen: self.wanted,
            answered: self.answered,
            ticked: self.ticked,
            folder: self.name.clone(),
            loose: name_of(&self.base),
            moving: self.moving.is_some(),
            note: self.note.clone(),
        })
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

/// Where things lie loose with this receive folder, and where the Ithmo folder
/// is, or would be: one inside it. (Until Mission 12 a folder that somebody chose
/// while they had the Ithmo folder was that itself: it stays both.)
fn loose_and_app(mode: ReceiveMode, now: &Path) -> (PathBuf, PathBuf) {
    let is_ithmos = now.file_name().is_some_and(|n| n == crate::consts::APP_NAME);
    match (mode, now.parent()) {
        (ReceiveMode::AppFolder, _) if now == default_dir(mode) => (default_dir(ReceiveMode::Loose), now.to_owned()),
        (ReceiveMode::AppFolder, Some(base)) if is_ithmos => (base.to_owned(), now.to_owned()),
        (ReceiveMode::AppFolder, _) => (now.to_owned(), now.to_owned()),
        _ => (now.to_owned(), now.join(crate::consts::APP_NAME)),
    }
}

/// The receive folder for another way of receiving, in the same folder (Mission 12 §16).
pub(super) fn receive_dir_as(was: ReceiveMode, now: &Path, mode: ReceiveMode) -> PathBuf {
    let (base, app) = loose_and_app(was, now);
    if mode == ReceiveMode::AppFolder { app } else { base }
}

/// …and for the folder that somebody picked: with "Ithmo folder" the one inside it, unless it's one of that name.
fn picked(mode: ReceiveMode, dir: PathBuf) -> PathBuf {
    if dir.file_name().is_some_and(|n| n == crate::consts::APP_NAME) && mode == ReceiveMode::AppFolder {
        return dir;
    }
    receive_dir_as(ReceiveMode::Loose, &dir, mode)
}

/// Did somebody choose a folder of their own?
pub(super) fn is_chosen(mode: ReceiveMode, now: &Path) -> bool {
    loose_and_app(mode, now).0 != default_dir(ReceiveMode::Loose)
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
        let (base, app) = loose_and_app(mode, &s.receive_dir);
        let many = things.len() > MANY && mode == ReceiveMode::Loose;
        // (somebody may have chosen another folder while it came)
        let within = |t: &Thing| t.at.parent().is_some_and(|p| p == base || own.iter().any(|o| p == o));
        // One such question at a time, also when two deliveries came at once
        let first = s.ask_place && !self.transfers.iter().any(Transfer::asks_first);
        let asks = match () {
            _ if many && things.iter().all(within) => Some(Asks::Many),
            _ if first && own.is_empty() => Some(Asks::First),
            // (a big first part in its folder, and no more than that to say)
            _ if own.is_empty() => return,
            _ => None,
        };
        let place = if own.is_empty() { mode.into() } else { Place::Together };
        // (with "One folder", a send that was many only in all its parts isn't in it yet)
        let wanted = if asks == Some(Asks::Many) && s.many == Many::Folder { Place::Together } else { place };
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
        let mode = match (put.asks, place) {
            (Some(Asks::Many), Place::Loose | Place::Together) => None,
            (Some(Asks::First), Place::Loose) => Some(ReceiveMode::Loose),
            (Some(Asks::First), Place::AppFolder) => Some(ReceiveMode::AppFolder),
            (Some(Asks::First), Place::Numbered) => Some(ReceiveMode::Numbered),
            _ => return Err("That can’t be chosen here.".into()),
        };
        // "Do this whenever more than 50 arrive" was ticked here: it means what's chosen last
        let many = (mode.is_none() && put.ticked).then(|| every_time(place));
        (put.wanted, put.answered) = (place, true);
        // The first delivery ever: this is how it's done from now on
        let receive_dir = mode.map(|m| put.dir_for(m).clone());
        if mode.is_some() || many.is_some() {
            self.cmd_settings(SettingsPatch { receive_mode: mode, receive_dir, many, ..Default::default() });
        }
        self.dirty = true;
        self.put_there(tid);
        Ok(())
    }

    /// A folder was picked, and files can be saved in it (`takes_files`): from now on they go there. In Settings, or
    /// (`tid`) where Received asks about the first delivery: that one goes there, too, as with the pictures.
    pub(super) fn cmd_receive_into(&mut self, dir: PathBuf, tid: Option<TransferId>) {
        let mode = self.store.settings().receive_mode.unwrap_or_default();
        let receive_dir = Some(picked(mode, dir));
        let asked = tid.and_then(|tid| self.put_away_of(tid)).filter(|p| p.asks == Some(Asks::First));
        if let (Some(p), Some(dir)) = (asked, &receive_dir) {
            (p.base, p.app) = loose_and_app(mode, dir);
            p.left.extend(std::mem::take(&mut p.made).into_iter().map(|(_, folder)| folder));
            (p.wanted, p.answered, p.elsewhere) = (mode.into(), true, true);
        }
        self.cmd_settings(SettingsPatch { receive_dir, place_asked: Some(true), ..Default::default() });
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
            if p.asks == Some(Asks::First) && (p.wanted != mode.into() || *p.dir_for(mode) != dir) {
                p.asks = None;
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
        let (wanted, many, saving) = (p.wanted, p.asks != Some(Asks::First), p.saving.take());
        let (peer, from, base, name) = (p.peer.clone(), p.from.clone(), p.base.clone(), p.name.clone());
        let (mut things, lines) = (p.things.clone(), p.lines.clone());
        let before = p.made.iter().find(|(place, _)| *place == wanted).map(|(_, dir)| dir.clone());
        let made: Vec<PathBuf> = p.made.iter().map(|(_, dir)| dir.clone()).chain(p.left.clone()).collect();
        let goal = match wanted {
            Place::Loose if many => Goal::Folder(base),
            Place::Loose | Place::AppFolder => Goal::Folder(self.receive_dir_for(Some(peer))),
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
        let by_itself = p.asks != Some(Asks::First) && !p.answered;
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
                if gone == p.things.len() && p.asks == Some(Asks::Many) {
                    p.asks = None;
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
        if !again && p.asks != Some(Asks::First) {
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
        self.leaving.remove(&tid);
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

    #[test]
    fn where_things_lie_loose_and_where_the_ithmo_folder_is() {
        use ReceiveMode::{AppFolder, Loose, Numbered};
        let (downloads, apart) = (default_dir(Loose), default_dir(AppFolder));
        for (mode, now) in [(Loose, &downloads), (AppFolder, &apart), (Numbered, &downloads)] {
            assert_eq!(loose_and_app(mode, now), (downloads.clone(), apart.clone()), "{mode:?}");
        }
        // One of the person's own
        let own = Path::new("/Users/sam/Desktop/From the PC").to_owned();
        for mode in [Loose, Numbered] {
            assert_eq!(loose_and_app(mode, &own), (own.clone(), own.join("Ithmo")));
        }
        assert_eq!(loose_and_app(AppFolder, &own), (own.clone(), own), "it's all in one place already");
    }

    /// Mission 12 §16: there's one folder, and three ways to receive in it.
    #[test]
    fn another_way_or_another_folder_leads_where_the_bar_says() {
        use ReceiveMode::{AppFolder, Loose, Numbered};
        let own = Path::new("/Users/sam/Desktop/New arrivals");
        for (mode, dir) in [(Loose, own.to_owned()), (AppFolder, own.join("Ithmo")), (Numbered, own.to_owned())] {
            assert_eq!(picked(mode, own.to_owned()), dir, "{mode:?}");
            assert!(is_chosen(mode, &dir), "{mode:?}");
            for next in [Loose, AppFolder, Numbered] {
                assert_eq!(receive_dir_as(mode, &dir, next), picked(next, own.to_owned()), "{mode:?} to {next:?}");
            }
            assert!(!is_chosen(mode, &default_dir(mode)), "{mode:?}: Downloads is nobody's choice");
        }
        // One that's called so already gets no second one inside it
        let its_own = Path::new("/Users/sam/Desktop/Ithmo").to_owned();
        assert_eq!(picked(AppFolder, its_own.clone()), its_own);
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
