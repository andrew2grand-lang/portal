//! A link: one authenticated TLS 1.3 connection to a peer, after the hello
//! exchange. A writer task sends control messages ahead of file data; a reader
//! task routes transfer traffic to the active transfer's sink (so file data
//! stays in order with its messages) and everything else to the node.
//!
//! Liveness: each side pings at least every second, whatever else it sends,
//! and **any bytes read count as alive** (a 1 MiB frame takes over 3 s on a
//! 300 KB/s link, so whole frames can't be the measure; nor can the encrypted
//! records of 16 KB, on a poor network: `Ear`). Time the reader
//! spends handing data to a full transfer queue (this computer's disk) never
//! counts as silence.
//!
//! **A link is dead only when it's dead** (Mission 11 §2.5): after
//! `quiet_limit` without a word the node tries a second connection beside it
//! (`node/links.rs`) and leaves this one open. It closes when the new one takes
//! over, when the system says it's broken, or after `DEAD`. Links to older
//! versions, which can't keep two, still close after `SILENCE`.

use std::collections::VecDeque;
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufWriter, ReadBuf};
use tokio::net::TcpStream;
use tokio::sync::{mpsc, watch};
use tokio_rustls::{TlsAcceptor, TlsConnector};

use super::waits::{self, Waits};
use crate::consts::ALPN;
use crate::model::Fingerprint;
use crate::proto::{
    self, ByeWhy, CAN_CLOUD, CAN_GROW, CAN_MOVE, CAN_TAKE_OFF, ErrorCode, Frame, Hello, LinkName, Msg, TransferId,
};

pub type LinkId = u64;

/// An encrypted connection.
pub type TlsStream = tokio_rustls::TlsStream<Ear>;

/// The socket under the encryption: it counts every byte that arrives. What's decrypted comes a whole record at a
/// time, and on a poor network one record can take longer than a computer may be silent (outage case 9b).
pub struct Ear {
    tcp: TcpStream,
    got: Arc<AtomicU64>,
}

impl Ear {
    fn on(tcp: TcpStream) -> Self {
        Self { tcp, got: Default::default() }
    }
}

impl AsyncRead for Ear {
    fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<std::io::Result<()>> {
        let before = buf.filled().len();
        let r = Pin::new(&mut self.tcp).poll_read(cx, buf);
        self.got.fetch_add((buf.filled().len() - before) as u64, Ordering::Relaxed);
        r
    }
}

impl AsyncWrite for Ear {
    fn poll_write(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<std::io::Result<usize>> {
        Pin::new(&mut self.tcp).poll_write(cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.tcp).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.tcp).poll_shutdown(cx)
    }

    fn poll_write_vectored(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bufs: &[std::io::IoSlice<'_>],
    ) -> Poll<std::io::Result<usize>> {
        Pin::new(&mut self.tcp).poll_write_vectored(cx, bufs)
    }

    fn is_write_vectored(&self) -> bool {
        self.tcp.is_write_vectored()
    }
}

/// This long without a word closes a link something is under way on (Mission
/// 11 §2.5). Long before that a second connection is tried beside it.
pub const DEAD: Duration = Duration::from_secs(15);
/// This long without a word is worth a second try beside the link, and is what
/// the window calls "Connection lost" (Mission 11 §2.8)…
pub const QUIET: Duration = Duration::from_secs(2);
/// …longer where answers take longer (`waits`), but never more than this.
pub const QUIET_MOST: Duration = Duration::from_secs(8);
/// With an older version on the other side: nothing at all read from the peer
/// for this long closes a busy link (a transfer offered, being set up or
/// moving). It pings every second, so a live peer is never this quiet.
pub const SILENCE: Duration = Duration::from_millis(2500);
/// The same for an idle link (Mission 08 §1.8): a computer dozing for a few
/// seconds, or a busy Wi-Fi, mustn't flap the status. A new connection from
/// the other side replaces a link this quiet at once.
pub const IDLE_SILENCE: Duration = Duration::from_secs(20);
/// With an older version on the other side, a new link gets this long before
/// silence counts against it (Mission 10 §1.7): the network under a fresh
/// connection can still be settling (a
/// neighbour entry not yet refreshed, Wi-Fi coming out of power save), and
/// both sides were silent for 2.5 s right after a resume in the first test
/// with the PC. Silence is then measured from the end of the grace; a dead
/// peer in steady state is noticed as before.
pub const GRACE: Duration = Duration::from_secs(4);
/// With nothing under way a link is pinged only once nothing has arrived for
/// this long: two computers that are just there send each other a few bytes
/// every ten seconds, not four times a second (Mission 11 §12.5).
pub const PING_IDLE: Duration = Duration::from_secs(10);
/// …and this often from then on, until something arrives. Also while a lot
/// comes in though nothing is under way (a large copy): the other side hears
/// nothing meanwhile, and its own questions wait behind what it's sending.
const PING_AGAIN: Duration = Duration::from_secs(1);
/// A lot: this many bytes since the watchdog last looked.
const LIVELY: u64 = 64 * 1024;
/// Each side pings this often while something is under way on the link…
const PING_BUSY: Duration = Duration::from_millis(500);
/// …and while the network is still settling after an outage (`node/links.rs`).
const PING_CLOSELY: Duration = Duration::from_millis(250);
/// File data leaves in frames of at most this many bytes, with messages in
/// between (Mission 11 §2.8). A frame counts once it has arrived whole: a
/// megabyte at a time is one sign of life every 8 s at 1 Mbit/s, and
/// everything else waits behind it.
const PIECE: usize = 64 * 1024;
/// A link that spoke this recently is alive (longer on a slow network).
const ALIVE: Duration = Duration::from_secs(1);
/// A closed link's last words get this long to leave and be heard; then the
/// socket goes, however much the network still owes it.
const LAST_WORDS: Duration = Duration::from_secs(1);
/// How often the watchdog looks: while something is under way, while nothing
/// is, and while an answer is due.
const WATCH_EVERY: Duration = Duration::from_millis(100);
const WATCH_IDLE: Duration = Duration::from_millis(2500);
/// The watchdog this late means this computer stalled, not the link.
const STALLED_HERE: Duration = Duration::from_secs(1);
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);
const EXPORTER_LABEL: &[u8] = b"EXPORTER-portal-pairing-v1";

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// Microseconds since the first link, for "last heard from" stamps.
fn now_us() -> u64 {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    EPOCH.get_or_init(Instant::now).elapsed().as_micros() as u64
}

#[derive(Clone, Debug)]
pub struct LinkInfo {
    pub id: LinkId,
    /// The peer's hello.
    pub hello: Hello,
    /// Its clock against ours, in ms (more than 0: ahead), if it said.
    pub clock: Option<i64>,
    /// Fingerprint of the certificate the peer presented in this session.
    pub peer_fp: Fingerprint,
    /// True if we opened the connection.
    pub dialer: bool,
    pub remote: SocketAddr,
    pub local: SocketAddr,
    /// TLS exporter secret bound to this session (pairing code input).
    pub exporter: [u8; 32],
    /// What the peer calls this link too.
    pub name: LinkName,
    /// Both sides can keep a second link and move a transfer to it (Mission 11 §2.5).
    pub can_move: bool,
    /// Files can join a transfer that's under way (Mission 11 §3.2).
    pub can_grow: bool,
    /// The receiver can be told that files come from the cloud first (Mission 12 §36).
    pub can_cloud: bool,
    /// What was added is told thing by thing, and the receiver can take it off (Mission 12 §17).
    pub can_take_off: bool,
}

#[derive(Debug)]
pub enum LinkEvent {
    Msg(LinkId, Msg),
    Closed(LinkId, String),
}

/// What the reader hands a running transfer.
#[derive(Debug)]
pub enum Inbound {
    Msg(Msg),
    Data(Vec<u8>),
}

#[derive(Debug, thiserror::Error)]
pub enum HandshakeError {
    #[error("{name} runs protocol version {theirs} ({app})")]
    Incompatible { theirs: u32, app: String, name: String, id: crate::model::DeviceId },
    #[error("the other side refused: {0:?} {1}")]
    Remote(ErrorCode, String),
    #[error("no reply in time")]
    Timeout,
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Core(#[from] crate::Error),
    /// We turned it away ourselves: its device is disconnected here.
    #[error("disconnected here")]
    TurnedAway,
}

#[derive(Clone)]
pub struct Link {
    inner: Arc<Inner>,
}

/// Where a transfer's messages and data go. Once the link has ended it takes
/// nobody: a transfer put on it then would wait for data that can't come.
#[derive(Default)]
struct Sink {
    to: Option<mpsc::Sender<Inbound>>,
    /// Only what's about this transfer (None: about any).
    of: Option<TransferId>,
    ended: bool,
}

struct Inner {
    info: LinkInfo,
    /// Urgent control messages: jump ahead of the ordered queue.
    ctrl: mpsc::Sender<Msg>,
    /// File data and the transfer messages that must stay in order with it,
    /// each with the `epoch` it was queued in.
    ordered: mpsc::Sender<(u64, Frame)>,
    /// Bumped by `discard_queued`: queued frames from an older epoch are dropped.
    epoch: AtomicU64,
    sink: Mutex<Sink>,
    closed: watch::Sender<bool>,
    /// When any bytes last arrived from the peer (`now_us`).
    heard: AtomicU64,
    /// …and the last thing that was whole (a record of the encryption): how late those are says how slow the network is.
    whole: AtomicU64,
    /// How often something was expected when it last did, in µs.
    expected: AtomicU64,
    /// How late things usually are, and the pings still without an answer.
    waits: Mutex<(Waits, VecDeque<u64>)>,
    /// When the watchdog last looked, and since when it has been looking
    /// without a stall of this computer (`now_us`).
    watched: AtomicU64,
    awake: AtomicU64,
    /// How long it's away between two looks, in µs, and what brings it back early.
    looks: AtomicU64,
    stir: tokio::sync::Notify,
    /// Pings sent and answered so far, and when the first one went that nothing
    /// has come after yet (`now_us`; before `heard`: nothing is owed).
    asked: AtomicU64,
    answered: AtomicU64,
    asked_at: AtomicU64,
    /// Bytes since the watchdog last looked.
    got: AtomicU64,
    /// The reader is handing something on (a full transfer queue: our disk,
    /// not the network), so the quiet isn't the peer's.
    delivering: AtomicBool,
    /// The watchdog closed the link: nothing heard for too long.
    silent: AtomicBool,
    /// How long it was quiet when the watchdog closed it (ms), for the log.
    silent_for: AtomicU64,
    /// A transfer is offered, set up or moving on it.
    busy: AtomicBool,
    /// The network is settling after an outage: ping often, so a stumble shows within a second.
    closely: AtomicBool,
    /// The peer said goodbye, and why.
    goodbye: Mutex<Option<Option<ByeWhy>>>,
    /// Closed here with a word: the socket stays until that's been heard.
    last_words: AtomicBool,
    /// Ends when the reader and the writer have both ended, which is when
    /// the socket is closed (Mission 08 §7.2: shutdown waits for it).
    socket: Mutex<Option<mpsc::Receiver<()>>>,
}

impl std::fmt::Debug for Link {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Link({} {} {})", self.inner.info.id, self.inner.info.hello.name, self.inner.info.remote)
    }
}

impl Link {
    pub fn info(&self) -> &LinkInfo {
        &self.inner.info
    }

    pub fn id(&self) -> LinkId {
        self.inner.info.id
    }

    /// Queues an urgent control message (ahead of any queued file data).
    pub async fn send(&self, msg: Msg) -> crate::Result<()> {
        self.inner.ctrl.send(msg).await.map_err(|_| crate::Error::Protocol("link closed".into()))
    }

    /// Queues a control message without waiting; false if the queue is full or closed.
    pub fn try_send(&self, msg: Msg) -> bool {
        self.inner.ctrl.try_send(msg).is_ok()
    }

    /// Queues file data. Waits when the queue is full (backpressure).
    pub async fn send_data(&self, data: Vec<u8>) -> crate::Result<()> {
        let epoch = self.inner.epoch.load(Ordering::SeqCst);
        self.inner
            .ordered
            .send((epoch, Frame::Data(data)))
            .await
            .map_err(|_| crate::Error::Protocol("link closed".into()))
    }

    /// Queues a transfer message in order with file data (dirs, file, file_end, done).
    pub async fn send_ordered(&self, msg: Msg) -> crate::Result<()> {
        let epoch = self.inner.epoch.load(Ordering::SeqCst);
        self.inner
            .ordered
            .send((epoch, Frame::Control(msg)))
            .await
            .map_err(|_| crate::Error::Protocol("link closed".into()))
    }

    /// Drops file data and transfer messages still queued (a cancelled
    /// transfer's), so nothing of it follows the `cancel`.
    pub fn discard_queued(&self) {
        self.inner.epoch.fetch_add(1, Ordering::SeqCst);
    }

    /// Routes transfer messages and data to `sink` (None: back to the node).
    /// On a link that has ended it's let go at once: the transfer hears so.
    pub fn set_sink(&self, sink: Option<mpsc::Sender<Inbound>>) {
        let mut s = self.inner.sink.lock().unwrap_or_else(|e| e.into_inner());
        (s.to, s.of) = (sink.filter(|_| !s.ended), None);
    }

    /// The same for one transfer: what's said about another one, late or
    /// paused, goes to the node.
    pub fn set_sink_of(&self, tid: TransferId, sink: mpsc::Sender<Inbound>) {
        let mut s = self.inner.sink.lock().unwrap_or_else(|e| e.into_inner());
        (s.to, s.of) = ((!s.ended).then_some(sink), Some(tid));
    }

    /// Closes the connection on purpose (another one takes over, a disconnect).
    pub fn close(&self) {
        self.close_saying(None);
    }

    /// Says goodbye, and why, and closes the connection.
    pub fn close_saying(&self, why: Option<ByeWhy>) {
        let _ = self.inner.ctrl.try_send(Msg::Bye { why });
        self.inner.last_words.store(true, Ordering::Relaxed);
        self.inner.closed.send_replace(true);
    }

    /// Closes the connection without a word (tests: as when the app is killed).
    pub fn cut(&self) {
        self.inner.closed.send_replace(true);
    }

    /// What the peer said when it closed the connection on purpose.
    pub fn goodbye(&self) -> Option<Option<ByeWhy>> {
        *self.inner.goodbye.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Something is offered, set up or moving on this link.
    pub fn set_busy(&self, busy: bool) {
        let was_idle = self.inner.is_idle();
        self.inner.busy.store(busy, Ordering::Relaxed);
        self.inner.stirs(was_idle);
    }

    /// Ping often: the network is settling after an outage.
    pub fn watch_closely(&self, closely: bool) {
        let was_idle = self.inner.is_idle();
        self.inner.closely.store(closely, Ordering::Relaxed);
        self.inner.stirs(was_idle);
    }

    /// Pings sent so far.
    pub fn pings(&self) -> u64 {
        self.inner.asked.load(Ordering::Relaxed)
    }

    /// How long the peer has been quiet on this link; on one with nothing under
    /// way, how long it has owed an answer. Nothing while this computer itself
    /// is what's slow (a full queue, a stall, just woken).
    pub fn quiet_for(&self) -> Duration {
        self.inner.quiet_for()
    }

    /// Quiet for longer than this is worth a second try beside it (`waits`).
    pub fn quiet_limit(&self) -> Duration {
        self.inner.waits().0.limit(Duration::from_micros(now_us()))
    }

    /// Quiet for longer than this it isn't alive: another one that answers
    /// takes over.
    pub fn alive_within(&self) -> Duration {
        let slack = self.inner.waits().0.slack(Duration::from_micros(now_us()));
        ALIVE.max(self.inner.ping_every().min(PING_AGAIN) + ALIVE / 2) + slack
    }

    /// Asks for a sign of life now, not at the next ping's turn.
    pub fn ping(&self) {
        self.inner.ping();
    }

    /// Has everything queued so far arrived? (A ping behind it is answered in
    /// its turn.) False: the link closed first. After `most` it counts as
    /// arrived: the link is still there.
    pub async fn delivered(&self, most: Duration) -> bool {
        if self.inner.ctrl.send(Msg::Ping).await.is_err() {
            return false;
        }
        let mine = self.inner.asked_one();
        let mut closed = self.inner.closed.subscribe();
        let answered = async {
            while self.inner.answered.load(Ordering::Relaxed) < mine {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        };
        tokio::select! {
            biased;
            _ = answered => true,
            _ = closed.wait_for(|c| *c) => self.inner.answered.load(Ordering::Relaxed) >= mine,
            _ = tokio::time::sleep(most) => true,
        }
    }

    /// After `close`: waits until the reader and the writer have ended and
    /// the socket is closed, so its port is free (Mission 08 §7.2).
    pub async fn socket_closed(&self) {
        let rx = self.inner.socket.lock().ok().and_then(|mut s| s.take());
        if let Some(mut rx) = rx {
            let _ = rx.recv().await;
        }
    }

    pub fn is_closed(&self) -> bool {
        *self.inner.closed.borrow()
    }

    /// Something (a frame of any kind) arrived from the peer after `since`.
    pub fn heard_since(&self, since: Instant) -> bool {
        let since_us = now_us().saturating_sub(since.elapsed().as_micros() as u64);
        self.inner.heard.load(Ordering::Relaxed) > since_us
    }

    /// Resolves when the link has closed.
    pub async fn closed(&self) {
        let mut rx = self.inner.closed.subscribe();
        let _ = rx.wait_for(|c| *c).await;
    }
}

impl Inner {
    fn is_idle(&self) -> bool {
        !self.busy.load(Ordering::Relaxed) && !self.closely.load(Ordering::Relaxed)
    }

    /// Something began on a link that nothing was under way on: from here on it
    /// is asked often, and its quiet counts from now, not from its last word.
    fn stirs(&self, was_idle: bool) {
        if !was_idle || self.is_idle() {
            return;
        }
        let now = now_us();
        if !self.stalled(now) {
            self.awake.store(now, Ordering::Relaxed);
        }
        self.ping();
        self.stir.notify_one();
    }

    /// The watchdog hasn't had its turn for a while: this computer stalled, and
    /// what arrived meanwhile still waits in the socket.
    fn stalled(&self, now: u64) -> bool {
        let late = now.saturating_sub(self.watched.load(Ordering::Relaxed));
        late > self.looks.load(Ordering::Relaxed) + STALLED_HERE.as_micros() as u64
    }

    /// Since the last word, or since this computer is awake again.
    fn silence(&self) -> Duration {
        let now = now_us();
        if self.delivering.load(Ordering::Relaxed) || self.stalled(now) {
            return Duration::ZERO;
        }
        let since = self.heard.load(Ordering::Relaxed).max(self.awake.load(Ordering::Relaxed));
        Duration::from_micros(now.saturating_sub(since))
    }

    /// On a link with nothing under way nobody says anything until they're
    /// asked: only what comes after a question counts.
    fn quiet_for(&self) -> Duration {
        let silence = self.silence();
        if !self.is_idle() {
            return silence;
        }
        let asked = self.asked_at.load(Ordering::Relaxed);
        if asked <= self.heard.load(Ordering::Relaxed) {
            return Duration::ZERO;
        }
        silence.min(Duration::from_micros(now_us().saturating_sub(asked)))
    }

    /// Bytes arrived. (Thousands of times a second: anything more than a look
    /// at the clock only when they're late.)
    fn heard_now(&self, bytes: u64) {
        let now = now_us();
        let idle = self.is_idle();
        let got = self.got.fetch_add(bytes, Ordering::Relaxed);
        if idle && got < LIVELY && got + bytes >= LIVELY {
            self.stir.notify_one();
        }
        // On an idle link it's the answer to a question that can be late
        let every = if idle { Duration::ZERO } else { self.ping_every() };
        self.heard.store(now, Ordering::Relaxed);
        let before = self.whole.swap(now, Ordering::Relaxed);
        let from = if idle { self.asked_at.load(Ordering::Relaxed) } else { before };
        if idle && from <= before {
            return;
        }
        let since = from.max(self.awake.load(Ordering::Relaxed));
        // (Pings may have just become more frequent, or less)
        let was = Duration::from_micros(self.expected.swap(every.as_micros() as u64, Ordering::Relaxed));
        let (gap, every) = (Duration::from_micros(now.saturating_sub(since)), every.max(was));
        if waits::is_late(gap, every) && !self.stalled(now) {
            self.waits().0.note(Duration::from_micros(now), gap, every);
        }
    }

    fn waits(&self) -> std::sync::MutexGuard<'_, (Waits, VecDeque<u64>)> {
        self.waits.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn ping(&self) {
        if self.ctrl.try_send(Msg::Ping).is_ok() {
            self.asked_one();
        }
    }

    /// One more ping is on its way: how many there have been.
    fn asked_one(&self) -> u64 {
        let now = now_us();
        if self.asked_at.load(Ordering::Relaxed) <= self.heard.load(Ordering::Relaxed) {
            self.asked_at.store(now, Ordering::Relaxed);
        }
        let mut waits = self.waits();
        // A quiet link's pings pile up: the first are the ones that count
        if waits.1.len() < 64 {
            waits.1.push_back(now);
        }
        self.asked.fetch_add(1, Ordering::Relaxed) + 1
    }

    /// A ping was answered (they're answered in turn).
    fn ponged(&self) {
        self.answered.fetch_add(1, Ordering::Relaxed);
        let mut waits = self.waits();
        if let Some(sent) = waits.1.pop_front() {
            waits.0.round_trip(Duration::from_micros(now_us().saturating_sub(sent)));
        }
    }

    fn ping_every(&self) -> Duration {
        if self.closely.load(Ordering::Relaxed) {
            PING_CLOSELY
        } else if self.busy.load(Ordering::Relaxed) {
            PING_BUSY
        } else {
            PING_IDLE
        }
    }
}

pub async fn accept_tls(tcp: TcpStream, config: Arc<rustls::ServerConfig>) -> crate::Result<TlsStream> {
    let tls = tokio::time::timeout(HANDSHAKE_TIMEOUT, TlsAcceptor::from(config).accept(Ear::on(tcp)))
        .await
        .map_err(|_| crate::Error::Protocol("TLS handshake timed out".into()))??;
    Ok(TlsStream::from(tls))
}

pub async fn connect_tls(tcp: TcpStream, config: Arc<rustls::ClientConfig>) -> crate::Result<TlsStream> {
    let name = rustls::pki_types::ServerName::try_from(crate::tls::SERVER_NAME).expect("static name");
    let tls = tokio::time::timeout(HANDSHAKE_TIMEOUT, TlsConnector::from(config).connect(name, Ear::on(tcp)))
        .await
        .map_err(|_| crate::Error::Protocol("TLS handshake timed out".into()))??;
    Ok(TlsStream::from(tls))
}

fn session_facts(stream: &TlsStream) -> crate::Result<(Fingerprint, [u8; 32], SocketAddr, SocketAddr)> {
    let (Ear { tcp, .. }, common): (&Ear, &rustls::CommonState) = match stream {
        TlsStream::Client(s) => (s.get_ref().0, s.get_ref().1),
        TlsStream::Server(s) => (s.get_ref().0, s.get_ref().1),
    };
    if common.alpn_protocol() != Some(ALPN) {
        return Err(crate::Error::Protocol("peer is not speaking this app's protocol".into()));
    }
    let peer_fp =
        crate::tls::peer_fingerprint(common).ok_or_else(|| crate::Error::Protocol("no peer certificate".into()))?;
    let mut exporter = [0u8; 32];
    match stream {
        TlsStream::Client(s) => s.get_ref().1.export_keying_material(&mut exporter, EXPORTER_LABEL, None)?,
        TlsStream::Server(s) => s.get_ref().1.export_keying_material(&mut exporter, EXPORTER_LABEL, None)?,
    };
    Ok((peer_fp, exporter, tcp.peer_addr()?, tcp.local_addr()?))
}

/// The same on both ends, and different for every link.
fn link_name(exporter: &[u8; 32]) -> LinkName {
    let [a, b, c, d, ..] = blake3::derive_key("Ithmo 2026-12 a link's name", exporter);
    LinkName(u32::from_le_bytes([a, b, c, d]))
}

/// The key the peer presented in this TLS session.
pub fn peer_fingerprint(stream: &TlsStream) -> Option<Fingerprint> {
    let common: &rustls::CommonState = match stream {
        TlsStream::Client(s) => s.get_ref().1,
        TlsStream::Server(s) => s.get_ref().1,
    };
    crate::tls::peer_fingerprint(common)
}

/// Answers the peer's hello with an error instead of ours, and hangs up.
pub async fn refuse(stream: TlsStream, code: ErrorCode, msg: &str) {
    let (_rd, wr) = tokio::io::split(stream);
    let mut wr = BufWriter::new(wr);
    let _ = proto::write_frame(&mut wr, &Frame::Control(Msg::Error { code, msg: msg.to_owned() })).await;
    let _ = wr.flush().await;
    let _ = wr.shutdown().await;
}

fn both_can(mine: &[String], theirs: &[String], what: &str) -> bool {
    [mine, theirs].iter().all(|can| can.iter().any(|c| c == what))
}

/// Exchanges hellos and starts the link's reader and writer tasks.
pub async fn handshake(
    stream: TlsStream,
    dialer: bool,
    mut mine: Hello,
    events: mpsc::Sender<LinkEvent>,
) -> Result<Link, HandshakeError> {
    let (peer_fp, exporter, remote, local) = session_facts(&stream)?;
    let my_proto = mine.proto;
    let my_can = mine.can.clone();
    let ear = stream.get_ref().0.got.clone();
    let (mut rd, wr) = tokio::io::split(stream);
    let mut wr = BufWriter::with_capacity(256 * 1024, wr);

    mine.now = Some(crate::util::now_ms());
    proto::write_frame(&mut wr, &Frame::Control(Msg::Hello(mine))).await?;
    wr.flush().await?;
    let theirs = match tokio::time::timeout(HANDSHAKE_TIMEOUT, proto::read_frame(&mut rd)).await {
        Err(_) => return Err(HandshakeError::Timeout),
        Ok(Err(e)) => return Err(e.into()),
        Ok(Ok(Frame::Control(Msg::Hello(h)))) => h,
        Ok(Ok(Frame::Control(Msg::Error { code, msg }))) => return Err(HandshakeError::Remote(code, msg)),
        Ok(Ok(_)) => return Err(crate::Error::Protocol("expected hello".into()).into()),
    };
    let clock = theirs.now.map(|t| (t as i64).saturating_sub(crate::util::now_ms() as i64));
    // What a device says about itself is kept and shown: no longer than we'd say it
    let short = |s: &mut String, most: usize| {
        if let Some((at, _)) = s.char_indices().nth(most) {
            s.truncate(at);
        }
    };
    let mut theirs = theirs;
    short(&mut theirs.app, 40);
    short(&mut theirs.name, 63);
    if let Err(code) = proto::check_versions(theirs.proto, my_proto) {
        let msg = format!("this device runs protocol {my_proto}, you run {}", theirs.proto);
        let _ = proto::write_frame(&mut wr, &Frame::Control(Msg::Error { code, msg })).await;
        let _ = wr.flush().await;
        let _ = wr.shutdown().await;
        return Err(HandshakeError::Incompatible {
            theirs: theirs.proto,
            app: theirs.app,
            name: theirs.name,
            id: theirs.id,
        });
    }

    let info = LinkInfo {
        id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
        can_move: both_can(&my_can, &theirs.can, CAN_MOVE),
        can_grow: both_can(&my_can, &theirs.can, CAN_GROW),
        can_cloud: both_can(&my_can, &theirs.can, CAN_CLOUD),
        can_take_off: both_can(&my_can, &theirs.can, CAN_TAKE_OFF),
        hello: theirs,
        clock,
        peer_fp,
        dialer,
        remote,
        local,
        name: link_name(&exporter),
        exporter,
    };
    let (ctrl_tx, ctrl_rx) = mpsc::channel(256);
    let (ordered_tx, ordered_rx) = mpsc::channel(8);
    let (closed_tx, closed_rx) = watch::channel(false);
    // The reader and the writer each hold a sender; both gone = socket closed
    let (gone_tx, gone_rx) = mpsc::channel::<()>(1);
    let inner = Arc::new(Inner {
        info,
        ctrl: ctrl_tx,
        ordered: ordered_tx,
        epoch: AtomicU64::new(0),
        sink: Mutex::default(),
        closed: closed_tx,
        heard: AtomicU64::new(now_us()),
        whole: AtomicU64::new(now_us()),
        expected: AtomicU64::new(0),
        waits: Default::default(),
        watched: AtomicU64::new(now_us()),
        awake: AtomicU64::new(now_us()),
        looks: AtomicU64::new(WATCH_EVERY.as_micros() as u64),
        stir: tokio::sync::Notify::new(),
        asked: AtomicU64::new(0),
        answered: AtomicU64::new(0),
        asked_at: AtomicU64::new(0),
        got: AtomicU64::new(0),
        delivering: AtomicBool::new(false),
        silent: AtomicBool::new(false),
        busy: AtomicBool::new(false),
        closely: AtomicBool::new(false),
        goodbye: Mutex::new(None),
        last_words: AtomicBool::new(false),
        silent_for: AtomicU64::new(0),
        socket: Mutex::new(Some(gone_rx)),
    });

    let (writing, gone) = (write_loop(wr, ctrl_rx, ordered_rx, closed_rx.clone(), inner.clone()), gone_tx.clone());
    tokio::spawn(async move {
        writing.await;
        drop(gone);
    });
    tokio::spawn(keep_alive(inner.clone(), closed_rx.clone()));
    let rd = Heard { inner: rd, known: ear.load(Ordering::Relaxed), ear, link: inner.clone() };
    let reading = read_loop(rd, inner.clone(), events, closed_rx);
    tokio::spawn(async move {
        reading.await;
        drop(gone_tx);
    });
    Ok(Link { inner })
}

/// The read half, marking `heard` whenever any bytes arrive, also those of a record that isn't whole yet.
struct Heard {
    inner: tokio::io::ReadHalf<TlsStream>,
    /// All that has arrived at the socket, and how much of it is known here.
    ear: Arc<AtomicU64>,
    known: u64,
    link: Arc<Inner>,
}

impl AsyncRead for Heard {
    fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<std::io::Result<()>> {
        let before = buf.filled().len();
        let r = Pin::new(&mut self.inner).poll_read(cx, buf);
        let got = buf.filled().len() - before;
        let all = self.ear.load(Ordering::Relaxed);
        let more = std::mem::replace(&mut self.known, all) != all;
        if got > 0 {
            self.link.heard_now(got as u64);
        } else if more {
            // (a sign of life, and no more than that: the network is as slow as it is)
            self.link.heard.store(now_us(), Ordering::Relaxed);
        }
        r
    }
}

/// Is a link dead? It's `age` old and nothing has been read from the peer for
/// `quiet`. Between two computers that can keep two links: after `DEAD` with
/// something under way, `IDLE_SILENCE` otherwise. An older version gives up
/// after `SILENCE`, so this side does too; in the first `GRACE` no quiet
/// counts there (it's measured from the grace's end).
pub fn is_dead(can_move: bool, busy: bool, age: Duration, quiet: Duration) -> bool {
    match (can_move, busy) {
        (_, false) => quiet.min(age.saturating_sub(GRACE)) >= IDLE_SILENCE,
        (true, true) => quiet >= DEAD,
        (false, true) => quiet.min(age.saturating_sub(GRACE)) >= SILENCE,
    }
}

/// Pings, and closes the link when it's dead (unless the reader is busy
/// handing data on).
///
/// If this watchdog itself was held up (this computer stalled: a blocked
/// runtime, heavy load, waking from sleep), the quiet counts only from when
/// it woke: the bytes the peer sent meanwhile are waiting in the socket, and
/// the reader gets its turn before anything is called dead.
async fn keep_alive(inner: Arc<Inner>, mut closed: watch::Receiver<bool>) {
    let mut pinged: Option<Instant> = None;
    let born = Instant::now();
    // Both sides last heard something at the same moment, so both would ask at
    // the same moment too, and twice as much be said: the one that made the
    // link asks, and the other only if it doesn't.
    let asks_after = if inner.info.dialer { PING_IDLE } else { PING_IDLE + WATCH_IDLE };
    loop {
        // Over a second late: this computer stalled (a busy moment's
        // jitter is far shorter, and mustn't keep the clock from running).
        let now = now_us();
        if inner.stalled(now) {
            inner.awake.store(now, Ordering::Relaxed);
        }
        inner.watched.store(now, Ordering::Relaxed);
        let (idle, silence) = (inner.is_idle(), inner.silence());
        let lively = inner.got.swap(0, Ordering::Relaxed) >= LIVELY;
        let calm = idle && !lively && silence < asks_after;
        let turn = if idle { PING_AGAIN } else { inner.ping_every() };
        if pinged.is_none_or(|at| !calm && at.elapsed() >= turn) {
            pinged = Some(Instant::now());
            inner.ping();
        }
        let look = match (idle, calm) {
            (_, true) => WATCH_IDLE.min(asks_after - silence),
            (true, false) => PING_AGAIN,
            (false, _) => WATCH_EVERY,
        };
        inner.looks.store(look.as_micros() as u64, Ordering::Relaxed);
        if is_dead(inner.info.can_move, inner.busy.load(Ordering::Relaxed), born.elapsed(), silence) {
            inner.silent_for.store(silence.as_millis() as u64, Ordering::Relaxed);
            inner.silent.store(true, Ordering::Relaxed);
            inner.closed.send_replace(true);
            return;
        }
        tokio::select! {
            _ = closed.wait_for(|c| *c) => return,
            _ = tokio::time::sleep(look) => {}
            _ = inner.stir.notified() => {}
        }
    }
}

type Reader = Heard;
type Writer = BufWriter<tokio::io::WriteHalf<TlsStream>>;

async fn write_loop(
    mut wr: Writer,
    mut ctrl: mpsc::Receiver<Msg>,
    mut ordered: mpsc::Receiver<(u64, Frame)>,
    mut closed: watch::Receiver<bool>,
    inner: Arc<Inner>,
) {
    let mut ended = closed.clone();
    let write = async {
        // File data under way: its epoch, the bytes, and how many have left.
        let mut data: Option<(u64, Vec<u8>, usize)> = None;
        loop {
            let frame = tokio::select! {
                biased;
                _ = closed.wait_for(|c| *c) => break,
                Some(msg) = ctrl.recv() => Some((u64::MAX, Frame::Control(msg))),
                _ = std::future::ready(()), if data.is_some() => None,
                Some(next) = ordered.recv() => Some(next),
                else => break,
            };
            match frame {
                // From a transfer that was cancelled: dropped
                Some((epoch, _)) if epoch < inner.epoch.load(Ordering::SeqCst) => {}
                Some((epoch, Frame::Data(bytes))) => data = Some((epoch, bytes, 0)),
                Some((_, frame)) => proto::write_frame(&mut wr, &frame).await?,
                None => {
                    if let Some((epoch, bytes, left)) = data.take()
                        && epoch >= inner.epoch.load(Ordering::SeqCst)
                    {
                        let to = (left + PIECE).min(bytes.len());
                        proto::write_data(&mut wr, &bytes[left..to]).await?;
                        data = (to < bytes.len()).then_some((epoch, bytes, to));
                    }
                }
            }
            if ctrl.is_empty() && ordered.is_empty() && data.is_none() {
                wr.flush().await?;
            }
        }
        // Closing: send whatever control messages are queued (e.g. bye, cancel).
        while let Ok(msg) = ctrl.try_recv() {
            proto::write_frame(&mut wr, &Frame::Control(msg)).await?;
        }
        wr.flush().await?;
        wr.shutdown().await?;
        Ok::<(), crate::Error>(())
    };
    // On a network that takes nothing, a write waits for minutes: a closed
    // link's socket goes all the same.
    let let_go = async {
        let _ = ended.wait_for(|c| *c).await;
        tokio::time::sleep(LAST_WORDS).await;
    };
    let result = tokio::select! {
        r = write => r,
        _ = let_go => Err(crate::Error::Protocol("closed before its last words were out".into())),
    };
    if let Err(e) = result {
        tracing::debug!("link {} writer stopped: {e}", inner.info.id);
        // The other side may have gone with a word, and that has arrived:
        // the reader gets to it, or to the end, first.
        let mut closed = inner.closed.subscribe();
        let _ = tokio::time::timeout(LAST_WORDS, closed.wait_for(|c| *c)).await;
    }
    inner.closed.send_replace(true);
}

async fn read_loop(
    mut rd: Reader,
    inner: Arc<Inner>,
    events: mpsc::Sender<LinkEvent>,
    mut closed: watch::Receiver<bool>,
) {
    let id = inner.info.id;
    // Hands something on; the time it waits for room isn't the peer's quiet.
    async fn deliver<T>(inner: &Inner, to: &mpsc::Sender<T>, item: T) -> bool {
        inner.delivering.store(true, Ordering::Relaxed);
        let ok = to.send(item).await.is_ok();
        let now = now_us();
        inner.heard.store(now, Ordering::Relaxed);
        inner.whole.store(now, Ordering::Relaxed);
        inner.delivering.store(false, Ordering::Relaxed);
        ok
    }
    let reason = loop {
        let frame = tokio::select! {
            _ = closed.wait_for(|c| *c) => break if inner.silent.load(Ordering::Relaxed) {
                format!("nothing heard for {:.1} s", inner.silent_for.load(Ordering::Relaxed) as f32 / 1000.0)
            } else {
                "closed here".to_owned()
            },
            r = proto::read_frame(&mut rd) => match r {
                Err(e) => break close_reason(&e),
                Ok(frame) => frame,
            },
        };
        let (sink, of) = {
            let s = inner.sink.lock().unwrap_or_else(|e| e.into_inner());
            (s.to.clone(), s.of)
        };
        match frame {
            Frame::Data(bytes) => match sink {
                Some(sink) => {
                    deliver(&inner, &sink, Inbound::Data(bytes)).await;
                }
                // The tail of a transfer that just ended here: already in
                // flight when it ended, so it's dropped, not an error.
                None => tracing::debug!("link {id}: {} bytes of file data outside a transfer, dropped", bytes.len()),
            },
            Frame::Control(Msg::Ping) => {
                let _ = inner.ctrl.try_send(Msg::Pong);
            }
            Frame::Control(Msg::Pong) => inner.ponged(),
            Frame::Control(Msg::Unknown) => {}
            Frame::Control(Msg::Bye { why }) => {
                *inner.goodbye.lock().unwrap_or_else(|e| e.into_inner()) = Some(why);
                break "the other side closed the connection".to_owned();
            }
            Frame::Control(msg) => match sink {
                Some(sink) if msg.transfer_id().is_some_and(|tid| of.is_none_or(|of| of == tid)) => {
                    deliver(&inner, &sink, Inbound::Msg(msg)).await;
                }
                _ => {
                    if !deliver(&inner, &events, LinkEvent::Msg(id, msg)).await {
                        break "node stopped".to_owned();
                    }
                }
            },
        }
    };
    inner.closed.send_replace(true);
    // Wake a transfer waiting on this link, and any that comes later.
    *inner.sink.lock().unwrap_or_else(|e| e.into_inner()) = Sink { ended: true, ..Default::default() };
    // What was said last is still on its way, perhaps behind file data. The
    // other side goes on sending until it has heard, and a socket that's
    // closed answers that with a reset: everything not delivered yet is lost.
    // So it's read to its end, which is when the other side has closed.
    let lingers = async {
        if inner.last_words.load(Ordering::Relaxed) {
            let mut rest = vec![0u8; 16 * 1024];
            let to_the_end = async { while matches!(rd.read(&mut rest).await, Ok(n) if n > 0) {} };
            let _ = tokio::time::timeout(LAST_WORDS, to_the_end).await;
        }
    };
    tokio::join!(events.send(LinkEvent::Closed(id, reason)), lingers).0.ok();
}

/// A short, readable reason for the log instead of raw I/O error text.
fn close_reason(e: &crate::Error) -> String {
    use std::io::ErrorKind::*;
    match e {
        crate::Error::Io(io) => match io.kind() {
            UnexpectedEof => "connection dropped".into(),
            ConnectionReset | ConnectionAborted | BrokenPipe => "connection reset".into(),
            TimedOut => "timed out".into(),
            _ => io.to_string(),
        },
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn a_link_is_given_up_only_after_fifteen_seconds_without_a_word() {
        let age = Duration::from_secs(60);
        assert!(!is_dead(true, true, age, ms(14_900)));
        assert!(is_dead(true, true, age, ms(15_000)));
        // …a new one too, and an idle one is allowed more (Mission 08 §1.8)
        assert!(!is_dead(true, true, ms(14_000), ms(14_000)));
        assert!(!is_dead(true, false, age, ms(19_000)));
        assert!(is_dead(true, false, age, IDLE_SILENCE));
    }

    #[test]
    fn with_an_older_version_a_busy_link_is_dead_after_two_and_a_half_seconds_of_quiet() {
        let age = Duration::from_secs(60);
        assert!(!is_dead(false, true, age, ms(2400)));
        assert!(is_dead(false, true, age, ms(2500)));
        assert!(!is_dead(false, false, age, ms(19_000)), "an idle link allows far longer");
        assert!(is_dead(false, false, age, IDLE_SILENCE));
    }

    #[test]
    fn with_an_older_version_a_new_link_gets_a_grace_before_silence_counts() {
        // 3 s of nothing right after connecting: not dead…
        assert!(!is_dead(false, true, ms(500), ms(3000)));
        assert!(!is_dead(false, true, GRACE, ms(30_000)), "…however long the quiet looks, until the grace is over");
        // …and after the grace the usual limit counts from its end.
        assert!(!is_dead(false, true, GRACE + ms(2400), ms(30_000)));
        assert!(is_dead(false, true, GRACE + ms(2500), ms(30_000)));
        // A peer that was heard from, then went quiet at 5 s, is dead 2.5 s on.
        assert!(!is_dead(false, true, ms(7000), ms(2400)));
        assert!(is_dead(false, true, ms(7600), ms(2600)));
    }
}
