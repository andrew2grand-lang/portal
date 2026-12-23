//! Every address of a paired computer is known, and only tried where it
//! belongs (Mission 11 §2.4): the PC's address at home is a stranger's
//! computer in a café. Two whole nodes on loopback; which network each is on
//! is made up (`Config::fault_place`), and so are the addresses they tell.

mod common;

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::{TestNode, free_tcp_port, free_udp_port, pair, paired_online, start, start_in};
use portal_core::Config;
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
