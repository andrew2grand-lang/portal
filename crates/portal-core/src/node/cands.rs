//! Which addresses to dial for a paired device, and in what order
//! (Mission 10 §1.4).
//!
//! Before: every path the device had been seen at, best link kind first,
//! then the addresses it connected from before, cut to the first six. A
//! flood of stale addresses (a computer that has rotated several IPv6
//! addresses, an address from an earlier network) could push the one
//! address that works off the end, and it was never tried.
//!
//! Now the age of the sighting comes first, and what must not be lost is
//! kept whatever the rest looks like:
//!
//! 1. **fresh** sightings (heard from in the last 10 s),
//! 2. the other **known** paths (heard from within the path lifetime),
//! 3. addresses it **connected from** before, most recent first;
//!
//! inside 1 and 2, by kind of link (a direct cable, Ethernet, Wi-Fi, an
//! address on no network of ours), IPv4 on a network this computer is on
//! before IPv6, and the newest first. At most `MAX` are dialled, but the
//! freshest sighting, the address that last worked and the best IPv4 on one
//! of our own networks are always among them.

use std::cmp::Reverse;
use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

use super::paths;
use crate::events::LinkKind;
use crate::net::discovery::Via;
use crate::net::iface::{self, Iface};

/// At most this many addresses are dialled at once (a quarter second apart).
pub const MAX: usize = 8;
/// A sighting this recent counts as "found just now".
pub const FRESH: Duration = Duration::from_secs(10);

/// An address the device was seen at (or connected from).
#[derive(Clone, Debug)]
pub struct Path {
    pub addr: SocketAddr,
    pub via: Via,
    pub if_index: Option<u32>,
    /// How long ago it was last seen.
    pub age: Duration,
}

/// IPv4 on a network this computer has an address on (a cable's 169.254
/// network counts: it's the interface's own).
fn on_our_network(ifaces: &[Iface], addr: &SocketAddr) -> bool {
    match addr.ip() {
        IpAddr::V4(v4) => ifaces.iter().any(|i| i.v4.iter().any(|(a, p)| iface::same_subnet(*a, v4, *p))),
        IpAddr::V6(_) => false,
    }
}

/// Worked once: a link was made from or to it.
fn worked(via: Via) -> bool {
    matches!(via, Via::Known | Via::Manual | Via::Inbound)
}

/// The addresses to dial, most promising first (see the module notes).
/// `stored`: the addresses it connected from before, most recent first.
pub fn order(paths: &[Path], stored: &[SocketAddr], ifaces: &[Iface]) -> Vec<SocketAddr> {
    type Key = (u8, (LinkKind, u8), Reverse<bool>, Duration);
    let key = |p: &Path| -> Key {
        let class = if p.age < FRESH { 0 } else { 1 };
        let kind = paths::classify(ifaces, &p.addr, None, p.if_index);
        let (kind, second) = paths::rank(kind, &p.addr);
        (class, (kind, second), Reverse(on_our_network(ifaces, &p.addr)), p.age)
    };
    let mut ranked: Vec<(&Path, Key)> = paths.iter().map(|p| (p, key(p))).collect();
    ranked.sort_by(|a, b| a.1.cmp(&b.1));
    let mut out: Vec<SocketAddr> = Vec::new();
    for (p, _) in &ranked {
        if !out.contains(&p.addr) {
            out.push(p.addr);
        }
    }
    for a in stored {
        if !out.contains(a) {
            out.push(*a);
        }
    }

    // What must survive the cut: the freshest sighting, the address that
    // last worked, and the best IPv4 on one of our own networks.
    let freshest = paths.iter().min_by_key(|p| p.age).map(|p| p.addr);
    let last_worked = paths
        .iter()
        .filter(|p| worked(p.via))
        .min_by_key(|p| p.age)
        .map(|p| p.addr)
        .or_else(|| stored.first().copied());
    let best_local_v4 = ranked
        .iter()
        .map(|(p, _)| p.addr)
        .find(|a| a.is_ipv4() && on_our_network(ifaces, a));
    let keep: Vec<SocketAddr> = [freshest, last_worked, best_local_v4].into_iter().flatten().collect();

    if out.len() > MAX {
        let mut head: Vec<SocketAddr> = out[..MAX].to_vec();
        for k in &keep {
            if head.contains(k) {
                continue;
            }
            // Take the place of the lowest-ranked one that isn't being kept.
            if let Some(slot) = head.iter().rposition(|a| !keep.contains(a)) {
                head[slot] = *k;
            }
        }
        out = head;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::iface::IfaceKind;

    fn wifi() -> Iface {
        Iface {
            index: 5,
            name: "en0".into(),
            label: "Wi-Fi".into(),
            kind: IfaceKind::Wifi,
            v4: vec![("192.168.1.24".parse().unwrap(), 24)],
            v6: vec!["2a02:8084:1:2::24".parse().unwrap()],
            has_gateway: true,
            is_default: true,
        }
    }

    fn path(addr: &str, via: Via, age_s: u64) -> Path {
        Path { addr: addr.parse().unwrap(), via, if_index: None, age: Duration::from_secs(age_s) }
    }

    fn addr(s: &str) -> SocketAddr {
        s.parse().unwrap()
    }

    #[test]
    fn a_fresh_address_on_another_subnet_beats_stale_ipv6_ones() {
        // The Mac came back at an IPv4 address on a network this PC has no
        // address on (kind "other"); its old IPv6 addresses are still in the
        // list, on the Wi-Fi's prefix. Before Mission 10 the old ones ranked
        // first by link kind, and six of them pushed the new one off the end.
        let mut paths: Vec<Path> = (1..=8)
            .map(|n| path(&format!("[2a02:8084:1:2::{n:x}]:47920"), Via::Mdns, 50 + n))
            .collect();
        paths.push(path("192.168.7.40:47920", Via::Mdns, 1));
        let order = order(&paths, &[], &[wifi()]);
        assert_eq!(order[0], addr("192.168.7.40:47920"), "{order:?}");
        assert!(order.len() <= MAX);
    }

    #[test]
    fn the_freshest_sighting_survives_any_number_of_stale_addresses() {
        let mut paths: Vec<Path> =
            (1..=12).map(|n| path(&format!("192.168.1.{}:47920", 100 + n), Via::Broadcast, 20 + n)).collect();
        paths.push(path("192.168.1.9:47920", Via::Mdns, 0));
        let stored: Vec<SocketAddr> = (1..=8).map(|n| addr(&format!("10.0.0.{n}:47920"))).collect();
        let order = order(&paths, &stored, &[wifi()]);
        assert_eq!(order.len(), MAX);
        assert_eq!(order[0], addr("192.168.1.9:47920"));
    }

    #[test]
    fn the_address_that_last_worked_is_never_cut() {
        // Twelve fresher sightings at addresses that go nowhere, and the one
        // that worked last time is only in the list of earlier connections.
        let paths: Vec<Path> =
            (1..=12).map(|n| path(&format!("192.168.1.{}:47920", 100 + n), Via::Mdns, n)).collect();
        let stored = vec![addr("172.16.4.2:47920"), addr("10.0.0.2:47920")];
        let order = order(&paths, &stored, &[wifi()]);
        assert_eq!(order.len(), MAX);
        assert!(order.contains(&addr("172.16.4.2:47920")), "{order:?}");
    }

    #[test]
    fn ipv4_on_a_network_this_computer_is_on_comes_before_ipv6_and_other_networks() {
        let paths = vec![
            path("[2a02:8084:1:2::99]:47920", Via::Mdns, 2),
            path("10.9.9.9:47920", Via::Mdns, 2),
            path("192.168.1.40:47920", Via::Mdns, 2),
        ];
        let order = order(&paths, &[], &[wifi()]);
        assert_eq!(order[0], addr("192.168.1.40:47920"), "{order:?}");
    }

    #[test]
    fn newer_sightings_come_before_older_ones_of_the_same_kind() {
        let paths = vec![
            path("192.168.1.50:47920", Via::Broadcast, 40),
            path("192.168.1.51:47920", Via::Broadcast, 3),
            path("192.168.1.52:47920", Via::Broadcast, 20),
        ];
        let order = order(&paths, &[], &[wifi()]);
        assert_eq!(order, [addr("192.168.1.51:47920"), addr("192.168.1.52:47920"), addr("192.168.1.50:47920")]);
    }

    #[test]
    fn earlier_connections_come_last_in_the_order_they_were_made_and_without_repeats() {
        let paths = vec![path("192.168.1.51:47920", Via::Mdns, 3)];
        let stored = vec![addr("192.168.1.51:47920"), addr("192.168.1.8:47920"), addr("192.168.1.7:47920")];
        let order = order(&paths, &stored, &[wifi()]);
        assert_eq!(order, [addr("192.168.1.51:47920"), addr("192.168.1.8:47920"), addr("192.168.1.7:47920")]);
    }

    #[test]
    fn nothing_known_gives_nothing_to_dial() {
        assert!(order(&[], &[], &[wifi()]).is_empty());
    }
}
