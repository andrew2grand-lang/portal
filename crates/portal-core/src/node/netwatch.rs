//! Noticing that the network changed under us (a new Wi-Fi network, a new
//! address from DHCP, waking from sleep) and recovering on our own: look
//! again, re-dial at once, and drop links that went dead instead of waiting
//! for them to time out.

use std::net::{IpAddr, Ipv4Addr};
use std::time::{Duration, Instant, SystemTime};

use super::Node;
use crate::events::Tone;
use crate::net::iface::{self, Iface, IfaceKind};

/// A tick this late: the computer slept.
const SLEEP_GAP: Duration = Duration::from_secs(5);

/// The addresses that decide who we can reach: IPv4 on Wi-Fi and wired
/// interfaces. (IPv6 privacy addresses rotate on their own; that's no change.)
pub(super) fn network_identity(ifaces: &[Iface]) -> Vec<(IfaceKind, Ipv4Addr)> {
    let mut out: Vec<_> = ifaces
        .iter()
        .filter(|i| matches!(i.kind, IfaceKind::Wifi | IfaceKind::Ethernet | IfaceKind::Bridge))
        .flat_map(|i| i.v4.iter().map(move |(a, _)| (i.kind, *a)))
        .collect();
    out.sort();
    out
}

/// No Wi-Fi and no cable with an address on it (tunnels and virtual adapters
/// don't count): this computer is offline.
pub(super) fn no_network(ifaces: &[Iface]) -> bool {
    !ifaces.iter().any(|i| {
        matches!(i.kind, IfaceKind::Wifi | IfaceKind::Ethernet | IfaceKind::Bridge)
            && !(i.v4.is_empty() && i.v6.is_empty())
    })
}

/// The ways out of this computer: every Wi-Fi and wired interface with an
/// address of its own (IPv6 privacy addresses, which rotate, don't count). A
/// new one may lead to a computer nobody else can reach (a cable has its IPv6
/// address long before it has an IPv4 one).
fn ways(ifaces: &[Iface]) -> Vec<(IfaceKind, u32, bool)> {
    let mut out: Vec<_> = ifaces
        .iter()
        .filter(|i| matches!(i.kind, IfaceKind::Wifi | IfaceKind::Ethernet | IfaceKind::Bridge))
        .map(|i| (i.kind, i.index, i.v6.iter().any(|a| iface::is_link_local(&IpAddr::V6(*a)))))
        .collect();
    out.sort();
    out
}

/// "Wi-Fi 192.168.1.23", "no network"
fn describe(identity: &[(IfaceKind, Ipv4Addr)]) -> String {
    if identity.is_empty() {
        return "no network".into();
    }
    let parts: Vec<String> = identity
        .iter()
        .map(|(kind, ip)| {
            let word = if *kind == IfaceKind::Wifi { "Wi-Fi" } else { "Ethernet" };
            format!("{word} {ip}")
        })
        .collect();
    parts.join(", ")
}

/// How long the computer slept between two ticks, if it did: how long it had slept
/// in all then, and now. (Not by the clock on the wall, which can be set, nor by
/// how late this tick is: a core that was held up for some seconds would take
/// itself for a Mac with its lid shut, and say goodbye. Mission 12 §21)
pub(super) fn slept(before: Duration, now: Duration) -> Option<Duration> {
    now.checked_sub(before).filter(|gap| *gap >= SLEEP_GAP)
}

/// How long this core stood still between two ticks, if it did: by its own clock, or by the one on the wall
/// (that one can also have been set). Not a sleep, as far as the system says.
pub(super) fn stood_still(before: (SystemTime, Instant), now: (SystemTime, Instant)) -> Option<Duration> {
    let wall = now.0.duration_since(before.0).unwrap_or_default();
    wall.max(now.1.duration_since(before.1)).checked_sub(super::TICK).filter(|gap| *gap >= SLEEP_GAP)
}

impl Node {
    /// The interface list changed. Only a change in the addresses we use
    /// counts as moving networks.
    pub(super) fn on_ifaces(&mut self, list: Vec<Iface>) {
        if *self.ifaces == list {
            return;
        }
        let now = Instant::now();
        let before = (network_identity(&self.ifaces), ways(&self.ifaces));
        let after = (network_identity(&list), ways(&list));
        let clearer = self.networks.look(&list, now);
        self.ifaces = std::sync::Arc::new(list);
        self.dirty = true;
        if before.0 != after.0 {
            let detail = format!("{} → {}", describe(&before.0), describe(&after.0));
            self.on_network_change("The network changed", Some(detail), false);
        } else if clearer && self.networks.since() == now {
            // Every other home gives out 192.168.1.10: the router says which one
            let detail = format!("{}, at another router", describe(&after.0));
            self.on_network_change("The network changed", Some(detail), false);
        } else if clearer || before.1 != after.1 {
            self.on_clearer(now);
        }
        for link in self.open_links() {
            self.tell_addrs(&link);
        }
    }

    /// Something moved: look again, re-dial without waiting, and check every
    /// link still works (a link over the old network is dead but doesn't
    /// know it yet). `woke`: that's why.
    pub(super) fn on_network_change(&mut self, what: &str, detail: Option<String>, woke: bool) {
        let now = Instant::now();
        self.say("net", what, detail, Some(Tone::Dim));
        self.count_change(now);
        self.reach.start_all(now);
        if woke {
            self.effort.woke(now);
        } else {
            self.effort.changed(now);
        }
        self.upgrade_tried.clear();
        self.facts.known_silent = false;
        // What's under way started on the old network; a link whose own
        // address is gone is dead, and the system may take minutes to say so.
        // The others aren't on trial (Mission 11 §2.5): they answer or they
        // don't, whenever they were made (`links`).
        self.tries.network_changed();
        for link in self.links.values() {
            if !self.cfg.loopback_only && !has_address(&self.ifaces, link.info().local.ip()) {
                link.close();
            } else {
                link.ping();
            }
        }
        self.reach_out(); // now, not at the next tick
        self.dirty = true;
    }

    /// This core stood still for so long, and the system says that it wasn't a sleep. (Or it was, and the
    /// system's clocks don't tell: nobody has seen yet how Windows' do in Modern Standby.) The connections may
    /// be dead, so each is asked, and whoever is missing is tried now. Nobody hears "asleep" for it.
    fn look_after(&mut self, gap: Duration, now: Instant) {
        self.tech("net", format!("stood still for {} s; looking at every connection", gap.as_secs()));
        self.tries.network_changed();
        self.effort.changed(now);
        for link in self.links.values() {
            link.ping();
        }
        self.reach_out();
    }

    /// Awake for a moment (`system`): whatever a transfer waits for is tried now,
    /// and nothing else goes out.
    pub(super) fn look_only_for_who_is_waited_for(&mut self) {
        let now = Instant::now();
        self.tech("net", "awake for a moment; only what waits goes out");
        self.effort.woke(now);
        self.tries.network_changed();
        for link in self.links.values() {
            link.ping();
        }
        self.reach_out();
    }

    /// Nobody moved, but there's a new way to ask around, or it's clear now
    /// which addresses belong here.
    fn on_clearer(&mut self, now: Instant) {
        for link in self.open_links() {
            self.keep_addrs(&link);
        }
        self.effort.changed(now);
        self.reach_out();
    }

    pub(super) fn open_links(&self) -> Vec<crate::net::link::Link> {
        self.links.values().filter(|l| !l.is_closed()).cloned().collect()
    }

    /// This computer has no network at all.
    pub(super) fn offline(&self) -> bool {
        let made_up = self.cfg.fault_offline.as_ref();
        made_up.map_or(!self.cfg.loopback_only && no_network(&self.ifaces), |f| {
            f.load(std::sync::atomic::Ordering::Relaxed)
        })
    }

    /// The clock on the wall and the one that only runs while the computer does.
    pub(super) fn clocks(&self) -> (SystemTime, Instant) {
        (SystemTime::now() + self.made_up_sleep(), Instant::now())
    }

    fn made_up_sleep(&self) -> Duration {
        let slept = self.cfg.fault_slept.as_ref().map(|ms| ms.load(std::sync::atomic::Ordering::Relaxed));
        Duration::from_millis(slept.unwrap_or_default())
    }

    /// How long this computer has slept in all.
    pub(super) fn asleep_so_far(&self) -> Duration {
        portal_sys::clock::asleep_so_far() + self.made_up_sleep()
    }

    /// Every tick: did we just wake up?
    pub(super) fn watch_network(&mut self) {
        let now = self.clocks();
        if let Some(place) = &self.cfg.fault_place {
            let place = place.lock().unwrap_or_else(|e| e.into_inner()).clone();
            if self.networks.go(place, now.1) {
                if self.networks.since() == now.1 {
                    self.on_network_change("The network changed", None, false);
                } else {
                    self.on_clearer(now.1);
                }
            }
        }
        let late = stood_still(std::mem::replace(&mut self.last_tick, now), now);
        let up = self.stayed_up(now.1) || self.half_awake_for_long(now.1);
        if up || slept(self.slept, self.asleep_so_far()).is_some() {
            self.woke(now.1, up); // (the system may not have said so)
        } else if let Some(gap) = late {
            self.look_after(gap, now.1);
        }
    }
}

/// Is this address (still) one of this computer's?
fn has_address(ifaces: &[Iface], ip: IpAddr) -> bool {
    ip.is_loopback()
        || ifaces.iter().any(|i| match ip.to_canonical() {
            IpAddr::V4(v4) => i.v4.iter().any(|(a, _)| *a == v4),
            IpAddr::V6(v6) => i.v6.contains(&v6),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn iface(kind: IfaceKind, v4: &[&str], v6: &[&str]) -> Iface {
        Iface {
            index: 4,
            name: "en0".into(),
            label: "Wi-Fi".into(),
            kind,
            v4: v4.iter().map(|a| (a.parse().unwrap(), 24)).collect(),
            v6: v6.iter().map(|a| a.parse().unwrap()).collect(),
            has_gateway: true,
            is_default: true,
            router: None,
        }
    }

    #[test]
    fn a_new_ipv4_address_is_a_network_change_and_a_new_ipv6_one_is_not() {
        let home = network_identity(&[iface(IfaceKind::Wifi, &["192.168.1.23"], &["2a02::1"])]);
        let rotated = network_identity(&[iface(IfaceKind::Wifi, &["192.168.1.23"], &["2a02::2"])]);
        let moved = network_identity(&[iface(IfaceKind::Wifi, &["192.168.1.40"], &["2a02::1"])]);
        let vpn = network_identity(&[
            iface(IfaceKind::Wifi, &["192.168.1.23"], &[]),
            iface(IfaceKind::Vpn, &["10.8.0.2"], &[]),
        ]);
        assert_eq!(home, rotated);
        assert_ne!(home, moved);
        assert_eq!(home, vpn, "a VPN coming up doesn't move us");
        assert_eq!(describe(&home), "Wi-Fi 192.168.1.23");
        assert_eq!(describe(&[]), "no network");
    }

    /// What the PC's log showed on 19 Dec: WSL's adapter, as `snapshot` would
    /// list it.
    fn wsl() -> Iface {
        let raw = crate::net::iface::RawIface {
            name: "{4D36E972-E325-11CE-BFC1-08002BE10318}",
            description: "Hyper-V Virtual Ethernet Adapter",
            friendly: "vEthernet (WSL (Hyper-V firewall))",
            netdev_type: "Ethernet",
            has_ipv4: true,
            ..Default::default()
        };
        Iface {
            index: 21,
            name: raw.name.into(),
            label: raw.friendly.into(),
            kind: crate::net::iface::classify(&raw),
            v4: vec![("172.20.0.1".parse().unwrap(), 20)],
            v6: vec![],
            has_gateway: false,
            is_default: false,
            router: None,
        }
    }

    #[test]
    fn a_virtual_adapter_coming_and_going_is_no_network_change_and_never_called_ethernet() {
        // "The network changed (Wi-Fi 192.168.1.10 → Ethernet 172.20.0.1, Wi-Fi …)"
        let wifi = iface(IfaceKind::Wifi, &["192.168.1.10"], &[]);
        let before = network_identity(std::slice::from_ref(&wifi));
        let after = network_identity(&[wifi.clone(), wsl()]);
        assert_eq!(before, after, "WSL starting is not a move to another network");
        assert!(!describe(&after).contains("Ethernet") && !describe(&after).contains("172.20"), "{}", describe(&after));
        // A real cable plugged in is one, and is called Ethernet
        let mut cable = iface(IfaceKind::Ethernet, &["192.168.1.40"], &[]);
        cable.index = 9;
        let with_cable = network_identity(&[wifi, cable]);
        assert_ne!(before, with_cable);
        assert!(describe(&with_cable).contains("Ethernet 192.168.1.40"));
    }

    #[test]
    fn a_cable_is_a_new_way_before_it_has_an_ipv4_address_and_a_rotated_address_is_not() {
        let wifi = iface(IfaceKind::Wifi, &["192.168.1.10"], &["fe80::1", "2a02::1"]);
        let mut cable = iface(IfaceKind::Ethernet, &[], &["fe80::2"]);
        cable.index = 9;
        let both = [wifi.clone(), cable];
        assert_eq!(network_identity(std::slice::from_ref(&wifi)), network_identity(&both), "not another network");
        assert_ne!(ways(std::slice::from_ref(&wifi)), ways(&both), "but a way worth asking on");
        let rotated = iface(IfaceKind::Wifi, &["192.168.1.10"], &["fe80::1", "2a02::2"]);
        assert_eq!(ways(&[wifi]), ways(&[rotated]));
    }

    #[test]
    fn offline_is_no_wifi_and_no_cable_whatever_else_there_is() {
        let wifi = |v4: &[&str], v6: &[&str]| iface(IfaceKind::Wifi, v4, v6);
        assert!(no_network(&[]));
        assert!(!no_network(&[wifi(&["192.168.1.10"], &[])]));
        assert!(!no_network(&[wifi(&[], &["fe80::1"])]), "IPv6 alone is a network too");
        assert!(no_network(&[iface(IfaceKind::Vpn, &["10.8.0.2"], &[]), wsl()]), "a tunnel and WSL aren't one");
        assert!(no_network(&[wifi(&[], &[])]));
    }

    /// Held up, a clock set forward, a sleep that the system's clocks don't tell of: connections are looked at.
    #[test]
    fn a_core_that_stood_still_notices() {
        let (wall, mono, s) = (SystemTime::now(), Instant::now(), Duration::from_secs);
        let after = |w: u64, m: u64| stood_still((wall, mono), (wall + s(w), mono + s(m)));
        assert_eq!(after(1, 1), None, "an ordinary tick");
        assert_eq!(after(4, 4), None, "a busy moment");
        assert_eq!(after(8, 8), Some(s(7)), "held up");
        assert_eq!(after(601, 1), Some(s(600)), "the clock on the wall went on, or was set");
        assert_eq!(stood_still((wall, mono), (wall - s(60), mono + s(1))), None, "set back");
    }

    /// (That a clock was set, or that this core was held up, isn't taken for it: `stood_still`.)
    #[test]
    fn only_sleeping_is_sleep_and_a_moment_of_it_isnt() {
        let (before, s) = (Duration::from_secs(86_400), Duration::from_secs);
        assert_eq!(slept(before, before), None, "an ordinary tick");
        assert_eq!(slept(before, before + s(600)), Some(s(600)), "ten minutes asleep");
        assert_eq!(slept(before, before + s(4)), None, "too short to change anything");
        assert_eq!(slept(before, before - Duration::from_millis(1)), None, "two clocks are never read at once");
    }
}
