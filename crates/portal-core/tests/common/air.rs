//! A network between computers on one machine that fails the way Wi-Fi does
//! (Mission 11 §2.9). Every computer gets a `Front`: the address the others
//! know it by, with the `Air` between it and them.
//!
//! What makes it honest, and harder than a plain relay:
//! - **Down means no answer.** A connection tried while the network is away
//!   gets nothing at all (the core asks `Air::no_answer` before it dials), it
//!   isn't accepted and then left hanging, and it never succeeds later.
//! - **An old connection doesn't spring back.** TCP waits longer after every
//!   try that got lost, so after a cut of N seconds an old connection stays
//!   dead for up to N seconds more. Here it always stays dead that long.
//! - **One direction can die alone**, an address can stop existing (a new
//!   DHCP lease), and a connection can be told to go quiet after so many
//!   bytes (what both of the owner's test rounds showed right after a return).
//! - Nobody is told about a close that happens while the network is away.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use portal_core::node::NoAnswer;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, watch};

/// An old connection stays dead after a cut for as long as the cut lasted, at most this.
const MOST_BACKOFF: Duration = Duration::from_secs(60);

/// Which way something travels: towards the computer a front stands for, or away from it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Line {
    /// Dead since.
    cut: Option<Instant>,
    /// The last cut: (began, ended).
    last: Option<(Instant, Instant)>,
    /// Connections made before this are dead for good (one end's address is gone).
    over: Option<Instant>,
}

/// One connection that goes quiet after carrying so many bytes.
#[derive(Clone, Copy, Debug)]
struct Trip {
    after: u64,
    quiet: Duration,
}

struct FrontState {
    /// To the computer behind it, and from it.
    lines: [watch::Sender<Line>; 2],
    /// Bytes that arrived at the far end, by direction (all connections).
    carried: [AtomicU64; 2],
    /// Connections made to it.
    made: AtomicU64,
    /// When something arrived at the far end, by direction, on a poor network (`silent_before`).
    arrived: [Mutex<Vec<Instant>>; 2],
    pub sizes: [Mutex<Vec<(Instant, usize)>>; 2],
}

#[derive(Default)]
struct State {
    /// Bytes per second each way, per connection (0: unlimited).
    rate: AtomicU64,
    /// One-way delay (ms).
    delay: AtomicU64,
    /// Packets lost, per thousand.
    loss: AtomicU64,
    fronts: Mutex<HashMap<SocketAddr, Arc<FrontState>>>,
    /// The next connection to carry this much goes quiet (used up by one connection).
    trip: Mutex<Option<Trip>>,
    /// When that happened.
    tripped: Mutex<Option<Instant>>,
}

#[derive(Clone, Default)]
pub struct Air {
    state: Arc<State>,
}

/// An address one computer is known by.
pub struct Front {
    pub addr: SocketAddr,
    state: Arc<FrontState>,
    stop: watch::Sender<bool>,
}

impl Air {
    pub fn new() -> Self {
        Self::default()
    }

    /// Bytes per second each way for every connection, now (0: unlimited).
    pub fn set_rate(&self, bytes_per_s: u64) {
        self.state.rate.store(bytes_per_s, Ordering::Relaxed);
    }

    /// A poor network: one-way delay, and packets lost per thousand.
    pub fn set_poor(&self, delay: Duration, loss_per_1000: u64) {
        self.state.delay.store(delay.as_millis() as u64, Ordering::Relaxed);
        self.state.loss.store(loss_per_1000, Ordering::Relaxed);
    }

    /// What arrived in the six seconds before, each way: how long before, and how much.
    pub fn just_before(&self, at: Instant) -> Vec<String> {
        let fronts = self.state.fronts.lock().unwrap();
        let mut out = vec![];
        for (addr, f) in fronts.iter() {
            for way in 0..2 {
                let all = f.sizes[way].lock().unwrap();
                let six = all.iter().filter(|(t, _)| *t <= at && at - *t < Duration::from_secs(6));
                let said: Vec<String> = six.map(|(t, n)| format!("-{:.2}:{n}", (at - *t).as_secs_f32())).collect();
                if !said.is_empty() {
                    out.push(format!("{addr} way {way}: {}", said.join(" ")));
                }
            }
        }
        out
    }

    /// How long nothing had arrived by then, the way that most goes. By its own rules a poor network is silent for
    /// two seconds at most; the computer it runs on can make that longer, and then "Reconnecting" is right.
    pub fn silent_before(&self, at: Instant) -> Option<Duration> {
        let fronts = self.state.fronts.lock().unwrap();
        let ways = fronts.values().flat_map(|f| f.arrived.iter().zip(&f.carried));
        let (most, _) = ways.max_by_key(|(_, carried)| carried.load(Ordering::Relaxed))?;
        let last = most.lock().unwrap().iter().copied().take_while(|then| *then <= at).last()?;
        Some(at - last)
    }

    /// The next connection to carry `after` bytes goes quiet for `quiet`, both ways.
    pub fn trip_next(&self, after: u64, quiet: Duration) {
        *self.state.trip.lock().unwrap() = Some(Trip { after, quiet });
        *self.state.tripped.lock().unwrap() = None;
    }

    /// When the connection of `trip_next` went quiet.
    pub fn tripped(&self) -> Option<Instant> {
        *self.state.tripped.lock().unwrap()
    }

    /// For `Config::fault_no_answer`: dialling a front that's cut off (either
    /// way: the question or the answer is lost), or an address nobody has any
    /// more, gets no answer.
    pub fn no_answer(&self) -> NoAnswer {
        let state = self.state.clone();
        NoAnswer(Arc::new(move |addr: &SocketAddr| {
            let fronts = state.fronts.lock().unwrap();
            fronts.get(addr).is_some_and(|f| f.lines.iter().any(|l| l.borrow().cut.is_some()))
        }))
    }

    /// An address for the computer listening at `target`.
    pub async fn front(&self, target: SocketAddr) -> Front {
        self.front_at("127.0.0.1:0", target).await
    }

    /// The same, on IPv6.
    pub async fn front_v6(&self, target: SocketAddr) -> Front {
        self.front_at("[::1]:0", target).await
    }

    async fn front_at(&self, at: &str, target: SocketAddr) -> Front {
        let listener = TcpListener::bind(at).await.unwrap();
        let addr = listener.local_addr().unwrap();
        let state = Arc::new(FrontState {
            lines: [watch::channel(Line::default()).0, watch::channel(Line::default()).0],
            carried: Default::default(),
            made: AtomicU64::new(0),
            arrived: Default::default(),
            sizes: Default::default(),
        });
        self.state.fronts.lock().unwrap().insert(addr, state.clone());
        let (stop, stopped) = watch::channel(false);
        let (air, front) = (self.state.clone(), state.clone());
        tokio::spawn(async move {
            let mut stop = stopped.clone();
            loop {
                let client = tokio::select! {
                    _ = stop.wait_for(|s| *s) => return,
                    r = listener.accept() => match r {
                        Ok((c, _)) => c,
                        Err(_) => return,
                    },
                };
                let (air, front, mut stop) = (air.clone(), front.clone(), stopped.clone());
                tokio::spawn(async move {
                    let Ok(server) = TcpStream::connect(target).await else { return };
                    front.made.fetch_add(1, Ordering::Relaxed);
                    let _ = (client.set_nodelay(true), server.set_nodelay(true));
                    let (cr, cw) = client.into_split();
                    let (sr, sw) = server.into_split();
                    let c = Arc::new(Conn {
                        born: Instant::now(),
                        carried: AtomicU64::new(0),
                        quiet: watch::channel(None).0,
                    });
                    tokio::select! {
                        _ = stop.wait_for(|s| *s) => {}
                        _ = async { tokio::join!(pipe(cr, sw, 0, &air, &front, &c), pipe(sr, cw, 1, &air, &front, &c)) } => {}
                    }
                });
            }
        });
        Front { addr, state, stop }
    }
}

impl Front {
    pub fn port(&self) -> u16 {
        self.addr.port()
    }

    /// Nothing gets to this computer or away from it.
    pub fn cut(&self) {
        self.cut_in();
        self.cut_out();
    }

    /// Both ways work again (old connections stay dead a while: see the top).
    pub fn heal(&self) {
        self.heal_in();
        self.heal_out();
    }

    /// Nothing sent to this computer over its address arrives.
    pub fn cut_in(&self) {
        cut(&self.state.lines[0]);
    }
    pub fn heal_in(&self) {
        heal(&self.state.lines[0]);
    }
    /// Nothing this computer answers over its address arrives.
    pub fn cut_out(&self) {
        cut(&self.state.lines[1]);
    }
    pub fn heal_out(&self) {
        heal(&self.state.lines[1]);
    }

    /// The address at one end changed: what was connected before is dead for good.
    pub fn end_old(&self) {
        for line in &self.state.lines {
            line.send_modify(|l| l.over = Some(Instant::now()));
        }
    }

    /// Bytes that arrived (to this computer, away from it) over this address.
    pub fn carried(&self) -> (u64, u64) {
        let c = &self.state.carried;
        (c[0].load(Ordering::Relaxed), c[1].load(Ordering::Relaxed))
    }

    /// Connections made to this address so far.
    pub fn made(&self) -> u64 {
        self.state.made.load(Ordering::Relaxed)
    }
}

impl Drop for Front {
    fn drop(&mut self) {
        self.stop.send_replace(true);
    }
}

fn cut(line: &watch::Sender<Line>) {
    line.send_modify(|l| l.cut = l.cut.or(Some(Instant::now())));
}

fn heal(line: &watch::Sender<Line>) {
    line.send_modify(|l| {
        if let Some(began) = l.cut.take() {
            l.last = Some((began, Instant::now()));
        }
    });
}

struct Conn {
    born: Instant,
    /// Both ways together.
    carried: AtomicU64,
    /// Quiet until (`trip_next`).
    quiet: watch::Sender<Option<Instant>>,
}

/// Waits until something sent on this connection gets through.
async fn open(line: &watch::Sender<Line>, c: &Conn) {
    let (mut changes, mut quiet) = (line.subscribe(), c.quiet.subscribe());
    loop {
        let now = Instant::now();
        let l = *changes.borrow_and_update();
        let hushed = *quiet.borrow_and_update();
        let until = match (l.cut, l.last) {
            _ if l.over.is_some_and(|o| c.born < o) => None,
            (Some(_), _) => None,
            // Older than the last cut: TCP's own next try is still to come
            (None, Some((began, ended))) if c.born < ended => {
                Some(ended + ended.duration_since(began.max(c.born)).min(MOST_BACKOFF))
            }
            _ => Some(now),
        };
        let until = match (until, hushed) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (u, _) => u,
        };
        if until.is_some_and(|t| t <= now) {
            return;
        }
        let wait = async {
            match until {
                Some(t) => tokio::time::sleep_until(t.into()).await,
                None => std::future::pending().await,
            }
        };
        tokio::select! {
            _ = wait => {}
            _ = changes.changed() => {}
            _ = quiet.changed() => {}
        }
    }
}

async fn pipe(mut from: OwnedReadHalf, mut to: OwnedWriteHalf, way: usize, air: &State, front: &FrontState, c: &Conn) {
    let (tx, mut rx) = mpsc::channel::<(Instant, Vec<u8>)>(8);
    let line = &front.lines[way];
    let reader = async move {
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            // Small pieces on a slow network, so it trickles as it would
            let rate = air.rate.load(Ordering::Relaxed);
            let piece = if rate == 0 { buf.len() } else { (rate as usize / 20).clamp(1400, buf.len()) };
            match from.read(&mut buf[..piece]).await {
                Ok(0) | Err(_) => return,
                Ok(n) => {
                    if tx.send((Instant::now(), buf[..n].to_vec())).await.is_err() {
                        return;
                    }
                }
            }
        }
    };
    let writer = async move {
        let mut next_free = Instant::now();
        let mut recovering = Instant::now();
        let mut dice = Dice(0x9e37_79b9_7f4a_7c15 ^ (way as u64 + 1));
        while let Some((at, data)) = rx.recv().await {
            let delay = Duration::from_millis(air.delay.load(Ordering::Relaxed));
            // Paced from the schedule, not from "now", so timer overshoot doesn't add up.
            let due = (at + delay).max(next_free);
            // (a wait that's over already costs 10 ms on Windows: 6 MB/s where nothing limits it)
            if due > Instant::now() {
                tokio::time::sleep_until(due.into()).await;
            }
            let loss = air.loss.load(Ordering::Relaxed);
            if loss > 0 {
                // A lost packet holds up what comes after it for one round
                // trip; now and then the second copy is lost as well.
                let packets = (data.len() as u64).div_ceil(1400);
                if Instant::now() >= recovering && (0..packets).any(|_| dice.roll(1000) < loss) {
                    let trips = if dice.roll(1000) < loss * 2 { 3 } else { 1 };
                    recovering = Instant::now() + delay * 2 * trips;
                }
                tokio::time::sleep_until(recovering.into()).await;
            }
            open(line, c).await;
            if to.write_all(&data).await.is_err() {
                return;
            }
            front.carried[way].fetch_add(data.len() as u64, Ordering::Relaxed);
            if loss > 0 {
                front.arrived[way].lock().unwrap().push(Instant::now());
                front.sizes[way].lock().unwrap().push((Instant::now(), data.len()));
            }
            let total = c.carried.fetch_add(data.len() as u64, Ordering::Relaxed) + data.len() as u64;
            {
                let mut trip = air.trip.lock().unwrap();
                if let Some(t) = *trip
                    && total >= t.after
                {
                    *trip = None;
                    *air.tripped.lock().unwrap() = Some(Instant::now());
                    c.quiet.send_replace(Some(Instant::now() + t.quiet));
                }
            }
            let rate = air.rate.load(Ordering::Relaxed);
            next_free = if rate > 0 { due + Duration::from_secs_f64(data.len() as f64 / rate as f64) } else { due };
        }
        // Closed at this end: the other end hears of it once something gets through
        open(line, c).await;
        let _ = to.shutdown().await;
    };
    tokio::join!(reader, writer);
}

/// The same "random" numbers in every run.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, below: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % below
    }
}
