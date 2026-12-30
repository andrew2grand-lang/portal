//! Every address of a paired computer is known, and only tried where it
//! belongs (Mission 11 §2.4): the PC's address at home is a stranger's
//! computer in a café. Two whole nodes on loopback; which network each is on
//! is made up (`Config::fault_place`), and so are the addresses they tell.

mod common;

use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::air::{Air, Front};
use common::{
    TestNode, Transfers, free_tcp_port, free_udp_port, pair, pair_ours, paired_online, start, start_in, within,
};
use portal_core::Config;
use portal_core::events::{PairStep, ReachState, Snapshot, TransferPhase, WhyAway};
use portal_core::net::networks::{NetId, Place};
use portal_core::node::{FaultPlace, NoAnswer};
use tokio::time::sleep;

const S: Duration = Duration::from_secs(1);

fn at(network: &str) -> Place {
    Place::On(vec![(0, NetId::named(network))])
}

fn go(place: &FaultPlace, to: Place) {
    *place.lock().unwrap() = to;
}

/// Every address this node starts a connection to, and when.
#[derive(Clone, Default)]
struct Tries(Arc<Mutex<Vec<(Instant, SocketAddr)>>>);

impl Tries {
    fn watch(&self) -> NoAnswer {
        let all = self.0.clone();
        NoAnswer(Arc::new(move |to| {
            all.lock().unwrap().push((Instant::now(), *to));
            false
        }))
    }

    fn since(&self, from: Instant) -> Vec<SocketAddr> {
        self.0.lock().unwrap().iter().filter(|(at, _)| *at >= from).map(|(_, to)| *to).collect()
    }
}

/// What's kept of the one paired computer: (address, network, did it work?).
fn kept(node: &TestNode) -> Vec<(String, String, bool)> {
    let all: serde_json::Value =
        serde_json::from_slice(&std::fs::read(node.dir.path().join("peers.json")).unwrap()).unwrap();
    let known = all[0]["known"].as_array().unwrap().iter();
    let text = |v: &serde_json::Value| v.as_str().unwrap_or("none").to_owned();
    known.map(|a| (text(&a["addr"]), text(&a["net"]), a["worked"].is_u64())).collect()
}

fn mark(network: &str) -> String {
    serde_json::to_value(NetId::named(network)).unwrap().as_str().unwrap().to_owned()
}

async fn until(what: &str, mut is: impl FnMut() -> bool) {
    let end = Instant::now() + 10 * S;
    while !is() {
        assert!(Instant::now() < end, "timed out waiting until {what}");
        sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn each_computer_tells_its_addresses_and_they_are_kept_with_the_network_they_belong_to() {
    let (home, port) = (Arc::new(Mutex::new(at("home"))), free_tcp_port());
    let place = home.clone();
    let mut mac = start("MacBook Pro", |c: &mut Config| c.fault_place = Some(place)).await;
    let mut pc = start("Desk PC", |c: &mut Config| {
        c.port = port;
        c.fault_told_addrs = Some(vec![([127, 0, 0, 1], port).into(), "[::1]:4999".parse().unwrap()]);
    })
    .await;
    pair(&mut pc, &mut mac).await;
    let want = |net: &str| {
        let mut want = vec![(format!("127.0.0.1:{port}"), mark(net), true), ("[::1]:4999".into(), mark(net), false)];
        want.sort();
        want
    };
    let sorted = |node: &TestNode| {
        let mut all = kept(node);
        all.sort();
        all
    };
    until("the PC's addresses are kept", || sorted(&mac) == want("home")).await;

    // The two meet somewhere else: the same addresses there are other ones
    mac.drain_logs();
    go(&home, at("the studio"));
    until("the Mac notices", || mac.drain_logs().iter().any(|l| l.contains("The network changed"))).await;
    let mut both: Vec<_> = want("home").into_iter().chain(want("the studio")).collect();
    both.sort();
    mac.core.fault_drop_links().await;
    until("they're kept for the studio too", || sorted(&mac) == both).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn on_another_network_not_one_try_and_not_one_question_goes_to_the_home_addresses() {
    let (place, tries) = (Arc::new(Mutex::new(at("home"))), Tries::default());
    let (watch, on, udp) = (tries.watch(), place.clone(), free_udp_port());
    let mut mac = start("MacBook Pro", |c: &mut Config| {
        c.fault_place = Some(on);
        c.fault_no_answer = Some(watch);
        c.broadcast = true; // so it asks by UDP too
        c.udp_port = udp;
    })
    .await;
    let mut pc = start("Desk PC", |_| {}).await;
    pair(&mut pc, &mut mac).await;
    mac.wait_for("both connected", paired_online).await;
    let pc_addr: SocketAddr = pc.addr().parse().unwrap();

    // The PC is gone, and the Mac keeps trying, at home…
    let gone = Instant::now();
    pc.core.shutdown().await;
    until("the Mac tries the PC at home", || tries.since(gone).contains(&pc_addr)).await;
    assert!(mac.core.link_stats().await.sent.questions > 0, "and asks there");

    // …until it's carried to a café. It opens there (which starts a round of
    // tries), is woken and looked at: nothing goes to the home address.
    go(&place, at("a café"));
    sleep(2 * S).await; // one tick, and what was under way
    let (from, asked) = (Instant::now(), mac.core.link_stats().await.sent.questions);
    mac.core.set_showing(true).await;
    mac.core.set_looking(true).await;
    sleep(6 * S).await;
    assert_eq!(tries.since(from), [], "tries at the home address in a café");
    assert_eq!(mac.core.link_stats().await.sent.questions, asked, "questions to the home address in a café");

    // Home again: at once
    let back = Instant::now();
    go(&place, at("home"));
    until("the Mac tries the PC again at home", || tries.since(back).contains(&pc_addr)).await;
    assert!(back.elapsed() < Duration::from_millis(1_600), "after {:?}", back.elapsed());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn where_the_network_cannot_be_told_only_the_last_address_that_worked_is_tried() {
    let (home, tries) = (Arc::new(Mutex::new(at("home"))), Tries::default());
    let place = home.clone();
    let mut mac = start("MacBook Pro", |c: &mut Config| c.fault_place = Some(place)).await;
    let mut pc = start("Desk PC", |c: &mut Config| {
        c.fault_told_addrs = Some(["[::1]:4998", "[::1]:4999"].map(|a| a.parse().unwrap()).to_vec());
    })
    .await;
    pair(&mut pc, &mut mac).await;
    until("the PC's addresses are kept", || kept(&mac).len() == 3).await;
    let pc_addr: SocketAddr = pc.addr().parse().unwrap();
    pc.core.shutdown().await;
    mac.core.shutdown().await;

    let watch = tries.watch();
    let mut mac = start_in("MacBook Pro", mac.dir, |c: &mut Config| {
        c.fault_place = Some(Arc::new(Mutex::new(Place::Unknown)));
        c.fault_no_answer = Some(watch);
    })
    .await;
    mac.core.set_showing(true).await;
    mac.wait_for_within(15 * S, "a few rounds", |_| tries.since(Instant::now() - 60 * S).len() >= 3).await;
    let to = tries.since(Instant::now() - 60 * S);
    assert!(to.iter().all(|a| *a == pc_addr), "{to:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn addresses_told_before_it_was_clear_which_network_this_is_are_kept_once_it_is() {
    let (home, port) = (Arc::new(Mutex::new(Place::Asking)), free_tcp_port());
    let place = home.clone();
    let mut mac = start("MacBook Pro", |c: &mut Config| c.fault_place = Some(place)).await;
    let mut pc = start("Desk PC", |c: &mut Config| {
        c.port = port;
        c.fault_told_addrs = Some(vec!["[::1]:4999".parse().unwrap()]);
    })
    .await;
    pair(&mut pc, &mut mac).await;
    sleep(S).await;
    assert_eq!(kept(&mac), [(format!("127.0.0.1:{port}"), "none".to_owned(), true)], "only the one that works");
    go(&home, at("home"));
    let want = vec![(format!("127.0.0.1:{port}"), mark("home"), true), ("[::1]:4999".into(), mark("home"), false)];
    until("both are kept, with their network", || kept(&mac) == want).await;
}

// ---- why it isn't there (Mission 12 §12) ----

/// Once it's shown as away: why.
fn why(s: &Snapshot) -> Option<WhyAway> {
    let reach = s.peers.iter().find(|p| p.paired)?.reach.as_ref()?;
    (reach.state == ReachState::Unreachable).then_some(reach.why)
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Went {
    Quit,
    Asleep,
    ByForce,
}

/// "Asleep or off" was said of all of them. The Mac is carried to a café afterwards, and home again: that
/// it's on another network is said only once it has looked around there, and then before what the PC said last.
async fn what_is_said_of_one_that(went: Went, said: WhyAway) {
    let place = Arc::new(Mutex::new(at("home")));
    let on = place.clone();
    let mut mac = start("MacBook Pro", |c: &mut Config| c.fault_place = Some(on)).await;
    let mut pc = start("Desk PC", |c: &mut Config| c.fault_no_goodbye = went == Went::ByForce).await;
    pair(&mut pc, &mut mac).await;
    mac.wait_for("both connected", paired_online).await;
    let gone = Instant::now();
    match went {
        Went::Asleep => pc.core.will_sleep().await,
        _ => pc.core.shutdown().await,
    }
    mac.wait_for_within(15 * S, "why it isn't there", |s| why(s) == Some(said)).await;
    if went == Went::ByForce {
        assert!(gone.elapsed() >= 9 * S, "it's looked for first: {:?}", gone.elapsed());
    } else {
        assert!(gone.elapsed() < 2 * S, "it said so itself: {:?}", gone.elapsed());
    }
    go(&place, at("a café"));
    let moved = Instant::now();
    let elsewhere = |s: &Snapshot| why(s) == Some(WhyAway::OtherNetwork);
    mac.wait_for_within(15 * S, "that it's on another network", elsewhere).await;
    assert!(moved.elapsed() >= 10 * S, "the PC may have come along: {:?}", moved.elapsed());
    go(&place, at("home"));
    mac.wait_for_within(15 * S, "what it was before", |s| why(s) == Some(said)).await;
}

/// What the PC said last still counts after this Ithmo was closed and opened again, and until it's been seen:
/// it's looked for first, and then it's "closed there", not "not found".
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn what_it_said_last_is_remembered_over_a_restart_here() {
    let mut mac = start("MacBook Pro", |_| {}).await;
    let port = free_tcp_port();
    let mut pc = start("Desk PC", |c: &mut Config| c.port = port).await;
    pair(&mut pc, &mut mac).await;
    mac.wait_for("both connected", paired_online).await;
    pc.core.shutdown().await;
    mac.wait_for("closed there", |s| why(s) == Some(WhyAway::Closed)).await;
    for time in 1..=2 {
        mac.core.shutdown().await;
        mac = start_in("MacBook Pro", mac.dir, |_| {}).await;
        assert_eq!(why(&mac.core.snapshot().await.unwrap()), None, "it's looked for first");
        let s = mac.wait_for_within(15 * S, "why it isn't there", |s| why(s).is_some()).await;
        assert_eq!(why(&s), Some(WhyAway::Closed), "after start {time}");
    }
    // Seen again: what it said is over. This time it's ended by force
    let mut pc = start_in("Desk PC", pc.dir, |c: &mut Config| (c.port, c.fault_no_goodbye) = (port, true)).await;
    mac.wait_for_within(20 * S, "the PC is there", paired_online).await;
    pc.wait_for("the Mac too", paired_online).await;
    pc.core.shutdown().await;
    mac.core.shutdown().await;
    let mut mac = start_in("MacBook Pro", mac.dir, |_| {}).await;
    let s = mac.wait_for_within(15 * S, "why it isn't there", |s| why(s).is_some()).await;
    assert_eq!(why(&s), Some(WhyAway::NotFound), "nobody said goodbye");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn one_that_was_quit_is_closed_there() {
    what_is_said_of_one_that(Went::Quit, WhyAway::Closed).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn one_that_went_to_sleep_is_asleep() {
    what_is_said_of_one_that(Went::Asleep, WhyAway::Asleep).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn one_that_was_ended_by_force_is_only_not_found() {
    what_is_said_of_one_that(Went::ByForce, WhyAway::NotFound).await;
}

// ---- another address, another network (Mission 12 §13, §14) ----

/// Two computers of one person's: at home each is known by an address with a network in between, and at the
/// hotspot by its own, which works only there. They find each other there by their announcements.
struct Pair {
    mac: TestNode,
    pc: TestNode,
    home: [Front; 2],
    places: [FaultPlace; 2],
    hotspot: Arc<AtomicBool>,
    /// The Mac's Wi-Fi is off.
    offline: Arc<AtomicBool>,
    _air: Air,
}

impl Pair {
    async fn at_home() -> Pair {
        let (air, hotspot) = (Air::new(), Arc::new(AtomicBool::new(false)));
        let (tcp, udp) = ([free_tcp_port(), free_tcp_port()], [free_udp_port(), free_udp_port()]);
        let local = |port| SocketAddr::from(([127, 0, 0, 1], port));
        let home = [air.front(local(tcp[0])).await, air.front(local(tcp[1])).await];
        let places = [0, 1].map(|_| Arc::new(Mutex::new(at("home"))));
        let config = |n: usize| {
            let (told, place, gate, there) = (home[n].port(), places[n].clone(), air.no_answer(), hotspot.clone());
            move |c: &mut Config| {
                (c.port, c.udp_port, c.fault_told_port, c.fault_place) = (tcp[n], udp[n], Some(told), Some(place));
                (c.broadcast, c.extra_targets) = (true, vec![local(udp[1 - n])]);
                c.fault_rate = Some(12_000_000);
                c.fault_no_answer = Some(NoAnswer(Arc::new(move |to: &SocketAddr| {
                    (tcp.contains(&to.port()) && !there.load(Ordering::Relaxed)) || (gate.0)(to)
                })));
            }
        };
        let offline = Arc::new(AtomicBool::new(false));
        let (of_mac, off) = (config(0), offline.clone());
        let mut mac = start("MacBook Pro", move |c| {
            of_mac(c);
            c.fault_offline = Some(off);
        })
        .await;
        let mut pc = start("Desk PC", config(1)).await;
        pair_ours(&mut mac, &mut pc, home[0].addr).await;
        Pair { mac, pc, home, places, hotspot, offline, _air: air }
    }

    /// Both are carried to a phone's hotspot. Nothing of home works there.
    fn both_move(&self) {
        for front in &self.home {
            front.cut();
            front.end_old();
        }
        self.hotspot.store(true, Ordering::Relaxed);
        self.places.iter().for_each(|p| go(p, at("a phone")));
    }

    /// No question, no pairing, nothing to look at.
    async fn nobody_is_asked_anything(&self) {
        for n in [&self.mac, &self.pc] {
            let s = n.core.snapshot().await.unwrap();
            // ("Paired with…" from the beginning may still be there)
            let asked = common::pair_step(&s).is_some_and(|step| step != PairStep::Paired);
            assert!(!asked && s.transfers.iter().all(|t| t.asks.is_none()), "{}", n.name);
            assert_eq!(s.peers.iter().filter(|p| p.paired).count(), 1, "{}: paired once", n.name);
        }
    }
}

/// "Whatever the network, it's just important that these two devices have ithmo on it."
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn both_on_another_network_find_each_other_by_themselves() {
    let mut p = Pair::at_home().await;
    sleep(S).await;
    let before = p.mac.core.link_stats().await.since[&p.pc.id().await];
    p.both_move();
    let moved = Instant::now();
    let id = p.pc.id().await;
    while p.mac.core.link_stats().await.since[&id] == before {
        assert!(moved.elapsed() < within(5 * S), "not connected again");
        sleep(Duration::from_millis(20)).await;
    }
    eprintln!("connected again {:?} after both moved", moved.elapsed());
    p.mac.wait_for("the PC is there", paired_online).await;
    p.pc.wait_for("the Mac is there", paired_online).await;
    p.nobody_is_asked_anything().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn both_move_to_another_network_in_the_middle_of_a_send() {
    let mut p = Pair::at_home().await;
    let file = p.pc.dir.path().join("video.mov");
    let bytes: Vec<u8> = (0..60u32 << 18).flat_map(|n| n.wrapping_mul(2_654_435_761).to_le_bytes()).collect();
    std::fs::write(&file, &bytes).unwrap();
    p.pc.core.send(&p.mac.id().await, vec![file]).await.unwrap();
    let there = |s: &Snapshot| s.transfer().map_or(0, |t| t.bytes);
    p.mac.wait_for("a third of it", |s| there(s) > 20 << 20).await;
    p.both_move();
    let moved = Instant::now();
    let had = there(&p.mac.core.snapshot().await.unwrap());
    p.mac.wait_for("more of it", |s| there(s) > had + (1 << 20)).await;
    eprintln!("it goes on {:?} after both moved", moved.elapsed());
    assert!(moved.elapsed() < within(5 * S), "after {:?}", moved.elapsed());
    p.nobody_is_asked_anything().await;
    let done = |s: &Snapshot| s.transfer().is_some_and(|t| t.phase == TransferPhase::Done);
    p.mac.wait_for_within(20 * S, "all of it", done).await;
    p.pc.wait_for("the sender to hear so", done).await;
    assert!(std::fs::read(p.mac.received().join("video.mov")).unwrap() == bytes, "the file isn't right");
}

/// Each moves to a network of its own: both say so.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn each_on_another_network_and_both_say_so() {
    let mut p = Pair::at_home().await;
    p.home.iter().for_each(Front::cut);
    go(&p.places[0], at("a café"));
    go(&p.places[1], at("a library"));
    for n in [&mut p.mac, &mut p.pc] {
        n.wait_for_within(15 * S, "why the other one isn't there", |s| why(s) == Some(WhyAway::OtherNetwork)).await;
    }
}

/// The Mac's Wi-Fi is off: that's what it says of the PC, from the first moment that it isn't connected. (As it was:
/// "Connecting…" for ten seconds, and then that the PC wasn't found and may be asleep.) The PC knows nothing of that.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn without_a_network_its_this_computer_that_is_offline() {
    let mut p = Pair::at_home().await;
    p.offline.store(true, Ordering::Relaxed);
    p.home.iter().for_each(Front::cut);
    let away = |s: &Snapshot| !paired_online(s);
    let s = p.mac.wait_for_within(40 * S, "that it isn't connected", away).await;
    assert_eq!(why(&s), Some(WhyAway::Offline), "at once");
    p.pc.wait_for_within(40 * S, "that it isn't connected there", away).await;
    let there = p.pc.wait_for_within(20 * S, "why", |s| why(s).is_some()).await;
    assert_eq!(why(&there), Some(WhyAway::NotFound));
    // It's back: looked for again, not "Not found" meanwhile
    p.offline.store(false, Ordering::Relaxed);
    p.mac.core.network_changed().await;
    let s = p.mac.wait_for("that it looks for the PC", |s| why(s) != Some(WhyAway::Offline)).await;
    assert_eq!(why(&s), None);
    p.home.iter().for_each(Front::heal);
    p.mac.wait_for_within(20 * S, "the PC", paired_online).await;
}

/// "The IP address changed on the MacBook Air." The router gives the PC another address while nothing runs: all
/// that was open to the old one is dead, and nobody says so. It's known by its key: the tile never leaves
/// "Connected", or not for longer than the reconnect takes.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_address_that_changes_while_nothing_runs_is_hardly_seen() {
    let p = Pair::at_home().await;
    sleep(S).await;
    let id = p.pc.id().await;
    let before = p.mac.core.link_stats().await.since[&id];
    // Its old address answers nobody any more, and the Mac's works as before
    p.home.iter().for_each(Front::cut);
    p.home.iter().for_each(Front::end_old);
    p.home[0].heal();
    let changed = Instant::now();
    p.pc.core.network_changed().await; // (the system tells the one it happens to)
    let (mut again, mut dark) = (None, [Duration::ZERO; 2]);
    while changed.elapsed() < 12 * S {
        let looked = Instant::now();
        sleep(Duration::from_millis(20)).await;
        for (n, node) in [&p.mac, &p.pc].into_iter().enumerate() {
            if !paired_online(&node.core.snapshot().await.unwrap()) {
                dark[n] += looked.elapsed();
            }
        }
        if again.is_none() && p.mac.core.link_stats().await.since[&id] != before {
            again = Some(changed.elapsed());
        }
    }
    let again = again.expect("connected over the new address");
    eprintln!("connected over the new address after {again:?}; not shown as there for {dark:?}");
    assert!(again < within(4 * S), "after {again:?}");
    assert!(dark.iter().all(|d| *d <= again), "{dark:?}, and the reconnect took {again:?}");
}
