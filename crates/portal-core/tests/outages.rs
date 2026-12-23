//! The outage table (Mission 11 §2.9): a drop heals by itself, fast and
//! calmly. Two (or three) cores with a network between them that fails the
//! way Wi-Fi does (`common/air.rs`), on loopback: real Wi-Fi is the owner's test.
//!
//! For every case:
//! - bytes arrive again within 2 s of the network working (3 s after a cut of
//!   more than a minute), counted on both sides,
//! - the finished file is right,
//! - at most 5 % is sent twice,
//! - the screen's state changes at most twice per outage.
//!
//! The long versions (3 min away, 5 min of poor network) are `#[ignore]`d and
//! run on `main` CI: `cargo test -p portal-core --test outages -- --ignored`.
mod common;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::air::{Air, Front};
use common::{TestNode, free_tcp_port, pair_via, start};
use portal_core::events::{Direction, Snapshot, TransferPhase, TransferView};
use portal_core::model::{DeviceId, Incoming};
use portal_core::transfer::shown::Shown;
use portal_core::{Config, Core};
use tokio::time::sleep;

const MB: u64 = 1024 * 1024;
const S: Duration = Duration::from_secs(1);
/// Bytes arrive again this soon after the network works.
const SOON: Duration = Duration::from_secs(2);

// ---- two computers with an air between them -------------------------------------------

struct Duo {
    air: Air,
    mac: TestNode,
    pc: TestNode,
    /// The address the PC knows the Mac by, and the other way round.
    to_mac: Front,
    to_pc: Front,
}

fn local(port: u16) -> std::net::SocketAddr {
    ([127, 0, 0, 1], port).into()
}

/// `b` dials `a` at `addr`, they pair, and each takes the other's files without asking.
async fn pair_ours(a: &mut TestNode, b: &mut TestNode, addr: std::net::SocketAddr) {
    pair_via(a, b, &addr.to_string()).await;
    let (ida, idb) = (a.id().await, b.id().await);
    a.core.set_incoming(&idb, Incoming::Always).await;
    b.core.set_incoming(&ida, Incoming::Always).await;
    for (node, other) in [(a, idb), (b, ida)] {
        node.wait_for("takes files", |s| s.peers.iter().any(|p| p.id == other && p.incoming == Incoming::Always)).await;
    }
}

impl Duo {
    /// Two computers of one person's, paired, at `rate` bytes per second.
    async fn start(rate: u64, tweak: impl Fn(&mut Config)) -> Duo {
        let air = Air::new();
        air.set_rate(rate);
        let (mac_port, pc_port) = (free_tcp_port(), free_tcp_port());
        let (to_mac, to_pc) = (air.front(local(mac_port)).await, air.front(local(pc_port)).await);
        let config = |port: u16, front: &Front| {
            let (gate, told) = (air.no_answer(), front.port());
            let tweak = &tweak;
            move |c: &mut Config| {
                c.port = port;
                c.fault_told_port = Some(told);
                c.fault_no_answer = Some(gate);
                tweak(c);
            }
        };
        let mut mac = start("MacBook Pro", config(mac_port, &to_mac)).await;
        let mut pc = start("Desk PC", config(pc_port, &to_pc)).await;
        pair_ours(&mut mac, &mut pc, to_mac.addr).await;
        Duo { air, mac, pc, to_mac, to_pc }
    }

    fn cut(&self) {
        self.to_mac.cut();
        self.to_pc.cut();
    }

    fn heal(&self) {
        self.to_mac.heal();
        self.to_pc.heal();
    }

    /// The network goes away for `d`. Returns when it came back.
    async fn away_for(&self, d: Duration) -> Instant {
        self.cut();
        sleep(d).await;
        self.heal();
        Instant::now()
    }

    /// The PC sends the Mac a file of this size.
    async fn send(&self, size: u64) -> Sending {
        let file = self.pc.dir.path().join("out/video.mov");
        write_file(&file, size, 7);
        let (mac_id, before) = (self.mac.id().await, self.carried_to_mac());
        self.pc.core.send(&mac_id, vec![file.clone()]).await.unwrap();
        let sending = Sending { file, size, receiver: watch(&self.mac.core), sender: watch(&self.pc.core), before };
        sending.receiver.until("bytes arriving", 15 * S, |s| s.bytes > MB).await;
        sending
    }

    /// Bytes that arrived at the Mac, over any connection.
    fn carried_to_mac(&self) -> u64 {
        self.to_mac.carried().0 + self.to_pc.carried().1
    }

    /// The file is there and right, and at most 5 % of it was sent twice.
    async fn finished(&mut self, s: &Sending, within: Duration) {
        let done = |s: &Snapshot| s.transfers.last().is_some_and(|t| t.phase == TransferPhase::Done);
        self.mac.wait_for_within(within, "the file to arrive", done).await;
        self.pc.wait_for_within(5 * S, "the sender to hear so", done).await;
        assert!(same(&s.file, &self.mac.received().join("video.mov")), "the file isn't right");
        let carried = self.carried_to_mac() - s.before;
        let most = s.size + s.size / 20 + MB;
        eprintln!("carried {:.1} MB for a file of {:.1} MB", carried as f64 / 1e6, s.size as f64 / 1e6);
        assert!(carried <= most, "{carried} bytes carried for a file of {}: more than 5 % twice", s.size);
    }
}

struct Sending {
    file: PathBuf,
    size: u64,
    receiver: Watch,
    sender: Watch,
    before: u64,
}

impl Sending {
    /// Bytes arrive again within `within` of `healed`, on both sides.
    async fn flows_again(&self, healed: Instant, within: Duration, what: &str) {
        let r = self.receiver.flows_after(healed, 40 * S).await;
        let s = self.sender.flows_after(healed, 40 * S).await;
        eprintln!("{what}: bytes arrive again after {}, confirmed after {}", secs(r), secs(s));
        for (who, took) in [("receiver", r), ("sender", s)] {
            let took = took.unwrap_or(Duration::MAX);
            assert!(took <= within, "{what}: the {who} saw bytes again only after {}", secs(Some(took)));
        }
    }

    /// What the screen said, on both sides, changed at most `most` times since `from`.
    fn calm_since(&self, from: Instant, most: usize, what: &str) {
        for (who, w) in [("receiver", &self.receiver), ("sender", &self.sender)] {
            let seen = w.shown_since(from);
            eprintln!("{what}: the {who} showed {seen:?}");
            assert!(seen.len() <= most + 1, "{what}: the {who}'s screen changed {} times: {seen:?}", seen.len() - 1);
        }
    }
}

fn secs(d: Option<Duration>) -> String {
    match d {
        Some(d) if d < Duration::MAX => format!("{:.2} s", d.as_secs_f64()),
        _ => "never".into(),
    }
}

// ---- what a computer shows, sampled ------------------------------------------------------

#[derive(Clone, Debug)]
struct Sample {
    at: Instant,
    bytes: u64,
    shown: String,
}

/// The state the window shows for a transfer (`transfer::shown`).
fn shown(t: &TransferView) -> String {
    let word = match (t.phase, t.shown) {
        (TransferPhase::Done, _) => "done",
        (TransferPhase::Paused, _) if t.stopped_here => "asks to resume",
        (_, Some(Shown::PausedHere | Shown::PausedBoth)) => "paused here",
        (_, Some(Shown::PausedThere)) => "paused there",
        (_, Some(s)) => return format!("{s:?}").to_lowercase(),
        (_, None) => "stopped",
    };
    word.to_owned()
}

struct Watch {
    samples: Arc<Mutex<Vec<Sample>>>,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.task.abort();
    }
}

fn watch(core: &Core) -> Watch {
    watch_where(core, |_| true)
}

/// Samples the newest transfer that matches, every 20 ms.
fn watch_where(core: &Core, which: impl Fn(&TransferView) -> bool + Send + 'static) -> Watch {
    let samples: Arc<Mutex<Vec<Sample>>> = Default::default();
    let (core, out) = (core.clone(), samples.clone());
    let task = tokio::spawn(async move {
        while let Ok(s) = core.snapshot().await {
            if let Some(t) = s.transfers.iter().rev().find(|t| which(t)) {
                out.lock().unwrap().push(Sample { at: Instant::now(), bytes: t.bytes, shown: shown(t) });
            }
            sleep(Duration::from_millis(20)).await;
        }
    });
    Watch { samples, task }
}

impl Watch {
    fn last(&self) -> Option<Sample> {
        self.samples.lock().unwrap().last().cloned()
    }

    async fn until(&self, what: &str, within: Duration, pred: impl Fn(&Sample) -> bool) -> Sample {
        let started = Instant::now();
        loop {
            if let Some(s) = self.last().filter(&pred) {
                return s;
            }
            assert!(started.elapsed() < within, "no {what} within {within:?}: {:?}", self.last());
            sleep(Duration::from_millis(20)).await;
        }
    }

    /// How long after `healed` more bytes had arrived than before it.
    async fn flows_after(&self, healed: Instant, give_up: Duration) -> Option<Duration> {
        loop {
            {
                let all = self.samples.lock().unwrap();
                let most = all.iter().filter(|s| s.at <= healed).map(|s| s.bytes).max().unwrap_or(0);
                if let Some(s) = all.iter().find(|s| s.at > healed && (s.bytes > most || s.shown == "done")) {
                    return Some(s.at - healed);
                }
            }
            if healed.elapsed() > give_up {
                return None;
            }
            sleep(Duration::from_millis(20)).await;
        }
    }

    /// The states shown since `from`, in order (the one at `from` first; "done" doesn't count).
    fn shown_since(&self, from: Instant) -> Vec<String> {
        let all = self.samples.lock().unwrap();
        let first = all.iter().rposition(|s| s.at <= from).unwrap_or(0);
        let mut seen: Vec<String> = Vec::new();
        for s in all[first..].iter().filter(|s| s.shown != "done") {
            if seen.last() != Some(&s.shown) {
                seen.push(s.shown.clone());
            }
        }
        seen
    }

    /// The longest time without a new byte since `from`.
    fn longest_wait_since(&self, from: Instant) -> Duration {
        let all = self.samples.lock().unwrap();
        let (mut last, mut bytes, mut longest) = (from, 0, Duration::ZERO);
        for s in all.iter().filter(|s| s.at >= from && s.shown != "done") {
            if s.bytes > bytes {
                (bytes, last) = (s.bytes, s.at);
            }
            longest = longest.max(s.at - last);
        }
        longest
    }
}

// ---- files -----------------------------------------------------------------------------------

/// `size` bytes that don't repeat, written in pieces.
fn write_file(path: &Path, size: u64, seed: u64) {
    use std::io::Write;
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut out = std::io::BufWriter::with_capacity(1 << 20, std::fs::File::create(path).unwrap());
    let mut x = seed | 1;
    let mut left = size;
    while left > 0 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        let word = x.to_le_bytes();
        let n = left.min(8) as usize;
        out.write_all(&word[..n]).unwrap();
        left -= n as u64;
    }
    out.flush().unwrap();
}

fn same(a: &Path, b: &Path) -> bool {
    use std::io::Read;
    let (Ok(a), Ok(b)) = (std::fs::File::open(a), std::fs::File::open(b)) else { return false };
    if a.metadata().unwrap().len() != b.metadata().unwrap().len() {
        return false;
    }
    let (mut a, mut b) = (std::io::BufReader::new(a), std::io::BufReader::new(b));
    let (mut x, mut y) = (vec![0u8; 1 << 20], vec![0u8; 1 << 20]);
    loop {
        let n = a.read(&mut x).unwrap();
        if n == 0 {
            return true;
        }
        if b.read_exact(&mut y[..n]).is_err() || x[..n] != y[..n] {
            return false;
        }
    }
}

// ---- 1. the network goes away for a while -----------------------------------------------------

async fn a_cut_of(away: Duration, within: Duration) {
    let mut duo = Duo::start(12_000_000, |_| {}).await;
    let s = duo.send(72 * MB).await;
    sleep(S).await;
    let from = Instant::now();
    let healed = duo.away_for(away).await;
    let what = format!("away for {away:?}");
    s.flows_again(healed, within, &what).await;
    duo.finished(&s, 30 * S).await;
    s.calm_since(from, 2, &what);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn case_01a_one_second() {
    a_cut_of(S, SOON).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn case_01b_five_seconds() {
    a_cut_of(5 * S, SOON).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn case_01c_twenty_seconds() {
    a_cut_of(20 * S, SOON).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "three minutes; on main CI"]
async fn case_01d_three_minutes() {
    a_cut_of(180 * S, 3 * S).await;
}

// ---- 2. ten cuts in a minute ---------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn case_02_ten_cuts_in_a_minute() {
    let mut duo = Duo::start(6_000_000, |_| {}).await;
    let s = duo.send(190 * MB).await;
    sleep(S).await;
    for (n, away) in [1, 3, 2, 4, 1, 3, 2, 4, 1, 3].into_iter().enumerate() {
        let from = Instant::now();
        let healed = duo.away_for(away * S).await;
        let what = format!("cut {} of ten, {away} s", n + 1);
        s.flows_again(healed, SOON, &what).await;
        tokio::time::sleep_until((healed + 3 * S).into()).await;
        s.calm_since(from, 2, &what);
    }
    duo.finished(&s, 60 * S).await;
}

// ---- 3. one direction dead, then the other ------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn case_03_one_direction_then_the_other() {
    let mut duo = Duo::start(12_000_000, |_| {}).await;
    let s = duo.send(72 * MB).await;
    sleep(S).await;
    let from = Instant::now();
    // What the PC sends doesn't arrive…
    duo.to_mac.cut_in();
    duo.to_pc.cut_out();
    sleep(10 * S).await;
    // …then what the Mac sends doesn't
    duo.to_mac.cut_out();
    duo.to_pc.cut_in();
    duo.to_mac.heal_in();
    duo.to_pc.heal_out();
    sleep(10 * S).await;
    duo.to_mac.heal_out();
    duo.to_pc.heal_in();
    let healed = Instant::now();
    s.flows_again(healed, SOON, "one direction, then the other").await;
    duo.finished(&s, 30 * S).await;
    s.calm_since(from, 2, "one direction, then the other");
}

// ---- 4. another address afterwards ------------------------------------------------------------------------

/// The PC comes back with another address: nothing it had open works any
/// more, and its old address answers nobody.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn case_04_another_address_afterwards() {
    let mut duo = Duo::start(12_000_000, |_| {}).await;
    let s = duo.send(72 * MB).await;
    sleep(S).await;
    let from = Instant::now();
    duo.cut();
    duo.to_mac.end_old();
    sleep(6 * S).await;
    // Only the way to the Mac's (unchanged) address works again
    duo.to_mac.heal();
    let healed = Instant::now();
    s.flows_again(healed, SOON, "another address").await;
    duo.finished(&s, 30 * S).await;
    s.calm_since(from, 2, "another address");
}

// ---- 5. only IPv6 works afterwards ----------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn case_05_only_ipv6_afterwards() {
    // Each tells the other its IPv6 address too, which it has never used
    let air = Air::new();
    air.set_rate(12_000_000);
    let (mac_port, pc_port) = (free_tcp_port(), free_tcp_port());
    let (to_mac, to_pc) = (air.front(local(mac_port)).await, air.front(local(pc_port)).await);
    let (mac_v6, pc_v6) = (air.front_v6(local(mac_port)).await, air.front_v6(local(pc_port)).await);
    mac_v6.cut();
    pc_v6.cut();
    let config = |port: u16, v4: &Front, v6: &Front| {
        let (gate, told, addrs) = (air.no_answer(), v4.port(), vec![v4.addr, v6.addr]);
        move |c: &mut Config| {
            c.port = port;
            c.fault_told_port = Some(told);
            c.fault_told_addrs = Some(addrs);
            c.fault_no_answer = Some(gate);
        }
    };
    let mut mac = start("MacBook Pro", config(mac_port, &to_mac, &mac_v6)).await;
    let mut pc = start("Desk PC", config(pc_port, &to_pc, &pc_v6)).await;
    pair_ours(&mut mac, &mut pc, to_mac.addr).await;
    let duo = Duo { air, mac, pc, to_mac, to_pc };
    let s = duo.send(72 * MB).await;
    sleep(S).await;
    let from = Instant::now();
    duo.cut();
    sleep(5 * S).await;
    mac_v6.heal();
    pc_v6.heal();
    let healed = Instant::now();
    s.flows_again(healed, SOON, "only IPv6 afterwards").await;
    let mut duo = duo;
    let done = |s: &Snapshot| s.transfers.last().is_some_and(|t| t.phase == TransferPhase::Done);
    duo.mac.wait_for_within(30 * S, "the file to arrive", done).await;
    assert!(same(&s.file, &duo.mac.received().join("video.mov")), "the file isn't right");
    s.calm_since(from, 2, "only IPv6 afterwards");
}

// ---- 6. three computers -----------------------------------------------------------------------------------------

/// The Mac sends to two computers at once; one of them drops. The other never notices.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn case_06_of_two_transfers_only_one_notices() {
    let duo = Duo::start(8_000_000, |_| {}).await;
    let Duo { air, mut mac, pc, to_mac, to_pc } = duo;
    let port = free_tcp_port();
    let to_third = air.front(local(port)).await;
    let (gate, told) = (air.no_answer(), to_third.port());
    let mut third = start("Old Laptop", move |c| {
        c.port = port;
        c.fault_told_port = Some(told);
        c.fault_no_answer = Some(gate);
    })
    .await;
    pair_ours(&mut third, &mut mac, to_third.addr).await;
    let (pc_id, third_id) = (pc.id().await, third.id().await);
    // The PC reaches the Mac through `to_mac`, and so would the third: from
    // here on the PC's own way to the Mac is what `cut_pc` cuts.
    let file = mac.dir.path().join("out/video.mov");
    write_file(&file, 96 * MB, 11);
    let sent = mac.core.send_many(vec![pc_id.clone(), third_id.clone()], vec![file.clone()]).await;
    assert!(sent.iter().all(|(_, r)| r.is_ok()), "{sent:?}");
    let to = |id: &DeviceId| {
        let id = id.clone();
        move |t: &TransferView| t.peer_id == id && t.direction == Direction::Out
    };
    let (pc_side, third_side) = (watch_where(&mac.core, to(&pc_id)), watch_where(&mac.core, to(&third_id)));
    let third_in = watch(&third.core);
    pc_side.until("bytes to the PC", 15 * S, |s| s.bytes > MB).await;
    third_side.until("bytes to the third", 15 * S, |s| s.bytes > MB).await;
    sleep(S).await;

    let from = Instant::now();
    to_mac.cut();
    to_pc.cut();
    sleep(5 * S).await;
    to_mac.heal();
    to_pc.heal();
    let healed = Instant::now();
    let took = pc_side.flows_after(healed, 40 * S).await;
    eprintln!("the one that dropped: bytes again after {}", secs(took));
    for (who, w) in [("sender", &third_side), ("receiver", &third_in)] {
        let (seen, longest) = (w.shown_since(from), w.longest_wait_since(from));
        eprintln!("the other one, {who}: showed {seen:?}, longest wait {longest:?}");
        assert_eq!(seen.len(), 1, "the other transfer noticed ({who}): {seen:?}");
        assert!(longest < S, "the other transfer stood still for {longest:?} ({who})");
    }
    assert!(took.is_some_and(|t| t <= SOON), "the one that dropped took {}", secs(took));
    let all_done = |s: &Snapshot| s.transfers.iter().filter(|t| t.phase == TransferPhase::Done).count() == 2;
    mac.wait_for_within(60 * S, "both to finish", all_done).await;
    for n in [&pc, &third] {
        assert!(same(&file, &n.received().join("video.mov")), "{}: the file isn't right", n.name);
    }
}

// ---- 9. a poor network -------------------------------------------------------------------------------------------

/// 1 Mbit/s, 300 ms each way, 2 % of packets lost: slow, never "reconnecting".
async fn a_poor_network_for(time: Duration) {
    let duo = Duo::start(125_000, |_| {}).await;
    duo.air.set_rate(0);
    let s = duo.send(80 * MB).await;
    duo.air.set_rate(125_000);
    duo.air.set_poor(Duration::from_millis(300), 20);
    let from = Instant::now();
    sleep(time).await;
    for (who, w) in [("receiver", &s.receiver), ("sender", &s.sender)] {
        let (seen, longest) = (w.shown_since(from), w.longest_wait_since(from));
        eprintln!("a poor network, {who}: showed {seen:?}, longest wait {longest:?}");
        assert_eq!(seen, ["moving"], "the {who}'s screen changed on a slow network");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn case_09a_forty_seconds_of_poor_network() {
    a_poor_network_for(40 * S).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "five minutes; on main CI"]
async fn case_09b_five_minutes_of_poor_network() {
    a_poor_network_for(300 * S).await;
}

// ---- 10. a person's pause stays ----------------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn case_10_a_persons_pause_survives_a_drop() {
    let mut duo = Duo::start(12_000_000, |_| {}).await;
    let s = duo.send(60 * MB).await;
    let tid = duo.mac.tid_where("arriving", |t| t.direction == Direction::In).await;
    duo.mac.core.pause(tid).await;
    s.receiver.until("the pause", 3 * S, |s| s.shown == "paused here").await;
    s.sender.until("the pause there", 3 * S, |s| s.shown == "paused there").await;
    let from = Instant::now();
    let healed = duo.away_for(5 * S).await;
    tokio::time::sleep_until((healed + 5 * S).into()).await;
    s.calm_since(from, 0, "paused by a person, away for 5 s");
    duo.mac.core.resume(tid).await;
    s.flows_again(Instant::now(), SOON, "Resume after it").await;
    duo.finished(&s, 30 * S).await;
}

// ---- 11. while the last file is checked and saved --------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn case_11_a_drop_while_the_last_file_is_saved() {
    let mut duo = Duo::start(24_000_000, |c| c.fault_finish_delay = Some(4 * S)).await;
    let s = duo.send(24 * MB).await;
    s.receiver.until("everything to arrive", 20 * S, |x| x.bytes == 24 * MB).await;
    sleep(Duration::from_millis(500)).await;
    let healed = duo.away_for(6 * S).await;
    // Saved during the cut; the sender hears so soon after it
    let done = |s: &Snapshot| s.transfers.last().is_some_and(|t| t.phase == TransferPhase::Done);
    duo.mac.wait_for_within(5 * S, "it to be saved", done).await;
    duo.pc.wait_for_within(20 * S, "the sender to hear so", done).await;
    let took = healed.elapsed();
    eprintln!("the sender knows it's done {took:?} after the network is back");
    assert!(took <= SOON, "{took:?}");
    duo.finished(&s, S).await;
    let kept = std::fs::read_dir(duo.mac.received()).unwrap().flatten().filter(|e| e.path().is_file()).count();
    assert_eq!(kept, 1, "saved once, not twice");
}

// ---- 13. the first connection afterwards goes quiet --------------------------------------------------------------------

/// What both of the owner's test rounds showed: after a return, the first
/// connection carried about 5 MB and then went quiet, and a second one worked at once.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn case_13_the_first_connection_afterwards_goes_quiet() {
    let mut duo = Duo::start(12_000_000, |_| {}).await;
    let s = duo.send(100 * MB).await;
    sleep(S).await;
    let from = Instant::now();
    duo.cut();
    sleep(20 * S).await;
    duo.air.trip_next(5 * MB, 4 * S);
    duo.heal();
    s.flows_again(Instant::now(), SOON, "away for 20 s").await;
    let started = Instant::now();
    let quiet = loop {
        if let Some(at) = duo.air.tripped() {
            break at;
        }
        assert!(started.elapsed() < 20 * S, "the first connection never carried 5 MB");
        sleep(Duration::from_millis(5)).await;
    };
    // Something already on its way may still land in the first moment
    s.flows_again(quiet + Duration::from_millis(200), Duration::from_millis(1300), "the connection went quiet").await;
    duo.finished(&s, 40 * S).await;
    s.calm_since(from, 2, "away for 20 s, then a quiet connection");
}

// ---- nothing is read again (§2.6) -------------------------------------------------------------------------------------

/// From the connection being there to the first new byte.
const AT_ONCE: Duration = Duration::from_millis(300);

/// Reading back what's there would take 6 s on the receiver and seconds on
/// the sender here, so doing it at all would show.
fn slow_to_read_back(c: &mut Config) {
    c.fault_restore_delay = Some(6 * S);
    c.fault_hash_rate = Some(60_000_000);
}

/// `duo`'s transfer goes on right where it was: what it took from the link
/// being there to the first new byte, for a cut of `away`.
async fn goes_on_at_once(duo: &Duo, s: &Sending, away: Duration) {
    let pc = duo.pc.id().await;
    duo.cut();
    sleep(away).await;
    let had = s.receiver.last().unwrap().bytes;
    duo.heal();
    let first = s.receiver.until("a new byte", 5 * S, |x| x.bytes > had).await.at;
    let up = duo.mac.core.link_stats().await.since[&pc];
    let took = first.saturating_duration_since(up);
    eprintln!("{} MB there, away for {away:?}: {took:?} from the link to the first new byte", had / MB);
    assert!(took <= AT_ONCE, "{took:?} from the link to the first new byte");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn case_14_a_drop_late_in_a_big_file_reads_nothing_again() {
    let mut duo = Duo::start(40_000_000, slow_to_read_back).await;
    let s = duo.send(220 * MB).await;
    for (at, away) in [(120, 3 * S), (170, S / 2 * 5), (200, 3 * S)] {
        s.receiver.until("that much", 30 * S, |x| x.bytes > at * MB).await;
        goes_on_at_once(&duo, &s, away).await;
    }
    duo.finished(&s, 30 * S).await;
}

/// The part that arrived, in the receiver's folder for what's under way.
fn partial_file(node: &TestNode) -> PathBuf {
    let staging = node.received().join(".ithmo-incoming");
    let tid = std::fs::read_dir(&staging).unwrap().next().unwrap().unwrap().path();
    tid.join("video.mov")
}

fn flip_a_byte(path: &Path) -> std::io::Result<()> {
    use std::io::{Read, Seek, SeekFrom, Write};
    let mut f = std::fs::OpenOptions::new().read(true).write(true).open(path)?;
    let mut b = [0u8];
    f.seek(SeekFrom::Start(1000))?;
    f.read_exact(&mut b)?;
    f.seek(SeekFrom::Start(1000))?;
    f.write_all(&[b[0] ^ 0xff])
}

/// Somebody changes what has arrived, or the file being sent, while the
/// connection is gone: still noticed, though nothing is read back otherwise.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn case_15_a_file_changed_during_the_gap_is_noticed() {
    for on_the_receiver in [true, false] {
        let mut duo = Duo::start(40_000_000, |_| {}).await;
        let s = duo.send(60 * MB).await;
        s.receiver.until("half of it", 20 * S, |x| x.bytes > 30 * MB).await;
        duo.cut();
        sleep(3 * S).await;
        let changed = if on_the_receiver { flip_a_byte(&partial_file(&duo.mac)) } else { flip_a_byte(&s.file) };
        if on_the_receiver && cfg!(windows) {
            assert!(changed.is_err(), "nobody else can write to it while it's open here");
        } else {
            changed.unwrap();
        }
        duo.heal();
        let done = |s: &Snapshot| s.transfers.last().is_some_and(|t| t.phase == TransferPhase::Done);
        duo.mac.wait_for_within(30 * S, "the file to arrive", done).await;
        duo.pc.wait_for_within(5 * S, "the sender to hear so", done).await;
        assert!(same(&s.file, &duo.mac.received().join("video.mov")), "the file isn't right");
    }
}
