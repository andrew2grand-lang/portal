//! Where a delivery is, once it has landed (Mission 11 §4.5, §8.2). Received
//! asks two things at most, never both: whether more than fifty at once stay
//! loose or go into one folder, and, with the first delivery ever, where files
//! go from now on. What's pressed happens at once, and everything that speaks
//! of the delivery follows: "saved in …", Show, Copy, Recent and History.
//!
//! Nothing waits for an answer: they are where Settings says until somebody
//! presses, and what was chosen stays when the screen goes. The moving itself
//! is `transfer/put_away.rs`.

use std::path::{Path, PathBuf};

use super::trust::default_dir;
use super::xfer::{Transfer, find, find_mut, numbered_folder, plural};
use super::{Internal, Node, SettingsPatch};
use crate::events::{Direction, Place, PutAwayView, Tone, TransferPhase};
use crate::proto::TransferId;
use crate::store::{Many, ReceiveMode};
use crate::transfer::put_away::{self, MANY, Moved, Thing};

pub struct PutAway {
    /// All there is, of every part of the send.
    things: Vec<Thing>,
    /// What's asked on Received (None: Settings has decided).
    asks: Option<Asks>,
    /// The folder they're loose in.
    base: PathBuf,
    /// What a folder of their own is called, or would be.
    name: String,
    /// Where they are…
    place: Place,
    dir: PathBuf,
    /// …and where they were pressed to. (They may be on their way.)
    wanted: Place,
    moving: Option<Place>,
    /// The folders made for this delivery, which go when they're empty.
    made: Vec<(Place, PathBuf)>,
    note: Option<String>,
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

/// What came of a move: the folder they went to, whether it was made for them, and what moved.
pub(super) type Outcome = Result<(PathBuf, bool, Moved), String>;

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
            folder: self.name.clone(),
            loose: name_of(&self.base),
            moving: self.moving.is_some(),
            note: self.note.clone(),
        })
    }

    /// All of it is where it's wanted. (One that stayed is tried again when that's pressed again.)
    fn there(&self) -> bool {
        self.place == self.wanted && self.things.iter().all(|t| t.at.parent() == Some(&self.dir))
    }

    /// For Copy: many together are copied as their folder, and what isn't in it beside it.
    pub fn whole(&self) -> Vec<PathBuf> {
        let folder = (self.place == Place::Together).then_some(&self.dir);
        let outside = |t: &&Thing| folder.is_none_or(|f| t.at.parent() != Some(f));
        folder.cloned().into_iter().chain(self.things.iter().filter(outside).map(|t| t.at.clone())).collect()
    }

    /// "2 files stayed in Downloads.", or nothing when all went along.
    fn stayed(&self, stayed: &[PathBuf]) -> Option<String> {
        let first = stayed.first()?;
        let folders = self.things.iter().any(|t| t.is_folder() && stayed.contains(&t.at));
        let what = if folders { ("item", "items") } else { ("file", "files") };
        let place = name_of(first.parent().unwrap_or(first));
        Some(format!("{} stayed in {place}.", plural(stayed.len() as u64, what.0, what.1)))
    }
}

impl Transfer {
    fn asks_first(&self) -> bool {
        self.put_away.as_ref().is_some_and(|p| p.asks == Some(Asks::First))
    }
}

impl Node {
    /// A send is over, all parts of it: is there something to ask about where it is?
    pub(super) fn ask_where(&mut self, tid: TransferId) {
        let over = |t: &&Transfer| {
            t.dir == Direction::In && t.phase == TransferPhase::Done && !t.goes_on() && t.put_away.is_none()
        };
        let Some(t) = find(&self.transfers, tid).filter(over) else { return };
        let (things, own, name) = (t.things_in_all(), t.own_folder.clone(), t.folder_name.clone());
        let Some(dir) = things.first().and_then(|t| t.at.parent()).map(Path::to_owned) else { return };
        let s = self.store.settings();
        let (mode, dir_now) = (s.receive_mode.unwrap_or_default(), s.receive_dir.clone());
        // (each way has a folder of its own, until one is chosen)
        let base = if dir_now == default_dir(mode) { default_dir(ReceiveMode::Loose) } else { dir_now };
        let many = things.len() > MANY && mode == ReceiveMode::Loose && s.many != Many::Loose;
        // (somebody may have chosen another folder while it came)
        let within = |t: &Thing| t.at.parent().is_some_and(|p| p == base || Some(p) == own.as_deref());
        // One such question at a time, also when two deliveries came at once
        let first = !s.place_asked && !self.transfers.iter().any(Transfer::asks_first);
        let asks = match s.many {
            Many::Ask if many && things.iter().all(within) => Some(Asks::Many),
            Many::Folder if many && things.iter().all(within) => None,
            _ if first && own.is_none() => Some(Asks::First),
            _ => return,
        };
        let place = if own.is_some() { Place::Together } else { mode.into() };
        let mut made: Vec<_> = own.clone().map(|f| (Place::Together, f)).into_iter().collect();
        if place == Place::Numbered {
            made.push((place, dir.clone()));
        }
        let Some(t) = find_mut(&mut self.transfers, tid) else { return };
        t.put_away = Some(PutAway {
            things,
            asks,
            base,
            name,
            place,
            dir: own.unwrap_or(dir),
            wanted: if asks.is_none() { Place::Together } else { place },
            moving: None,
            made,
            note: None,
        });
        self.dirty = true;
        // (with the setting, a send that was many only in all its parts isn't there yet)
        if asks.is_none() {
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
        put.wanted = place;
        // The first delivery ever: this is how it's done from now on. "Do this
        // whenever more than 50 arrive" is ticked: it means what's chosen last
        let always = mode.is_none() && self.store.settings().many != Many::Ask;
        let many = always.then_some(if place == Place::Together { Many::Folder } else { Many::Loose });
        if mode.is_some() || many.is_some() {
            self.cmd_settings(SettingsPatch { receive_mode: mode, many, ..Default::default() });
        }
        self.dirty = true;
        self.put_there(tid);
        Ok(())
    }

    /// Brings them to where they're wanted, unless they're there or on their way.
    fn put_there(&mut self, tid: TransferId) {
        let slow = self.cfg.fault_put_away_delay;
        let Some(t) = find(&self.transfers, tid) else { return };
        let (peer, from) = (t.peer.clone(), t.peer_name.clone());
        let Some(p) = t.put_away.as_ref().filter(|p| p.moving.is_none() && !p.there()) else { return };
        let (wanted, many) = (p.wanted, p.asks != Some(Asks::First));
        let (base, name) = (p.base.clone(), p.name.clone());
        let before = p.made.iter().find(|(place, _)| *place == wanted).map(|(_, dir)| dir.clone());
        let goal = match wanted {
            Place::Loose if many => Goal::Folder(base),
            Place::Loose | Place::AppFolder => Goal::Folder(self.receive_dir_for(Some(peer))),
            Place::Together => Goal::Own(base, name),
            Place::Numbered => Goal::Numbered(self.store.settings().receive_dir.clone(), from),
        };
        let Some(p) = find_mut(&mut self.transfers, tid).and_then(|t| t.put_away.as_mut()) else { return };
        (p.moving, p.note) = (Some(wanted), None);
        let (mut things, made) = (p.things.clone(), p.made.clone());
        let (note, internal) = (self.journal.moving_note(tid), self.internal_tx.clone());
        tokio::task::spawn_blocking(move || {
            // (the one they were in a moment ago may still hold something)
            let there = before.filter(|dir| dir.is_dir()).map(|dir| (dir, false));
            let outcome = there.map_or_else(|| goal.reach(), Ok).and_then(|(dir, new)| {
                let mut made: Vec<PathBuf> = made.into_iter().map(|(_, dir)| dir).collect();
                made.extend(new.then(|| dir.clone()));
                let moved = put_away::bring(&mut things, &dir, &made, &note, slow)?;
                Ok((dir, new, moved))
            });
            let _ = internal.blocking_send(Internal::PutAway(tid, things, outcome.map_err(|e| e.to_string())));
        });
    }

    pub(super) fn on_put_away(&mut self, tid: TransferId, things: Vec<Thing>, outcome: Outcome) {
        // History follows, also when the delivery's screen is gone by now
        let moved = outcome.as_ref().map_or(&[][..], |(_, _, m)| &m.moved);
        self.history_moved(moved, self.journal.moving_note(tid));
        self.dirty = true;
        let Some(t) = find_mut(&mut self.transfers, tid) else { return };
        let Some(p) = t.put_away.as_mut() else { return };
        let went = p.moving.take().unwrap_or(p.wanted);
        let (what, why, tone) = match outcome {
            Err(e) => {
                p.note = Some("They couldn’t be moved. They’re where they were.".into());
                ("Couldn’t move a delivery".to_owned(), Some(e), Some(Tone::Warn))
            }
            Ok((dir, new, Moved { moved, stayed })) => {
                p.things = things;
                p.note = p.stayed(&stayed);
                if new {
                    p.made.retain(|(place, _)| *place != went);
                    p.made.push((went, dir.clone()));
                }
                if !p.things.iter().any(|t| t.at.parent() == Some(&dir)) && stayed.is_empty() {
                    let was = name_of(&p.dir);
                    p.note = Some(format!("They aren’t in {was} any more. They may have been moved or deleted."));
                } else if !moved.is_empty() {
                    (p.place, p.dir) = (went, dir);
                }
                if p.place == Place::Together {
                    p.name = name_of(&p.dir);
                }
                if let Some(r) = t.result.as_mut() {
                    let first = p.things.first().map(|t| t.at.display().to_string());
                    let whole = (p.place == Place::Together).then(|| p.dir.display().to_string());
                    r.saved_to = Some(p.dir.display().to_string());
                    r.open = r.open.take().and(first.clone());
                    r.reveal = whole.or(first.clone());
                    r.first = first;
                }
                let n = plural(moved.len() as u64, "item", "items");
                let to = name_of(&p.dir);
                let left = (!stayed.is_empty()).then(|| format!("{} stayed", stayed.len()));
                (format!("Moved {n} of a delivery to {to}"), left, None)
            }
        };
        // Pressed again meanwhile? Else it's where it could be brought to
        let again = p.wanted != went;
        if !again && p.asks != Some(Asks::First) {
            p.wanted = p.place;
        }
        self.say("saved", what, why, tone);
        if again {
            self.put_there(tid);
        }
    }

    /// Done on Received: the question about all that follow was seen, and what's chosen stays.
    pub(super) fn left_received(&mut self, tid: TransferId) {
        if find(&self.transfers, tid).is_some_and(Transfer::asks_first) {
            self.cmd_settings(SettingsPatch { place_asked: Some(true), ..Default::default() });
        }
    }

    /// Where a delivery's things are now, in History; then nothing is left to finish.
    pub(super) fn history_moved(&mut self, moved: &[(PathBuf, PathBuf)], note: PathBuf) {
        if !moved.is_empty()
            && let Err(e) = self.history.moved(moved)
        {
            self.say("history", "Couldn’t save where a delivery is now", Some(e.to_string()), Some(Tone::Dim));
        }
        let (saves, history) = (self.saves.clone(), self.history.path().to_owned());
        tokio::task::spawn_blocking(move || {
            saves.written(&history);
            put_away::forget(&note);
        });
    }

    /// At the start: a move that was under way when Ithmo went down is finished.
    pub(super) fn finish_moves(&self) {
        let (journal, internal) = (self.journal.clone(), self.internal_tx.clone());
        tokio::task::spawn_blocking(move || {
            for note in journal.moving_left() {
                let moved = put_away::finish(&note);
                let _ = internal.blocking_send(Internal::MoveFinished(note, moved));
            }
        });
    }
}
