//! Menu bar (macOS) / system tray (Windows), five lines (Mission 09 §6): Open
//! Ithmo; Review incoming files when some wait; Send clipboard to (each
//! computer reachable now); Pause or Resume clipboard sync; Quit. "No
//! computers nearby" greyed at the top when none is reachable. Everything
//! else lives in the app. A dot on the icon means files wait; the tooltip
//! says what's happening.
//!
//! The menu is rebuilt from the snapshot whenever its lines change (computers
//! come and go).

use std::sync::Mutex;

use portal_core::events::{
    Direction, PairStep, PeerView, ReachState, ReachStep, Snapshot, TransferPhase, TransferView, WhyAway,
};
use portal_core::ids::TransferId;
use portal_core::transfer::shown::Shown;
use tauri::image::Image;
use tauri::menu::{IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

use crate::{shell, window};

/// One line of the menu, as data (so a rebuild happens only when it changes).
#[derive(Clone, Debug, PartialEq)]
enum Line {
    Text(String),
    Action { id: String, text: String },
    Sub { text: String, items: Vec<(String, String)> },
    Sep,
}

pub struct Tray {
    icon: TrayIcon,
    lines: Mutex<Vec<Line>>,
    last: Mutex<Option<Snapshot>>,
    alert: std::sync::atomic::AtomicBool,
}

/// The icon (Mission 07 §2): on macOS the black mark as a template image
/// (macOS recolours it); on Windows a black mark on a light taskbar and a
/// white one on a dark taskbar, at the notification area's pixel size so it
/// stays crisp (16, 24 or 32 px). `alert`: a dot, files are waiting.
fn image(alert: bool) -> Image<'static> {
    let bytes: &'static [u8] = if cfg!(target_os = "macos") {
        if alert { include_bytes!("../icons/tray/mac-alert.png") } else { include_bytes!("../icons/tray/mac.png") }
    } else {
        win_icon(portal_sys::taskbar::is_light(), alert, portal_sys::taskbar::icon_px())
    };
    Image::from_bytes(bytes).expect("bundled tray icon")
}

/// The Windows tray image for a taskbar theme, alert and size (the smallest
/// rendered size at least `px`, else the largest).
fn win_icon(light: bool, alert: bool, px: u32) -> &'static [u8] {
    macro_rules! set {
        ($tone:literal) => {
            [
                (16, include_bytes!(concat!("../icons/tray/win-", $tone, "-16.png")).as_slice()),
                (24, include_bytes!(concat!("../icons/tray/win-", $tone, "-24.png")).as_slice()),
                (32, include_bytes!(concat!("../icons/tray/win-", $tone, "-32.png")).as_slice()),
            ]
        };
    }
    let sizes = match (light, alert) {
        (true, false) => set!("black"),
        (true, true) => set!("black-alert"),
        (false, false) => set!("white"),
        (false, true) => set!("white-alert"),
    };
    sizes.iter().find(|(size, _)| *size >= px).unwrap_or(&sizes[2]).1
}

pub fn build(app: &AppHandle) -> tauri::Result<()> {
    let name = app.package_info().name.clone();
    let starting = menu_lines(&name, &MenuState::default());
    let menu = menu_of(app, &starting)?;
    let icon = TrayIconBuilder::with_id("portal")
        .icon(image(false))
        .icon_as_template(cfg!(target_os = "macos"))
        .tooltip(&name)
        .menu(&menu)
        // macOS: the menu on click, like every menu bar item. Windows: a left
        // click opens the app (or the waiting offer); right click is the menu.
        .show_menu_on_left_click(cfg!(target_os = "macos"))
        .on_menu_event(|app, event| on_menu(app, event.id.as_ref()))
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event
                && !cfg!(target_os = "macos")
            {
                shell::open_for_attention(tray.app_handle(), "its icon beside the clock");
            }
        })
        .build(app)?;
    app.manage(Tray { icon, lines: Mutex::new(starting), last: Mutex::new(None), alert: false.into() });
    // Windows: follow the taskbar's light or dark theme as it changes.
    let handle = app.clone();
    portal_sys::taskbar::watch(move |_light| {
        if let Some(tray) = handle.try_state::<Tray>() {
            let alert = tray.alert.load(std::sync::atomic::Ordering::SeqCst);
            let _ = tray.icon.set_icon(Some(image(alert)));
        }
    });
    Ok(())
}

/// Its icon goes: Ithmo is ending.
pub fn hide(app: &AppHandle) {
    if let Some(tray) = app.try_state::<Tray>() {
        let _ = tray.icon.set_visible(false);
    }
}

fn on_menu(app: &AppHandle, id: &str) {
    let spawn = |f: fn(AppHandle) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>>| {
        let app = app.clone();
        tauri::async_runtime::spawn(f(app));
    };
    match id {
        "open" => window::show(app, "“Open” in its menu"),
        "review" => shell::open_accept(app),
        // Send clipboard to one computer (Mission 09 §6)
        _ if id.starts_with(SEND_CLIP_TO) => {
            let Some(to) = portal_core::model::DeviceId::parse(&id[SEND_CLIP_TO.len()..]) else { return };
            let app = app.clone();
            tauri::async_runtime::spawn(async move { crate::clipboard::send_and_say(&app, Some(vec![to])).await });
        }
        "clip_pause_hour" => spawn(|app| {
            Box::pin(async move {
                with_core(&app, |c| async move { c.pause_clip_sync(Some(std::time::Duration::from_secs(3600))).await })
                    .await
            })
        }),
        "clip_pause_restart" => spawn(|app| {
            Box::pin(async move { with_core(&app, |c| async move { c.pause_clip_sync(None).await }).await })
        }),
        "clip_resume" => {
            spawn(|app| Box::pin(async move { with_core(&app, |c| async move { c.resume_clip_sync().await }).await }))
        }
        // (the one in a Mac app's own menu, too)
        "quit" => crate::quit::pressed(app),
        _ => {}
    }
}

async fn with_core<F, Fut>(app: &AppHandle, f: F)
where
    F: FnOnce(portal_core::Core) -> Fut,
    Fut: std::future::Future<Output = ()>,
{
    if let Some(b) = app.try_state::<crate::bridge::Bridge>() {
        f(b.core.clone()).await;
    }
}

fn menu_of(app: &AppHandle, lines: &[Line]) -> tauri::Result<Menu<Wry>> {
    let menu = Menu::new(app)?;
    for (i, line) in lines.iter().enumerate() {
        match line {
            Line::Text(text) => menu.append(&MenuItem::with_id(app, format!("text{i}"), text, false, None::<&str>)?)?,
            Line::Action { id, text } => {
                menu.append(&MenuItem::with_id(app, id.as_str(), text, true, None::<&str>)?)?
            }
            Line::Sub { text, items } => {
                let children: Vec<MenuItem<Wry>> = items
                    .iter()
                    .map(|(id, t)| MenuItem::with_id(app, id.as_str(), t, true, None::<&str>))
                    .collect::<tauri::Result<_>>()?;
                let refs: Vec<&dyn IsMenuItem<Wry>> = children.iter().map(|c| c as &dyn IsMenuItem<Wry>).collect();
                menu.append(&Submenu::with_items(app, text, true, &refs)?)?;
            }
            Line::Sep => menu.append(&PredefinedMenuItem::separator(app)?)?,
        }
    }
    Ok(menu)
}

/// "Connecting…" for this long after a computer is lost, as in the window (`buildWorld.ts`, `statusOf`).
const CONNECTING_FOR_MS: u64 = 10_000;

fn now_ms() -> u64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    now.map_or(0, |d| d.as_millis() as u64)
}

/// Why it isn't there, once the window says so, too; None while it's being connected to.
fn unreachable(p: &PeerView, now_ms: u64) -> Option<WhyAway> {
    let trying = |state, step, since: u64| {
        state == ReachState::Connecting
            && (step == ReachStep::TryingFound || now_ms.saturating_sub(since) < CONNECTING_FOR_MS)
    };
    p.reach.as_ref().filter(|r| !trying(r.state, r.step, r.since_ms)).map(|r| r.why)
}

/// This computer, as a sentence begins with it: "This Mac"
fn here(s: &Snapshot) -> String {
    let words = s.me.os.this_computer();
    words[..1].to_uppercase() + &words[1..]
}

/// …in the window's words for the same (Mission 12 §12: `deviceWords.ts`, and both
/// are held to `tests/fixtures/away.json`).
/// `here`: this computer ("This Mac").
fn away_line(name: &str, why: WhyAway, here: &str) -> String {
    match why {
        WhyAway::Offline => format!("{here} is offline"),
        WhyAway::Asleep => format!("{name} is asleep"),
        WhyAway::Closed => format!("{} is closed on {name}", portal_core::consts::APP_NAME),
        WhyAway::OtherNetwork => format!("{name} is on another network"),
        WhyAway::Disconnected => format!("{name} disconnected from this computer"),
        WhyAway::NotFound => format!("{name} wasn’t found"),
    }
}

/// …and of all that are paired, when none of them is there: what the window's card says.
fn nobody_there(gone: &[(&str, WhyAway)], here: &str) -> String {
    let app = portal_core::consts::APP_NAME;
    match gone {
        [] => NOBODY.into(),
        [(name, why)] => away_line(name, *why, here),
        many if many.iter().all(|(_, why)| *why == many[0].1) => match (many[0].1, many.len()) {
            (WhyAway::Offline, _) => away_line("", WhyAway::Offline, here),
            (WhyAway::Asleep, 2) => "Both are asleep".into(),
            (WhyAway::Asleep, _) => "They’re all asleep".into(),
            (WhyAway::Closed, 2) => format!("{app} is closed on both"),
            (WhyAway::Closed, _) => format!("{app} is closed on all of them"),
            (WhyAway::OtherNetwork, 2) => "Both are on another network".into(),
            (WhyAway::OtherNetwork, _) => "They’re all on another network".into(),
            (WhyAway::Disconnected, 2) => "Both disconnected from this computer".into(),
            (WhyAway::Disconnected, _) => "They all disconnected from this computer".into(),
            (WhyAway::NotFound, 2) => "Neither was found".into(),
            (WhyAway::NotFound, _) => "None of them was found".into(),
        },
        [(a, why_a), (b, why_b)] => format!("{}, and {}", away_line(a, *why_a, here), away_line(b, *why_b, here)),
        _ => "None of them is there right now".into(),
    }
}

/// What's said when no paired computer is there: that one is reconnected or connected to (the window's tiles say so,
/// too), else why they aren't there. None: one is there, or none could be. (One that's disconnected here, has another
/// version or has removed this computer isn't counted.)
fn all_gone(s: &Snapshot, now_ms: u64) -> Option<String> {
    let could = |p: &&PeerView| p.paired && !p.disconnected && p.incompatible.is_none() && !p.revoked;
    let wanted: Vec<&PeerView> = s.peers.iter().filter(could).collect();
    if wanted.is_empty() || s.peers.iter().any(|p| p.paired && p.online) {
        return None;
    }
    let lost = under_way(s).into_iter().find(|(_, shown)| *shown == Shown::Reconnecting);
    if let Some((t, shown)) = lost {
        return Some(transfer_words(shown, t.direction, &t.peer_name, &here(s)));
    }
    let trying: Vec<&str> =
        wanted.iter().filter(|p| unreachable(p, now_ms).is_none()).map(|p| p.name.as_str()).collect();
    if !trying.is_empty() {
        return Some(format!("Connecting to {}…", names(&trying)));
    }
    let gone: Vec<_> = wanted.iter().filter_map(|p| Some((p.name.as_str(), unreachable(p, now_ms)?))).collect();
    Some(nobody_there(&gone, &here(s)))
}

/// "A, B and C" (the window's `names`)
fn names(all: &[&str]) -> String {
    match all {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

/// How one transfer is going, in the words the window has on that computer's
/// tile (Mission 11 §2.8: one table; the window's is `transferState.ts`, and both
/// are held to `tests/fixtures/states.json`). "Paused" is only ever about a
/// person who pressed Pause.
fn transfer_line(shown: Shown, direction: Direction, name: &str, pct: u64, here: &str) -> String {
    let line = transfer_words(shown, direction, name, here);
    if shown == Shown::Asks { line } else { format!("{line} · {pct}%") }
}

fn transfer_words(shown: Shown, direction: Direction, name: &str, here: &str) -> String {
    let doing = if direction == Direction::Out { "Sending to" } else { "Receiving from" };
    match shown {
        Shown::Moving | Shown::Waiting => format!("{doing} {name}"),
        Shown::Reconnecting => format!("Reconnecting to {name}"),
        Shown::Looking => format!("{name} can’t be reached"),
        Shown::Asleep => format!("{name} is asleep"),
        Shown::Closed => format!("{} is closed on {name}", portal_core::consts::APP_NAME),
        Shown::OtherNetwork => format!("{name} is on another network"),
        Shown::Offline => format!("{here} is offline"),
        Shown::PausedHere | Shown::PausedBoth => format!("Paused: {} {name}", doing.to_lowercase()),
        Shown::PausedThere => format!("Paused by {name}"),
        Shown::Asks => format!("{doing} {name}: waiting for you"),
    }
}

fn percent(done: u64, total: u64) -> u64 {
    (done * 100).checked_div(total).unwrap_or(0).min(100)
}

/// Transfers under way, without what somebody here still has to accept.
fn under_way(s: &Snapshot) -> Vec<(&TransferView, Shown)> {
    let asked = |t: &TransferView| t.direction == Direction::In && t.phase == TransferPhase::Offered && !t.accepting;
    s.transfers.iter().filter(|t| !asked(t)).filter_map(|t| Some((t, t.shown?))).collect()
}

/// The tooltip: what's happening, in a line
fn status_line(s: &Snapshot, now_ms: u64) -> String {
    let offers: Vec<&str> = s
        .transfers
        .iter()
        .filter(|t| t.direction == Direction::In && t.phase == TransferPhase::Offered)
        .map(|t| t.peer_name.as_str())
        .collect();
    let paired: Vec<&PeerView> = s.peers.iter().filter(|p| p.paired).collect();
    if let [one, rest @ ..] = offers.as_slice() {
        return if rest.is_empty() {
            format!("{one} wants to send")
        } else {
            format!("{one} and {} more want to send", rest.len())
        };
    }
    match under_way(s).as_slice() {
        [] => {}
        // Files come from the cloud first (Mission 12 §36): of the send itself nothing has moved yet
        [(t, Shown::Moving)] if t.from_cloud.is_some_and(|c| !c.over && !c.added) => {
            let place = t.from_cloud.map_or("the cloud", |c| c.place.name());
            return match t.direction {
                Direction::Out => format!("Downloading from {place} for {}", t.peer_name),
                Direction::In => format!("Receiving from {}: from {place} first", t.peer_name),
            };
        }
        [(t, shown)] => {
            return transfer_line(*shown, t.direction, &t.peer_name, percent(t.bytes, t.total_bytes), &here(s));
        }
        many => {
            let (done, total) = many.iter().fold((0, 0), |(d, n), (t, _)| (d + t.bytes, n + t.total_bytes));
            return format!("{} transfers · {}%", many.len(), percent(done, total));
        }
    }
    if paired.is_empty() {
        return if s.peers.is_empty() { "Looking for your other computer".into() } else { "Not paired yet".into() };
    }
    if paired.iter().any(|p| p.online) {
        return "Ready".into();
    }
    match paired.as_slice() {
        [p] if p.disconnected => format!("Disconnected from {}", p.name),
        _ => all_gone(s, now_ms).unwrap_or_else(|| NOBODY.into()),
    }
}

/// None is paired, or none of them could be connected
const NOBODY: &str = "No computers nearby";
/// The id prefix of "Send clipboard to <computer>"
const SEND_CLIP_TO: &str = "send_clip_to:";

/// What the menu shows, from the snapshot (Mission 09 §6)
#[derive(Clone, Debug, Default, PartialEq)]
struct MenuState {
    /// Files offered and waiting for an answer
    offers: usize,
    /// A computer asking to pair: the question is in the window
    pair_ask: Option<String>,
    /// What's said when none of the paired ones is there
    nobody: Option<String>,
    /// The paired computers reachable now (id, name): the clipboard may go to
    /// any of them by hand, someone else's too
    reachable: Vec<(String, String)>,
    /// This computer's copies go to at least one computer
    sync_on: bool,
    paused: bool,
}

fn menu_state(s: &Snapshot, now_ms: u64) -> MenuState {
    let pair_ask = s.pairing.as_ref().filter(|p| !p.mine && p.step == PairStep::Asked && p.failed.is_none());
    MenuState {
        offers: s
            .transfers
            .iter()
            .filter(|t| t.direction == Direction::In && t.phase == TransferPhase::Offered)
            .count(),
        pair_ask: pair_ask.map(|p| p.peer_name.clone()),
        nobody: all_gone(s, now_ms),
        reachable: s
            .peers
            .iter()
            .filter(|p| p.paired && p.online)
            .map(|p| (p.id.to_string(), p.name.clone()))
            .collect(),
        sync_on: s.peers.iter().any(|p| p.paired && p.clip.as_ref().is_some_and(|c| c.mine)),
        paused: s.me.clipboard_paused.is_some(),
    }
}

fn menu_lines(name: &str, m: &MenuState) -> Vec<Line> {
    let action = |id: &str, text: String| Line::Action { id: id.to_owned(), text };
    let mut lines = Vec::new();
    if m.reachable.is_empty() {
        lines.push(Line::Text(m.nobody.clone().unwrap_or_else(|| NOBODY.into())));
    }
    lines.push(action("open", format!("Open {name}")));
    if m.offers > 0 {
        lines.push(action("review", format!("Review incoming files ({})", m.offers)));
    }
    if let Some(who) = &m.pair_ask {
        lines.push(action("open", format!("{who} wants to pair…")));
    }
    let mut clip = Vec::new();
    match m.reachable.as_slice() {
        [] => {}
        [(id, one)] => clip.push(action(&format!("{SEND_CLIP_TO}{id}"), format!("Send clipboard to {one}"))),
        many => clip.push(Line::Sub {
            text: "Send clipboard to".into(),
            items: many.iter().map(|(id, n)| (format!("{SEND_CLIP_TO}{id}"), n.clone())).collect(),
        }),
    }
    if m.sync_on {
        clip.push(if m.paused {
            action("clip_resume", "Resume clipboard sync".into())
        } else {
            Line::Sub {
                text: "Pause clipboard sync".into(),
                items: vec![
                    ("clip_pause_hour".into(), "For 1 hour".into()),
                    ("clip_pause_restart".into(), format!("Until {name} restarts")),
                ],
            }
        });
    }
    if !clip.is_empty() {
        lines.push(Line::Sep);
        lines.extend(clip);
    }
    lines.push(Line::Sep);
    lines.push(action("quit", format!("Quit {name}")));
    lines
}

fn refresh(app: &AppHandle, tray: &Tray) {
    let Some(s) = tray.last.lock().unwrap_or_else(|e| e.into_inner()).clone() else { return };
    let lines = menu_lines(&app.package_info().name, &menu_state(&s, now_ms()));
    let mut last = tray.lines.lock().unwrap_or_else(|e| e.into_inner());
    if *last == lines {
        return;
    }
    if let Ok(menu) = menu_of(app, &lines) {
        let _ = tray.icon.set_menu(Some(menu));
    }
    *last = lines;
}

/// Keeps the menu and the icon in step with the core.
pub fn update(app: &AppHandle, s: &Snapshot) {
    let Some(tray) = app.try_state::<Tray>() else { return };
    *tray.last.lock().unwrap_or_else(|e| e.into_inner()) = Some(s.clone());
    refresh(app, &tray);
    let alert = s.transfers.iter().any(|t| t.direction == Direction::In && t.phase == TransferPhase::Offered);
    if tray.alert.swap(alert, std::sync::atomic::Ordering::SeqCst) != alert {
        let _ = tray.icon.set_icon(Some(image(alert)));
        #[cfg(target_os = "macos")]
        let _ = tray.icon.set_icon_as_template(true);
    }
    let status = status_line(s, now_ms());
    let sync = if s.me.clipboard_sync { " · clipboard sync on" } else { "" };
    let _ = tray.icon.set_tooltip(Some(format!("{} · {status}{sync}", app.package_info().name)));
}

/// Live percentage during one transfer, without a full snapshot: in the
/// icon's tooltip (the menu has no status line, Mission 09 §6). How it's going
/// is the last snapshot's word.
pub fn progress(app: &AppHandle, id: TransferId, done: u64, total: u64) {
    let Some(tray) = app.try_state::<Tray>() else { return };
    let last = tray.last.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(s) = last.as_ref()
        && let [(t, shown)] = under_way(s).as_slice()
        && t.id == id
    {
        let text = transfer_line(*shown, t.direction, &t.peer_name, percent(done, total), &here(s));
        let _ = tray.icon.set_tooltip(Some(format!("{} · {text}", app.package_info().name)));
    }
}

/// Updates live in the window (the gear's dot, Settings → General): the menu
/// keeps to its five lines (Mission 09 §6), so an update changes nothing here.
pub fn update_offer(_app: &AppHandle, _v: &crate::updates::UpdateView) {}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(lines: &[Line]) -> Vec<String> {
        lines
            .iter()
            .map(|l| match l {
                Line::Text(t) => format!("({t})"),
                Line::Action { text, .. } => text.clone(),
                Line::Sub { text, items } => {
                    format!("{text} ▸ {}", items.iter().map(|(_, t)| t.as_str()).collect::<Vec<_>>().join(" / "))
                }
                Line::Sep => "—".into(),
            })
            .collect()
    }
    fn reachable(names: &[&str]) -> Vec<(String, String)> {
        names.iter().enumerate().map(|(i, n)| (format!("{i}"), (*n).to_owned())).collect()
    }

    /// Mission 11 §2.8: what a transfer shows, everywhere from one table. The
    /// window's half reads the same file (`transferState.test.ts`).
    #[test]
    fn a_transfer_is_said_in_the_windows_words() {
        #[derive(serde::Deserialize)]
        struct Row {
            shown: String,
            direction: String,
            menu: String,
        }
        let rows: Vec<Row> = serde_json::from_str(include_str!("../tests/fixtures/states.json")).unwrap();
        let all = [
            Shown::Moving,
            Shown::Waiting,
            Shown::Reconnecting,
            Shown::Looking,
            Shown::Asleep,
            Shown::Closed,
            Shown::OtherNetwork,
            Shown::Offline,
            Shown::PausedHere,
            Shown::PausedThere,
            Shown::PausedBoth,
            Shown::Asks,
        ];
        assert_eq!(rows.len(), 2 * all.len(), "every state, both ways");
        for row in rows {
            let is = |x: &Shown| serde_json::to_value(x).unwrap() == row.shown;
            let shown = all.into_iter().find(is).unwrap_or_else(|| panic!("unknown: {}", row.shown));
            let direction = if row.direction == "out" { Direction::Out } else { Direction::In };
            assert_eq!(transfer_line(shown, direction, "Desk PC", 52, "This Mac"), row.menu);
        }
    }

    /// The same for a computer that isn't there (Mission 12 §12; `deviceWords.test.ts` has the window's half).
    #[test]
    fn a_computer_that_isnt_there_is_said_in_the_windows_words() {
        #[derive(serde::Deserialize)]
        struct Row {
            why: String,
            sentence: String,
            both: String,
            all: String,
        }
        let rows: Vec<Row> = serde_json::from_str(include_str!("../tests/fixtures/away.json")).unwrap();
        use WhyAway::*;
        let all = [Asleep, Closed, OtherNetwork, Disconnected, NotFound, Offline];
        let nobody_there = |gone: &[(&str, WhyAway)]| nobody_there(gone, "This Mac");
        assert_eq!(rows.len(), all.len(), "every reason");
        for (row, why) in rows.iter().zip(all) {
            assert_eq!(serde_json::to_value(why).unwrap(), row.why);
            assert_eq!(away_line("Desk PC", why, "This Mac"), row.sentence);
            assert_eq!(nobody_there(&[("Desk PC", why), ("Studio", why)]), row.both);
            assert_eq!(nobody_there(&[("Desk PC", why), ("Studio", why), ("Air", why)]), row.all);
        }
        let mixed = [("Desk PC", Closed), ("Studio", NotFound), ("Air", Asleep)];
        assert_eq!(nobody_there(&mixed[..2]), "Ithmo is closed on Desk PC, and Studio wasn’t found");
        assert_eq!(nobody_there(&mixed), "None of them is there right now");
    }

    const NOW: u64 = 1_800_000_000_000;

    /// A snapshot as a core gives it, with nobody in it yet
    fn alone() -> Snapshot {
        let dir = tempfile::tempdir().unwrap();
        tauri::async_runtime::block_on(async {
            let (core, _events) =
                portal_core::Core::start(portal_core::Config::for_tests(dir.path())).await.expect("a core");
            let s = core.snapshot().await.expect("its snapshot");
            core.shutdown().await;
            s
        })
    }

    /// One that isn't there: looked for since so many seconds, and why
    fn away(name: &str, state: ReachState, secs: u64, why: WhyAway) -> PeerView {
        let reach = portal_core::events::ReachView {
            state,
            why,
            since_ms: NOW - secs * 1000,
            attempts: 3,
            last_failure: None,
            next_try_ms: None,
            step: ReachStep::TryingKnown,
        };
        PeerView {
            id: portal_core::model::DeviceId::random(),
            name: name.into(),
            os: portal_core::model::Os::Windows,
            paired: true,
            online: false,
            arriving: false,
            link: None,
            addr: None,
            via: None,
            incoming: portal_core::model::Incoming::Ask,
            accepts: None,
            one_folder: false,
            incompatible: None,
            outdated: None,
            their_app: None,
            kind: None,
            revoked: false,
            disconnected: false,
            reach: Some(reach),
            clip: None,
            shelf: None,
            yours: None,
        }
    }

    /// A send to it, 43 of 100 bytes there
    fn send_to(p: &PeerView, shown: Shown) -> TransferView {
        TransferView {
            id: TransferId::from_number(7),
            direction: Direction::Out,
            peer_id: p.id.clone(),
            peer_name: p.name.clone(),
            phase: TransferPhase::Paused,
            accepting: false,
            unanswered: false,
            cancelled_by: None,
            block: None,
            items: vec![],
            total_bytes: 100,
            file_count: 1,
            added: None,
            taken_off: None,
            earlier: None,
            auto_accepted: false,
            bytes: 43,
            elapsed_ms: None,
            link: None,
            shown: Some(shown),
            trying: false,
            result: None,
            missed: None,
            put_away: None,
            one_folder: false,
            failure: None,
            save_to: None,
            paused_since_ms: None,
            can_send_again: false,
            asks: None,
            cloud: None,
            from_cloud: None,
            percent_known: true,
            paused_by: None,
        }
    }

    /// Mission 12 §12, the review of the whole: which of the words the menu takes. The window says "Connecting…" for ten
    /// seconds, and "Reconnecting" under a transfer; and a computer without a network of its own knows nothing of others.
    #[test]
    fn the_menu_and_the_tooltip_say_what_the_window_says_at_that_moment() {
        use ReachState::{Connecting, Unreachable};
        let base = alone();
        let this = here(&base);
        let with = |peers: Vec<PeerView>, transfers: Vec<TransferView>| {
            let s = Snapshot { peers, transfers, ..base.clone() };
            let menu = texts(&menu_lines("Ithmo", &menu_state(&s, NOW)))[0].clone();
            (menu, status_line(&s, NOW))
        };
        let both = |line: &str| (format!("({line})"), line.to_owned());
        let pc = |state, secs, why| away("Desk PC", state, secs, why);
        let air = |state, secs, why| away("Air", state, secs, why);
        // (a) the first ten seconds after a loss, a start or a wake
        assert_eq!(with(vec![pc(Connecting, 3, WhyAway::NotFound)], vec![]), both("Connecting to Desk PC…"));
        assert_eq!(
            with(vec![pc(Connecting, 3, WhyAway::NotFound), air(Connecting, 3, WhyAway::NotFound)], vec![]),
            both("Connecting to Desk PC and Air…")
        );
        assert_eq!(
            with(vec![pc(Connecting, 3, WhyAway::NotFound), air(Unreachable, 60, WhyAway::Asleep)], vec![]),
            both("Connecting to Desk PC…"),
            "the one that's asleep is no news"
        );
        let lost = pc(Connecting, 3, WhyAway::NotFound);
        let sent = send_to(&lost, Shown::Reconnecting);
        assert_eq!(
            with(vec![lost], vec![sent]),
            ("(Reconnecting to Desk PC)".into(), "Reconnecting to Desk PC · 43%".into())
        );
        // …and not for longer than the window says it, whatever the core still counts
        assert_eq!(with(vec![pc(Connecting, 12, WhyAway::NotFound)], vec![]), both("Desk PC wasn’t found"));
        assert_eq!(
            with(vec![pc(Unreachable, 60, WhyAway::Asleep), air(Unreachable, 60, WhyAway::Asleep)], vec![]),
            both("Both are asleep")
        );
        // (b) without a network here: with a transfer and without
        let off = pc(Unreachable, 1, WhyAway::Offline);
        let sent = send_to(&off, Shown::Offline);
        assert_eq!(
            with(vec![off, air(Unreachable, 1, WhyAway::Offline)], vec![sent]),
            (format!("({this} is offline)"), format!("{this} is offline · 43%"))
        );
        assert_eq!(with(vec![pc(Unreachable, 1, WhyAway::Offline)], vec![]), both(&format!("{this} is offline")));
        // Whoever isn't looked for at all isn't "Connecting…"
        let old = PeerView { incompatible: Some(5), reach: None, ..pc(Connecting, 3, WhyAway::NotFound) };
        assert_eq!(with(vec![old], vec![]), both(NOBODY));
        let apart = PeerView { disconnected: true, reach: None, ..pc(Connecting, 3, WhyAway::NotFound) };
        assert_eq!(with(vec![apart], vec![]).1, "Disconnected from Desk PC");
        // One is there: no greyed line
        let there = PeerView { online: true, reach: None, ..pc(Connecting, 3, WhyAway::NotFound) };
        assert_eq!(
            with(vec![there, air(Unreachable, 60, WhyAway::Asleep)], vec![]),
            ("Open Ithmo".into(), "Ready".into())
        );
    }

    #[test]
    fn the_menu_says_why_nobody_is_there() {
        let m = MenuState { nobody: Some("Both are asleep".into()), ..Default::default() };
        assert_eq!(texts(&menu_lines("Ithmo", &m))[..2], ["(Both are asleep)", "Open Ithmo"]);
    }

    #[test]
    fn five_lines_with_one_computer_and_clipboard_sync_on() {
        let m = MenuState { reachable: reachable(&["Desk PC"]), sync_on: true, ..Default::default() };
        assert_eq!(
            texts(&menu_lines("Ithmo", &m)),
            [
                "Open Ithmo",
                "—",
                "Send clipboard to Desk PC",
                "Pause clipboard sync ▸ For 1 hour / Until Ithmo restarts",
                "—",
                "Quit Ithmo"
            ]
        );
    }

    #[test]
    fn several_computers_are_a_submenu_and_review_shows_only_with_files_waiting() {
        let m = MenuState { reachable: reachable(&["Desk PC", "Studio"]), offers: 2, ..Default::default() };
        assert_eq!(
            texts(&menu_lines("Ithmo", &m)),
            ["Open Ithmo", "Review incoming files (2)", "—", "Send clipboard to ▸ Desk PC / Studio", "—", "Quit Ithmo"]
        );
    }

    #[test]
    fn paused_says_resume() {
        let m = MenuState { reachable: reachable(&["Desk PC"]), sync_on: true, paused: true, ..Default::default() };
        assert!(texts(&menu_lines("Ithmo", &m)).contains(&"Resume clipboard sync".to_owned()));
    }

    #[test]
    fn nobody_nearby_says_so_greyed_and_hides_the_clipboard() {
        let m = MenuState { sync_on: true, ..Default::default() };
        // Sync still on for a computer that's away: Pause stays; nothing to send to
        assert_eq!(
            texts(&menu_lines("Ithmo", &m)),
            [
                "(No computers nearby)",
                "Open Ithmo",
                "—",
                "Pause clipboard sync ▸ For 1 hour / Until Ithmo restarts",
                "—",
                "Quit Ithmo"
            ]
        );
        assert_eq!(
            texts(&menu_lines("Ithmo", &MenuState::default())),
            ["(No computers nearby)", "Open Ithmo", "—", "Quit Ithmo"]
        );
    }

    #[test]
    fn each_computer_has_its_own_send_clipboard_item() {
        let m = MenuState { reachable: reachable(&["Desk PC", "Studio"]), ..Default::default() };
        let Some(Line::Sub { items, .. }) = menu_lines("Ithmo", &m).into_iter().find(|l| matches!(l, Line::Sub { .. }))
        else {
            panic!("a submenu")
        };
        assert_eq!(items.iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>(), ["send_clip_to:0", "send_clip_to:1"]);
    }
}
