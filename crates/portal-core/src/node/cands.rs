//! Which addresses to dial for a paired device, and in what order
//! (Mission 10 §1.4).
//!
//! Before: every path the device had been seen at, best link kind first,
//! then the addresses it connected from before, cut to the first six. A
//! flood of stale addresses (a computer that has rotated several IPv6
//! addresses, an address from an earlier network) could push the one
//! address that works off the end, and it was never tried.
//!
//! Now what must not be lost is kept whatever the rest looks like. In this
//! order (Mission 11 §2.4), each a quarter second after the one before:
//!
//! 1. the address that **last worked** on this network,
//! 2. **fresh** sightings (heard from in the last 10 s),
//! 3. the others **known** for this network (it told them itself, or a
//!    connection ran over them), the last heard of first,
//! 4. older sightings (from within the path lifetime);
//!
//! inside 2 and 4, by kind of link (a direct cable, Ethernet, Wi-Fi, an
//! address on no network of ours), IPv4 on a network this computer is on
//! before IPv6, and the newest first. At most `MAX` are dialled, but the
//! address that last worked, the freshest sighting and the best IPv4 on one
//! of our own networks are always among them. (Which addresses belong to this
//! network: `net::networks`.)

use std::cmp::Reverse;
use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

use super::paths;
use crate::events::LinkKind;
use crate::net::iface::{self, Iface};

/// At most this many addresses are dialled at once (a quarter second apart).
pub const MAX: usize = 8;
/// A sighting this recent counts as "found just now".
pub const FRESH: Duration = Duration::from_secs(10);

/// An address the device was seen at (or connected from).
#[derive(Clone, Debug)]
pub struct Path {
    pub addr: SocketAddr,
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

/// The addresses to dial, most promising first (see the module notes).
/// `known`: the stored ones that belong to this network, the last heard of
/// first; `worked`: the first of them is the one that last worked.
pub fn order(paths: &[Path], known: &[SocketAddr], worked: bool, ifaces: &[Iface]) -> Vec<SocketAddr> {
    type Key = ((LinkKind, u8), Reverse<bool>, Duration);
    // IPv6 is switched off here: no such address can be reached from this computer, and each
    // try would only be another "no route" (1,374 of them in the owner's PC's logs, Mission 12 §2)
    let v4_only = ifaces.iter().any(|i| !i.v4.is_empty()) && ifaces.iter().all(|i| i.v6.is_empty());
    let can = |a: &SocketAddr| crate::was("2v6") || !(v4_only && a.is_ipv6());
    let paths: Vec<&Path> = paths.iter().filter(|p| can(&p.addr)).collect();
    let known: Vec<SocketAddr> = known.iter().copied().filter(can).collect();
    let key = |p: &Path| -> Key {
        let kind = paths::classify(ifaces, &p.addr, None, p.if_index);
        (paths::rank(kind, &p.addr), Reverse(on_our_network(ifaces, &p.addr)), p.age)
    };
    let mut ranked: Vec<(&Path, Key)> = paths.iter().map(|p| (*p, key(p))).collect();
    ranked.sort_by_key(|a| a.1);
    let (fresh, older): (Vec<_>, Vec<_>) = ranked.iter().map(|(p, _)| *p).partition(|p| p.age < FRESH);
    let last_worked = known.first().filter(|_| worked).copied();

    let mut out: Vec<SocketAddr> = Vec::new();
    let all = last_worked.into_iter().chain(fresh.iter().map(|p| p.addr)).chain(known.iter().copied());
    for a in all.chain(older.iter().map(|p| p.addr)) {
        if !out.contains(&a) {
            out.push(a);
        }
    }

    // What must survive the cut.
    let freshest = paths.iter().min_by_key(|p| p.age).map(|p| p.addr);
    let best_local_v4 = ranked.iter().map(|(p, _)| p.addr).find(|a| a.is_ipv4() && on_our_network(ifaces, a));
    let keep: Vec<SocketAddr> = [last_worked, freshest, best_local_v4].into_iter().flatten().collect();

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
            router: None,
        }
    }

    /// The owner's PC: its Wi-Fi has no IPv6 address at all, not even the one every card gives itself.
    #[test]
    fn without_ipv6_here_no_ipv6_address_is_tried() {
        let told = [addr("[fe80::9%5]:47920"), addr("[fd00:1:2:3::9]:47920"), addr("192.168.1.9:47920")];
        let paths = [path("[2a02:8084:1:2::9]:47920", 1), path("192.168.1.9:47920", 3)];
        let v4_only = Iface { v6: vec![], ..wifi() };
        assert_eq!(order(&paths, &told, true, &[v4_only]), [addr("192.168.1.9:47920")]);
        assert_eq!(order(&paths, &told, true, &[wifi()]).len(), 4, "with IPv6 here: all of them");
    }

    fn path(addr: &str, age_s: u64) -> Path {
        Path { addr: addr.parse().unwrap(), if_index: None, age: Duration::from_secs(age_s) }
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
        let mut paths: Vec<Path> = (1..=8).map(|n| path(&format!("[2a02:8084:1:2::{n:x}]:47920"), 50 + n)).collect();
        paths.push(path("192.168.7.40:47920", 1));
        let order = order(&paths, &[], false, &[wifi()]);
        assert_eq!(order[0], addr("192.168.7.40:47920"), "{order:?}");
        assert!(order.len() <= MAX);
    }

    #[test]
    fn the_freshest_sighting_survives_any_number_of_stale_addresses() {
        let mut paths: Vec<Path> = (1..=12).map(|n| path(&format!("192.168.1.{}:47920", 100 + n), 20 + n)).collect();
        paths.push(path("192.168.1.9:47920", 0));
        let told: Vec<SocketAddr> = (1..=8).map(|n| addr(&format!("10.0.0.{n}:47920"))).collect();
        let order = order(&paths, &told, false, &[wifi()]);
        assert_eq!(order.len(), MAX);
        assert_eq!(order[0], addr("192.168.1.9:47920"));
    }

    #[test]
    fn the_address_that_last_worked_is_never_cut() {
        // Twelve fresher sightings at addresses that go nowhere, and the one
        // that worked last time is only in the list of earlier connections.
        let paths: Vec<Path> = (1..=12).map(|n| path(&format!("192.168.1.{}:47920", 100 + n), n)).collect();
        let known = vec![addr("172.16.4.2:47920"), addr("10.0.0.2:47920")];
        let order = order(&paths, &known, true, &[wifi()]);
        assert_eq!(order.len(), MAX);
        assert_eq!(order[0], addr("172.16.4.2:47920"), "and it's the first one tried: {order:?}");
    }

    #[test]
    fn ipv4_on_a_network_this_computer_is_on_comes_before_ipv6_and_other_networks() {
        let paths =
            vec![path("[2a02:8084:1:2::99]:47920", 2), path("10.9.9.9:47920", 2), path("192.168.1.40:47920", 2)];
        let order = order(&paths, &[], false, &[wifi()]);
        assert_eq!(order[0], addr("192.168.1.40:47920"), "{order:?}");
    }

    #[test]
    fn newer_sightings_come_before_older_ones_of_the_same_kind() {
        let paths = vec![path("192.168.1.50:47920", 40), path("192.168.1.51:47920", 3), path("192.168.1.52:47920", 20)];
        let order = order(&paths, &[], false, &[wifi()]);
        assert_eq!(order, [addr("192.168.1.51:47920"), addr("192.168.1.52:47920"), addr("192.168.1.50:47920")]);
    }

    #[test]
    fn what_it_said_itself_comes_after_what_was_just_heard_and_before_what_was_heard_long_ago() {
        let paths = vec![path("192.168.1.51:47920", 3), path("192.168.1.60:47920", 40)];
        let known = ["192.168.1.20:47920", "192.168.1.51:47920", "192.168.1.8:47920"].map(addr);
        let order = order(&paths, &known, true, &[wifi()]);
        let want = ["192.168.1.20:47920", "192.168.1.51:47920", "192.168.1.8:47920", "192.168.1.60:47920"];
        assert_eq!(order, want.map(addr));
    }

    #[test]
    fn nothing_known_gives_nothing_to_dial() {
        assert!(order(&[], &[], false, &[wifi()]).is_empty());
    }
}
