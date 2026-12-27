//! The core of v0.6.0-beta.4, told what to do line by line (Mission 11 §13.9,
//! §13.10). Not built with this version: `check.yml` puts it among the examples
//! of that tag and builds it there; `tests/old_version.rs` talks to it.
//!
//!   driven --data DIR --receive DIR --name NAME --port N
//!
//! Lines in: copy TEXT | private TEXT | sync | shelf TEXT | lock TEXT |
//!   mine (every paired computer is the same person's) | send PATH | quit.
//! Lines out: `peer NAME (ID) on port N`, `PAIR CODE 012345`, `ONLINE NAME`,
//!   `CLIP TEXT` and `SHELF a|b` when they change, `DONE NAME`, `log …`.

use std::sync::Arc;

use portal_core::clip::{Contents, MemoryClipboard, Read};
use portal_core::events::{Direction, Event, PairStep, Snapshot, TransferPhase};
use portal_core::node::{PairAction, SettingsPatch};
use portal_core::{Config, Core};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |name: &str| args.iter().position(|a| a == name).map(|i| args[i + 1].clone()).expect(name);
    let clip = Arc::new(MemoryClipboard::default());
    let mut cfg = Config::new(arg("--data"), env!("CARGO_PKG_VERSION"));
    cfg.device_name = Some(arg("--name"));
    cfg.port = arg("--port").parse()?;
    cfg.mdns = false;
    cfg.broadcast = false;
    cfg.loopback_only = true;
    cfg.clipboard = clip.clone();
    let (core, mut events) = Core::start(cfg).await?;
    core.update_settings(SettingsPatch { receive_dir: Some(arg("--receive").into()), ..Default::default() }).await;
    let me = core.snapshot().await?.me;
    println!("peer {} ({}) on port {}", me.name, me.id, me.port);

    // (this core is built without tokio's own standard input)
    let (told, mut lines) = tokio::sync::mpsc::unbounded_channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lines().map_while(Result::ok) {
            if told.send(line).is_err() {
                return;
            }
        }
    });
    let mut look = tokio::time::interval(std::time::Duration::from_millis(50));
    let (mut code, mut clip_was, mut shelf_was) = (String::new(), String::new(), String::new());
    let (mut online, mut done) = (Vec::new(), Vec::new());
    loop {
        tokio::select! {
            line = lines.recv() => {
                let Some(line) = line else { return Ok(()) };
                let (what, rest) = line.split_once(' ').unwrap_or((&line, ""));
                let paired = || async { core.snapshot().await.map(|s| s.peers.into_iter().filter(|p| p.paired).map(|p| p.id).collect::<Vec<_>>()) };
                match what {
                    "copy" => clip.copy(Contents { text: Some(rest.into()), ..Default::default() }),
                    "private" => clip.copy_private_text(rest),
                    "sync" => for id in paired().await? { core.set_clip_sync(&id, true).await },
                    "mine" => for id in paired().await? { core.set_yours(&id, true).await },
                    "shelf" => core.shelf_add("", rest, false).await?,
                    "lock" => core.shelf_add("Locked", rest, true).await?,
                    "send" => for id in paired().await? { core.send(&id, vec![rest.into()]).await? },
                    "add" => for (_, r) in core.send_many(paired().await?, vec![rest.into()]).await { r?; },
                    "quit" => { core.shutdown().await; return Ok(()) }
                    other => println!("log unknown: {other}"),
                }
                println!("log told: {what}");
            }
            Some(event) = events.recv() => match event {
                Event::Log(l) => println!("log {} {}", l.tag, l.text),
                Event::Snapshot(s) => {
                    said(&s, &mut online, &mut done);
                    if let Some(p) = s.pairing.as_ref().filter(|p| p.failed.is_none()) {
                        match (p.step, &p.code) {
                            (PairStep::Asked, _) => { let _ = core.pairing(PairAction::ShowCode).await; }
                            (PairStep::Code, Some(c)) if *c != code => { println!("PAIR CODE {c}"); code = c.clone(); }
                            _ => {}
                        }
                    }
                    for t in s.transfers.iter().filter(|t| t.phase == TransferPhase::Offered && t.direction == Direction::In) {
                        core.accept(t.tid, false).await;
                    }
                    let shelf: Vec<String> = s.shelf.iter().map(|i| i.preview.clone().unwrap_or_else(|| format!("({})", i.name))).collect();
                    if shelf.join("|") != shelf_was { shelf_was = shelf.join("|"); println!("SHELF {shelf_was}"); }
                }
                _ => {}
            },
            _ = look.tick() => {
                let now = match clip.current() {
                    Read::Contents { contents, .. } => contents.text.unwrap_or_default(),
                    _ => String::new(),
                };
                if now != clip_was { println!("CLIP {now}"); clip_was = now; }
            }
        }
    }
}

fn said(s: &Snapshot, online: &mut Vec<String>, done: &mut Vec<String>) {
    for p in s.peers.iter().filter(|p| p.paired) {
        let there = online.contains(&p.name);
        if p.online && !there {
            println!("ONLINE {}", p.name);
            online.push(p.name.clone());
        } else if !p.online && there {
            println!("OFFLINE {}", p.name);
            online.retain(|n| *n != p.name);
        }
    }
    for t in s.transfers.iter().filter(|t| t.phase == TransferPhase::Done) {
        if !done.contains(&t.tid.to_string()) {
            println!("DONE {}", t.peer_name);
            done.push(t.tid.to_string());
        }
    }
}
