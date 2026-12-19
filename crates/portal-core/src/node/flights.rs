//! Dials under way to each paired device (Mission 10 §1.1).
//!
//! A dial tries a list of addresses, one after another a moment apart, and
//! can take a while: an address nobody answers at takes 4 s to give up on,
//! one that accepts and stays silent 10 s. Meanwhile new things can happen:
//! the device is seen at another address, or the network changed under the
//! dial. Those must start a dial of their own to whatever isn't being tried,
//! not wait for the first to run out (before Mission 10 a sighting of a
//! computer that was back was simply dropped while an older dial was still
//! under way), and must not start a second dial to an address that
//! one is already trying.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::time::{Duration, Instant};

use crate::model::DeviceId;

/// At most this many dials to one device at once.
pub const MAX_PER_DEVICE: usize = 4;
/// A dial that never reported back (its task died) is forgotten after this
/// long: nothing should keep a device from being dialled for good. The
/// slowest honest dial is a 4 s connect plus 10 s of TLS and 10 s of hellos.
pub const FORGET_AFTER: Duration = Duration::from_secs(40);

#[derive(Debug)]
struct Flight {
    device: DeviceId,
    addrs: Vec<SocketAddr>,
    since: Instant,
}

#[derive(Debug, Default)]
pub(super) struct Flights {
    next: u64,
    live: HashMap<u64, Flight>,
}

impl Flights {
    /// A dial to `addrs` starts; its number, to say when it's over.
    pub fn start(&mut self, device: &DeviceId, addrs: Vec<SocketAddr>, now: Instant) -> u64 {
        self.next += 1;
        self.live.insert(self.next, Flight { device: device.clone(), addrs, since: now });
        self.next
    }

    pub fn finish(&mut self, dial: u64) {
        self.live.remove(&dial);
    }

    /// Is any dial to this device under way?
    pub fn any(&self, device: &DeviceId) -> bool {
        self.live.values().any(|f| &f.device == device)
    }

    pub fn count(&self, device: &DeviceId) -> usize {
        self.live.values().filter(|f| &f.device == device).count()
    }

    /// The candidates no dial is trying now, in the order given. With
    /// `supersede`, a dial that began longer ago than that doesn't count as
    /// trying (it was started on a network that's gone, say).
    pub fn untried(
        &self,
        device: &DeviceId,
        candidates: &[SocketAddr],
        now: Instant,
        supersede: Option<Duration>,
    ) -> Vec<SocketAddr> {
        let trying = |addr: &SocketAddr| {
            self.live.values().any(|f| {
                &f.device == device
                    && f.addrs.contains(addr)
                    && supersede.is_none_or(|limit| now.saturating_duration_since(f.since) < limit)
            })
        };
        candidates.iter().filter(|a| !trying(a)).copied().collect()
    }

    /// Forgets dials that never reported back. How many there were.
    pub fn forget_lost(&mut self, now: Instant) -> usize {
        let before = self.live.len();
        self.live.retain(|_, f| now.saturating_duration_since(f.since) < FORGET_AFTER);
        before - self.live.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn addr(s: &str) -> SocketAddr {
        s.parse().unwrap()
    }

    #[test]
    fn an_address_being_dialled_is_not_dialled_again() {
        let (mut f, d) = (Flights::default(), DeviceId::random());
        let now = Instant::now();
        let (a, b) = (addr("192.168.1.5:47920"), addr("192.168.1.9:47920"));
        let first = f.start(&d, vec![a], now);
        assert_eq!(f.untried(&d, &[a, b], now, None), vec![b], "only the one nobody is trying");
        assert!(f.untried(&d, &[a], now, None).is_empty());
        f.finish(first);
        assert_eq!(f.untried(&d, &[a, b], now, None), vec![a, b], "free again once it's over");
        assert!(!f.any(&d));
    }

    #[test]
    fn dials_to_another_device_do_not_count() {
        let (mut f, d, other) = (Flights::default(), DeviceId::random(), DeviceId::random());
        let now = Instant::now();
        let a = addr("192.168.1.5:47920");
        f.start(&other, vec![a], now);
        assert_eq!(f.untried(&d, &[a], now, None), vec![a]);
        assert_eq!((f.count(&d), f.count(&other)), (0, 1));
    }

    #[test]
    fn an_old_dial_can_be_superseded_by_a_new_network() {
        let (mut f, d) = (Flights::default(), DeviceId::random());
        let t0 = Instant::now();
        let a = addr("192.168.1.5:47920");
        f.start(&d, vec![a], t0);
        let later = t0 + Duration::from_millis(1100);
        let limit = Some(Duration::from_millis(900));
        assert_eq!(f.untried(&d, &[a], later, limit), vec![a], "1.1 s old: start another");
        assert!(f.untried(&d, &[a], t0 + Duration::from_millis(300), limit).is_empty(), "0.3 s old: wait");
        assert!(f.untried(&d, &[a], later, None).is_empty(), "normally it keeps its address");
    }

    #[test]
    fn a_dial_that_never_reports_back_does_not_block_a_device_for_good() {
        let (mut f, d) = (Flights::default(), DeviceId::random());
        let t0 = Instant::now();
        f.start(&d, vec![addr("192.168.1.5:47920")], t0);
        assert_eq!(f.forget_lost(t0 + Duration::from_secs(30)), 0, "a slow honest dial is kept");
        assert_eq!(f.forget_lost(t0 + FORGET_AFTER), 1);
        assert!(!f.any(&d));
    }
}
