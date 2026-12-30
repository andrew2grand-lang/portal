//! Everything Ithmo says to somebody who isn't looking at it (Mission 11 §7):
//! one route for all of it, and Ithmo's own pop-up.
//!
//! **Ithmo is the front app → a note in its window. It isn't → the pop-up.**
//! `main_focused` decides, and it's never both. (What the window shows by
//! itself, a delivery or somebody's question, needs no note there. Of a send
//! that's complete the window knows itself whether its screen is the one that's
//! open: if not, it says so in its foot.) A
//! delivery that's complete also brings the window forward, if Settings says so:
//! that's the pop-up **and** the window (Mission 12, item 11; it was the one or
//! the other, DECISIONS 644). The two never say it at different times: the pop-up
//! waits until the bar in a window that can be seen is full, and one that can't
//! be seen shows no bar any more (item 39). System
//! notifications are gone: this is part of the app, so "Do Not Disturb" and
//! Focus aren't asked about (the owner's word).
//!
//! The words are the core's (`portal_core::news`). What shows and when is in
//! `stage.rs`, where it stands in `place.rs`, both without a window. The window
//! itself is `mac.rs` or `win.rs`: it never takes the keyboard, not when it
//! comes, not when it's pressed; it's see-through and lets clicks through
//! except on what's visible. While it shows, the pointer is looked at about
//! thirty times a second; when nothing shows, nothing looks.
//!
//! Everything here is on the main thread.

mod place;
mod stage;

#[cfg(target_os = "macos")]
#[path = "mac.rs"]
mod imp;
#[cfg(windows)]
#[path = "win.rs"]
mod imp;
#[cfg(not(any(target_os = "macos", windows)))]
#[path = "other.rs"]
mod imp;

use std::cell::RefCell;
use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use portal_core::events::{PairStep, Snapshot, TransferPhase};
use portal_core::ids::TransferId;
use portal_core::news::{Does, Help, Message, News};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use self::stage::{Act, Point, Press, Stage};
use crate::bridge::Bridge;

pub const LABEL: &str = "popup";
/// The page's events come by this name.
const EVENT: &str = "popup";
/// The window: as large as the open card with its shadow can be. The pop-up's
/// lower edge is this far above the window's. (`--popup-window-w`, `-h` and
/// `--popup-foot` in tokens.css; popupLogic.test.ts keeps them in step.)
pub const WINDOW_W: f64 = 560.0;
pub const WINDOW_H: f64 = 170.0;
pub const FOOT: f64 = 60.0;

/// While it shows, and while it rides up or down.
const LOOKS: Duration = Duration::from_millis(33);
const LOOKS_RIDING: Duration = Duration::from_millis(16);
/// So many of the window's notes are known by their number.
const NOTES_KEPT: usize = 16;

/// Settings → General → Show pop-ups, kept current by the bridge.
pub static ON: AtomicBool = AtomicBool::new(true);
/// Something shows or waits, also for its bar, so each new state of the core is compared with it.
static BUSY: AtomicBool = AtomicBool::new(false);
/// What the computers are called that Ithmo knows: a reason can have one of them in it (`with_names`).
static COMPUTERS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// What the page is told.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ToPage {
    /// (It's always drawn dark: Mission 12, item 38. Appearance is the window's.)
    Show {
        id: u64,
        message: Box<Message>,
    },
    Open {
        id: u64,
        on: bool,
    },
    Leave {
        id: u64,
    },
    /// Where the pointer is on it, in the page's pixels; `x` is None when it has left.
    Point {
        x: Option<f64>,
        y: f64,
    },
    /// Somebody pressed there (Windows: the page gets no input of its own).
    #[cfg_attr(not(windows), allow(dead_code, reason = "a panel's page hears clicks itself"))]
    Press {
        x: f64,
        y: f64,
    },
}

/// The note for the window, on the core's own channel.
#[derive(Clone, Serialize)]
#[serde(tag = "type", rename = "note", rename_all = "camelCase")]
struct Note {
    id: u64,
    message: Message,
}

/// It was asked at this moment, and this is what came back.
struct Asked<T>(Instant, T);

#[derive(Default)]
struct Popup {
    stage: Stage,
    window: Option<imp::Window>,
    building: bool,
    /// The page has said that it's there.
    ready: bool,
    /// Somebody is looking after it already (`look_after`).
    looked_after: bool,
    /// Of the message on screen: the screen it's on, and how it rides.
    home: Option<imp::Look>,
    ride: place::Ride,
    #[cfg(target_os = "macos")]
    hiding: place::HidingDock,
    /// The pointer was on it when the page last heard of it.
    pointed: bool,
    open: bool,
    #[cfg(target_os = "macos")]
    dock: Option<Asked<portal_sys::desktop::Dock>>,
    /// What stands in the window's note, or did lately.
    notes: VecDeque<(u64, News)>,
    note_ids: u64,
}

thread_local! {
    static POPUP: RefCell<Popup> = RefCell::default();
}

fn with<T>(f: impl FnOnce(&mut Popup) -> T) -> T {
    POPUP.with(|p| f(&mut p.borrow_mut()))
}

/// Where the pop-up's panel is: on screen or not, with the keyboard or not, and its place (`mac.rs`).
/// For the end-to-end test only. Main thread.
#[cfg(all(feature = "e2e-remote", target_os = "macos"))]
pub fn stands() -> Option<(bool, bool, [f64; 4])> {
    with(|p| p.window.as_ref().and_then(imp::Window::stands))
}

// ---- One route for everything -------------------------------------------------

/// Something happened. From any thread.
pub fn tell(app: &AppHandle, news: News) {
    if crate::shell::QUITTING.load(Ordering::SeqCst) {
        return; // (what's under way stops now, and that's no news)
    }
    let handle = app.clone();
    if let Err(e) = app.run_on_main_thread(move || route(&handle, news)) {
        tracing::warn!("couldn't say it: {e}");
    }
}

/// Ithmo is ending: it goes from the screen at once.
pub fn hide() {
    with(|p| p.window.iter().for_each(|w| w.hide()));
}

/// Where it's said. (That the window comes forward as well is `comes_forward`'s.)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Where {
    /// The window comes forward and shows it, and that's all: somebody asks.
    Forward,
    /// The window is in front and shows it by itself.
    There,
    /// …or in a note, if its screen for it isn't the one that's open (only the window knows: notes.ts).
    Note,
    PopUp,
    Nowhere,
}

fn place_for(news: &News, in_front: bool, forward: bool, popups: bool) -> Where {
    let on_its_own = matches!(news, News::Arrived { .. } | News::WantsToSend { .. } | News::WantsToPair { .. });
    match () {
        _ if matches!(news, News::WantsToSend { .. }) && forward => Where::Forward,
        _ if in_front && on_its_own => Where::There,
        _ if in_front => Where::Note,
        _ if popups || news.kind().asks() => Where::PopUp,
        _ => Where::Nowhere,
    }
}

/// A delivery or a send that's complete.
fn is_over_there(news: &News) -> bool {
    matches!(news, News::Arrived { .. } | News::Sent { .. })
}

/// The window comes forward for a delivery, whatever else says it (Settings: "Bring Ithmo forward…").
fn comes_forward(news: &News, in_front: bool, forward: bool) -> bool {
    matches!(news, News::Arrived { .. }) && forward && !in_front
}

/// The window shows its bar for at least this long (`MOMENT_MS` in the page's moment.ts), and it
/// hears of the start a little later than the core knows of it.
const BAR: Duration = Duration::from_millis(2000 + 200);

/// How long until the bar in the window is full, where the window can be seen.
fn bar_left(news: &News, seen: bool) -> Option<Duration> {
    let (News::Arrived { moved, .. } | News::Sent { moved, .. }) = news else { return None };
    BAR.checked_sub(*moved).filter(|left| seen && !left.is_zero())
}

fn route(app: &AppHandle, news: News) {
    let (in_front, forward) = (crate::window::in_front(app), crate::shell::BRING_FORWARD.load(Ordering::SeqCst));
    let seen = crate::window::on_screen(app);
    if is_over_there(&news) && !in_front && !seen {
        // Nobody sees its bar: when the window comes it shows what's there, from its first moment
        if let Err(e) = app.emit_to(crate::shell::MAIN, crate::bridge::EVENT, Told::of(&news)) {
            tracing::warn!("the window didn't hear that it's over: {e}");
        }
    }
    if comes_forward(&news, in_front, forward) {
        tracing::info!(target: "portal", "said {:?}: Forward", news.kind());
        crate::window::bring_forward(app, "something arrived");
    }
    if let Some(left) = bar_left(&news, seen).filter(|_| !in_front) {
        let app = app.clone();
        let id = with(|p| p.stage.waits(news));
        BUSY.store(true, Ordering::SeqCst);
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(left).await;
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || {
                let news = with(|p| p.stage.waited(id));
                BUSY.store(with(|p| p.stage.listens()), Ordering::SeqCst);
                news.into_iter().for_each(|news| said(&handle, news));
            });
        });
        return;
    }
    said(app, news);
}

/// The window's page: the bar's moment is over for this one (`moment.ts`).
#[derive(Clone, Serialize)]
#[serde(tag = "type", rename = "told", rename_all = "camelCase")]
struct Told {
    /// In the window's form (`Display`): as a number, no transfer the window knows would have it.
    transfers: Vec<String>,
}

impl Told {
    fn of(news: &News) -> Self {
        let transfers = match news {
            News::Arrived { transfer, .. } => vec![*transfer],
            News::Sent { each, .. } => each.clone(),
            _ => vec![],
        };
        Self { transfers: transfers.iter().map(ToString::to_string).collect() }
    }
}

fn said(app: &AppHandle, news: News) {
    let (in_front, forward) = (crate::window::in_front(app), crate::shell::BRING_FORWARD.load(Ordering::SeqCst));
    let to = place_for(&news, in_front, forward, ON.load(Ordering::SeqCst));
    // (kinds only: what it's about is in Details)
    tracing::info!(target: "portal", "said {:?}: {to:?}", news.kind());
    match to {
        Where::Forward => crate::window::bring_forward(app, "somebody asks"),
        Where::There | Where::Nowhere => {}
        Where::Note => note(app, news),
        Where::PopUp => {
            let now = Instant::now();
            let acts = with(|p| p.stage.tell(news, now));
            act_on(app, acts);
        }
    }
}

fn note(app: &AppHandle, news: News) {
    let note = with(|p| {
        p.note_ids += 1;
        let note = Note { id: p.note_ids, message: news.message() };
        p.notes.push_back((note.id, news));
        while p.notes.len() > NOTES_KEPT {
            p.notes.pop_front();
        }
        note
    });
    if let Err(e) = app.emit_to(crate::shell::MAIN, crate::bridge::EVENT, note) {
        tracing::warn!("the note didn't reach the window: {e}");
    }
}

/// The main window is in front now: it shows what the pop-up had to say. Never both.
pub fn window_in_front(app: &AppHandle) {
    // (Windows' framework says so of a window that only came forward, for a delivery, while
    // somebody works in another one: the pop-up was gone again 0.16 s after it came)
    if !BUSY.load(Ordering::SeqCst) || !crate::window::in_front(app) {
        return;
    }
    let (left, acts) = with(|p| p.stage.hand_over(Instant::now()));
    act_on(app, acts);
    left.into_iter().for_each(|news| said(app, news));
}

/// Each new state of the core: what has been answered somewhere else, was taken
/// back, or isn't there any more goes.
pub fn follow(app: &AppHandle, s: &Snapshot) {
    *COMPUTERS.lock().unwrap_or_else(|e| e.into_inner()) = s.peers.iter().map(|p| p.name.clone()).collect();
    if !BUSY.load(Ordering::SeqCst) {
        return;
    }
    let (handle, s) = (app.clone(), s.clone());
    let _ = app.run_on_main_thread(move || {
        let acts = with(|p| p.stage.drop_if(|news| is_over(&s, news), Instant::now()));
        act_on(&handle, acts);
    });
}

/// A person has put this delivery or send away in the window: nobody has to be told of it any more.
pub fn put_away(app: &AppHandle, id: TransferId) {
    if !BUSY.load(Ordering::SeqCst) {
        return;
    }
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let acts = with(|p| p.stage.drop_if(|news| is_about(news, id), Instant::now()));
        act_on(&handle, acts);
    });
}

fn is_about(news: &News, id: TransferId) -> bool {
    matches!(news, News::Arrived { transfer, .. } | News::Sent { transfer, .. } if *transfer == id)
}

/// A transfer that didn't go well: once it's off the list it was sent again or put away, and that's over. (Not one
/// that's done: that's told until a person puts it away. The next one from the same computer takes its place on the
/// list, and that says nothing of the first, which went unsaid.)
fn over_without(news: &News) -> Option<TransferId> {
    match news {
        News::Stopped { transfer, .. } | News::NothingSent { transfer, .. } | News::NothingArrived { transfer, .. } => {
            Some(*transfer)
        }
        _ => None,
    }
}

fn is_over(s: &Snapshot, news: &News) -> bool {
    let the = |id| s.transfers.iter().find(|t| t.id == id);
    match news {
        News::WantsToSend { transfer, .. } => {
            the(*transfer).is_none_or(|t| t.phase != TransferPhase::Offered || t.accepting)
        }
        News::WantsToPair { peer, .. } => {
            s.pairing.as_ref().is_none_or(|p| p.peer_id != *peer || p.mine || p.step != PairStep::Asked)
        }
        News::CloudAsks { transfer, .. } => the(*transfer).is_none_or(|t| t.asks.is_none()),
        News::PairingLocked { .. } => !s.me.pairing_locked,
        _ => over_without(news).is_some_and(|id| the(id).is_none()),
    }
}

// ---- The window -----------------------------------------------------------------

fn act_on(app: &AppHandle, acts: Vec<Act>) {
    for act in acts {
        match act {
            Act::Show { id, message } => {
                with(|p| p.settle(Instant::now()));
                if !with(|p| p.window.is_some()) {
                    // (its page asks for the message as soon as it's there: `popup_ready`)
                    build(app);
                    continue;
                }
                with(|p| {
                    (p.open, p.pointed) = (false, false);
                    p.put(Instant::now());
                    if let Some(w) = &p.window {
                        w.show();
                    }
                });
                say(app, ToPage::Show { id, message: Box::new(with_names(*message)) });
            }
            Act::Open { id, on } => {
                with(|p| p.open = on);
                say(app, ToPage::Open { id, on });
            }
            Act::Leave { id } => say(app, ToPage::Leave { id }),
            Act::Catch(on) => with(|p| p.window.iter().for_each(|w| w.catch_clicks(on))),
        }
    }
    BUSY.store(with(|p| p.stage.listens()), Ordering::SeqCst);
    look_after(app);
}

/// With the computers' names that are in its line, too: the page shortens those, and not the reason.
fn with_names(mut message: Message) -> Message {
    let known = COMPUTERS.lock().unwrap_or_else(|e| e.into_inner());
    let more: Vec<_> =
        known.iter().filter(|n| message.line.contains(*n) && !message.names.contains(n)).cloned().collect();
    message.names.extend(more);
    message
}

fn say(app: &AppHandle, what: ToPage) {
    if with(|p| p.ready)
        && let Err(e) = app.emit_to(LABEL, EVENT, what)
    {
        tracing::warn!("the pop-up's page didn't hear it: {e}");
    }
}

/// Once, when it's first needed; it's kept after that. (On Windows a web view
/// takes most of a second to build, and what the pop-up says is news.)
fn build(app: &AppHandle) {
    if with(|p| std::mem::replace(&mut p.building, true)) {
        return;
    }
    // Not while `POPUP` is borrowed: building waits for the web view, and lets other work go on
    let page = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html?view=popup".into()));
    let page = crate::driveable(page)
        .title(app.package_info().name.clone())
        .inner_size(WINDOW_W, WINDOW_H)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .minimizable(false)
        .maximizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .focusable(false)
        .accept_first_mouse(true)
        .visible(false);
    match page.build().and_then(imp::Window::new) {
        Ok(window) => with(|p| {
            p.window = Some(window);
            p.put(Instant::now());
            p.window.iter().for_each(|w| w.show());
        }),
        Err(e) => {
            tracing::warn!("couldn't make the pop-up's window: {e}");
            with(|p| (p.stage, p.building) = (Stage::default(), false));
        }
    }
}

/// Windows: nothing draws it any more (`webviews`). It goes; what it has to say stays.
#[cfg(windows)]
pub fn take_down(app: &AppHandle) {
    with(|p| (p.window, p.building, p.ready) = (None, false, false));
    if let Some(w) = app.get_webview_window(LABEL) {
        let _ = w.destroy();
    }
}

/// …and there's another one, if something is still to be said.
#[cfg(windows)]
pub fn back_again(app: &AppHandle) {
    if with(|p| p.stage.busy()) {
        build(app);
    }
}

/// Looks after it for as long as it shows or something waits.
fn look_after(app: &AppHandle) {
    let start = with(|p| {
        let start = !p.looked_after && p.stage.busy() && p.ready;
        p.looked_after |= start;
        start
    });
    if !start {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut wait = LOOKS;
        loop {
            tokio::time::sleep(wait).await;
            let (tx, rx) = tokio::sync::oneshot::channel();
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || {
                let _ = tx.send(look(&handle));
            });
            match rx.await {
                Ok(Some(next)) => wait = next,
                _ => return,
            }
        }
    });
}

/// One look: the pointer, and what's at the bottom of the screen. When to look next; None: nothing is left to look after.
fn look(app: &AppHandle) -> Option<Duration> {
    let now = Instant::now();
    let (acts, point) = with(|p| {
        let at = p.follow_the_desktop(now);
        let acts = p.stage.tick(at, now);
        (acts, p.point(at))
    });
    act_on(app, acts);
    if let Some(point) = point {
        say(app, point);
    }
    with(|p| {
        if !p.stage.showing() {
            p.window.iter().for_each(|w| w.hide());
            p.home = None;
        }
        match () {
            _ if p.stage.showing() && p.ride.moving(now) => Some(LOOKS_RIDING),
            _ if p.stage.showing() => Some(LOOKS),
            _ => {
                p.looked_after = false;
                None
            }
        }
    })
}

impl Popup {
    /// A message is about to come up: on the screen the pointer is on, in its place at once.
    fn settle(&mut self, now: Instant) {
        self.home = imp::look();
        self.ride = place::Ride::at(self.foot(now));
    }

    /// What's at the bottom of its screen reaches this far up, in the page's pixels.
    fn foot(&mut self, now: Instant) -> f64 {
        let Some(home) = self.home else { return 0.0 };
        self.foot_of(home, now)
    }

    #[cfg(target_os = "macos")]
    fn foot_of(&mut self, home: imp::Look, now: Instant) -> f64 {
        if self.dock.as_ref().is_none_or(|a| now.saturating_duration_since(a.0) >= Duration::from_secs(2)) {
            self.dock = Some(Asked(now, portal_sys::desktop::dock()));
        }
        let dock = self.dock.as_ref().map(|a| a.1).filter(|d| d.at_the_bottom);
        match dock {
            // (at a side it takes nothing at the bottom)
            None => 0.0,
            Some(d) if d.hides => {
                let up = imp::look().map_or(f64::MAX, |l| if home.has(l.pointer) { l.up() } else { f64::MAX });
                self.hiding.foot(d.tile, up, now)
            }
            Some(_) => home.dock(),
        }
    }

    #[cfg(windows)]
    fn foot_of(&mut self, home: imp::Look, _now: Instant) -> f64 {
        portal_sys::desktop::taskbar_over(home.area()) / home.scale()
    }

    #[cfg(not(any(target_os = "macos", windows)))]
    fn foot_of(&mut self, _home: imp::Look, _now: Instant) -> f64 {
        0.0
    }

    /// Puts it where it belongs at this moment. Where the pointer is, as the
    /// pop-up sees it (None: not known).
    fn follow_the_desktop(&mut self, now: Instant) -> Option<Point> {
        let home = self.home.filter(|_| self.stage.showing())?;
        let foot = self.foot(now);
        self.ride.follow(foot, now);
        self.put(now);
        let (right, up) = home.offset_of(imp::look()?);
        Some(Point { x: right, y: up - self.ride.now(now) })
    }

    fn put(&self, now: Instant) {
        if let (Some(w), Some(home)) = (&self.window, self.home) {
            w.put(home, self.ride.now(now) - FOOT);
        }
    }

    /// What the page hears of the pointer: only while it's open, and once when it has left.
    fn point(&mut self, at: Option<Point>) -> Option<ToPage> {
        let at = at.filter(|p| self.open && p.x.abs() <= WINDOW_W / 2.0 && (0.0..=WINDOW_H - FOOT).contains(&p.y));
        let was = std::mem::replace(&mut self.pointed, at.is_some());
        match at {
            Some(p) => Some(ToPage::Point { x: Some(p.x + WINDOW_W / 2.0), y: WINDOW_H - FOOT - p.y }),
            None => was.then_some(ToPage::Point { x: None, y: 0.0 }),
        }
    }
}

/// Windows: pressed there, in the page's pixels.
#[cfg(windows)]
fn pressed_at(app: &AppHandle, x: f64, y: f64) {
    say(app, ToPage::Press { x, y });
}

// ---- What its page says ------------------------------------------------------------

/// Only the pop-up's own page may call these.
fn is_popup(window: &WebviewWindow) -> bool {
    window.label() == LABEL
}

/// The page is there (again): what to show now, if anything.
#[tauri::command]
pub fn popup_ready(app: AppHandle, window: WebviewWindow) -> Option<ToPage> {
    if !is_popup(&window) {
        return None;
    }
    let show = with(|p| {
        p.ready = true;
        p.stage.again(Instant::now())
    });
    act_on(&app, Vec::new());
    show.map(|(id, message)| ToPage::Show { id, message: Box::new(with_names(message)) })
}

#[tauri::command]
pub fn popup_size(app: AppHandle, window: WebviewWindow, id: u64, small: f64, open: f64) {
    if is_popup(&window) {
        with(|p| p.stage.sized(id, small, open, Instant::now()));
        act_on(&app, Vec::new());
    }
}

#[tauri::command]
pub fn popup_gone(app: AppHandle, window: WebviewWindow, id: u64) {
    if is_popup(&window) {
        let acts = with(|p| p.stage.gone(id, Instant::now()));
        act_on(&app, acts);
    }
}

#[tauri::command]
pub fn popup_press(app: AppHandle, window: WebviewWindow, id: u64, does: String) {
    let press = match &*does {
        "close" => Some(Press::Close),
        "card" => Some(Press::Card),
        "tap" => Some(Press::Tap),
        key => serde_json::from_value(key.into()).ok().map(Press::Key),
    };
    let Some(press) = press.filter(|_| is_popup(&window)) else { return };
    let (what, acts) = with(|p| p.stage.press(id, press, Instant::now()));
    act_on(&app, acts);
    let Some((news, press)) = what else { return };
    let does = match press {
        Press::Key(does) => does,
        _ => Does::Open,
    };
    tauri::async_runtime::spawn(async move {
        match carry_out(&app, &news, does).await {
            Ok(None) => {}
            Ok(Some(next)) => tell(&app, next),
            Err(no) => tell(&app, News::NotDone { what: no.what.into(), why: no.why }),
        }
    });
}

/// A key on the note in the window. A refusal is a sentence, for the note itself.
#[tauri::command]
pub async fn portal_note_press(app: AppHandle, id: u64, does: Does) -> Result<(), String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    let _ = app.run_on_main_thread(move || {
        let _ = tx.send(with(|p| p.notes.iter().find(|(n, _)| *n == id).map(|(_, news)| news.clone())));
    });
    let Ok(Some(news)) = rx.await else { return Err("That note is too old.".into()) };
    if let Some(next) = carry_out(&app, &news, does).await.map_err(|no| no.why)? {
        tell(&app, next);
    }
    Ok(())
}

// ---- What its keys do ----------------------------------------------------------------

/// "Not copied", and why.
struct No {
    what: &'static str,
    why: String,
}

fn no(what: &'static str) -> impl FnOnce(String) -> No {
    move |why| No { what, why }
}

/// Does it, and says what's to be said next, if anything.
async fn carry_out(app: &AppHandle, news: &News, does: Does) -> Result<Option<News>, No> {
    let Some(bridge) = app.try_state::<Bridge>() else { return Ok(None) };
    let core = &bridge.core;
    let count = match news {
        News::NotShared { count, .. } | News::ClipboardNotSent { help: Help::SendAnyway { count }, .. } => Some(*count),
        _ => None,
    };
    let transfer = match news {
        News::Arrived { transfer, .. }
        | News::Sent { transfer, .. }
        | News::WantsToSend { transfer, .. }
        | News::Stopped { transfer, .. }
        | News::NothingSent { transfer, .. }
        | News::NothingArrived { transfer, .. }
        | News::CloudAsks { transfer, .. } => Some(*transfer),
        _ => None,
    };
    match (does, transfer) {
        (Does::SendAnyway, _) => {
            let Some(count) = count else { return Ok(None) };
            let sent = core.send_private(count).await.map_err(no("Not sent"))?;
            Ok(Some(News::ClipboardSent { to: sent.to, files: None }))
        }
        (Does::PutOnShelf, _) => {
            core.clip_to_shelf(count).await.map_err(no("Not put on the Shelf"))?;
            Ok(Some(News::OnShelf))
        }
        (Does::SendAsFile | Does::SendClipboard, _) => Ok(Some(crate::clipboard::send(app, None).await)),
        (Does::Copy, Some(id)) => match core.copy_received(id).await.map_err(no("Not copied"))? {
            None => Ok(None),
            Some(why) => Err(No { what: "Not everything was copied", why }),
        },
        (Does::Show, Some(id)) => show_in_folder(app, core, id).await.map(|()| None).map_err(no("Not there")),
        (Does::Decline, Some(id)) => {
            core.decline(id).await;
            Ok(None)
        }
        (Does::Accept, Some(id)) => {
            core.accept(id, false).await;
            Ok(None)
        }
        (Does::Ignore, _) => {
            core.pairing(portal_core::node::PairAction::Ignore).await.map(|()| None).map_err(no("Not ignored"))
        }
        (Does::Open, _) => {
            let (handle, news) = (app.clone(), news.clone());
            let _ = app.run_on_main_thread(move || open(&handle, &news));
            Ok(None)
        }
        // A key about a transfer on a message that isn't about one: there is none
        (Does::Copy | Does::Show | Does::Decline | Does::Accept, None) => Ok(None),
    }
}

async fn show_in_folder(app: &AppHandle, core: &portal_core::Core, id: TransferId) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let Some(path) = core.where_it_is(id).await else {
        return Err("Ithmo doesn’t know any more where it is. History may.".into());
    };
    if !path.exists() {
        return Err(portal_core::open::not_there_words(&[path]));
    }
    app.opener().reveal_item_in_dir(path).map_err(|e| e.to_string())
}

/// Pressed beside its keys, or Open: Ithmo, at the right place.
fn open(app: &AppHandle, news: &News) {
    match news {
        News::WantsToSend { .. } if !crate::window::visible(app) => return crate::shell::open_accept(app),
        News::ShelfFull { .. } | News::OnShelf => crate::window::open_at(app, "shelf"),
        News::NotShared { .. }
        | News::ClipboardSent { .. }
        | News::ClipboardNotSent { .. }
        | News::NotSynced { .. } => {
            crate::window::open_at(app, "clipboard");
        }
        News::PairingLocked { .. } => crate::window::open_at(app, "devices"),
        _ => crate::window::open_at(app, "send"),
    }
    crate::window::show(app, "the pop-up was pressed");
}

#[cfg(test)]
mod tests {
    use super::*;
    use portal_core::news::Arrived;

    fn arrived() -> News {
        let what = Arrived::One { name: "plan.pdf".into(), folder: false };
        let (from, place) = ("Desk PC".into(), "Downloads".into());
        News::Arrived {
            transfer: TransferId::from_number(1),
            from,
            what,
            place,
            together: false,
            part: None,
            moved: Duration::ZERO,
        }
    }
    fn sent() -> News {
        let what = Arrived::One { name: "3gb.bin".into(), folder: false };
        let (transfer, to) = (TransferId::from_number(2), vec!["Desk PC".into()]);
        News::Sent { transfer, each: vec![transfer], to, what, part: None, moved: Duration::ZERO }
    }
    fn wants_to_send() -> News {
        let (from, what) = ("Anna’s laptop".into(), "3 files".into());
        News::WantsToSend { transfer: TransferId::from_number(1), from, laptop: true, what }
    }
    fn not_shared() -> News {
        News::NotShared { app: Some("Tor Browser".into()), count: 7, guessed: None }
    }

    /// The window open, but behind the app somebody works in: that was the case in which
    /// nothing showed (Mission 11 §7.1).
    #[test]
    fn in_front_its_a_note_in_the_window_otherwise_the_pop_up_and_never_both() {
        let to = |news: &News, in_front, forward| place_for(news, in_front, forward, true);
        assert_eq!([to(&not_shared(), true, true), to(&not_shared(), false, true)], [Where::Note, Where::PopUp]);
        // How a transfer ended is on the Send screen, and somebody may be in Settings: that a send had failed was
        // said nowhere then. (The window leaves the note out where its screen says it: notes.test.ts)
        let (transfer, why) = (TransferId::from_number(1), || "Why".to_owned());
        for news in [
            News::Stopped { transfer, why: why() },
            News::NothingSent { transfer, why: why() },
            News::NothingArrived { transfer, why: why() },
            News::CloudAsks { transfer, what: "3 files didn’t come from OneDrive".into(), why: why() },
        ] {
            assert_eq!([to(&news, true, true), to(&news, false, true)], [Where::Note, Where::PopUp]);
        }
        // What the window shows by itself needs no note there
        for news in [arrived(), wants_to_send()] {
            assert_eq!([to(&news, true, false), to(&news, false, false)], [Where::There, Where::PopUp]);
        }
        assert_eq!(to(&wants_to_send(), false, true), Where::Forward, "“Bring Ithmo forward” is on");
    }

    /// Mission 12, item 11 (it was "either the window or the pop-up, never both", DECISIONS 644).
    #[test]
    fn a_delivery_thats_complete_is_said_and_brings_the_window_a_send_is_only_said() {
        let how = |news: &News, in_front, forward, popups| {
            (place_for(news, in_front, forward, popups), comes_forward(news, in_front, forward))
        };
        assert_eq!(how(&arrived(), false, true, true), (Where::PopUp, true), "both ways");
        assert_eq!(how(&arrived(), false, false, true), (Where::PopUp, false));
        assert_eq!(how(&arrived(), false, true, false), (Where::Nowhere, true), "pop-ups are off");
        assert_eq!(how(&sent(), false, true, true), (Where::PopUp, false), "nobody has to come for that");
        assert_eq!(how(&arrived(), true, true, true), (Where::There, false), "Ithmo is in front: its screen says it");
        // (or a line in its foot, if another page is open: only the window knows)
        assert_eq!(how(&sent(), true, true, true), (Where::Note, false));
        for news in [arrived(), sent()] {
            assert_eq!(how(&news, false, false, false), (Where::Nowhere, false));
        }
    }

    #[test]
    fn a_reason_with_a_computer_in_it_says_which_name_that_is() {
        *COMPUTERS.lock().unwrap() = vec!["Desk PC".into(), "Studio".into()];
        let why = "Desk PC isn’t connected right now.".into();
        let news = News::ClipboardNotSent { why, help: Help::Open };
        assert_eq!(with_names(news.message()).names, ["Desk PC"]);
        assert_eq!(with_names(arrived().message()).names, ["Desk PC", "Downloads"], "once");
    }

    /// A second delivery from the same computer, begun before the first one's bar was full: the first wasn't said.
    /// Its place on the list was taken, and that looked as if somebody had put it away.
    #[test]
    fn whats_done_is_told_until_a_person_puts_it_away() {
        assert_eq!([arrived(), sent()].map(|news| over_without(&news)), [None, None]);
        let stopped = News::Stopped { transfer: TransferId::from_number(1), why: "Why".into() };
        assert_eq!(over_without(&stopped), Some(TransferId::from_number(1)), "it was sent again, or put away");
        let about = |n| [arrived(), sent()].map(|news| is_about(&news, TransferId::from_number(n)));
        assert_eq!([about(1), about(2), about(3)], [[true, false], [false, true], [false, false]]);
    }

    /// The window hears it of every transfer the message is about: one to several computers is several.
    #[test]
    fn a_send_to_three_is_over_for_each_of_the_three_bars() {
        let each: Vec<_> = (1..=3).map(TransferId::from_number).collect();
        let News::Sent { transfer, to, what, part, moved, .. } = sent() else { unreachable!() };
        let told = Told::of(&News::Sent { transfer, each: each.clone(), to, what, part, moved });
        // (letter for letter as the window has a transfer's id: it once was a number, and nothing knew it)
        let transfers = ["0000000000000001", "0000000000000002", "0000000000000003"];
        assert_eq!(serde_json::to_value(&told).unwrap(), serde_json::json!({ "type": "told", "transfers": transfers }));
        assert_eq!(Told::of(&arrived()).transfers, ["0000000000000001"]);
    }

    /// Item 39: "it says it's arrived before the 2-second minimum time for the loading screen".
    #[test]
    fn it_waits_until_the_bar_in_a_window_that_can_be_seen_is_full() {
        let after = |ms| {
            let (what, to) = (Arrived::One { name: "a".into(), folder: false }, vec![]);
            let moved = Duration::from_millis(ms);
            News::Sent { transfer: TransferId::from_number(1), each: vec![], to, what, part: None, moved }
        };
        assert_eq!(bar_left(&after(200), true), Some(Duration::from_millis(2000)));
        assert_eq!(bar_left(&after(60_000), true), None, "it moved for a minute");
        assert_eq!(bar_left(&after(200), false), None, "nobody sees it");
        assert_eq!(bar_left(&not_shared(), true), None);
    }

    #[test]
    fn switched_off_only_the_two_questions_still_show() {
        let peer = portal_core::model::DeviceId::parse(&"a".repeat(32)).unwrap();
        let pair = News::WantsToPair { peer, from: "Anna’s laptop".into(), laptop: true };
        let to = |news: &News| place_for(news, false, false, false);
        assert_eq!([to(&pair), to(&wants_to_send())], [Where::PopUp; 2]);
        assert_eq!([to(&arrived()), to(&sent()), to(&not_shared())], [Where::Nowhere; 3]);
        assert_eq!(place_for(&not_shared(), true, false, false), Where::Note, "the window's own notes stay");
    }
}
