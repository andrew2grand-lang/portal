//! The outage table (Mission 11 §2.9): a drop heals by itself, fast and
//! calmly. Two (or three) cores with a network between them that fails the
//! way Wi-Fi does (`common/air.rs`), on loopback: real Wi-Fi is the owner's test.
//!
//! For every case:
//! - bytes arrive again within 2 s of the two being able to reach each other (3 s
//!   after a cut of more than a minute), counted on both sides. (That isn't when
//!   the Wi-Fi is back: some routers take up to a minute until two computers on it
//!   can. Measured at the owner's without Ithmo, Mission 12 §2),
//! - the finished file is right,
//! - at most 5 % is sent twice,
//! - the screen's state changes at most twice per outage.
//!
//! The long versions (3 min away, 5 min of poor network) are `#[ignore]`d and
//! run on `main` CI: `cargo test -p portal-core --test outages -- --ignored`.
mod common;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::air::{Air, Front};
use common::{TestNode, free_tcp_port, pair_ours, start};
use portal_core::events::{Direction, Snapshot, TransferPhase, TransferView};
use portal_core::model::{DeviceId, Incoming};
use portal_core::node::PairAction;
use portal_core::transfer::shown::Shown;
use portal_core::{Config, Core};
use tokio::time::sleep;

const MB: u64 = 1024 * 1024;
const S: Duration = Duration::from_secs(1);
/// Bytes arrive again this soon after the two can reach each other.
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
        self.send_this(file, size).await
    }

    async fn send_this(&self, file: PathBuf, size: u64) -> Sending {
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

    /// The file is there and right. (Ended hard in between: more of it may have come twice.)
    async fn finished_again(&mut self, s: &Sending, within: Duration) {
        let done = |s: &Snapshot| s.transfers.last().is_some_and(|t| t.phase == TransferPhase::Done);
        self.mac.wait_for_within(within, "the file to arrive", done).await;
        self.pc.wait_for_within(5 * S, "the sender to hear so", done).await;
        assert!(same(&s.file, &self.mac.received().join("video.mov")), "the file isn't right");
    }

    /// The file is there and right, and at most 5 % of it was sent twice.
    async fn finished(&mut self, s: &Sending, within: Duration) {
        let done = |s: &Snapshot| s.transfers.last().is_some_and(|t| t.phase == TransferPhase::Done);
        self.mac.wait_for_within(within, "the file to arrive", done).await;
        self.pc.wait_for_within(5 * S, "the sender to hear so", done).await;
        assert!(same(&s.file, &self.mac.received().join("video.mov")), "the file isn't right");
        let carried = self.carried_to_mac() - s.before;
        // (what a cut swallows is what was under way: on Linux several megabytes fit between two programs)
        let under_way = if cfg!(target_os = "linux") { 8 * MB } else { MB };
        let most = s.size + s.size / 20 + under_way;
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

    /// When it stopped showing "moving" since `from`, each time.
    fn stopped_moving_since(&self, from: Instant) -> Vec<Instant> {
        let all = self.samples.lock().unwrap();
        let two = all.windows(2).filter(|two| two[1].at > from && two[0].shown == "moving");
        two.filter(|two| !["moving", "done"].contains(&&*two[1].shown)).map(|two| two[1].at).collect()
    }

    /// The longest the core took to answer since `from` (it's asked every 20 ms).
    fn longest_silence_since(&self, from: Instant) -> Duration {
        let all = self.samples.lock().unwrap();
        let at: Vec<Instant> = all.iter().map(|s| s.at).filter(|at| *at >= from).collect();
        at.windows(2).map(|w| w[1] - w[0]).max().unwrap_or_default()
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
    // (after ten seconds the orb comes to rest: Mission 12 §5, where it was a minute)
    let most = if away > 10 * S { 3 } else { 2 };
    s.calm_since(from, most, &what);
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
        // (the next one is counted from a screen that has settled)
        for w in [&s.receiver, &s.sender] {
            w.until("moving on the screen", 5 * S, |x| x.shown == "moving" || x.shown == "done").await;
        }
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
    s.calm_since(from, 3, "one direction, then the other"); // (longer than 10 s: it came to rest between, Mission 12 §5)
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

// ---- 7. ended hard, then opened again ------------------------------------------------------------------------------

/// Ithmo in a process of its own, which can be ended the way Task Manager
/// and a crash end it.
struct App {
    child: std::process::Child,
    log: PathBuf,
}

impl Drop for App {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        if std::thread::panicking() {
            eprintln!("---- {}\n{}", self.log.display(), std::fs::read_to_string(&self.log).unwrap_or_default());
        }
    }
}

impl App {
    /// Opens it on the data of a core that was stopped, `front` before it.
    fn open(was: &TestNode, front: &Front, run: usize, send: Option<&Path>) -> App {
        let log = was.dir.path().join(format!("run-{run}.log"));
        let mut c = std::process::Command::new(common::peer::peer_binary());
        c.args(["--loopback", "--no-mdns", "--no-broadcast", "--name", &was.name]);
        c.args(["--port", &was.port.to_string(), "--told-port", &front.port().to_string()]);
        c.arg("--data").arg(was.dir.path()).arg("--receive").arg(was.dir.path().join("Received"));
        if let Some(file) = send {
            c.arg("--send").arg(file);
        }
        App::start(c, log)
    }

    fn start(mut c: std::process::Command, log: PathBuf) -> App {
        c.stdout(std::fs::File::create(&log).unwrap()).stderr(std::process::Stdio::null());
        App { child: c.spawn().expect("the peer program starts"), log }
    }

    /// Waits until it has said `what`, and gives the rest of that line.
    async fn says(&self, what: &str) -> String {
        let started = Instant::now();
        loop {
            let log = std::fs::read_to_string(&self.log).unwrap_or_default();
            if let Some((rest, _)) = log.split_once(what).and_then(|(_, rest)| rest.split_once('\n')) {
                return rest.to_owned();
            }
            assert!(started.elapsed() < 20 * S, "it never says {what:?}");
            sleep(Duration::from_millis(5)).await;
        }
    }

    /// When it was open: it listens, and has said so.
    async fn is_open(&self) -> Instant {
        self.says(" on port ").await;
        Instant::now()
    }

    fn kill(mut self) {
        self.child.kill().unwrap();
        self.child.wait().unwrap();
    }
}

/// Ends one side hard when `percent` is there, and opens it again after 2 s:
/// it carries on by itself. The receiver saves its place once a second, so a
/// hard end can cost it that second (and what was just being saved).
async fn ended_hard_at(percent: u64, the_sender: bool) {
    const RATE: u64 = 8_000_000;
    let duo = Duo::start(RATE, |_| {}).await;
    let size = 160 * MB;
    let file = duo.pc.dir.path().join("out/video.mov");
    write_file(&file, size, 3);
    let before = duo.carried_to_mac();
    let Duo { air: _air, mut mac, mut pc, to_mac, to_pc } = duo;
    let mac_id = mac.id().await;
    // One side stays in this process, the other is one of its own
    let gone = if the_sender { &mut pc } else { &mut mac };
    gone.core.shutdown().await;
    let (gone, stays) = if the_sender { (&pc, &mut mac) } else { (&mac, &mut pc) };
    let front = if the_sender { &to_pc } else { &to_mac };
    let received = if the_sender { stays.received() } else { gone.received() };
    let app = App::open(gone, front, 1, the_sender.then_some(file.as_path()));
    app.is_open().await;
    if !the_sender {
        stays.wait_for("it to connect", common::paired_online).await;
        stays.core.send(&mac_id, vec![file.clone()]).await.unwrap();
    }
    let w = watch(&stays.core);
    w.until("that much", 30 * S, |s| s.bytes >= size * percent / 100).await;
    app.kill();
    let from = Instant::now();
    sleep(2 * S).await;
    let app = App::open(gone, front, 2, None);
    let open = app.is_open().await;
    let what = format!("{} ended at {percent} %", if the_sender { "the sender" } else { "the receiver" });
    // (counted on the way: what the receiver lost comes first, and isn't new)
    let on_the_way = || to_mac.carried().0 + to_pc.carried().1;
    let at_first = on_the_way();
    // (at 99 % there may be less than that left, or nothing: then it's when all of it is there. The check of
    // the whole file that follows takes a test build seconds, and is none of this)
    let all_there = || w.last().is_some_and(|s| s.shown == "done" || s.bytes >= size && s.shown == "moving");
    while on_the_way() < at_first + MB / 4 && !all_there() {
        assert!(open.elapsed() < 30 * S, "{what}: nothing comes any more");
        sleep(Duration::from_millis(5)).await;
    }
    let took = open.elapsed();
    eprintln!(
        "{what}: bytes again {} after it was open again ({} to open)",
        secs(Some(took)),
        secs(Some(open - from - 2 * S))
    );
    assert!(took <= SOON, "{what}: it took {took:?}");
    w.until("the end", 30 * S, |s| s.shown == "done").await;
    // (the other side has its last word on disk a moment later)
    let there = received.join("video.mov");
    let started = Instant::now();
    while !same(&file, &there) {
        assert!(started.elapsed() < 5 * S, "{what}: the file isn't right");
        sleep(Duration::from_millis(50)).await;
    }
    let carried = on_the_way() - before;
    let seen = w.shown_since(from);
    eprintln!("{what}: carried {:.1} MB for {:.1} MB; showed {seen:?}", carried as f64 / 1e6, size as f64 / 1e6);
    let twice = if the_sender { size / 20 } else { RATE * 3 / 2 };
    assert!(carried <= size + twice + MB, "{what}: too much was sent twice");
    assert!(seen.len() <= 3, "{what}: the screen changed {} times: {seen:?}", seen.len() - 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn case_07a_the_sender_ended_at_10_percent() {
    ended_hard_at(10, true).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn case_07b_the_sender_ended_at_50_percent() {
    ended_hard_at(50, true).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn case_07c_the_sender_ended_at_99_percent() {
    ended_hard_at(99, true).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn case_07d_the_receiver_ended_at_10_percent() {
    ended_hard_at(10, false).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn case_07e_the_receiver_ended_at_50_percent() {
    ended_hard_at(50, false).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn case_07f_the_receiver_ended_at_99_percent() {
    ended_hard_at(99, false).await;
}

// ---- 8. one side sleeps ------------------------------------------------------------------------------------------

/// `who` sleeps for ten minutes: nothing reaches it, and its clock jumps.
/// `told`: the system says so before and after. Else the lid was shut on it:
/// the other side hears nothing, and only the clock tells the one that slept.
async fn one_side_sleeps(who: &'static str, told: bool) {
    let clock: Arc<AtomicU64> = Default::default();
    let its = clock.clone();
    let mut duo = Duo::start(12_000_000, move |c| {
        if c.device_name.as_deref() == Some(who) {
            c.fault_slept = Some(its.clone());
        }
    })
    .await;
    let s = duo.send(72 * MB).await;
    sleep(S).await;
    let from = Instant::now();
    let (sleeper, other) = if who == "Desk PC" { (&duo.pc.core, &s.receiver) } else { (&duo.mac.core, &s.sender) };
    let tries = sleeper.link_stats().await.sent.tries;
    if told {
        sleeper.will_sleep().await;
        assert!(from.elapsed() < S, "the computer waits for this before it sleeps: {:?}", from.elapsed());
        other.until("asleep", 2 * S, |x| x.shown == "asleep").await;
        // The network is still there for a moment, and the other one tries
        // again: it isn't let in, only to go silent, and it doesn't hammer
        let front = if who == "Desk PC" { &duo.to_pc } else { &duo.to_mac };
        let made = front.made();
        sleep(3 * S).await;
        assert_eq!(other.last().unwrap().shown, "asleep", "it stays asleep there");
        let made = front.made() - made;
        assert!(made <= 5, "{made} connections in 3 s to a computer that said it's asleep");
        assert_eq!(sleeper.link_stats().await.sent.tries, tries, "nothing is tried until it wakes");
    }
    duo.cut();
    sleep(6 * S).await;
    clock.store(600_000, Ordering::Relaxed);
    duo.heal();
    if told {
        sleeper.woke().await;
    }
    let healed = Instant::now();
    let what = format!("{who} slept{}", if told { "" } else { " without a word" });
    s.flows_again(healed, SOON, &what).await;
    duo.finished(&s, 30 * S).await;
    s.calm_since(from, 2, &what);
    let sleeper = if who == "Desk PC" { &mut duo.pc } else { &mut duo.mac };
    let woke = sleeper.drain_logs().into_iter().filter(|l| l.contains("Woke from sleep")).count();
    assert_eq!(woke, 1, "the system and the clock both told of it: one wake");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn case_08a_the_sender_sleeps() {
    one_side_sleeps("Desk PC", true).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn case_08b_the_receiver_sleeps() {
    one_side_sleeps("MacBook Pro", true).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn case_08c_the_sender_sleeps_without_a_word() {
    one_side_sleeps("Desk PC", false).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn case_08d_the_receiver_sleeps_without_a_word() {
    one_side_sleeps("MacBook Pro", false).await;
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
        // (GitHub's Windows now and then holds up everything here for a second, in beta.5 as well: 3 rounds of 18.
        // Where the line itself was silent for three seconds, "Reconnecting" is what's true)
        let silent: Vec<_> = w.stopped_moving_since(from).into_iter().map(|at| duo.air.silent_before(at)).collect();
        let true_then = silent.iter().all(|s| s.is_some_and(|s| s >= 3 * S));
        eprintln!("a poor network, {who}: the line was silent before each change for {silent:?}");
        for at in w.stopped_moving_since(from) {
            eprintln!("{who}: changed {:.2} s in", (at - from).as_secs_f32());
            duo.air.just_before(at).iter().for_each(|l| eprintln!("   {l}"));
        }
        assert!(
            seen == ["moving"] || (true_then && silent.len() <= 2),
            "the {who}'s screen changed on a slow network: {seen:?}"
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn case_09a_forty_seconds_of_poor_network() {
    a_poor_network_for(40 * S).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "looking"]
async fn case_09x_ninety_five_seconds() {
    a_poor_network_for(95 * S).await;
    panic!("to see what it says");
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

// ---- 12. an older version on one side ----------------------------------------------------------------------------------

/// The Mac runs this version, the PC `examples/peer` as the tag of an older one has it: `v0.6.0-beta.4`,
/// or with `ITHMO_BEFORE=beta.5` that one (`check.yml` builds both: the job "long outages").
/// It never listens after they've paired: every connection is one it makes,
/// through the network that fails.
struct WithTheOldOne {
    /// (first, so that its log can still be read when a case fails)
    app: Option<App>,
    mac: TestNode,
    to_mac: Front,
    _air: Air,
    pc: tempfile::TempDir,
    port: u16,
    pc_id: DeviceId,
    run: usize,
}

fn the_old_one() -> PathBuf {
    let path = std::env::var_os("ITHMO_OLD_PEER");
    path.expect("ITHMO_OLD_PEER: examples/peer built from the older version's tag").into()
}

impl WithTheOldOne {
    async fn start() -> WithTheOldOne {
        let air = Air::new();
        air.set_rate(12_000_000);
        let (mac_port, port) = (free_tcp_port(), free_tcp_port());
        let to_mac = air.front(local(mac_port)).await;
        let (gate, told) = (air.no_answer(), to_mac.port());
        let mac = start("New Mac", |c: &mut Config| {
            c.port = mac_port;
            c.fault_told_port = Some(told);
            c.fault_no_answer = Some(gate);
        })
        .await;
        let mut duo = WithTheOldOne {
            to_mac,
            _air: air,
            pc: tempfile::tempdir().unwrap(),
            port,
            pc_id: mac.id().await,
            app: None,
            run: 0,
            mac,
        };
        // They pair: the PC shows its code (`--auto`), it's typed on the Mac
        duo.open(&["--auto"]).await;
        let mac = &mut duo.mac;
        mac.core.connect(&local(port).to_string()).await.unwrap();
        let id = mac.wait_for("the PC", |s| !s.peers.is_empty()).await.peers[0].id.clone();
        mac.core.pair(&id).await.unwrap();
        let code = duo.app.as_ref().unwrap().says("PAIR CODE ").await;
        mac.core.pairing(PairAction::Code(code[..6].to_owned())).await.unwrap();
        mac.wait_for("paired", common::paired_online).await;
        duo.pc_id = id;
        // (the PC is told last, and has to have saved it before it's ended)
        duo.app.as_ref().unwrap().says("Paired with ").await;
        duo.end().await;
        duo
    }

    async fn open(&mut self, args: &[&str]) {
        self.run += 1;
        let log = self.pc.path().join(format!("run-{}.log", self.run));
        let mut c = std::process::Command::new(the_old_one());
        c.args(["--loopback", "--no-mdns", "--no-broadcast", "--name", "Old PC", "--port", &self.port.to_string()]);
        c.arg("--data").arg(self.pc.path()).arg("--receive").arg(self.pc.path().join("Received")).args(args);
        let app = App::start(c, log);
        app.is_open().await;
        self.app = Some(app);
    }

    /// Opens it so that nobody can reach it: it makes every connection itself.
    async fn open_deaf(&mut self, args: &[&str]) {
        self.open(&[&["--listen-after", "100000"], args].concat()).await;
        self.mac.wait_for_within(20 * S, "the old one to connect", common::paired_online).await;
    }

    async fn end(&mut self) {
        self.app.take().unwrap().kill();
        self.mac.wait_for_within(20 * S, "it to be gone", |s| !common::paired_online(s)).await;
    }

    fn file(&self, node: &Path, seed: u64) -> PathBuf {
        let file = node.join("out/video.mov");
        write_file(&file, 72 * MB, seed);
        file
    }
}

/// How long it may take until the old one has made a connection again: it
/// tries every five seconds, as it always has.
const IN_THE_OLD_WAY: Duration = Duration::from_secs(12);

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "needs the peer program of an older version; on main CI"]
async fn case_12a_the_old_one_sends() {
    let mut duo = WithTheOldOne::start().await;
    let file = duo.file(duo.pc.path(), 21);
    let w = watch(&duo.mac.core);
    duo.open_deaf(&["--send", file.to_str().unwrap()]).await;
    let offered = |s: &Snapshot| s.transfers.iter().any(|t| t.phase == TransferPhase::Offered);
    duo.mac.wait_for("the offer", offered).await;
    duo.mac.accept(false).await;
    w.until("half of it", 30 * S, |s| s.bytes > 36 * MB).await;
    duo.to_mac.cut();
    sleep(6 * S).await;
    duo.to_mac.heal();
    let took = w.flows_after(Instant::now(), 40 * S).await;
    eprintln!("bytes again {} after the network is back", secs(took));
    assert!(took.is_some_and(|t| t <= IN_THE_OLD_WAY), "{}", secs(took));
    w.until("the end", 40 * S, |s| s.shown == "done").await;
    assert!(same(&file, &duo.mac.received().join("video.mov")), "the file isn't right");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "needs the peer program of an older version; on main CI"]
async fn case_12b_the_new_one_sends_and_is_closed_in_the_middle() {
    let mut duo = WithTheOldOne::start().await;
    let file = duo.file(duo.mac.dir.path(), 22);
    duo.open_deaf(&["--auto"]).await;
    let w = watch(&duo.mac.core);
    duo.mac.core.send(&duo.pc_id, vec![file.clone()]).await.unwrap();
    w.until("a third of it", 30 * S, |s| s.bytes > 24 * MB).await;
    duo.to_mac.cut();
    sleep(6 * S).await;
    duo.to_mac.heal();
    let took = w.flows_after(Instant::now(), 40 * S).await;
    eprintln!("bytes again {} after the network is back", secs(took));
    assert!(took.is_some_and(|t| t <= IN_THE_OLD_WAY), "{}", secs(took));
    w.until("the end", 40 * S, |s| s.shown == "done").await;
    let there = duo.pc.path().join("Received/video.mov");
    let started = Instant::now();
    while !same(&file, &there) {
        assert!(started.elapsed() < 5 * S, "the file isn't right");
        sleep(Duration::from_millis(50)).await;
    }
}

/// This version is closed in the middle and opened again: it goes on by itself.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "needs the peer program of an older version; on main CI"]
async fn case_12c_the_new_one_is_closed_and_opened_again() {
    let mut duo = WithTheOldOne::start().await;
    let file = duo.file(duo.mac.dir.path(), 23);
    duo.open_deaf(&["--auto"]).await;
    duo.mac.core.send(&duo.pc_id, vec![file.clone()]).await.unwrap();
    let w = watch(&duo.mac.core);
    w.until("half of it", 30 * S, |s| s.bytes > 36 * MB).await;
    let (port, told) = (duo.mac.port, duo.to_mac.port());
    duo.mac.core.shutdown().await;
    sleep(3 * S).await;
    let WithTheOldOne { mac, pc, app: _app, to_mac: _front, _air, .. } = duo;
    let mut mac = common::start_in("New Mac", mac.dir, |c: &mut Config| {
        c.port = port;
        c.fault_told_port = Some(told);
    })
    .await;
    let opened = Instant::now();
    let done = |s: &Snapshot| s.transfers.last().is_some_and(|t| t.phase == TransferPhase::Done);
    mac.wait_for_within(40 * S, "it to finish by itself", done).await;
    eprintln!("finished {} after it was open again", secs(Some(opened.elapsed())));
    assert!(same(&file, &pc.path().join("Received/video.mov")), "the file isn't right");
}

/// The older one is ended in the middle and opened again. beta.4 waits for its person, as it always
/// has: this version says so, and Cancel ends it on both. beta.5 goes on by itself.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "needs the peer program of an older version; on main CI"]
async fn case_12d_the_old_one_is_ended_and_opened_again() {
    let mut duo = WithTheOldOne::start().await;
    let file = duo.file(duo.mac.dir.path(), 24);
    duo.open_deaf(&["--auto"]).await;
    duo.mac.core.send(&duo.pc_id, vec![file.clone()]).await.unwrap();
    let w = watch(&duo.mac.core);
    w.until("half of it", 30 * S, |s| s.bytes > 36 * MB).await;
    duo.end().await;
    duo.open_deaf(&["--auto"]).await;
    if common::before() != "beta.4" {
        w.until("the end", 40 * S, |s| s.shown == "done").await;
        assert!(same(&file, &duo.pc.path().join("Received/video.mov")), "the file isn't right");
        return;
    }
    duo.mac
        .wait_for("it to say who it waits for", |s| {
            s.transfers.iter().any(|t| t.phase == TransferPhase::Paused && t.shown == Some(Shown::Waiting))
        })
        .await;
    duo.mac.cancel().await;
    duo.mac.wait_for("nothing under way", |s| s.transfers.iter().all(|t| t.phase != TransferPhase::Paused)).await;
    common::assert_nothing_partial(&duo.pc.path().join("Received")).await;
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
    let soon = common::within(Duration::from_millis(1300));
    s.flows_again(quiet + Duration::from_millis(200), soon, "the connection went quiet").await;
    duo.finished(&s, 40 * S).await;
    s.calm_since(from, 3, "away for 20 s, then a quiet connection"); // (it came to rest between, Mission 12 §5)
}

// ---- 16. an offer nobody has answered yet ------------------------------------------------------------------------------

/// The PC's files are asked about on the Mac, and one is about to be sent.
async fn asks_first() -> (Duo, PathBuf) {
    let mut duo = Duo::start(24_000_000, |_| {}).await;
    let pc = duo.pc.id().await;
    duo.mac.core.set_incoming(&pc, Incoming::Ask).await;
    let asks = |s: &Snapshot| s.peers.iter().any(|p| p.id == pc && p.incoming == Incoming::Ask);
    duo.mac.wait_for("asks", asks).await;
    let file = duo.pc.dir.path().join("out/video.mov");
    write_file(&file, 12 * MB, 5);
    (duo, file)
}

fn asked(s: &Snapshot) -> bool {
    s.transfers.iter().any(|t| t.direction == Direction::In && t.phase == TransferPhase::Offered)
}

impl Duo {
    async fn offer(&mut self, file: &Path) {
        let mac = self.mac.id().await;
        self.pc.core.send(&mac, vec![file.to_owned()]).await.unwrap();
        self.mac.wait_for("the question", asked).await;
    }

    async fn arrives(&mut self, file: &Path, within: Duration) {
        let done = |s: &Snapshot| s.transfers.last().is_some_and(|t| t.phase == TransferPhase::Done);
        self.mac.wait_for_within(within, "the file to arrive", done).await;
        self.pc.wait_for_within(5 * S, "the sender to hear so", done).await;
        assert!(same(file, &self.mac.received().join("video.mov")), "the file isn't right");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn case_16a_an_offer_made_while_nothing_gets_through_arrives_once() {
    let (mut duo, file) = asks_first().await;
    let mac = duo.mac.id().await;
    duo.cut(); // nobody has noticed yet
    duo.pc.core.send(&mac, vec![file.clone()]).await.unwrap();
    sleep(6 * S).await;
    duo.heal();
    let healed = Instant::now();
    duo.mac.wait_for_within(SOON, "the question", asked).await;
    eprintln!("asked {} after the network is back", secs(Some(healed.elapsed())));
    sleep(3 * S).await;
    assert_eq!(duo.mac.core.snapshot().await.unwrap().transfers.len(), 1, "asked once");
    duo.mac.accept(false).await;
    duo.arrives(&file, 10 * S).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn case_16b_a_no_said_without_a_connection_arrives() {
    let (mut duo, file) = asks_first().await;
    duo.offer(&file).await;
    duo.cut();
    sleep(S).await;
    duo.mac.decline().await;
    sleep(4 * S).await;
    duo.heal();
    let healed = Instant::now();
    let said_no = |s: &Snapshot| s.transfers.last().is_some_and(|t| t.phase == TransferPhase::Declined);
    duo.pc.wait_for_within(SOON + S, "the no", said_no).await;
    eprintln!("the sender knows {} after the network is back", secs(Some(healed.elapsed())));
    sleep(3 * S).await;
    assert!(duo.mac.core.snapshot().await.unwrap().transfers.is_empty(), "a no isn't asked about again");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn case_16c_an_offer_withdrawn_without_a_connection_goes() {
    let (mut duo, file) = asks_first().await;
    duo.offer(&file).await;
    duo.cut();
    sleep(S).await;
    duo.pc.cancel().await;
    sleep(4 * S).await;
    duo.heal();
    let healed = Instant::now();
    duo.mac.wait_for_within(5 * S, "the question to go", |s| s.transfers.is_empty()).await;
    eprintln!("the question goes {} after the network is back", secs(Some(healed.elapsed())));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn case_16d_a_yes_said_without_a_connection_starts_it() {
    let (mut duo, file) = asks_first().await;
    duo.offer(&file).await;
    duo.cut();
    sleep(S).await;
    duo.mac.accept(false).await;
    sleep(4 * S).await;
    duo.heal();
    let healed = Instant::now();
    duo.arrives(&file, SOON + 2 * S).await;
    eprintln!("12 MB are there {} after the network is back", secs(Some(healed.elapsed())));
}

// ---- nothing is read again (§2.6) -------------------------------------------------------------------------------------

/// From the connection being there to the first new byte.
const AT_ONCE: Duration = Duration::from_millis(300);
/// On a machine that's busy with eight of these cases it can take longer once,
/// but never as long as reading anything back would (3 s and more here).
const BUSY: Duration = Duration::from_millis(1500);

/// Reading back what's there would take 6 s on the receiver and seconds on
/// the sender here, so doing it at all would show.
fn slow_to_read_back(c: &mut Config) {
    c.fault_restore_delay = Some(6 * S);
    c.fault_hash_rate = Some(60_000_000);
}

/// `duo`'s transfer goes on right where it was: what it took from the link
/// being there to the first new byte, for a cut of `away`.
async fn goes_on_at_once(duo: &Duo, s: &Sending, away: Duration) -> Duration {
    let pc = duo.pc.id().await;
    duo.cut();
    sleep(away).await;
    let had = s.receiver.last().unwrap().bytes;
    duo.heal();
    let first = s.receiver.until("a new byte", 5 * S, |x| x.bytes > had).await.at;
    let up = duo.mac.core.link_stats().await.since[&pc];
    let took = first.saturating_duration_since(up);
    eprintln!("{} MB there, away for {away:?}: {took:?} from the link to the first new byte", had / MB);
    assert!(took <= BUSY, "{took:?} from the link to the first new byte");
    took
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn case_14_a_drop_late_in_a_big_file_reads_nothing_again() {
    let mut duo = Duo::start(40_000_000, slow_to_read_back).await;
    let s = duo.send(220 * MB).await;
    let mut took = Vec::new();
    for (at, away) in [(120, 3 * S), (170, S / 2 * 5), (200, 3 * S)] {
        s.receiver.until("that much", 30 * S, |x| x.bytes > at * MB).await;
        took.push(goes_on_at_once(&duo, &s, away).await);
    }
    took.sort();
    assert!(took[1] <= AT_ONCE, "two of three at once: {took:?}");
    duo.finished(&s, 30 * S).await;
}

/// As big as people's biggest: at 90 % of 10 GB it goes on at once, and the file is right.
/// (Mostly empty, so it takes no room at the sender; the receiver writes all of it. At 50 MB/s: three to four times
/// as fast, a drive like GitHub's on Windows still has the last seconds to write when the connection is back, and
/// the first new byte waits for that, 2 to 5 s. That's no reading again, and it was so before Mission 12, too.)
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "writes 10 GB; on main CI, alone"]
async fn case_14b_at_90_percent_of_ten_gigabytes() {
    let gb = std::env::var("ITHMO_BIG_GB").ok().and_then(|n| n.parse().ok()).unwrap_or(10);
    let size = gb * 1024 * MB;
    let mut duo = Duo::start(50_000_000, |_| {}).await;
    let file = duo.pc.dir.path().join("out/video.mov");
    sparse_file(&file, size);
    let s = duo.send_this(file, size).await;
    s.receiver.until("90 % of it", 600 * S, |x| x.bytes >= size / 10 * 9).await;
    let took = goes_on_at_once(&duo, &s, 3 * S).await;
    assert!(took <= AT_ONCE, "it ran alone: {took:?}");
    duo.finished(&s, 300 * S).await;
}

/// A big file coming in keeps the drive busy, and everything saved then takes
/// a second. Nothing waits for that: not the core, not the transfer.
fn busy_drive(c: &mut Config) {
    c.fault_slow_saves = Some(S);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn case_14c_on_a_drive_thats_busy() {
    let mut duo = Duo::start(40_000_000, busy_drive).await;
    let s = duo.send(200 * MB).await;
    let from = Instant::now();
    for at in [60, 130] {
        s.receiver.until("that much", 30 * S, |x| x.bytes > at * MB).await;
        let took = goes_on_at_once(&duo, &s, 3 * S).await;
        assert!(took < S * 9 / 10, "it waited for a save, which takes a second: {took:?}");
    }
    duo.finished(&s, 30 * S).await;
    for (who, w) in [("receiver", &s.receiver), ("sender", &s.sender)] {
        let longest = w.longest_silence_since(from);
        eprintln!("the {who}'s core took {longest:?} at most to answer");
        assert!(longest < Duration::from_millis(300), "the {who}'s core stood still for {longest:?}");
    }
}

/// A file of this size with something in it at the start, in the middle, at 90 % and at the end.
fn sparse_file(path: &Path, size: u64) {
    use std::io::{Seek, SeekFrom, Write};
    write_file(path, MB, 5);
    let some = std::fs::read(path).unwrap();
    #[cfg(windows)]
    assert!(std::process::Command::new("fsutil").args(["sparse", "setflag"]).arg(path).status().unwrap().success());
    let mut f = std::fs::OpenOptions::new().write(true).open(path).unwrap();
    f.set_len(size).unwrap();
    for at in [size / 2, size / 10 * 9, size - MB] {
        f.seek(SeekFrom::Start(at)).unwrap();
        f.write_all(&some).unwrap();
    }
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

/// Both computers find each other again at the same moment, so there are two
/// new connections beside the old one, and one computer is busy just then:
/// what the other says about them waits, and is read together. One is kept,
/// always. (As it was, each side could close the one the other had just
/// chosen: in 18 rounds more than 30 times "The connection to … closed".)
#[tokio::test(flavor = "multi_thread")]
async fn case_17_both_come_back_at_once_while_one_is_busy() {
    let duos = tokio::join!(back_at_once(0, false), back_at_once(1, false), back_at_once(2, true));
    let lost = [duos.0, duos.1, duos.2].concat();
    assert!(lost.is_empty(), "every connection was closed: {lost:#?}");
}

/// Six rounds of it. With `sending`, a file is under way and arrives in the end.
async fn back_at_once(n: u64, sending: bool) -> Vec<String> {
    let mut duo = Duo::start(if sending { 12_000_000 } else { 0 }, |_| {}).await;
    let s = if sending { Some(duo.send(60 * MB).await) } else { None };
    let (to_mac, to_pc) = (duo.to_mac.addr.to_string(), duo.to_pc.addr.to_string());
    let mut lost = Vec::new();
    for round in 0..6u64 {
        duo.away_for(Duration::from_millis(1700)).await;
        duo.mac.drain_logs();
        duo.pc.drain_logs();
        let (mac, pc) = (duo.mac.core.clone(), duo.pc.core.clone());
        let busy = if (round + n).is_multiple_of(2) { mac.clone() } else { pc.clone() };
        // (whether a try gets through doesn't matter: one of the two does)
        let _ = tokio::join!(mac.connect(&to_pc), pc.connect(&to_mac), async {
            sleep(Duration::from_millis(1)).await;
            busy.fault_busy(Duration::from_millis(200)).await;
        });
        sleep(Duration::from_millis(800)).await;
        for node in [&mut duo.mac, &mut duo.pc] {
            let name = node.name.clone();
            let closed = node.drain_logs().into_iter().filter(|l| l.contains("The connection to"));
            lost.extend(closed.map(|l| format!("{n}.{round} {name}: {l}")));
            // (a second one is the spare, while something is under way)
            let settled = Instant::now();
            loop {
                let links = node.core.link_stats().await.links.values().sum::<usize>();
                if links == 1 || (sending && links == 2) {
                    break;
                }
                assert!(settled.elapsed() < 3 * S, "{n}.{round} {name}: {links} connections");
                sleep(Duration::from_millis(50)).await;
            }
        }
    }
    if let Some(s) = s {
        duo.finished(&s, 40 * S).await;
    }
    lost
}

// ---- 18. the other one is gone for good (Mission 12 §5) -----------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
enum Gone {
    /// Ended in Task Manager, or a crash: no goodbye.
    ByForce,
    Quit,
    Asleep,
    NoNetwork,
}

/// The computer that receives is gone. What the one that sends shows after 1, 11 and 60 seconds; and once
/// the other one is back it goes on, by itself, and with "Try again now". (As it was: an orb that turned for
/// a minute and a half, for an app that somebody had closed.)
async fn the_other_one_is(gone: Gone) {
    let mut duo = Duo::start(12_000_000, |c| {
        c.fault_no_goodbye = gone == Gone::ByForce && c.device_name.as_deref() == Some("MacBook Pro");
    })
    .await;
    let s = duo.send(120 * MB).await;
    let mac_id = duo.mac.id().await;
    let (at_1, at_11) = match gone {
        Gone::ByForce | Gone::NoNetwork => ("moving", "looking"),
        Gone::Quit => ("closed", "closed"),
        Gone::Asleep => ("asleep", "asleep"),
    };
    for (round, away) in [13 * S, 60 * S].into_iter().enumerate() {
        sleep(S).await;
        let from = Instant::now();
        match gone {
            Gone::ByForce | Gone::Quit => duo.mac.core.shutdown().await,
            Gone::Asleep => duo.mac.core.will_sleep().await,
            Gone::NoNetwork => {}
        }
        if matches!(gone, Gone::NoNetwork | Gone::Asleep) {
            duo.cut();
        }
        let shows = |at: Duration| {
            let s = &s;
            async move {
                tokio::time::sleep_until((from + at).into()).await;
                s.sender.last().unwrap().shown
            }
        };
        assert_eq!(shows(S).await, at_1, "{gone:?}, after a second");
        if round == 0 && at_1 == "moving" {
            // Pressed the moment "Reconnecting" is there: the old connection isn't given up yet, and it tries all the same
            s.sender.until("reconnecting", 3 * S, |x| x.shown == "reconnecting").await;
            duo.pc.core.try_now(&mac_id).await;
            let pressed = Instant::now();
            while !duo.pc.core.snapshot().await.unwrap().transfers[0].trying {
                assert!(pressed.elapsed() < Duration::from_millis(500), "{gone:?}: nothing happens");
                sleep(Duration::from_millis(20)).await;
            }
        }
        assert_eq!(shows(11 * S).await, at_11, "{gone:?}, after eleven");
        assert_eq!(shows(away).await, at_11, "{gone:?}, after {away:?}");
        if round == 1 {
            // Pressed while it's still gone: it shows that it tries
            duo.pc.core.try_now(&mac_id).await;
            s.sender.until("that it tries", Duration::from_millis(300), |x| x.shown == "reconnecting").await;
            assert!(duo.pc.core.snapshot().await.unwrap().transfers[0].trying);
        }
        match gone {
            Gone::ByForce | Gone::Quit => {
                let (mac, told, gate) = (duo.mac, duo.to_mac.port(), duo.air.no_answer());
                let listens = mac.port;
                let opened = common::start_in("MacBook Pro", mac.dir, move |c: &mut Config| {
                    (c.port, c.fault_told_port, c.fault_no_answer) = (listens, Some(told), Some(gate));
                    c.fault_no_goodbye = gone == Gone::ByForce;
                });
                duo = Duo { mac: opened.await, ..duo };
            }
            Gone::Asleep => {
                duo.heal();
                duo.mac.core.woke().await;
            }
            Gone::NoNetwork => duo.heal(),
        }
        let back = Instant::now();
        if round == 1 {
            sleep(Duration::from_millis(1050)).await; // (pressed twice within a second is one press)
            duo.pc.core.try_now(&mac_id).await;
        }
        let took = s.sender.flows_after(back, 40 * S).await;
        eprintln!("{gone:?}, away for {away:?}: confirmed again after {}", secs(took));
        assert!(took.is_some_and(|t| t <= 3 * S), "{gone:?}: {}", secs(took));
        s.sender.until("moving on the screen", 5 * S, |x| x.shown == "moving").await;
    }
    duo.finished_again(&s, 40 * S).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn case_18a_the_other_one_was_ended_by_force() {
    the_other_one_is(Gone::ByForce).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn case_18b_the_other_one_was_quit() {
    the_other_one_is(Gone::Quit).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn case_18c_the_other_one_is_asleep() {
    the_other_one_is(Gone::Asleep).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn case_18d_the_other_one_has_no_network() {
    the_other_one_is(Gone::NoNetwork).await;
}

// ---- 19. Pause and Resume while nobody answers (Mission 12 §4) -------------------------------------------------------------

/// "A little flicker of it continuing before going back to reconnecting."
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn case_19_pause_and_resume_while_the_network_is_gone() {
    let mut duo = Duo::start(12_000_000, |_| {}).await;
    let s = duo.send(72 * MB).await;
    sleep(S).await;
    let tid = duo.pc.tid_where("sending", |t| t.direction == Direction::Out).await;
    duo.cut();
    for w in [&s.sender, &s.receiver] {
        w.until("that it's lost", 5 * S, |x| x.shown == "reconnecting").await;
    }
    let from = Instant::now();
    for apart in [200, 500, 1000, 2000, 3000].map(Duration::from_millis) {
        duo.pc.core.pause(tid).await;
        s.sender.until("the pause", S, |x| x.shown == "paused here").await;
        sleep(apart).await;
        duo.pc.core.resume(tid).await;
        s.sender.until("that it goes on", S, |x| x.shown != "paused here").await;
        sleep(apart).await;
    }
    for (who, w) in [("sender", &s.sender), ("receiver", &s.receiver)] {
        let seen = w.shown_since(from);
        eprintln!("Pause and Resume without a network, {who}: {seen:?}");
        assert!(!seen.iter().any(|x| x == "moving"), "the {who} showed that it goes on: {seen:?}");
    }
    duo.heal();
    s.flows_again(Instant::now(), 3 * S, "after five pauses without a network").await;
    duo.finished(&s, 30 * S).await;
}
