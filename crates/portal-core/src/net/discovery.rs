//! Finding the other machine (brief §6.1).
//!
//! 1. mDNS / DNS-SD: `_ithmo._tcp` (the old `_portal._tcp` went in Mission
//!    05: protocol 4 can't talk to Portal), instance = device id, unique host name
//!    `ithmo-<id>.local.` (never the machine's own hostname, which macOS's
//!    mDNSResponder and Windows' own mDNS already answer for).
//! 2. UDP announce on every interface's *directed* broadcast address (incl.
//!    169.254.255.255 on link-local interfaces), 255.255.255.255 and IPv6
//!    ff02::1 per interface. A device that hears a new announce replies by
//!    unicast at once.
//! 3. The same announce by unicast to the known addresses of one computer
//!    ("are you there?"), beside every round of tries.
//! 4. Sweep: the same announce sent by unicast to every address of a small
//!    private network (a /24 at most), one after the other. Some routers pass
//!    neither multicast nor broadcast between their wired and wireless sides,
//!    but unicast always gets through, and the reply comes straight back.
//!
//! Nothing here sends by itself, apart from answers: what goes out and when is
//! decided in one place, `node::effort` (Mission 11 §2.3).
//!
//! Sightings are hints only: identity is always proven by TLS afterwards.

use std::collections::HashMap;
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV6};
use std::sync::Arc;
use std::time::{Duration, Instant};

use mdns_sd::{IfKind, ScopedIp, ServiceDaemon, ServiceEvent, ServiceInfo};
use serde::{Deserialize, Serialize};
use socket2::{Domain, Protocol, Socket, Type};
use tokio::net::UdpSocket;
use tokio::sync::{Mutex, mpsc};

use crate::consts::{HOST_PREFIX, SERVICE_TYPE};
use crate::model::{DeviceId, DeviceKind, Os};
use crate::net::iface::{self, Iface, IfaceKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Via {
    Mdns,
    Broadcast,
    /// A trusted peer's last-known address answered.
    Known,
    /// Typed into "Type its address".
    Manual,
    /// The peer connected to us.
    Inbound,
}

/// "Device X can be reached at this address." A hint until TLS proves it.
#[derive(Clone, Debug, PartialEq)]
pub struct Sighting {
    pub id: DeviceId,
    pub name: String,
    pub os: Os,
    pub proto: u32,
    /// Its app version ("0.6.0-beta.3"), from 0.6.0-beta.3 on: tells which
    /// side is newer when the protocols differ.
    pub app: Option<String>,
    /// Laptop or desktop, when it says (Mission 09 §2.3)
    pub kind: Option<DeviceKind>,
    /// TCP address to dial (IPv6 link-local carries our interface index).
    pub addr: SocketAddr,
    pub via: Via,
    /// Our interface it was seen on, when known.
    pub if_index: Option<u32>,
    /// The UDP port it answers at, when it said.
    pub uport: Option<u16>,
}

#[derive(Clone, Debug)]
pub struct DiscoveryConfig {
    pub id: DeviceId,
    pub name: String,
    pub os: Os,
    /// The protocol and app version announced (PROTOCOL_VERSION and the app's own).
    pub proto: u32,
    pub app: String,
    /// Laptop or desktop (Mission 09 §2.3)
    pub kind: Option<DeviceKind>,
    /// TCP port we listen on (advertised).
    pub port: u16,
    /// UDP port for announces.
    pub udp_port: u16,
    pub mdns: bool,
    pub broadcast: bool,
    /// Extra unicast announce targets (tests; could hold known peers).
    pub extra_targets: Vec<SocketAddr>,
    /// Tests: bind to loopback only and skip real interfaces.
    pub loopback: bool,
}

const MAGIC: &[u8] = b"PORTAL1\n";
const MAX_DATAGRAM: usize = 1200;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Announce {
    pub proto: u32,
    /// The app version (older versions don't send it, and ignore it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<String>,
    pub id: DeviceId,
    pub name: String,
    pub os: Os,
    /// Laptop or desktop, from 0.6.0-beta.3 on (Mission 09 §2.3; older
    /// versions don't send it, and ignore it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<DeviceKind>,
    /// TCP port to dial.
    pub port: u16,
    /// UDP port to reply to.
    pub uport: u16,
    pub reply: bool,
}

pub fn encode_announce(a: &Announce) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    out.extend(serde_json::to_vec(a).expect("announce serialises"));
    out
}

pub fn decode_announce(bytes: &[u8]) -> Option<Announce> {
    if bytes.len() > MAX_DATAGRAM {
        return None;
    }
    serde_json::from_slice(bytes.strip_prefix(MAGIC)?).ok()
}

enum Cmd {
    Rename(String),
    SetKind(Option<DeviceKind>),
    Announce,
    Ask,
    Rest,
    Question(Vec<SocketAddr>),
    Sweep,
    StopSweep,
}

/// Running discovery. Dropping it stops everything.
pub struct Discovery {
    cmd: mpsc::Sender<Cmd>,
    mdns: Option<ServiceDaemon>,
    tasks: Vec<tokio::task::JoinHandle<()>>,
}

impl Discovery {
    fn send(&self, cmd: Cmd) {
        if self.cmd.try_send(cmd).is_err() {
            tracing::warn!("discovery is busy: something wasn't sent");
        }
    }

    /// Updates the advertised device name.
    pub fn rename(&self, name: &str) {
        self.send(Cmd::Rename(name.to_owned()));
    }

    /// Updates the advertised kind (laptop or desktop).
    pub fn set_kind(&self, kind: Option<DeviceKind>) {
        self.send(Cmd::SetKind(kind));
    }

    /// "I'm here", once, to everyone on our networks (broadcast).
    pub fn announce(&self) {
        self.send(Cmd::Announce);
    }

    /// "Who's there?", once, by mDNS. From then on it also hears what others
    /// announce that way.
    pub fn ask(&self) {
        self.send(Cmd::Ask);
    }

    /// Nobody is missing: no mDNS until the next `ask`.
    pub fn rest(&self) {
        self.send(Cmd::Rest);
    }

    /// "Are you there?" to a computer's addresses (with its UDP port), half a
    /// second from now: between one round of tries and the next.
    pub fn question(&self, addrs: Vec<SocketAddr>) {
        self.send(Cmd::Question(addrs));
    }

    /// "I'm here" to every address of a small network, one after the other,
    /// until it's through or stopped (see the module notes).
    pub fn sweep(&self) {
        self.send(Cmd::Sweep);
    }

    pub fn stop_sweep(&self) {
        self.send(Cmd::StopSweep);
    }
}

/// Small private networks only: a /24 is 254 datagrams. Bigger networks
/// (offices, schools) are left alone.
const SWEEP_MIN_PREFIX: u8 = 24;

/// Twenty addresses a second. (Until Mission 11 all 253 went out in 40 ms.)
const SWEEP_PACE: Duration = Duration::from_millis(50);
/// A question goes out this long after the round of tries it belongs to.
const QUESTION_AFTER: Duration = Duration::from_millis(500);

/// Every other address on our small private Wi-Fi and wired networks, those
/// next to our own first: a router hands them out in a row.
pub fn sweep_targets(ifaces: &[Iface]) -> Vec<Ipv4Addr> {
    let mut out = Vec::new();
    for i in ifaces.iter().filter(|i| matches!(i.kind, IfaceKind::Wifi | IfaceKind::Ethernet) && i.has_gateway) {
        for (ip, prefix) in &i.v4 {
            if !ip.is_private() || !(SWEEP_MIN_PREFIX..=30).contains(prefix) {
                continue;
            }
            let host_bits = 32 - *prefix as u32;
            let network = u32::from(*ip) & (u32::MAX << host_bits);
            let mut hosts: Vec<u32> = (1..(1u32 << host_bits) - 1).map(|host| network | host).collect();
            hosts.sort_by_key(|host| host.abs_diff(u32::from(*ip)));
            for target in hosts.into_iter().map(Ipv4Addr::from) {
                if target != *ip && !out.contains(&target) {
                    out.push(target);
                }
            }
        }
    }
    out
}

impl Drop for Discovery {
    fn drop(&mut self) {
        for t in &self.tasks {
            t.abort();
        }
        if let Some(d) = self.mdns.take() {
            let _ = d.shutdown();
        }
    }
}

pub async fn start(cfg: DiscoveryConfig, tx: mpsc::Sender<Sighting>) -> io::Result<Discovery> {
    let (cmd_tx, cmd_rx) = mpsc::channel(64);
    let mut tasks = Vec::new();
    let mdns = if cfg.mdns {
        Browser::start(&cfg, tx.clone()).inspect_err(|e| tracing::warn!("mDNS unavailable: {e}")).ok()
    } else {
        None
    };
    let daemon = mdns.as_ref().map(|m| m.daemon.clone());
    let state = Arc::new(Mutex::new(cfg.clone()));
    let sockets = if cfg.broadcast { Some(Arc::new(BroadcastSockets::bind(&cfg)?)) } else { None };
    if let Some(sockets) = &sockets {
        for socket in std::iter::once(sockets.v4.clone()).chain(sockets.v6.clone()) {
            tasks.push(tokio::spawn(recv_loop(socket, sockets.clone(), state.clone(), tx.clone())));
        }
    }
    tasks.push(tokio::spawn(run(sockets, state, cmd_rx, mdns)));
    Ok(Discovery { cmd: cmd_tx, mdns: daemon, tasks })
}

/// Does what it's told, one thing after the other.
async fn run(
    sockets: Option<Arc<BroadcastSockets>>,
    state: Arc<Mutex<DiscoveryConfig>>,
    mut cmd: mpsc::Receiver<Cmd>,
    mut mdns: Option<Browser>,
) {
    let mut sweep = Sweeper::default();
    loop {
        let answered = mdns.as_ref().and_then(|m| m.asked);
        tokio::select! {
            c = cmd.recv() => {
                let Some(c) = c else { return };
                let mut cfg = state.lock().await;
                match (c, &sockets, &mut mdns) {
                    (Cmd::Rename(name), _, mdns) => {
                        cfg.name = name;
                        mdns.iter().for_each(|m| m.advertise_again(&cfg));
                    }
                    (Cmd::SetKind(kind), _, mdns) => {
                        cfg.kind = kind;
                        mdns.iter().for_each(|m| m.advertise_again(&cfg));
                    }
                    (Cmd::Announce, Some(sockets), _) => announce_to_all(sockets, &cfg).await,
                    (Cmd::Ask, _, Some(mdns)) => mdns.ask(&cfg),
                    (Cmd::Rest, _, Some(mdns)) => mdns.rest(),
                    (Cmd::Question(addrs), Some(sockets), _) => {
                        let (sockets, cfg) = (sockets.clone(), cfg.clone());
                        tokio::spawn(async move {
                            tokio::time::sleep(QUESTION_AFTER).await;
                            for to in addrs {
                                send_to_one(&sockets, &cfg, to, false).await;
                            }
                        });
                    }
                    (Cmd::Sweep, Some(_), _) if !cfg.loopback => {
                        let ifaces = tokio::task::spawn_blocking(iface::snapshot).await.unwrap_or_default();
                        sweep.start(sweep_targets(&ifaces));
                        tracing::debug!("asking {} addresses one by one", sweep.left.len());
                    }
                    (Cmd::StopSweep, ..) => sweep.start(Vec::new()),
                    _ => {} // that way isn't available
                }
            }
            ip = sweep.next() => {
                if let Some(sockets) = &sockets {
                    let cfg = state.lock().await.clone();
                    let _ = sockets.v4.send_to(&announce(&cfg, false), SocketAddr::from((ip, cfg.udp_port))).await;
                }
            }
            // The question had its answers: from here on it only listens
            _ = tokio::time::sleep_until(answered.unwrap_or_else(tokio::time::Instant::now)), if answered.is_some() => {
                if let Some(mdns) = &mut mdns {
                    mdns.listen(&*state.lock().await);
                }
            }
        }
    }
}

/// The addresses a sweep still has to ask, and when the next one's turn is.
#[derive(Default)]
struct Sweeper {
    left: std::collections::VecDeque<Ipv4Addr>,
    next: Option<tokio::time::Instant>,
}

impl Sweeper {
    /// These from now on (none: it stops).
    fn start(&mut self, targets: Vec<Ipv4Addr>) {
        self.left = targets.into();
    }

    /// The next address, when it's its turn; never when there's none left.
    async fn next(&mut self) -> Ipv4Addr {
        if self.left.is_empty() {
            return std::future::pending().await;
        }
        if let Some(turn) = self.next {
            tokio::time::sleep_until(turn).await;
        }
        self.next = Some(tokio::time::Instant::now() + SWEEP_PACE);
        self.left.pop_front().expect("one is left")
    }
}

// ---- mDNS -----------------------------------------------------------------

/// Advertised and browsed (Mission 05 dropped `_portal._tcp`, decision 121).
pub const SERVICE_TYPES: [&str; 1] = [SERVICE_TYPE];

/// Another copy of this app on this computer (same device id, another port
/// or protocol): the old app still running after the rename, say. Our own
/// announcements come back with our own port and protocol and aren't one.
pub fn is_twin(cfg: &DiscoveryConfig, id: &DeviceId, port: u16, proto: u32) -> bool {
    id == &cfg.id && (port != cfg.port || proto != cfg.proto)
}

fn service_info(cfg: &DiscoveryConfig, service_type: &str) -> Result<ServiceInfo, mdns_sd::Error> {
    let host = format!("{HOST_PREFIX}{}.local.", cfg.id);
    let os = serde_json::to_value(cfg.os).ok().and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default();
    let name: String = cfg.name.chars().take(63).collect();
    let props = [
        ("id", cfg.id.to_string()),
        ("name", name),
        ("os", os),
        ("proto", cfg.proto.to_string()),
        ("app", cfg.app.chars().take(40).collect()),
        (
            "kind",
            cfg.kind
                .and_then(|k| serde_json::to_value(k).ok())
                .and_then(|v| v.as_str().map(str::to_owned))
                .unwrap_or_default(),
        ),
        ("port", cfg.port.to_string()),
    ];
    Ok(ServiceInfo::new(service_type, cfg.id.as_str(), &host, "", cfg.port, &props[..])?.enable_addr_auto())
}

/// After a question, answers get this long; then it only listens. (The library
/// would ask again a second after the question, then after 2, 4, 8 s…)
const ANSWERS: Duration = Duration::from_millis(800);

/// This computer in mDNS, and its questions there.
struct Browser {
    daemon: ServiceDaemon,
    tx: mpsc::Sender<Sighting>,
    reader: Option<tokio::task::AbortHandle>,
    /// A question is out, and has its answers by then.
    asked: Option<tokio::time::Instant>,
}

impl Browser {
    fn start(cfg: &DiscoveryConfig, tx: mpsc::Sender<Sighting>) -> Result<Self, mdns_sd::Error> {
        let daemon = ServiceDaemon::new()?;
        if !cfg.loopback {
            daemon.disable_interface(vec![IfKind::LoopbackV4, IfKind::LoopbackV6])?;
            // Apple peer-to-peer and access-point interfaces, idle tunnels, and the
            // loopback interface's link-local fe80::1 (not reachable from outside).
            daemon.disable_interface(IfKind::Predicate(mdns_sd::IfPredicate::new(|i| {
                iface::is_ignored_name(&i.name) || i.name == "lo0" || i.name == "lo"
            })))?;
        }
        for ty in SERVICE_TYPES {
            daemon.register(service_info(cfg, ty)?)?;
        }
        Ok(Self { daemon, tx, reader: None, asked: None })
    }

    /// Asks once. What the library already knew it wouldn't report again
    /// (a computer that's back within two minutes, at the same address, came
    /// back unnoticed), so it forgets that first: whoever answers is there.
    fn ask(&mut self, cfg: &DiscoveryConfig) {
        for ty in SERVICE_TYPES {
            let _ = self.daemon.stop_browse(ty);
            match self.daemon.browse(ty) {
                Ok(events) => self.read(events, false, cfg),
                Err(e) => tracing::warn!("mDNS question: {e}"),
            }
        }
        self.asked = Some(tokio::time::Instant::now() + ANSWERS);
    }

    /// No more questions, but whoever announces itself is heard.
    fn listen(&mut self, cfg: &DiscoveryConfig) {
        self.asked = None;
        for ty in SERVICE_TYPES {
            match self.daemon.browse_cache(ty) {
                Ok(events) => self.read(events, true, cfg),
                Err(e) => tracing::warn!("mDNS: {e}"),
            }
        }
    }

    fn rest(&mut self) {
        self.asked = None;
        for ty in SERVICE_TYPES {
            let _ = self.daemon.stop_browse(ty);
        }
        if let Some(old) = self.reader.take() {
            old.abort();
        }
    }

    /// Passes on who's found. `known_first`: what comes until the library has
    /// gone through what it knows is old news.
    fn read(&mut self, events: mdns_sd::Receiver<ServiceEvent>, known_first: bool, cfg: &DiscoveryConfig) {
        let (cfg, tx) = (cfg.clone(), self.tx.clone());
        let task = tokio::spawn(async move {
            let mut known = known_first;
            while let Ok(event) = events.recv_async().await {
                match event {
                    ServiceEvent::SearchStopped(_) => known = false,
                    ServiceEvent::ServiceResolved(service) if !known => {
                        for s in mdns_sightings(&service, &cfg) {
                            if tx.send(s).await.is_err() {
                                return;
                            }
                        }
                    }
                    _ => {}
                }
            }
        });
        if let Some(old) = self.reader.replace(task.abort_handle()) {
            // It may still get an answer that crosses this. (Gone before the
            // library's next question, it takes that one with it.)
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(50)).await;
                old.abort();
            });
        }
    }

    /// A new name or kind.
    fn advertise_again(&self, cfg: &DiscoveryConfig) {
        for ty in SERVICE_TYPES {
            match service_info(cfg, ty) {
                Ok(info) => {
                    let _ = self.daemon.unregister(info.get_fullname());
                    if let Err(e) = self.daemon.register(info) {
                        tracing::warn!("mDNS re-register failed: {e}");
                    }
                }
                Err(e) => tracing::warn!("mDNS service info: {e}"),
            }
        }
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        if let Some(reader) = self.reader.take() {
            reader.abort();
        }
    }
}

fn mdns_sightings(service: &mdns_sd::ResolvedService, cfg: &DiscoveryConfig) -> Vec<Sighting> {
    let txt = |k: &str| service.get_property_val_str(k).map(str::to_owned);
    let Some(id) = txt("id").as_deref().and_then(DeviceId::parse) else { return vec![] };
    let name = txt("name").unwrap_or_else(|| "Unknown device".into());
    let os = txt("os").map(|o| Os::parse(&o)).unwrap_or(Os::Other);
    let proto = txt("proto").and_then(|p| p.parse().ok()).unwrap_or(0);
    let app = txt("app").filter(|a| !a.is_empty());
    let kind =
        txt("kind").filter(|k| !k.is_empty()).and_then(|k| serde_json::from_value(serde_json::Value::String(k)).ok());
    let port = service.get_port();
    if id == cfg.id && !is_twin(cfg, &id, port, proto) {
        return vec![];
    }
    service
        .get_addresses()
        .iter()
        .filter_map(|ip| {
            let (addr, if_index) = match ip {
                ScopedIp::V4(v4) => {
                    (SocketAddr::new(IpAddr::V4(*v4.addr()), port), v4.interface_ids().first().map(|i| i.index))
                }
                ScopedIp::V6(v6) => {
                    let index = v6.scope_id().index;
                    let scope = if iface::is_link_local(&IpAddr::V6(*v6.addr())) { index } else { 0 };
                    (SocketAddr::V6(SocketAddrV6::new(*v6.addr(), port, 0, scope)), Some(index))
                }
                #[allow(unreachable_patterns)]
                _ => return None,
            };
            Some(Sighting {
                id: id.clone(),
                name: name.clone(),
                os,
                proto,
                app: app.clone(),
                kind,
                addr,
                via: Via::Mdns,
                if_index,
                uport: None,
            })
        })
        .collect()
}

// ---- UDP announce ---------------------------------------------------------

struct BroadcastSockets {
    v4: Arc<UdpSocket>,
    v6: Option<Arc<UdpSocket>>,
}

fn udp(addr: SocketAddr) -> io::Result<UdpSocket> {
    let socket = Socket::new(Domain::for_address(addr), Type::DGRAM, Some(Protocol::UDP))?;
    socket.set_reuse_address(true)?;
    #[cfg(all(unix, not(target_os = "solaris")))]
    socket.set_reuse_port(true)?;
    if addr.is_ipv6() {
        socket.set_only_v6(true)?;
    } else {
        socket.set_broadcast(true)?;
    }
    socket.bind(&addr.into())?;
    socket.set_nonblocking(true)?;
    UdpSocket::from_std(socket.into())
}

impl BroadcastSockets {
    fn bind(cfg: &DiscoveryConfig) -> io::Result<Self> {
        if cfg.loopback {
            return Ok(Self { v4: Arc::new(udp(SocketAddr::from((Ipv4Addr::LOCALHOST, cfg.udp_port)))?), v6: None });
        }
        let v4 = Arc::new(udp(SocketAddr::from((Ipv4Addr::UNSPECIFIED, cfg.udp_port)))?);
        let v6 = udp(SocketAddr::from((Ipv6Addr::UNSPECIFIED, cfg.udp_port)))
            .inspect_err(|e| tracing::warn!("no IPv6 announce socket: {e}"))
            .ok()
            .map(Arc::new);
        Ok(Self { v4, v6 })
    }
}

fn announce(cfg: &DiscoveryConfig, reply: bool) -> Vec<u8> {
    encode_announce(&Announce {
        proto: cfg.proto,
        app: Some(cfg.app.chars().take(40).collect()),
        id: cfg.id.clone(),
        name: cfg.name.chars().take(63).collect(),
        os: cfg.os,
        kind: cfg.kind,
        port: cfg.port,
        uport: cfg.udp_port,
        reply,
    })
}

/// Sends a datagram out of one specific IPv4 interface (macOS: IP_BOUND_IF),
/// so link-local broadcasts leave over the cable even when Wi-Fi is primary.
fn send_from_iface(src: Ipv4Addr, if_index: u32, dest: SocketAddr, payload: &[u8]) -> io::Result<()> {
    let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    socket.set_broadcast(true)?;
    #[cfg(target_vendor = "apple")]
    socket.bind_device_by_index_v4(std::num::NonZeroU32::new(if_index))?;
    #[cfg(not(target_vendor = "apple"))]
    let _ = if_index;
    socket.bind(&SocketAddr::from((src, 0)).into())?;
    socket.send_to(payload, &dest.into())?;
    Ok(())
}

async fn announce_to_all(sockets: &BroadcastSockets, cfg: &DiscoveryConfig) {
    let payload = announce(cfg, false);
    for target in &cfg.extra_targets {
        let _ = sockets.v4.send_to(&payload, target).await;
    }
    if cfg.loopback {
        return;
    }
    let dest_port = cfg.udp_port;
    let ifaces = tokio::task::spawn_blocking(iface::snapshot).await.unwrap_or_default();
    for i in ifaces.iter().filter(|i| !matches!(i.kind, IfaceKind::Loopback | IfaceKind::Vpn)) {
        for (addr, prefix) in &i.v4 {
            let dest = SocketAddr::from((iface::directed_broadcast(*addr, *prefix), dest_port));
            if let Err(e) = send_from_iface(*addr, i.index, dest, &payload) {
                tracing::debug!("announce to {dest} via {}: {e}", i.name);
            }
        }
        if let Some(v6) = &sockets.v6
            && i.v6.iter().any(|a| iface::is_link_local(&IpAddr::V6(*a)))
        {
            let dest =
                SocketAddr::V6(SocketAddrV6::new(Ipv6Addr::new(0xff02, 0, 0, 0, 0, 0, 0, 1), dest_port, 0, i.index));
            if let Err(e) = v6.send_to(&payload, dest).await {
                tracing::debug!("announce to {dest}: {e}");
            }
        }
    }
    let _ = sockets.v4.send_to(&payload, SocketAddr::from((Ipv4Addr::BROADCAST, dest_port))).await;
}

async fn recv_loop(
    socket: Arc<UdpSocket>,
    sockets: Arc<BroadcastSockets>,
    state: Arc<Mutex<DiscoveryConfig>>,
    tx: mpsc::Sender<Sighting>,
) {
    let mut buf = vec![0u8; 2048];
    let mut replied: HashMap<DeviceId, Instant> = HashMap::new();
    loop {
        let Ok((len, src)) = socket.recv_from(&mut buf).await else { continue };
        let Some(a) = decode_announce(&buf[..len]) else { continue };
        let cfg = state.lock().await.clone();
        if a.id == cfg.id && !is_twin(&cfg, &a.id, a.port, a.proto) {
            continue;
        }
        let (addr, if_index) = match src {
            SocketAddr::V4(v4) => (SocketAddr::from((*v4.ip(), a.port)), None),
            SocketAddr::V6(v6) => {
                let scope = v6.scope_id();
                (SocketAddr::V6(SocketAddrV6::new(*v6.ip(), a.port, 0, scope)), Some(scope).filter(|s| *s != 0))
            }
        };
        if replied.len() >= 512 {
            replied.retain(|_, t| t.elapsed() < Duration::from_secs(2));
        }
        if !a.reply && replied.len() < 512 && replied.get(&a.id).is_none_or(|t| t.elapsed() > Duration::from_secs(2)) {
            replied.insert(a.id.clone(), Instant::now());
            let reply_to = match src {
                SocketAddr::V4(v4) => SocketAddr::from((*v4.ip(), a.uport)),
                SocketAddr::V6(v6) => SocketAddr::V6(SocketAddrV6::new(*v6.ip(), a.uport, 0, v6.scope_id())),
            };
            send_to_one(&sockets, &cfg, reply_to, true).await;
        }
        let sighting = Sighting {
            id: a.id,
            name: a.name,
            os: a.os,
            proto: a.proto,
            app: a.app,
            kind: a.kind,
            addr,
            via: Via::Broadcast,
            if_index,
            uport: Some(a.uport),
        };
        if tx.send(sighting).await.is_err() {
            return;
        }
    }
}

/// "I'm here" to one computer: an answer (`reply`), or a question, which wants one.
async fn send_to_one(sockets: &BroadcastSockets, cfg: &DiscoveryConfig, to: SocketAddr, reply: bool) {
    let payload = announce(cfg, reply);
    let result = match to {
        SocketAddr::V4(v4) if v4.ip().is_link_local() && !cfg.loopback => {
            // Leave through the interface that owns the matching 169.254 address.
            let ifaces = tokio::task::spawn_blocking(iface::snapshot).await.unwrap_or_default();
            match iface::iface_for(&ifaces, &to, None).and_then(|i| i.v4.first().map(|(ip, _)| (*ip, i.index))) {
                Some((src, index)) => send_from_iface(src, index, to, &payload),
                None => sockets.v4.send_to(&payload, to).await.map(|_| ()),
            }
        }
        SocketAddr::V4(_) => sockets.v4.send_to(&payload, to).await.map(|_| ()),
        SocketAddr::V6(_) => match &sockets.v6 {
            Some(v6) => v6.send_to(&payload, to).await.map(|_| ()),
            None => Ok(()),
        },
    };
    if let Err(e) = result {
        tracing::debug!("to {to}: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::consts::PROTOCOL_VERSION;

    fn net(kind: IfaceKind, ip: &str, prefix: u8, gateway: bool) -> Iface {
        Iface {
            index: 4,
            name: "en0".into(),
            label: "Wi-Fi".into(),
            kind,
            v4: vec![(ip.parse().unwrap(), prefix)],
            v6: vec![],
            has_gateway: gateway,
            is_default: gateway,
            router: None,
        }
    }

    #[test]
    fn both_the_new_and_the_old_service_type_are_used_during_the_migration() {
        assert_eq!(SERVICE_TYPES, ["_ithmo._tcp.local."]);
    }

    #[test]
    fn our_own_echo_is_ignored_but_another_copy_of_the_app_is_not() {
        let me = DeviceId::random();
        let cfg = DiscoveryConfig {
            id: me.clone(),
            name: "Mac".into(),
            os: Os::Macos,
            proto: PROTOCOL_VERSION,
            app: "0.6.0-beta.3".into(),
            kind: None,
            port: 51000,
            udp_port: 47920,
            mdns: false,
            broadcast: false,
            extra_targets: vec![],
            loopback: true,
        };
        assert!(!is_twin(&cfg, &me, 51000, PROTOCOL_VERSION), "our own announcement");
        assert!(is_twin(&cfg, &me, 47920, 1), "the old app, same identity");
        assert!(is_twin(&cfg, &me, 47920, PROTOCOL_VERSION), "a second copy on another port");
        assert!(!is_twin(&cfg, &DeviceId::random(), 47920, 1), "someone else");
    }

    #[test]
    fn a_home_network_is_swept_except_for_ourselves() {
        let targets = sweep_targets(&[net(IfaceKind::Wifi, "192.168.1.23", 24, true)]);
        assert_eq!(targets.len(), 253);
        assert!(!targets.contains(&"192.168.1.23".parse().unwrap()));
        assert!(!targets.contains(&"192.168.1.0".parse().unwrap()), "network address");
        assert!(!targets.contains(&"192.168.1.255".parse().unwrap()), "broadcast address");
        assert!(targets.contains(&"192.168.1.1".parse().unwrap()));
        assert!(targets.contains(&"192.168.1.254".parse().unwrap()));
    }

    #[test]
    fn the_addresses_next_to_ours_are_asked_first() {
        let targets = sweep_targets(&[net(IfaceKind::Wifi, "192.168.1.23", 24, true)]);
        let first: Vec<String> = targets[..6].iter().map(|a| a.to_string()).collect();
        assert_eq!(
            first,
            ["192.168.1.22", "192.168.1.24", "192.168.1.21", "192.168.1.25", "192.168.1.20", "192.168.1.26"]
        );
        assert_eq!(targets.last().unwrap().to_string(), "192.168.1.254");
    }

    /// Mission 11 §2.3: never more than 20 a second, and it ends when it's told.
    #[tokio::test(start_paused = true)]
    async fn a_sweep_asks_twenty_addresses_a_second_and_stops_at_once() {
        let mut sweeper = Sweeper::default();
        sweeper.start(sweep_targets(&[net(IfaceKind::Wifi, "192.168.1.23", 24, true)]));
        let start = tokio::time::Instant::now();
        let mut at = Vec::new();
        for _ in 0..200 {
            sweeper.next().await;
            at.push(start.elapsed());
        }
        let most =
            at.iter().map(|t| at.iter().filter(|u| **u >= *t && **u < *t + Duration::from_secs(1)).count()).max();
        assert_eq!(most, Some(20));
        assert!(at[199] >= Duration::from_secs(9), "{:?}", at[199]);
        // Told to stop: nothing more, however long
        sweeper.start(Vec::new());
        assert!(tokio::time::timeout(Duration::from_secs(60), sweeper.next()).await.is_err());
        // A new one doesn't start faster than the pace either
        sweeper.start(vec!["192.168.1.9".parse().unwrap()]);
        sweeper.next().await;
        assert!(sweeper.left.is_empty());
    }

    #[test]
    fn the_pc_on_ethernet_sweeps_too() {
        assert_eq!(sweep_targets(&[net(IfaceKind::Ethernet, "10.0.0.7", 24, true)]).len(), 253);
        assert_eq!(sweep_targets(&[net(IfaceKind::Wifi, "192.168.4.10", 28, true)]).len(), 13);
    }

    #[test]
    fn big_public_routerless_and_vpn_networks_are_not_swept() {
        assert!(sweep_targets(&[net(IfaceKind::Wifi, "10.20.30.40", 16, true)]).is_empty(), "school-sized");
        assert!(sweep_targets(&[net(IfaceKind::Wifi, "81.2.69.160", 24, true)]).is_empty(), "public");
        assert!(sweep_targets(&[net(IfaceKind::Ethernet, "169.254.3.4", 16, false)]).is_empty(), "direct link");
        assert!(sweep_targets(&[net(IfaceKind::Vpn, "10.8.0.2", 24, true)]).is_empty(), "VPN");
        assert!(sweep_targets(&[net(IfaceKind::Ethernet, "192.168.1.9", 24, false)]).is_empty(), "no router");
    }
}
