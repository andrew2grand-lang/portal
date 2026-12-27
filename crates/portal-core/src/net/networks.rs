//! Which network this computer is on, and which of a computer's addresses
//! belong to it (Mission 11 §2.4).
//!
//! An address is only tried on its own network: the PC's address at home is a
//! stranger's computer in a café. A network is told by its router, by its
//! address and its hardware address together (every other home has a
//! 192.168.1.1). What's kept of the two is a short hash, so the list of paired
//! computers doesn't say where this one has been.
//!
//! - **On a network that can be told:** every address known for it there, the
//!   last one that worked first.
//! - **No router, or one that doesn't give its hardware address** (a cable
//!   between the two): only the last address that worked, and whatever mDNS
//!   hears.
//! - **Just joined:** the system may need a moment to learn the router's
//!   hardware address. Back at the same address behind the same router it's
//!   the same network (a Wi-Fi drop at home); anywhere else nothing is tried
//!   until it's told, for three seconds at most.

use std::cmp::Reverse;
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV6};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use super::iface::{self, Iface, IfaceKind};
use crate::store::KnownAddr;

/// How long an unknown router is waited for.
const ASKING: Duration = Duration::from_secs(3);
/// At most this many addresses are told to another computer, or taken from it.
pub const MOST_TOLD: usize = 8;

/// A network, told apart from others.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct NetId(String);

impl NetId {
    pub fn of(router: IpAddr, hw: [u8; 6]) -> NetId {
        NetId::named(&format!("{router} {hw:02x?}"))
    }

    /// By a name of its own: this computer alone ("loopback"), and in tests.
    pub fn named(name: &str) -> NetId {
        let hash = blake3::derive_key("Ithmo 2026-12 which network an address belongs to", name.as_bytes());
        NetId(hash[..8].iter().map(|b| format!("{b:02x}")).collect())
    }

    /// The addresses of this computer itself (127.0.0.1).
    pub fn loopback() -> NetId {
        NetId::named("loopback")
    }

    /// Saved by a version before Mission 11, which didn't say where an address
    /// belongs.
    pub fn from_before() -> NetId {
        NetId::named("from before Mission 11")
    }
}

/// Where this computer is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    /// On these networks, each with the interface that's on it.
    On(Vec<(u32, NetId)>),
    /// There's a router, and the system doesn't know its hardware address yet.
    Asking,
    /// No network, or one that can't be told from others.
    Unknown,
}

impl Place {
    /// The network the interface with this index is on.
    fn net(&self, index: u32) -> Option<&NetId> {
        match self {
            Place::On(nets) => nets.iter().find(|(i, _)| *i == index).map(|(_, n)| n),
            _ => None,
        }
    }
}

/// Follows where this computer is as the list of interfaces changes.
#[derive(Debug)]
pub struct Networks {
    place: Place,
    /// Since when it's been there.
    since: Instant,
    /// This computer's own addresses there.
    own: Vec<Ipv4Addr>,
    /// The last router known on each interface, and the computer's own
    /// addresses there.
    routers: HashMap<u32, (Vec<Ipv4Addr>, IpAddr, [u8; 6])>,
}

impl Networks {
    pub fn new(now: Instant) -> Self {
        Self::at(Place::Unknown, now)
    }

    /// Always here (tests, and the computer's own addresses).
    pub fn at(place: Place, now: Instant) -> Self {
        Self { place, since: now, own: Vec::new(), routers: HashMap::new() }
    }

    /// The interfaces as they are now. True: this computer is somewhere else
    /// than before, or it became clear where it is.
    pub fn look(&mut self, ifaces: &[Iface], now: Instant) -> bool {
        let mut nets = Vec::new();
        let mut asking = false;
        let mut all_own = Vec::new();
        for i in ifaces.iter().filter(|i| is_network(i)) {
            let own: Vec<Ipv4Addr> = i.v4.iter().map(|(a, _)| *a).collect();
            all_own.extend_from_slice(&own);
            let Some(router) = i.router else { continue };
            let hw = router.hw.or_else(|| {
                let (was, ip, hw) = self.routers.get(&i.index)?;
                (*was == own && *ip == router.ip && !own.is_empty()).then_some(*hw)
            });
            match hw {
                Some(hw) => {
                    self.routers.insert(i.index, (own, router.ip, hw));
                    nets.push((i.index, NetId::of(router.ip, hw)));
                }
                None => asking = true,
            }
        }
        let place = match (nets.is_empty(), asking) {
            (false, _) => Place::On(nets),
            (true, true) => Place::Asking,
            (true, false) => Place::Unknown,
        };
        // One place that can't be told from the next: another address of this
        // computer's own is all that shows it moved
        let moved = !matches!(place, Place::On(_)) && all_own != self.own;
        self.own = all_own;
        let news = self.go(place, now);
        if moved {
            self.since = now;
        }
        news
    }

    /// Now here. True: that's somewhere else.
    pub fn go(&mut self, place: Place, now: Instant) -> bool {
        if self.place == place {
            return false;
        }
        // It only became clear where this is, or there's one network more:
        // what was seen here is still here
        let still = match (&self.place, &place) {
            (Place::Asking, Place::On(_)) => true,
            (Place::On(was), Place::On(is)) => was.iter().all(|(_, n)| is.iter().any(|(_, m)| m == n)),
            _ => false,
        };
        if !still {
            self.since = now;
        }
        self.place = place;
        true
    }

    pub fn place(&self, now: Instant) -> &Place {
        match &self.place {
            Place::Asking if now.saturating_duration_since(self.since) >= ASKING => &Place::Unknown,
            place => place,
        }
    }

    /// What was seen before this was seen somewhere else.
    pub fn since(&self) -> Instant {
        self.since
    }

    /// There's a router the system may tell more about any moment.
    pub fn asking(&self, now: Instant) -> bool {
        matches!(self.place(now), Place::Asking)
    }

    /// The network that `local`, an address of this computer, is on.
    pub fn of(&self, ifaces: &[Iface], local: IpAddr) -> Option<NetId> {
        let local = local.to_canonical();
        if local.is_loopback() {
            return match &self.place {
                Place::On(nets) => nets.first().map(|(_, n)| n.clone()),
                _ => None,
            };
        }
        let on = ifaces.iter().find(|i| match local {
            IpAddr::V4(v4) => i.v4.iter().any(|(a, _)| *a == v4),
            IpAddr::V6(v6) => i.v6.contains(&v6),
        })?;
        self.place.net(on.index).cloned()
    }
}

/// An interface that puts this computer on a network others can be on too.
fn is_network(i: &Iface) -> bool {
    matches!(i.kind, IfaceKind::Wifi | IfaceKind::Ethernet | IfaceKind::Bridge)
}

/// Did the last connection to a computer run over a network that this computer
/// isn't on now? No, where either can't be told.
pub fn last_met_elsewhere(known: &[KnownAddr], place: &Place) -> bool {
    let Place::On(nets) = place else { return false };
    let last = known.iter().filter(|a| a.worked.is_some()).max_by_key(|a| a.worked).and_then(|a| a.net.as_ref());
    last.is_some_and(|last| *last != NetId::from_before() && !nets.iter().any(|(_, n)| n == last))
}

/// The addresses of `known` that may be tried from `place`: the last one that
/// worked first, then the last ones heard of. And whether the first worked.
pub fn usable(known: &[KnownAddr], place: &Place) -> (Vec<SocketAddr>, bool) {
    let before = NetId::from_before();
    let last = |of: &dyn Fn(&&KnownAddr) -> bool| {
        known.iter().filter(of).filter(|a| a.worked.is_some()).max_by_key(|a| a.worked)
    };
    let mut list: Vec<&KnownAddr> = match place {
        Place::On(nets) => known.iter().filter(|a| nets.iter().any(|(_, n)| a.net.as_ref() == Some(n))).collect(),
        Place::Asking => Vec::new(),
        // One that can't be told either, else the last that worked anywhere
        Place::Unknown => last(&|a| a.net.is_none()).or_else(|| last(&|_| true)).into_iter().collect(),
    };
    // Nothing says where the ones from before belong: the last that worked is
    // worth a try, until a connection has run over one that's known
    if list.is_empty() && matches!(place, Place::On(_)) && known.iter().all(|a| a.net.as_ref() == Some(&before)) {
        list.extend(last(&|_| true));
    }
    list.sort_by_key(|a| Reverse((a.worked, a.seen)));
    let worked = list.first().is_some_and(|a| a.worked.is_some());
    let mut out: Vec<SocketAddr> = Vec::new();
    for addr in list.iter().filter_map(|a| a.addr.parse::<SocketAddr>().ok()) {
        out.extend(scoped(addr, place));
    }
    (out, worked)
}

/// An IPv6 link-local address only means something on one interface: this
/// computer's own on that network.
fn scoped(addr: SocketAddr, place: &Place) -> Vec<SocketAddr> {
    match (addr, place) {
        (SocketAddr::V6(v6), Place::On(nets)) if iface::is_link_local(&IpAddr::V6(*v6.ip())) => {
            nets.iter().map(|(index, _)| SocketAddr::V6(SocketAddrV6::new(*v6.ip(), v6.port(), 0, *index))).collect()
        }
        (SocketAddr::V6(v6), _) if iface::is_link_local(&IpAddr::V6(*v6.ip())) => Vec::new(),
        _ => vec![addr],
    }
}

/// The addresses to tell a computer that this one talks to from `local`: that
/// interface's first, then those of the other networks it's on (an address
/// that only means something on one interface, only if it's that one).
pub fn to_tell(ifaces: &[Iface], local: IpAddr, port: u16) -> Vec<SocketAddr> {
    let local = local.to_canonical();
    let has = |i: &Iface| match local {
        IpAddr::V4(v4) => i.v4.iter().any(|(a, _)| *a == v4),
        IpAddr::V6(v6) => i.v6.contains(&v6),
    };
    let mut on: Vec<(bool, &Iface)> = ifaces.iter().filter(|i| is_network(i)).map(|i| (!has(i), i)).collect();
    on.sort_by_key(|(other, _)| *other);
    let mut out: Vec<IpAddr> = vec![local];
    for (other, i) in on {
        let all = i.v4.iter().map(|(a, _)| IpAddr::V4(*a)).chain(i.v6.iter().map(|a| IpAddr::V6(*a)));
        for ip in all.filter(|ip| !(other && iface::is_link_local(ip))) {
            if !out.contains(&ip) {
                out.push(ip);
            }
        }
    }
    out.into_iter().filter(is_reachable).take(MOST_TOLD).map(|ip| SocketAddr::new(ip, port)).collect()
}

/// Could another computer be reached here at all?
fn is_reachable(ip: &IpAddr) -> bool {
    !(ip.is_loopback() || ip.is_unspecified() || ip.is_multicast()) && *ip != IpAddr::V4(Ipv4Addr::BROADCAST)
}

/// Which of the addresses a paired computer says it has are taken: ones that
/// can be on a network of this computer's (a private address, or one that
/// starts like this computer's own). So it can't make this computer knock
/// on doors out on the internet.
pub fn taken(told: &[String], ifaces: &[Iface], loopback: bool) -> Vec<SocketAddr> {
    let near = |ip: &IpAddr| match ip.to_canonical() {
        IpAddr::V4(v4) => {
            v4.is_private()
                || v4.is_link_local()
                || ifaces.iter().any(|i| i.v4.iter().any(|(a, p)| iface::same_subnet(*a, v4, *p)))
        }
        IpAddr::V6(v6) => {
            iface::is_link_local(ip)
                || v6.is_unique_local()
                || ifaces.iter().any(|i| i.v6.iter().any(|a| a.segments()[..3] == v6.segments()[..3]))
        }
    };
    let mut out: Vec<SocketAddr> = Vec::new();
    for a in told.iter().take(4 * MOST_TOLD).filter_map(|a| a.parse::<SocketAddr>().ok()) {
        let ip = a.ip();
        let good = if loopback { ip.is_loopback() } else { is_reachable(&ip) && near(&ip) };
        if good && a.port() != 0 && !out.contains(&a) {
            out.push(a);
        }
    }
    out.truncate(MOST_TOLD);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::iface::Router;

    const HOME: [u8; 6] = [2, 0, 0, 0, 0, 1];
    const CAFE: [u8; 6] = [2, 0, 0, 0, 0, 9];

    /// The Wi-Fi, at this address, behind this router.
    fn wifi(own: &str, router: Option<(&str, Option<[u8; 6]>)>) -> Iface {
        Iface {
            index: 5,
            name: "en0".into(),
            label: "Wi-Fi".into(),
            kind: IfaceKind::Wifi,
            v4: vec![(own.parse().unwrap(), 24)],
            v6: vec!["fe80::24".parse().unwrap(), "2001:db8:1:2::24".parse().unwrap()],
            has_gateway: router.is_some(),
            is_default: true,
            router: router.map(|(ip, hw)| Router { ip: ip.parse().unwrap(), hw }),
        }
    }

    fn cable() -> Iface {
        Iface {
            index: 9,
            kind: IfaceKind::Ethernet,
            v4: vec![("169.254.3.4".parse().unwrap(), 16)],
            v6: vec!["fe80::9".parse().unwrap()],
            router: None,
            ..wifi("169.254.3.4", None)
        }
    }

    fn known(addr: &str, net: Option<&NetId>, seen: u64, worked: Option<u64>) -> KnownAddr {
        KnownAddr { addr: addr.into(), net: net.cloned(), seen, worked }
    }

    fn addr(s: &str) -> SocketAddr {
        s.parse().unwrap()
    }

    fn home() -> NetId {
        NetId::of("192.168.1.1".parse().unwrap(), HOME)
    }

    #[test]
    fn two_networks_with_the_same_router_address_are_two_networks() {
        let now = Instant::now();
        let mut n = Networks::new(now);
        assert!(n.look(&[wifi("192.168.1.24", Some(("192.168.1.1", Some(HOME))))], now));
        assert_eq!(n.place(now), &Place::On(vec![(5, home())]));
        // The same own address too, and still another place
        assert!(n.look(&[wifi("192.168.1.24", Some(("192.168.1.1", Some(CAFE))))], now));
        assert_ne!(n.place(now), &Place::On(vec![(5, home())]));
    }

    #[test]
    fn what_is_kept_of_a_network_does_not_say_which_router_it_was() {
        let kept = serde_json::to_string(&home()).unwrap();
        assert_eq!(kept.len(), 18, "{kept}");
        assert!(!kept.contains("192") && !kept.contains("02:00") && !kept.contains("020000"), "{kept}");
        assert_eq!(home(), NetId::of("192.168.1.1".parse().unwrap(), HOME), "the same again after a restart");
    }

    #[test]
    fn back_at_the_same_address_behind_the_same_router_it_is_the_same_network_at_once() {
        let now = Instant::now();
        let mut n = Networks::new(now);
        n.look(&[wifi("192.168.1.24", Some(("192.168.1.1", Some(HOME))))], now);
        // The Wi-Fi goes…
        assert!(n.look(&[], now));
        assert_eq!(n.place(now), &Place::Unknown);
        // …and comes back before the system knows the router's hardware address
        assert!(n.look(&[wifi("192.168.1.24", Some(("192.168.1.1", None)))], now));
        assert_eq!(n.place(now), &Place::On(vec![(5, home())]));
        // Learning it then changes nothing
        assert!(!n.look(&[wifi("192.168.1.24", Some(("192.168.1.1", Some(HOME))))], now));
        // …and nor does the system forgetting it for a while
        assert!(!n.look(&[wifi("192.168.1.24", Some(("192.168.1.1", None)))], now));
    }

    #[test]
    fn an_unknown_router_is_waited_for_and_then_it_is_a_network_that_cannot_be_told() {
        let now = Instant::now();
        let mut n = Networks::new(now);
        n.look(&[wifi("192.168.1.24", Some(("192.168.1.1", Some(HOME))))], now);
        // Another address of this computer's own: this may be anywhere
        n.look(&[wifi("192.168.1.77", Some(("192.168.1.1", None)))], now);
        assert_eq!(n.place(now), &Place::Asking);
        let known = [known("192.168.1.20:47920", Some(&home()), 5, Some(5))];
        assert!(usable(&known, n.place(now)).0.is_empty(), "not one try at the home address");
        assert_eq!(n.place(now + ASKING), &Place::Unknown);
        // Told after all
        assert!(n.look(&[wifi("192.168.1.77", Some(("192.168.1.1", Some(CAFE))))], now));
        assert!(usable(&known, n.place(now)).0.is_empty(), "a café with the same router address");
    }

    #[test]
    fn what_was_seen_here_counts_until_this_is_somewhere_else() {
        let begin = Instant::now();
        let at = |s: u64| begin + Duration::from_secs(s);
        let mut n = Networks::new(begin);
        n.look(&[wifi("192.168.1.24", Some(("192.168.1.1", None)))], at(10));
        n.look(&[wifi("192.168.1.24", Some(("192.168.1.1", Some(HOME))))], at(11));
        assert_eq!(n.since(), at(10), "it was here all along, only now it's clear where that is");
        let mut lan = wifi("10.0.0.7", Some(("10.0.0.1", Some(CAFE))));
        lan.index = 11;
        let home = wifi("192.168.1.24", Some(("192.168.1.1", Some(HOME))));
        n.look(&[home, lan.clone()], at(20));
        assert_eq!(n.since(), at(10), "one network more");
        n.look(&[lan], at(30));
        assert_eq!(n.since(), at(30), "home is gone");
        // A cable to another computer, and then to a third: no router says so
        n.look(&[cable()], at(40));
        assert_eq!((n.since(), n.place(at(40))), (at(40), &Place::Unknown));
        n.look(&[Iface { v4: vec![("169.254.9.9".parse().unwrap(), 16)], ..cable() }], at(50));
        assert_eq!(n.since(), at(50));
    }

    #[test]
    fn on_its_own_network_every_address_known_there_is_tried_the_last_that_worked_first() {
        let cafe = NetId::of("192.168.1.1".parse().unwrap(), CAFE);
        let all = [
            known("192.168.1.21:47920", Some(&home()), 30, None),
            known("192.168.1.20:47920", Some(&home()), 10, Some(10)),
            known("[fe80::20]:47920", Some(&home()), 40, None),
            known("192.168.1.50:47920", Some(&cafe), 50, Some(50)),
            known("169.254.7.7:47920", None, 60, Some(60)),
        ];
        let (to, worked) = usable(&all, &Place::On(vec![(5, home())]));
        assert_eq!(to, [addr("192.168.1.20:47920"), addr("[fe80::20%5]:47920"), addr("192.168.1.21:47920")]);
        assert!(worked);
        let (to, _) = usable(&all, &Place::On(vec![(5, cafe)]));
        assert_eq!(to, [addr("192.168.1.50:47920")], "and not one of home's");
        let elsewhere = NetId::named("a hotel");
        assert_eq!(usable(&all, &Place::On(vec![(5, elsewhere)])), (vec![], false));
    }

    #[test]
    fn where_the_network_cannot_be_told_only_the_last_address_that_worked_is_tried() {
        let on_the_cable = known("169.254.7.7:47920", None, 60, Some(60));
        let at_home = known("192.168.1.20:47920", Some(&home()), 90, Some(90));
        let told = known("192.168.1.21:47920", Some(&home()), 99, None);
        let all = [at_home.clone(), told.clone(), on_the_cable];
        assert_eq!(usable(&all, &Place::Unknown), (vec![addr("169.254.7.7:47920")], true), "one like this place first");
        assert_eq!(usable(&[at_home, told.clone()], &Place::Unknown), (vec![addr("192.168.1.20:47920")], true));
        assert_eq!(usable(&[told], &Place::Unknown), (vec![], false), "one that never worked isn't");
    }

    #[test]
    fn addresses_from_before_are_tried_once_and_only_until_one_is_marked() {
        let before = NetId::from_before();
        let old = ["192.168.1.8:47920", "192.168.1.20:47920"].map(|a| known(a, Some(&before), 9, Some(a.len() as u64)));
        assert_eq!(usable(&old, &Place::On(vec![(5, home())])).0, [addr("192.168.1.20:47920")]);
        assert_eq!(usable(&old, &Place::Unknown).0, [addr("192.168.1.20:47920")]);
        let mut with_one = old.to_vec();
        with_one.push(known("10.0.0.2:47920", Some(&NetId::named("office")), 20, Some(20)));
        assert!(usable(&with_one, &Place::On(vec![(5, home())])).0.is_empty());
    }

    #[test]
    fn a_computer_is_told_the_addresses_it_can_use() {
        let all = [cable(), wifi("192.168.1.24", Some(("192.168.1.1", Some(HOME))))];
        let to = to_tell(&all, "192.168.1.24".parse().unwrap(), 47920);
        let want = ["192.168.1.24:47920", "[fe80::24]:47920", "[2001:db8:1:2::24]:47920"].map(addr);
        assert_eq!(to, want, "the cable's own addresses mean nothing over the Wi-Fi");
        let over_the_cable = to_tell(&all, "fe80::9".parse().unwrap(), 47920);
        assert_eq!(over_the_cable[..2], ["[fe80::9]:47920", "169.254.3.4:47920"].map(addr));
        assert!(over_the_cable.contains(&addr("192.168.1.24:47920")), "{over_the_cable:?}");
        assert!(to_tell(&[], "127.0.0.1".parse().unwrap(), 47920).is_empty());
    }

    #[test]
    fn a_computer_cannot_send_this_one_knocking_on_the_internet() {
        let here = [wifi("192.168.1.24", None)];
        let told: Vec<String> = [
            "192.168.1.20:47920",
            "203.0.113.7:47920",        // a stranger's server
            "[2001:db8:1:7::20]:47920", // another network of the same home
            "[2606:4700::1111]:443",    // a stranger's
            "[fd00::20]:47920",
            "127.0.0.1:22",
            "255.255.255.255:47920",
            "224.0.0.251:5353",
            "192.168.1.20:0",
            "not an address",
        ]
        .map(String::from)
        .to_vec();
        let took = taken(&told, &here, false);
        assert_eq!(took, ["192.168.1.20:47920", "[2001:db8:1:7::20]:47920", "[fd00::20]:47920"].map(addr));
        let many: Vec<String> = (1..100).map(|n| format!("192.168.1.{n}:47920")).collect();
        assert_eq!(taken(&many, &here, false).len(), MOST_TOLD);
    }
}
