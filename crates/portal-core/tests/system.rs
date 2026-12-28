//! What the system tells the core, and what it doesn't.
//!
//! - A real change of network reaches the core at once, not with the look every
//!   three seconds (Mission 11 §2.2). It takes an administrator to change an
//!   address, so this only ever runs on GitHub's Macs: `cargo test -p portal-core
//!   --test system -- --ignored`. (On Windows only the listener itself is tested,
//!   in `portal-sys`: giving the runner's own network card another address can
//!   cut it off.)
//! - A Mac with its lid shut wakes for a moment every few minutes, and nobody
//!   tells the app (Mission 12 §21): made up here, with a clock that jumps and a
//!   network that comes and goes.

mod common;

use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use common::air::{Air, Front};
use common::{TestNode, Transfers, free_tcp_port, pair_ours, paired_online, start, within};
use portal_core::events::{Event, ReachState, Snapshot, TransferPhase, WhyAway};
use portal_core::node::Config;
use portal_core::transfer::shown::Shown;
use tokio::time::sleep;

const S: Duration = Duration::from_secs(1);

/// What the tile says: connected, or how looking for it goes and why it isn't there; and whether something
/// could be pressed for it before that (`arriving`).
type Tile = (bool, Option<(ReachState, WhyAway)>, bool);

fn tile(s: &Snapshot) -> Tile {
    let p = s.peers.iter().find(|p| p.paired).expect("paired");
    (p.online, p.reach.as_ref().map(|r| (r.state, r.why)), p.arriving)
}

const ASLEEP: Tile = (false, Some((ReachState::Unreachable, WhyAway::Asleep)), false);

/// A MacBook that sleeps and wakes, and the PC beside it.
struct Beside {
    mac: TestNode,
    pc: TestNode,
    ways: [Front; 2],
    /// How long the Mac has slept in all.
    slept: Arc<AtomicU64>,
    _air: Air,
}

impl Beside {
    /// `tells`: like macOS, the system tells of every real wake.
    async fn start(tells: bool) -> Beside {
        let (air, ports) = (Air::new(), [free_tcp_port(), free_tcp_port()]);
        air.set_rate(6_000_000);
        let local = |port| SocketAddr::from(([127, 0, 0, 1], port));
        let ways = [air.front(local(ports[0])).await, air.front(local(ports[1])).await];
        let slept: Arc<AtomicU64> = Default::default();
        let at = |n: usize| {
            let (port, told, gate) = (ports[n], ways[n].port(), air.no_answer());
            move |c: &mut Config| (c.port, c.fault_told_port, c.fault_no_answer) = (port, Some(told), Some(gate))
        };
        let (of_mac, clock) = (at(0), slept.clone());
        let mut mac = start("MacBook Pro", move |c| {
            of_mac(c);
            (c.fault_slept, c.fault_hears_wakes) = (Some(clock), tells);
        })
        .await;
        let mut pc = start("Desk PC", at(1)).await;
        pair_ours(&mut mac, &mut pc, ways[0].addr).await;
        Beside { mac, pc, ways, slept, _air: air }
    }

    /// The lid is shut: it says so, and is gone.
    async fn lid_shut(&mut self) {
        self.mac.core.will_sleep().await;
        self.ways.iter().for_each(Front::cut);
        self.pc.wait_for("that it's asleep", |s| tile(s) == ASLEEP).await;
    }

    /// It has slept for three minutes, and is awake for this long, with the lid shut.
    async fn wakes_for(&self, how_long: Duration) {
        sleep(3 * S).await;
        self.slept.fetch_add(180_000, Ordering::Relaxed);
        self.ways.iter().for_each(Front::heal);
        sleep(how_long).await;
        self.ways.iter().for_each(Front::cut); // (without a word)
    }

    /// Everything the PC's tile says from here on, each once.
    fn watch(&self) -> (Arc<std::sync::Mutex<Vec<Tile>>>, tokio::task::JoinHandle<()>) {
        let seen: Arc<std::sync::Mutex<Vec<Tile>>> = Default::default();
        let (out, core) = (seen.clone(), self.pc.core.clone());
        let task = tokio::spawn(async move {
            while let Ok(s) = core.snapshot().await {
                let now = tile(&s);
                {
                    let mut out = out.lock().unwrap();
                    if out.last() != Some(&now) {
                        out.push(now);
                    }
                }
                sleep(Duration::from_millis(20)).await;
            }
        });
        (seen, task)
    }

    /// …and for almost three seconds from the moment that the PC is let in, whenever its next try is.
    async fn is_reached_for_three_seconds(&mut self) {
        sleep(3 * S).await;
        self.slept.fetch_add(180_000, Ordering::Relaxed);
        self.connections();
        self.ways.iter().for_each(Front::heal);
        let woke = Instant::now();
        while self.connections() == 0 {
            assert!(woke.elapsed() < 30 * S, "never connected");
            sleep(Duration::from_millis(10)).await;
        }
        sleep(Duration::from_millis(2900)).await;
        self.ways.iter().for_each(Front::cut); // (without a word)
        // (it isn't given up at once: it could speak again on the same connection)
        let cut = Instant::now();
        while self.pc.core.link_stats().await.links.values().sum::<usize>() > 0 {
            assert!(cut.elapsed() < 30 * S, "it still has a connection");
            sleep(Duration::from_millis(50)).await;
        }
    }

    fn connections(&mut self) -> usize {
        self.pc.drain_logs().iter().filter(|l| l.contains("Connected to MacBook Pro")).count()
    }
}

/// The owner's PC on 26 December: "it flickered from the connected state and the disconnected state three
/// times (even though my MacBook wasn't open)".
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_shut_mac_that_wakes_for_a_moment_never_shows_as_there() {
    let mut b = Beside::start(true).await;
    b.lid_shut().await;
    b.connections();
    let tries = b.mac.core.link_stats().await.sent.tries;
    let (seen, watching) = b.watch();
    for secs in [3, 24, 41] {
        b.wakes_for(secs * S).await;
    }
    assert_eq!(*seen.lock().unwrap(), [ASLEEP], "the tile never changes");
    // It was let in and sent away meanwhile, and it looked for nobody itself (863 tries in one night)
    let connected = b.connections();
    assert!((2..=5).contains(&connected), "they were connected underneath, and not over and over: {connected} times");
    assert_eq!(b.mac.core.link_stats().await.sent.tries, tries, "the Mac tried to reach somebody");
    // The lid is opened: the system says so. Now it's there, once it has stayed for five seconds
    b.slept.fetch_add(180_000, Ordering::Relaxed);
    b.ways.iter().for_each(Front::heal);
    b.mac.core.woke().await;
    let open = Instant::now();
    b.pc.wait_for_within(15 * S, "the Mac is there", paired_online).await;
    assert!(open.elapsed() >= 5 * S, "after {:?}", open.elapsed());
    watching.abort();
}

/// One whose system says nothing of its wakes, or of none in particular (a PC, a version before this one):
/// the five seconds alone.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn one_that_wakes_for_three_seconds_never_shows_as_there_either() {
    let mut b = Beside::start(false).await;
    b.lid_shut().await;
    let (seen, watching) = b.watch();
    for _ in 0..3 {
        b.is_reached_for_three_seconds().await;
    }
    assert_eq!(*seen.lock().unwrap(), [ASLEEP], "the tile never changes");
    watching.abort();
}

/// A Mac that's awake, and whose core is held up for some seconds (a full drive, a Mac under load): it isn't
/// asleep, and tells nobody so. (By how late it was, it took itself for one with the lid shut: every
/// connection closed with "asleep", and nobody tried for up to a minute.)
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn one_that_was_held_up_doesnt_say_that_its_asleep() {
    let mut b = Beside::start(true).await;
    b.pc.drain_logs();
    b.mac.core.fault_busy(Duration::from_millis(6500)).await;
    sleep(11 * S).await;
    let said = b.pc.drain_logs();
    assert!(!said.iter().any(|l| l.contains("closed")), "{said:#?}");
    assert!(paired_online(&b.pc.core.snapshot().await.unwrap()), "and it's there");
}

/// …but it looks for whoever is away at once, as after a change of network: a sleep that the system's clocks don't
/// tell of would look just like this. (Its window is closed: after half a minute it tries only every 30 s and less.)
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn one_that_was_held_up_looks_who_is_there() {
    let mut b = Beside::start(true).await;
    b.mac.core.set_showing(false).await;
    b.ways.iter().for_each(Front::cut);
    b.mac.wait_for_within(60 * S, "that the PC is gone", |s| !paired_online(s)).await;
    sleep(34 * S).await;
    let before = b.mac.core.link_stats().await.sent.tries;
    b.mac.core.fault_busy(Duration::from_millis(6500)).await;
    sleep(S * 17 / 2).await;
    assert!(b.mac.core.link_stats().await.sent.tries > before, "it doesn't wait for its timetable");
}

/// Only the screen waits for the five seconds: a send that waits for that Mac goes on within a second of its
/// waking, and then it shows as there at once, too.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_send_that_waits_goes_on_within_a_second_of_a_short_wake() {
    let mut b = Beside::start(true).await;
    let file = b.pc.dir.path().join("video.mov");
    std::fs::write(&file, vec![9u8; 40 << 20]).unwrap();
    b.pc.core.send(&b.mac.id().await, vec![file]).await.unwrap();
    let bytes = |s: &Snapshot| s.transfer().map_or(0, |t| t.bytes);
    b.pc.wait_for("some of it to arrive", |s| bytes(s) > 4 << 20).await;
    b.lid_shut().await;
    let there = bytes(&b.pc.core.snapshot().await.unwrap());
    sleep(5 * S).await;
    b.slept.fetch_add(180_000, Ordering::Relaxed);
    b.ways.iter().for_each(Front::heal);
    let woke = Instant::now();
    let s = b.pc.wait_for("more of it to arrive", |s| bytes(s) > there).await;
    let took = woke.elapsed();
    eprintln!("bytes again {took:?} after it woke");
    // (that they're confirmed is told four times a second)
    assert!(took <= within(Duration::from_millis(1250)), "after {took:?}");
    assert!(tile(&s).0, "and it shows as there");
    b.pc.wait_for_within(20 * S, "the rest", |s| s.transfer().is_some_and(|t| t.phase == TransferPhase::Done)).await;
}

/// A person who presses something for that computer never waits for the five seconds. The window learns after
/// three of them that something can be pressed for it, and draws nothing else for that; the core takes it at once.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_press_for_it_shows_it_at_once() {
    for at_once in [true, false] {
        pressed_for_one_that_is_just_back(at_once).await;
    }
}

async fn pressed_for_one_that_is_just_back(at_once: bool) {
    let mut b = Beside::start(false).await;
    b.lid_shut().await;
    b.connections();
    b.ways.iter().for_each(Front::heal);
    b.mac.core.woke().await;
    let started = Instant::now();
    while b.connections() == 0 {
        assert!(started.elapsed() < 10 * S, "never connected");
        sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(tile(&b.pc.core.snapshot().await.unwrap()), ASLEEP, "not yet");
    if !at_once {
        let can = b.pc.wait_for_within(7 * S, "that something can be pressed", |s| tile(s) != ASLEEP).await;
        assert_eq!(tile(&can), (ASLEEP.0, ASLEEP.1, true), "that, and nothing else yet");
    }
    let file = b.pc.dir.path().join("a.txt");
    std::fs::write(&file, "hello").unwrap();
    b.pc.core.send(&b.mac.id().await, vec![file]).await.expect("it goes, whatever the tile says");
    assert!(tile(&b.pc.core.snapshot().await.unwrap()).0, "it's there now");
}

/// A transfer that a person had paused, and that Mac is back a moment ago. Resume, here or there: it moves at
/// once, and says so, not "asleep" for as long as the five seconds take.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_resume_for_it_shows_it_at_once() {
    for here in [true, false] {
        let mut b = Beside::start(false).await;
        let file = b.pc.dir.path().join("video.mov");
        std::fs::write(&file, vec![9u8; 60 << 20]).unwrap();
        b.pc.core.send(&b.mac.id().await, vec![file]).await.unwrap();
        let s = b.pc.wait_for("some of it", |s| s.transfer().is_some_and(|t| t.bytes > 4 << 20)).await;
        let tid = s.transfer().unwrap().id;
        let who = if here { b.pc.core.clone() } else { b.mac.core.clone() };
        who.pause(tid).await;
        let paused = |s: &Snapshot| s.transfer().and_then(|t| t.shown).is_some_and(|s| s.paused());
        b.pc.wait_for("the pause", paused).await;
        b.lid_shut().await;
        b.connections();
        b.ways.iter().for_each(Front::heal);
        b.mac.core.woke().await;
        let started = Instant::now();
        while b.connections() == 0 {
            assert!(started.elapsed() < 10 * S, "never connected");
            sleep(Duration::from_millis(20)).await;
        }
        who.resume(tid).await;
        let pressed = Instant::now();
        b.pc.wait_for_within(2 * S, "that it moves", |s| {
            s.transfer().is_some_and(|t| t.shown == Some(Shown::Moving)) && tile(s).0
        })
        .await;
        eprintln!("Resume (here: {here}): it shows {:?} later", pressed.elapsed());
        let (_, seen) = b.pc.drain_logs_keeping(|e| matches!(e, Event::Snapshot(_)));
        assert!(seen.iter().all(|e| !matches!(e, Event::Snapshot(s) if s.transfer().and_then(|t| t.shown) == Some(Shown::Asleep) && s.transfer().is_some_and(|t| t.phase == TransferPhase::Running))));
    }
}

/// macOS may not say that it's awake for good. Somebody who presses a key there is proof enough.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn somebody_at_a_half_awake_mac_wakes_it() {
    let mut b = Beside::start(true).await;
    b.mac.core.set_showing(false).await;
    b.lid_shut().await;
    b.slept.fetch_add(180_000, Ordering::Relaxed);
    b.ways.iter().for_each(Front::heal);
    sleep(7 * S).await;
    assert!(!paired_online(&b.pc.core.snapshot().await.unwrap()), "awake for a moment, as far as it knows");
    b.mac.core.set_showing(true).await;
    b.pc.wait_for_within(12 * S, "the Mac is there", paired_online).await;
}

#[cfg(target_os = "macos")]
fn run(program: &str, args: &[&str]) -> String {
    let out = std::process::Command::new(program).args(args).output().expect("runs");
    assert!(out.status.success(), "{program} {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[cfg(target_os = "macos")]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "changes an address: only on GitHub's computers"]
async fn a_real_change_of_network_is_noticed_at_once() {
    if std::env::var("GITHUB_ACTIONS").as_deref() != Ok("true") {
        return; // never on somebody's own computer
    }
    let route = run("route", &["-n", "get", "default"]);
    let card = route.lines().find_map(|l| l.trim().strip_prefix("interface: ")).expect("a network").to_owned();
    let mut mac = start("Moving Mac", |c| c.loopback_only = false).await;
    sleep(S).await;
    mac.drain_logs();
    // The look every 3 s would find one in five by luck, not all of them
    for round in 0..6 {
        let what = if round % 2 == 0 { "alias" } else { "-alias" };
        run("sudo", &["-n", "ifconfig", &card, what, "10.255.255.9", "netmask", "255.255.255.255"]);
        let changed = Instant::now();
        let line = loop {
            if let Some(l) = mac.drain_logs().into_iter().find(|l| l.contains("The network changed")) {
                break l;
            }
            assert!(changed.elapsed() < Duration::from_millis(700), "round {round}: not noticed");
            sleep(Duration::from_millis(10)).await;
        };
        eprintln!("{what}: {line} after {:?}", changed.elapsed());
        sleep(Duration::from_millis(1300)).await;
    }
}

/// Can Ithmo's own tries make macOS send nothing to a computer for 20 s (Mission 12 §2)? When nobody says
/// which hardware address belongs to an IP address, the system asks five times and then says "host is down"
/// (64) at once, without asking (`arpt_down` in Apple's `in_arp.c`). In both of the owner's drops the
/// connection came right as such a wait ended. One address of this computer's own network that nobody has is
/// tried as Ithmo tries one: once a second, each try four seconds long. If this passes, a Mac should ask around
/// before it tries an address after a change of network: that's built, on the branch `mission-12-asks-first`.
#[cfg(target_os = "macos")]
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "tries an address of the network: only on GitHub's computers"]
async fn five_unanswered_tries_make_a_mac_send_nothing_for_twenty_seconds() {
    if std::env::var("GITHUB_ACTIONS").as_deref() != Ok("true") {
        return; // never on somebody's own network
    }
    let route = run("route", &["-n", "get", "default"]);
    let card = route.lines().find_map(|l| l.trim().strip_prefix("interface: ")).expect("a network").to_owned();
    let own: std::net::Ipv4Addr = run("ipconfig", &["getifaddr", &card]).trim().parse().expect("an address");
    let [a, b, c, d] = own.octets();
    let nobody = SocketAddr::from(([a, b, c, if d < 128 { 247 } else { 11 }], 47_920));
    let began = Instant::now();
    let (told, mut said) = tokio::sync::mpsc::unbounded_channel();
    let trying = tokio::spawn(async move {
        loop {
            let told = told.clone();
            tokio::spawn(async move {
                let at = Instant::now();
                let e = portal_core::net::dial::dial(nobody, None, 4 * S).await.expect_err("nobody is there");
                let _ = told.send((at, at.elapsed(), e.raw_os_error()));
            });
            sleep(S).await;
        }
    });
    let mut at_once = Vec::new();
    while began.elapsed() < 45 * S {
        let Ok(Some((at, took, number))) = tokio::time::timeout(5 * S, said.recv()).await else { continue };
        let at = at - began;
        eprintln!("the try at {:4.1} s: {number:?} after {took:?}", at.as_secs_f32());
        // (65, "no route to host", in the same moment and from the first try on: this Mac doesn't let the program ask at
        // all, as macOS does with one that may not look into the local network. GitHub's did, 28 Dec: no answer to this)
        if number == Some(65) && took < Duration::from_millis(50) && at < S / 2 {
            trying.abort();
            eprintln!("it can’t be asked on this Mac: the question stays open");
            return;
        }
        if number == Some(64) && took < Duration::from_millis(200) {
            at_once.push(at);
        }
    }
    trying.abort();
    let (first, last) = (at_once.first().copied(), at_once.iter().copied().take_while(|t| *t < 28 * S).last());
    eprintln!("“host is down” at once, without asking: from {first:?} to {last:?}, {} tries", at_once.len());
    let (first, last) = (first.expect("never: Ithmo’s tries don’t start it"), last.expect("some"));
    assert!((3 * S..=12 * S).contains(&first), "it begins after {first:?}");
    assert!((12 * S..=21 * S).contains(&(last - first)), "it lasts {:?}", last - first);
}
