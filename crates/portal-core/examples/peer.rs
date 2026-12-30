//! A headless Portal peer for testing against the app without a second
//! computer. Prints the core's log, snapshots and progress.
//!
//!   cargo run -p portal-core --example peer -- --name "Test PC" [--port 0]
//!       [--data DIR] [--receive DIR] [--connect 192.168.1.20] [--auto]
//!       [--send PATH]... [--no-mdns] [--no-broadcast]
//!       [--loopback] [--udp-port N] [--announce-to ADDR]... [--listen-after SECS]
//!       [--told-port N] [--rate BYTES] [--never-dials] [--orders]
//!       [--app VERSION] [--speaks N] [--finishes-after SECS]
//!
//! --auto          shows a pairing code when asked (printed as `PAIR CODE 048213`,
//!                 to type in the app) and accepts offers by itself
//! --send          sends PATH to the first paired, connected device (once)
//! --loopback      127.0.0.1 only, clipboard in memory (tests); announces go
//!                 only to --announce-to addresses (another peer's UDP port)
//! --listen-after  starts listening this many seconds late (needs --port)
//! --blind         ignores discovery: only ever dials stored addresses
//! --told-port     tells others to dial back at this port (a test's network in front of it)
//! --rate          sends at most this many bytes a second
//! --never-dials   no address answers it: only the other side ever connects
//! --orders        does what it's told on standard input, and tells what happens as JSON
//! --app, --speaks says it's this version of the app, and speaks this protocol number
//! --finishes-after checking and saving what has arrived takes this many seconds longer
//!
//! Prints `ONLINE <name>` / `OFFLINE <name>` when a paired device connects or drops.
//!
//! With `--orders` it's the second computer of the app's end-to-end test
//! (`e2e/lib/peer.mjs`): each line of standard input is one order, done in turn.
//!
//!   status                      everything it knows: its snapshot and its clipboard
//!   connect <address>           Connect by IP
//!   pair, code <six digits>     asks to pair, and types the code shown there
//!   show-code, ignore           the answers to being asked
//!   stop-pairing                Cancel, on either side
//!   yours, not-yours            the answer to "Is this your computer?"
//!   incoming ask|always|never   what it does with files from there
//!   forget                      Remove, for the other computer
//!   send <path or list>         sends these there
//!   accept, decline             the offer that waits here
//!   pause, resume, cancel       the transfer under way
//!   dismiss                     clears what has ended
//!   clip <text>                 sends this text to the clipboard there
//!   copy <text>                 somebody copies this here (it goes by itself while `sync on`)
//!   copy-file <path>            …copies this file in Finder or Explorer
//!   sync on|off                 "Send my copies to it"
//!   shelf <text>                keeps this on the Shelf
//!   shelf-edit <text>           somebody changes the newest item there: this is its text now
//!   shelf-clear                 and removes all of them
//!   sleep, wake                 what the system says before and after it sleeps
//!   quit
//!
//! A text or a path is the rest of the line, or JSON: a string (for line ends), and for
//! `send` also a list. There's one other computer here, the app: every order means that one.
//!
//! Every order is answered with one line, and every change here told with one, both `@ ` and
//! a JSON object. `n` counts the orders:
//!
//!   @ {"answer":"send","n":3,"ok":true}
//!   @ {"answer":"pause","n":4,"ok":false,"why":"Nothing is under way."}
//!   @ {"direction":"in","event":"transfer","id":"…","phase":"running",…}
//!
//! Events: `ready`, `peer`, `pairing`, `transfer`, `clip`, `shelf` and `news`, with what the
//! app's own window is told (`events.rs`), when it changed. What runs all the time (bytes,
//! seconds) is only in `progress` and `status`. What an order changes is told after its answer.

use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use portal_core::clip::{Contents, MemoryClipboard, Read};
use portal_core::events::{Direction, Event, PairStep, PausedBy, PeerView, Snapshot, TransferPhase, TransferView};
use portal_core::ids::ClipId;
use portal_core::model::Incoming;
use portal_core::node::{NoAnswer, PairAction, SettingsPatch};
use portal_core::{Config, Core};
use serde_json::{Value, json};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let mut name = "Test peer".to_owned();
    let mut port = 0u16;
    let mut data: Option<PathBuf> = None;
    let mut receive: Option<PathBuf> = None;
    let mut connect: Option<String> = None;
    let mut sends: Vec<PathBuf> = Vec::new();
    let (mut mdns, mut broadcast, mut auto, mut loopback) = (true, true, false, false);
    let mut udp_port: Option<u16> = None;
    let mut announce_to: Vec<std::net::SocketAddr> = Vec::new();
    let mut listen_after: Option<f64> = None;
    let mut blind = false;
    let mut told_port: Option<u16> = None;
    let mut rate: Option<u64> = None;
    let (mut never_dials, mut takes_orders) = (false, false);
    let mut app = env!("CARGO_PKG_VERSION").to_owned();
    let mut speaks: Option<u32> = None;
    let mut finishes_after: Option<f64> = None;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--name" => name = args.next().ok_or("--name needs a value")?,
            "--port" => port = args.next().ok_or("--port needs a value")?.parse()?,
            "--data" => data = Some(args.next().ok_or("--data needs a value")?.into()),
            "--receive" => receive = Some(args.next().ok_or("--receive needs a value")?.into()),
            "--connect" => connect = Some(args.next().ok_or("--connect needs a value")?),
            "--send" => sends.push(std::fs::canonicalize(args.next().ok_or("--send needs a value")?)?),
            "--auto" => auto = true,
            "--no-mdns" => mdns = false,
            "--no-broadcast" => broadcast = false,
            "--loopback" => loopback = true,
            "--blind" => blind = true,
            "--never-dials" => never_dials = true,
            "--orders" => takes_orders = true,
            "--app" => app = args.next().ok_or("--app needs a value")?,
            "--speaks" => speaks = Some(args.next().ok_or("--speaks needs a value")?.parse()?),
            "--finishes-after" => finishes_after = Some(args.next().ok_or("--finishes-after needs a value")?.parse()?),
            "--told-port" => told_port = Some(args.next().ok_or("--told-port needs a value")?.parse()?),
            "--rate" => rate = Some(args.next().ok_or("--rate needs a value")?.parse()?),
            "--udp-port" => udp_port = Some(args.next().ok_or("--udp-port needs a value")?.parse()?),
            "--announce-to" => announce_to.push(args.next().ok_or("--announce-to needs a value")?.parse()?),
            "--listen-after" => listen_after = Some(args.next().ok_or("--listen-after needs a value")?.parse()?),
            other => return Err(format!("unknown argument {other}").into()),
        }
    }
    let dir = data.unwrap_or_else(|| std::env::temp_dir().join(format!("portal-peer-{}", name.replace(' ', "-"))));
    let mut cfg = Config::new(&dir, &app);
    cfg.fault_proto = speaks;
    cfg.fault_finish_delay = finishes_after.map(std::time::Duration::from_secs_f64);
    cfg.device_name = Some(name);
    cfg.port = port;
    cfg.mdns = mdns;
    cfg.broadcast = broadcast;
    let clipboard = loopback.then(|| Arc::new(MemoryClipboard::default()));
    if let Some(clipboard) = &clipboard {
        cfg.loopback_only = true;
        cfg.clipboard = clipboard.clone();
    }
    if never_dials {
        cfg.fault_no_answer = Some(NoAnswer(Arc::new(|_| true)));
    }
    if let Some(p) = udp_port {
        cfg.udp_port = p;
    }
    cfg.extra_targets = announce_to;
    cfg.fault_listen_after = listen_after.map(std::time::Duration::from_secs_f64);
    cfg.fault_blind = blind;
    cfg.fault_told_port = told_port;
    cfg.fault_rate = rate;
    let (core, mut events) = Core::start(cfg).await?;
    if let Some(r) = receive {
        core.update_settings(SettingsPatch { receive_dir: Some(r), ..Default::default() }).await;
    }
    let me = core.snapshot().await?.me;
    println!("peer {} ({}) on port {} — data in {}", me.name, me.id, me.port, dir.display());
    let mut told = takes_orders.then(Told::default);
    let mut orders = if takes_orders { lines_of_stdin() } else { tokio::sync::mpsc::unbounded_channel().1 };
    let mut n = 0u64;
    if takes_orders {
        tell("ready", json!({ "name": me.name, "id": me.id, "port": me.port }));
    }
    if let Some(addr) = connect {
        match core.connect(&addr).await {
            Ok(p) => println!("connected to {} ({:?})", p.name, p.os),
            Err(e) => println!("connect failed: {e}"),
        }
    }
    let mut last = String::new();
    let mut sent = false;
    // The pairing code last printed (printed once per code)
    let mut shown: Option<String> = None;
    let mut online: HashSet<String> = Default::default();
    let mut linked: HashSet<String> = Default::default();
    loop {
        let event = tokio::select! {
            event = events.recv() => event,
            Some(line) = orders.recv() => {
                n += 1;
                let word = line.split_whitespace().next().unwrap_or_default();
                let done = carry_out(&core, clipboard.as_deref(), &line).await;
                let mut answer = done.unwrap_or_else(|why| json!({ "ok": false, "why": why }));
                answer["answer"] = word.into();
                answer["n"] = n.into();
                println!("@ {answer}");
                if word == "quit" {
                    return Ok(());
                }
                continue;
            }
        };
        let Some(event) = event else { return Ok(()) };
        if let Some(told) = &mut told {
            told.about(&event);
        }
        match event {
            Event::Log(l) => println!("{:>8} {}", l.tag, l.text),
            Event::Progress(p) => println!(
                "progress {:>5.1}%  {:.0} MB/s  {}",
                p.bytes as f64 * 100.0 / p.total.max(1) as f64,
                p.rate / 1e6,
                p.file
            ),
            Event::News(n) => {
                let m = n.message();
                println!("  news {}: {}", m.title.whole(), m.line);
            }
            Event::Snapshot(s) => {
                for p in s.peers.iter().filter(|p| p.paired) {
                    // (connected, and maybe not shown as there yet: Mission 12 §21)
                    if (p.online || p.arriving) && linked.insert(p.id.to_string()) {
                        println!("LINKED {}", p.name);
                    } else if !p.online && !p.arriving {
                        linked.remove(&p.id.to_string());
                    }
                    if p.online && online.insert(p.id.to_string()) {
                        println!("ONLINE {}", p.name);
                    } else if !p.online && online.remove(&p.id.to_string()) {
                        println!("OFFLINE {}", p.name);
                    }
                }
                if auto {
                    if let Some(p) = &s.pairing
                        && p.failed.is_none()
                    {
                        match (p.step, &p.code) {
                            (PairStep::Asked, _) => {
                                let _ = core.pairing(PairAction::ShowCode).await;
                            }
                            (PairStep::Code, Some(code)) if shown.as_deref() != Some(code.as_str()) => {
                                println!("PAIR CODE {code}  (type it on {})", p.peer_name);
                                shown = Some(code.clone());
                            }
                            _ => {}
                        }
                    }
                    for t in s.transfers.iter().filter(|t| {
                        t.phase == TransferPhase::Offered && t.direction == portal_core::events::Direction::In
                    }) {
                        core.accept(t.id, false).await;
                    }
                }
                if !sent
                    && !sends.is_empty()
                    && let Some(p) = s.peers.iter().find(|p| p.paired && p.online)
                {
                    sent = true;
                    match core.send(&p.id, sends.clone()).await {
                        Ok(()) => println!("sending to {}", p.name),
                        Err(e) => println!("send failed: {e}"),
                    }
                }
                let peers: Vec<String> = s
                    .peers
                    .iter()
                    .map(|p| {
                        format!(
                            "{}[{}{}{:?}]",
                            p.name,
                            if p.paired { "paired " } else { "" },
                            if p.online { "online " } else { "" },
                            p.link
                        )
                    })
                    .collect();
                let t: String = s
                    .transfers
                    .iter()
                    .map(|t| {
                        format!(
                            " transfer {} {:?} {:?}{}",
                            t.peer_name,
                            t.direction,
                            t.phase,
                            t.failure.as_ref().map(|f| format!(": {f}")).unwrap_or_default()
                        )
                    })
                    .collect();
                let line = format!("peers: {}{t}", peers.join(", "));
                if line != last {
                    println!("{line}");
                    last = line;
                }
            }
        }
    }
}

/// Standard input, line by line. On a thread of its own: a read can't be
/// given up, and it mustn't keep the program from ending. When nobody gives
/// orders any more, the computer stays on.
fn lines_of_stdin() -> tokio::sync::mpsc::UnboundedReceiver<String> {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lines().map_while(Result::ok) {
            if !line.trim().is_empty() && tx.send(line).is_err() {
                return;
            }
        }
    });
    rx
}

/// Does one order. The answer comes once the core has it, so what it changes
/// is on its way; an error says why it can't be done.
async fn carry_out(core: &Core, clipboard: Option<&MemoryClipboard>, line: &str) -> Result<Value, String> {
    let (word, rest) = line.trim().split_once(' ').unwrap_or((line.trim(), ""));
    let now = core.snapshot().await.map_err(|e| e.to_string())?;
    match word {
        "status" => {
            let mut all = json!(now);
            all["clipboard"] = clipboard.map_or(Value::Null, |c| holds(&c.current()));
            all["ok"] = true.into();
            return Ok(all);
        }
        "connect" => core.connect(rest).await.map(|_| ())?,
        "pair" => core.pair(&other(&now)?.id).await?,
        "code" => core.pairing(PairAction::Code(rest.to_owned())).await?,
        "show-code" => core.pairing(PairAction::ShowCode).await?,
        "ignore" => core.pairing(PairAction::Ignore).await?,
        "stop-pairing" => core.pairing(PairAction::Cancel).await?,
        "yours" | "not-yours" => core.set_yours(&other(&now)?.id, word == "yours").await,
        "incoming" => {
            let what = match rest {
                "ask" => Incoming::Ask,
                "always" => Incoming::Always,
                "never" => Incoming::Never,
                _ => return Err(format!("“incoming” is ask, always or never, not {rest:?}.")),
            };
            core.set_incoming(&other(&now)?.id, what).await;
        }
        "forget" => core.remove_peer(&other(&now)?.id).await,
        "send" => {
            let to = other(&now)?.id.clone();
            let paths: Vec<PathBuf> = if rest.starts_with('[') {
                serde_json::from_str(rest).map_err(|e| format!("That isn’t a list of paths: {e}."))?
            } else {
                vec![text(rest)?.into()]
            };
            if let Some(p) = paths.iter().find(|p| !p.is_absolute() || !p.exists()) {
                return Err(format!("There’s nothing at {} (it has to be a whole path).", p.display()));
            }
            // (as the window does: to one that's busy they go next, or join what's on its way there)
            for (_, started) in core.send_many(vec![to], paths).await {
                started?;
            }
        }
        "accept" | "decline" => {
            let waits = |t: &&TransferView| t.phase == TransferPhase::Offered && t.direction == Direction::In;
            let tid = now.transfers.iter().rev().find(waits).ok_or("No offer waits here.")?.id;
            if word == "accept" { core.accept(tid, false).await } else { core.decline(tid).await }
        }
        "pause" | "resume" | "cancel" => {
            let mine = |t: &&TransferView| match word {
                // (or one the other computer has paused already: both can press at the same moment)
                "pause" => t.phase == TransferPhase::Running || t.paused_by == Some(PausedBy::There),
                "resume" => t.phase == TransferPhase::Paused,
                // (an offer made here is taken back)
                _ => under_way(t) || (t.phase == TransferPhase::Offered && t.direction == Direction::Out),
            };
            let tid = now.transfers.iter().rev().find(mine).ok_or("Nothing is under way.")?.id;
            match word {
                "pause" => core.pause(tid).await,
                "resume" => core.resume(tid).await,
                _ => core.cancel(tid).await,
            }
        }
        "dismiss" => {
            for t in &now.transfers {
                core.dismiss(t.id).await; // (only one that has ended goes)
            }
        }
        "clip" => {
            let said = core.send_text(Some(vec![other(&now)?.id.clone()]), text(rest)?, false).await?;
            return Ok(json!({ "ok": true, "said": said }));
        }
        "copy" => {
            let clipboard = clipboard.ok_or("Only with --loopback: it mustn’t touch this computer’s own clipboard.")?;
            clipboard.copy(Contents { text: Some(text(rest)?), ..Default::default() });
        }
        "copy-file" => {
            let clipboard = clipboard.ok_or("Only with --loopback: it mustn’t touch this computer’s own clipboard.")?;
            clipboard.copy_files(vec![text(rest)?.into()]);
        }
        "sync" => core.set_clip_sync(&other(&now)?.id, on_or_off(rest)?).await,
        "shelf" => core.shelf_add("", &text(rest)?, false).await?,
        "shelf-edit" => {
            let newest = now.shelf.first().ok_or("There’s nothing on the Shelf.")?;
            core.shelf_edit(&newest.id, None, Some(text(rest)?)).await?;
        }
        "shelf-clear" => core.shelf_remove(None).await,
        "sleep" => core.will_sleep().await,
        "wake" => core.woke().await,
        "quit" => {
            core.shutdown().await;
            return Ok(json!({ "ok": true }));
        }
        _ => return Err(format!("There’s no order {word:?}.")),
    }
    // Some of these only leave a note for the core: it has read it once it answers this
    core.snapshot().await.map_err(|e| e.to_string())?;
    Ok(json!({ "ok": true }))
}

/// The rest of an order, as it is or as a JSON string.
fn text(rest: &str) -> Result<String, String> {
    if rest.starts_with('"') {
        return serde_json::from_str(rest).map_err(|e| format!("That isn’t a JSON string: {e}."));
    }
    Ok(rest.to_owned())
}

fn on_or_off(rest: &str) -> Result<bool, String> {
    match rest {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => Err(format!("It’s on or off, not {rest:?}.")),
    }
}

/// The app: the paired computer that's connected, else the paired one, else
/// the one that has shown up.
fn other(s: &Snapshot) -> Result<&PeerView, String> {
    let paired = || s.peers.iter().filter(|p| p.paired);
    let found = paired().find(|p| p.online).or_else(|| paired().next()).or(s.peers.first());
    found.ok_or_else(|| "No other computer yet.".into())
}

fn under_way(t: &TransferView) -> bool {
    matches!(t.phase, TransferPhase::Running | TransferPhase::Paused)
}

/// What's on the clipboard in memory, for the test to compare.
fn holds(r: &Read) -> Value {
    match r {
        Read::Empty | Read::Busy => Value::Null,
        Read::Files(paths) => json!({ "files": paths }),
        Read::Private { .. } => json!({ "private": true }),
        Read::Contents { contents: c, .. } => {
            json!({ "text": c.text, "html": c.html, "rich": c.rtf.is_some(), "image": c.png.as_ref().map(Vec::len) })
        }
    }
}

fn tell(event: &str, what: Value) {
    let mut line = what;
    line["event"] = event.into();
    println!("@ {line}");
}

/// What has been told, so that each change is told once.
#[derive(Default)]
struct Told {
    peers: BTreeMap<String, Value>,
    transfers: BTreeMap<String, Value>,
    pairing: Value,
    clips: HashSet<ClipId>,
    shelf: Value,
}

impl Told {
    fn about(&mut self, event: &Event) {
        match event {
            Event::Log(_) => {}
            Event::Progress(p) => tell("progress", json!(p)),
            Event::News(n) => tell("news", json!(n.message())),
            Event::Snapshot(s) => self.snapshot(s),
        }
    }

    fn snapshot(&mut self, s: &Snapshot) {
        let peers = s.peers.iter().map(|p| (p.id.to_string(), without(json!(p), &["reach"])));
        changed("peer", &mut self.peers, peers.collect());
        let transfers = s.transfers.iter().map(|t| (t.id.to_string(), without(json!(t), &["bytes", "elapsedMs"])));
        changed("transfer", &mut self.transfers, transfers.collect());
        let pairing = s.pairing.as_ref().map_or(json!({ "step": null }), |p| without(json!(p), &["leftMs"]));
        if self.pairing != pairing && !(self.pairing.is_null() && s.pairing.is_none()) {
            tell("pairing", pairing.clone());
        }
        self.pairing = pairing;
        for c in s.clips.iter().rev() {
            if self.clips.insert(c.id) {
                tell("clip", without(json!(c), &["thumb"]));
            }
        }
        let shelf = json!({ "items": s.shelf });
        if self.shelf != shelf && !(self.shelf.is_null() && s.shelf.is_empty()) {
            tell("shelf", shelf.clone());
        }
        self.shelf = shelf;
    }
}

/// Tells what's new or different in `now`, and what's `gone` since `before`.
fn changed(event: &str, before: &mut BTreeMap<String, Value>, now: BTreeMap<String, Value>) {
    for id in before.keys().filter(|id| !now.contains_key(*id)) {
        tell(event, json!({ "id": id, "gone": true }));
    }
    for (_, v) in now.iter().filter(|(id, v)| before.get(*id) != Some(v)) {
        tell(event, v.clone());
    }
    *before = now;
}

fn without(mut v: Value, keys: &[&str]) -> Value {
    if let Some(map) = v.as_object_mut() {
        map.retain(|k, _| !keys.contains(&k.as_str()));
    }
    v
}
