//! One line per outage in the technical log (Mission 11 §2.8), so that the
//! next one can be explained afterwards: how long it was, what was tried and
//! what the system answered, whether the router was there, whether anything was
//! heard from the other computer, and what ended it.
//!
//! On 19 and 22 December nothing got through for two and a half minutes after
//! the Wi-Fi was back, and the log couldn't say whose fault that was: the
//! router's, the other computer's, or something on this one.

use std::collections::{BTreeMap, BTreeSet};
use std::net::{SocketAddr, SocketAddrV6};
use std::time::{Duration, Instant};

use super::{Internal, Node};
use crate::model::DeviceId;
use crate::net::dial;
use crate::net::iface::Iface;
use crate::net::link::Link;

/// The router is asked no sooner than this after a drop, and this often.
const ROUTER_AFTER: Duration = Duration::from_secs(2);
const ROUTER_EVERY: Duration = Duration::from_secs(15);
/// …and not for ever: by then it's that computer that's off, not the network that's gone.
const ROUTER_FOR: Duration = Duration::from_secs(600);
const ROUTER_WAITS: Duration = Duration::from_secs(3);
/// Nearly every router answers here, if only with "refused".
const ROUTER_PORT: u16 = 80;

/// A time without a connection to a paired computer.
#[derive(Clone, Debug)]
pub(super) struct Outage {
    since: Instant,
    /// Ithmo had only just started: there was no connection before.
    from_start: bool,
    goodbye: bool,
    tries: usize,
    addrs: BTreeSet<SocketAddr>,
    failed: BTreeMap<String, usize>,
    changes: usize,
    changed: Option<Instant>,
    router: (usize, usize),
    heard: Option<Instant>,
}

impl Outage {
    pub fn new(since: Instant, from_start: bool) -> Self {
        Self {
            since,
            from_start,
            goodbye: false,
            tries: 0,
            addrs: BTreeSet::new(),
            failed: BTreeMap::new(),
            changes: 0,
            changed: None,
            router: (0, 0),
            heard: None,
        }
    }

    fn tried(&mut self, addrs: impl Iterator<Item = SocketAddr>) {
        for addr in addrs {
            self.tries += 1;
            self.addrs.insert(addr);
        }
    }

    fn failed(&mut self, tried: &[(SocketAddr, String)]) {
        for (_, why) in tried {
            *self.failed.entry(why.clone()).or_default() += 1;
        }
    }

    /// Everything about it in one line.
    pub fn line(&self, now: Instant, ended: &str) -> String {
        let lasted = |since: Instant| took(now.saturating_duration_since(since));
        let after = |t: Instant| took(t.saturating_duration_since(self.since));
        let mut out = format!("{} without a connection", lasted(self.since));
        if self.from_start {
            out += " since the start";
        }
        if self.goodbye {
            out += " (it had said goodbye)";
        }
        out += &format!("; {}", count(self.tries, "try", "tries"));
        if self.tries > 0 {
            out += &format!(" to {}", count(self.addrs.len(), "address", "addresses"));
        }
        if !self.failed.is_empty() {
            let mut why: Vec<_> = self.failed.iter().collect();
            why.sort_by_key(|(_, n)| std::cmp::Reverse(**n));
            let why: Vec<String> = why.iter().map(|(why, n)| format!("{why} {n}×")).collect();
            out += &format!(" ({})", why.join(", "));
        }
        if let Some(t) = self.changed {
            let times = count(self.changes, "time", "times");
            out += &format!("; the network here changed {times}, last {} before the end", lasted(t));
        }
        if self.router.0 > 0 {
            out += &format!("; the router answered {} of {}", self.router.1, count(self.router.0, "time", "times"));
        }
        out += &match self.heard {
            Some(t) => format!("; first heard from it after {}", after(t)),
            None => "; nothing heard from it".into(),
        };
        out + "; ended: " + ended
    }
}

fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// "0.9 s", "19 s", "2 min 26 s", "9 h 12 min"
fn took(d: Duration) -> String {
    match d.as_secs() {
        0..10 => format!("{:.1} s", d.as_secs_f32()),
        s @ 10..60 => format!("{s} s"),
        s @ 60..3600 => format!("{} min {} s", s / 60, s % 60),
        s => format!("{} h {} min", s / 3600, s % 3600 / 60),
    }
}

/// The router of the network this computer is on.
fn router(ifaces: &[Iface]) -> Option<SocketAddr> {
    let (i, r) = ifaces.iter().find_map(|i| i.router.map(|r| (i, r)))?;
    Some(match r.ip {
        std::net::IpAddr::V6(v6) => SocketAddrV6::new(v6, ROUTER_PORT, 0, i.index).into(),
        v4 => SocketAddr::new(v4, ROUTER_PORT),
    })
}

/// Is anybody there at all? "Refused" is an answer too.
async fn answers(addr: SocketAddr) -> bool {
    use std::io::ErrorKind::{ConnectionRefused, ConnectionReset};
    match dial::dial(addr, None, ROUTER_WAITS).await {
        Ok(_) => true,
        Err(e) => matches!(e.kind(), ConnectionRefused | ConnectionReset),
    }
}

impl Node {
    /// Nothing comes from this paired computer any more, since `since`.
    pub(super) fn went_away(&mut self, id: &DeviceId, since: Instant) {
        self.lanes.entry(id.clone()).or_default().away.get_or_insert_with(|| Outage::new(since, false));
    }

    /// It said goodbye (asleep, or closed there).
    pub(super) fn went_with_goodbye(&mut self, id: &DeviceId) {
        if let Some(o) = self.lanes.get_mut(id).and_then(|l| l.away.as_mut()) {
            o.goodbye = true;
        }
    }

    pub(super) fn count_tries(&mut self, id: &DeviceId, addrs: impl Iterator<Item = SocketAddr>, now: Instant) {
        if self.link_for(id).is_none() {
            self.lanes.entry(id.clone()).or_default().away.get_or_insert_with(|| Outage::new(now, true));
        }
        if let Some(o) = self.lanes.get_mut(id).and_then(|l| l.away.as_mut()) {
            o.tried(addrs);
        }
    }

    pub(super) fn count_failed(&mut self, id: &DeviceId, tried: &[(SocketAddr, String)]) {
        if let Some(o) = self.lanes.get_mut(id).and_then(|l| l.away.as_mut()) {
            o.failed(tried);
        }
    }

    pub(super) fn count_heard(&mut self, id: &DeviceId, now: Instant) {
        if let Some(o) = self.lanes.get_mut(id).and_then(|l| l.away.as_mut()) {
            o.heard.get_or_insert(now);
        }
    }

    pub(super) fn count_change(&mut self, now: Instant) {
        for o in self.lanes.values_mut().filter_map(|l| l.away.as_mut()) {
            o.changes += 1;
            o.changed = Some(now);
        }
    }

    /// It's over: the line.
    pub(super) fn came_back(&mut self, id: &DeviceId, link: &Link, ended: Option<&str>) {
        let Some(o) = self.lanes.get_mut(id).and_then(|l| l.away.take()) else { return };
        let info = link.info();
        let ended = match ended {
            Some(how) => how.to_owned(),
            None if info.dialer => format!("a connection made here to {}", info.remote),
            None => format!("a connection made there, from {}", info.remote),
        };
        self.tech("outage", format!("{}: {}", info.hello.name, o.line(Instant::now(), &ended)));
    }

    /// Ithmo closes while something waits for a computer that's away.
    pub(super) fn closing_during_outages(&self) {
        let now = Instant::now();
        for (id, o) in self.lanes.iter().filter_map(|(id, l)| Some((id, l.away.as_ref()?))) {
            if self.under_way_with(id)
                && let Some(t) = self.store.peer(id)
            {
                self.tech(
                    "outage",
                    format!("{}: {}", t.name, o.line(now, &format!("{} closes", crate::consts::APP_NAME))),
                );
            }
        }
    }

    /// Now and then, while a transfer waits: is at least the router there?
    /// (One connection to its own address, never to anybody else's.)
    pub(super) fn ask_router(&mut self) {
        let now = Instant::now();
        let waits = self.lanes.iter().any(|(id, l)| {
            l.away
                .as_ref()
                .is_some_and(|o| (ROUTER_AFTER..ROUTER_FOR).contains(&now.saturating_duration_since(o.since)))
                && self.under_way_with(id)
        });
        let due = self.router_asked.is_none_or(|t| now.saturating_duration_since(t) >= ROUTER_EVERY);
        if !waits || !due || self.asleep() || self.offline() {
            return;
        }
        let Some(addr) = self.cfg.fault_router.or_else(|| router(&self.ifaces)) else { return };
        self.router_asked = Some(now);
        let to = self.internal_tx.clone();
        tokio::spawn(async move {
            let there = answers(addr).await;
            let _ = to.send(Internal::Router(there)).await;
        });
    }

    pub(super) fn on_router(&mut self, there: bool) {
        for o in self.lanes.values_mut().filter_map(|l| l.away.as_mut()) {
            o.router.0 += 1;
            o.router.1 += usize::from(there);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(s: &str) -> SocketAddr {
        s.parse().unwrap()
    }

    const S: Duration = Duration::from_secs(1);

    #[test]
    fn the_line_says_everything_that_could_explain_it() {
        // 22 Dec, as it should have read
        let t0 = Instant::now();
        let mut o = Outage::new(t0, false);
        let (a, b) = (at("192.168.1.10:47920"), at("[fe80::9%5]:47920"));
        for _ in 0..70 {
            o.tried([a, b].into_iter());
            o.failed(&[(a, "no answer".into()), (b, "no route (65)".into())]);
        }
        o.failed(&[(a, "host is down (64)".into())]);
        (o.changes, o.changed) = (2, Some(t0 + 19 * S));
        o.router = (10, 9);
        o.heard = Some(t0 + 163 * S);
        assert_eq!(
            o.line(t0 + 165 * S, "a connection made there, from 192.168.1.10:51000"),
            "2 min 45 s without a connection; 140 tries to 2 addresses \
             (no answer 70×, no route (65) 70×, host is down (64) 1×); \
             the network here changed 2 times, last 2 min 26 s before the end; \
             the router answered 9 of 10 times; first heard from it after 2 min 43 s; \
             ended: a connection made there, from 192.168.1.10:51000"
        );
    }

    #[test]
    fn a_short_one_is_a_short_line() {
        let t0 = Instant::now();
        let mut o = Outage::new(t0, false);
        o.tried([at("192.168.1.10:47920")].into_iter());
        assert_eq!(
            o.line(t0 + Duration::from_millis(2100), "it spoke again"),
            "2.1 s without a connection; 1 try to 1 address; nothing heard from it; ended: it spoke again"
        );
        o.goodbye = true;
        assert!(o.line(t0 + 33_120 * S, "x").starts_with("9 h 12 min without a connection (it had said goodbye); "));
        assert!(
            Outage::new(t0, true).line(t0 + 12 * S, "x").starts_with("12 s without a connection since the start; ")
        );
    }

    #[tokio::test]
    async fn refused_is_an_answer_and_silence_is_none() {
        let open = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        assert!(answers(open.local_addr().unwrap()).await, "somebody took the connection");
        let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        assert!(answers(closed).await, "refused");
    }

    #[test]
    fn the_router_is_the_one_of_the_network_this_computer_is_on() {
        use crate::net::iface::{IfaceKind, Router};
        let wifi = |router: Option<&str>| Iface {
            index: 5,
            name: "en0".into(),
            label: "Wi-Fi".into(),
            kind: IfaceKind::Wifi,
            v4: vec![("192.168.1.23".parse().unwrap(), 24)],
            v6: vec![],
            has_gateway: router.is_some(),
            is_default: true,
            router: router.map(|ip| Router { ip: ip.parse().unwrap(), hw: None }),
        };
        assert_eq!(router(&[wifi(Some("192.168.1.1"))]), Some(at("192.168.1.1:80")));
        assert_eq!(router(&[wifi(Some("fe80::1"))]), Some(at("[fe80::1%5]:80")));
        assert_eq!(router(&[wifi(None)]), None);
        assert_eq!(router(&[]), None);
    }
}
