//! Tries under way to reach paired computers (Mission 11 §2.4).
//!
//! A try is one address: TCP, TLS pinned to the computer's key, hellos. A
//! round goes to every address known for it, 250 ms apart. Rounds overlap: an
//! address nobody answers at takes 4 s to give up on, and the network may be
//! back long before that, so the next round tries it again.
//!
//! - **At most two tries per address.** A third takes the place of the oldest,
//!   whose question went out before anything changed. One that already got as
//!   far as a connection has proved the way works, so it gets `HANDSHAKE` to
//!   finish; with two of those there's nothing to add.
//! - **A network change drops the tries started on the old network.**
//! - **The first link that's made ends the rest.**
//!
//! What came of a round is known when its last try has ended: that is one
//! failed attempt for the window ("isn't reachable") and one line, at most,
//! for the technical log.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::model::DeviceId;

/// Tries to one address at the same time.
pub const PER_ADDRESS: usize = 2;
/// How long a try whose connection was accepted keeps its place: far longer
/// than TLS and two hellos take on a slow network.
pub const HANDSHAKE: Duration = Duration::from_secs(4);
/// A try that never reported back (its task died) is forgotten after this
/// long: nothing should keep a computer from being dialled for good. The
/// slowest honest one is a 4 s connect plus 10 s of TLS and 10 s of hellos.
pub const FORGET_AFTER: Duration = Duration::from_secs(40);

/// Ends a try's task.
pub(super) type Stop = Box<dyn FnOnce() + Send>;

struct Try {
    device: DeviceId,
    addr: SocketAddr,
    since: Instant,
    round: u64,
    /// Its connection was accepted: the way to that address works.
    reached: Arc<AtomicBool>,
    stop: Option<Stop>,
}

#[derive(Default)]
struct Round {
    left: usize,
    failed: Vec<(SocketAddr, String)>,
    plain: String,
}

/// A try to start: its number (to report with), where, and after how long.
pub(super) struct Start {
    pub number: u64,
    pub addr: SocketAddr,
    pub after: Duration,
    pub reached: Arc<AtomicBool>,
}

/// A round that ended without a link: what each address said.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Failed {
    pub device: DeviceId,
    pub tried: Vec<(SocketAddr, String)>,
    /// The last one's reason, in plain words.
    pub plain: String,
}

#[derive(Default)]
pub(super) struct Tries {
    next: u64,
    live: HashMap<u64, Try>,
    rounds: HashMap<u64, Round>,
}

impl Tries {
    /// Books a round to `addrs`, the first at once and the others `apart`.
    /// Oldest tries make room; an address where none can gets no new one.
    /// Also returned: the rounds that ended because of it.
    pub fn begin(
        &mut self,
        device: &DeviceId,
        addrs: &[SocketAddr],
        apart: Duration,
        now: Instant,
    ) -> (Vec<Start>, Vec<Failed>) {
        let mut over = Vec::new();
        let mut to = Vec::new();
        for addr in addrs {
            // Those that may still be about to make it come last
            let mut there: Vec<(bool, Instant, u64)> = self
                .live
                .iter()
                .filter(|(_, t)| &t.device == device && &t.addr == addr)
                .map(|(n, t)| {
                    let shaking =
                        t.reached.load(Ordering::Relaxed) && now.saturating_duration_since(t.since) < HANDSHAKE;
                    (shaking, t.since, *n)
                })
                .collect();
            there.sort();
            let room = there.iter().take((there.len() + 1).saturating_sub(PER_ADDRESS));
            if room.clone().any(|(shaking, ..)| *shaking) {
                continue;
            }
            for (.., number) in room {
                over.extend(self.drop_try(*number));
            }
            to.push(*addr);
        }
        if to.is_empty() {
            return (Vec::new(), over);
        }
        self.next += 1;
        let round = self.next;
        self.rounds.insert(round, Round { left: to.len(), ..Default::default() });
        let starts = to
            .iter()
            .enumerate()
            .map(|(n, addr)| {
                self.next += 1;
                let reached = Arc::new(AtomicBool::new(false));
                let t = Try {
                    device: device.clone(),
                    addr: *addr,
                    since: now,
                    round,
                    reached: reached.clone(),
                    stop: None,
                };
                self.live.insert(self.next, t);
                Start { number: self.next, addr: *addr, after: apart * n as u32, reached }
            })
            .collect();
        (starts, over)
    }

    /// How to end this try's task.
    pub fn started(&mut self, number: u64, stop: Stop) {
        if let Some(t) = self.live.get_mut(&number) {
            t.stop = Some(stop);
        }
    }

    /// A try ended without a link (`why` for the technical log, `plain` for a
    /// person). Its round, if it was the last of it.
    pub fn failed(&mut self, number: u64, why: &str, plain: String) -> Option<Failed> {
        let t = self.live.remove(&number)?;
        self.leave(t, why, plain)
    }

    /// A try made a link: it's over, and so are all others to that computer.
    pub fn made(&mut self, device: &DeviceId) {
        self.stop(|t| &t.device == device);
    }

    /// The network changed: whatever is under way started on the old one.
    pub fn network_changed(&mut self) {
        self.stop(|_| true);
    }

    fn stop(&mut self, which: impl Fn(&Try) -> bool) {
        let numbers: Vec<u64> = self.live.iter().filter(|(_, t)| which(t)).map(|(n, _)| *n).collect();
        for n in numbers {
            self.drop_try(n);
        }
    }

    /// Ends a try's task. Its round, if it was the last of it.
    fn drop_try(&mut self, number: u64) -> Option<Failed> {
        let mut t = self.live.remove(&number)?;
        if let Some(stop) = t.stop.take() {
            stop();
        }
        let plain = format!("No answer from {}", t.addr.ip());
        self.leave(t, "no answer", plain)
    }

    fn leave(&mut self, t: Try, why: &str, plain: String) -> Option<Failed> {
        let round = self.rounds.get_mut(&t.round)?;
        round.left -= 1;
        round.failed.push((t.addr, why.to_owned()));
        round.plain = plain;
        if round.left > 0 {
            return None;
        }
        let round = self.rounds.remove(&t.round)?;
        Some(Failed { device: t.device, tried: round.failed, plain: round.plain })
    }

    /// Is this try still one of ours? (Its answer may cross a network change.)
    pub fn has(&self, number: u64) -> bool {
        self.live.contains_key(&number)
    }

    /// Has a try at this address begun after `since`?
    pub fn begun_since(&self, device: &DeviceId, addr: &SocketAddr, since: Instant) -> bool {
        self.live.values().any(|t| &t.device == device && &t.addr == addr && t.since > since)
    }

    /// Is any try to this computer under way?
    pub fn any(&self, device: &DeviceId) -> bool {
        self.live.values().any(|t| &t.device == device)
    }

    /// Forgets tries that never reported back. How many there were.
    pub fn forget_lost(&mut self, now: Instant) -> usize {
        let lost: Vec<u64> = self
            .live
            .iter()
            .filter(|(_, t)| now.saturating_duration_since(t.since) >= FORGET_AFTER)
            .map(|(n, _)| *n)
            .collect();
        for n in &lost {
            self.drop_try(*n);
        }
        lost.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    const APART: Duration = Duration::from_millis(250);

    fn addr(s: &str) -> SocketAddr {
        s.parse().unwrap()
    }

    /// Starts a round and notes which tries get ended early.
    fn begin(t: &mut Tries, d: &DeviceId, to: &[SocketAddr], now: Instant, ended: &Arc<Mutex<Vec<u64>>>) -> Vec<u64> {
        let (starts, _) = t.begin(d, to, APART, now);
        let numbers: Vec<u64> = starts.iter().map(|s| s.number).collect();
        for n in &numbers {
            let (n, ended) = (*n, ended.clone());
            t.started(n, Box::new(move || ended.lock().unwrap().push(n)));
        }
        numbers
    }

    #[test]
    fn a_round_goes_to_every_address_a_quarter_second_apart() {
        let mut t = Tries::default();
        let to = [addr("192.168.1.5:47920"), addr("192.168.1.9:47920"), addr("[fe80::9%5]:47920")];
        let (starts, over) = t.begin(&DeviceId::random(), &to, APART, Instant::now());
        assert_eq!(starts.iter().map(|s| s.addr).collect::<Vec<_>>(), to);
        assert_eq!(starts.iter().map(|s| s.after.as_millis()).collect::<Vec<_>>(), [0, 250, 500]);
        assert!(over.is_empty());
    }

    #[test]
    fn at_most_two_tries_at_one_address_and_the_oldest_makes_room() {
        let (mut t, d, ended) = (Tries::default(), DeviceId::random(), Default::default());
        let (a, t0) = (addr("192.168.1.5:47920"), Instant::now());
        let s = Duration::from_secs(1);
        let first = begin(&mut t, &d, &[a], t0, &ended);
        begin(&mut t, &d, &[a], t0 + s, &ended);
        assert!(ended.lock().unwrap().is_empty(), "two are fine");
        begin(&mut t, &d, &[a], t0 + 2 * s, &ended);
        assert_eq!(*ended.lock().unwrap(), first, "the oldest");
        assert_eq!(t.live.len(), PER_ADDRESS);
        // Other computers, and other addresses, don't count
        begin(&mut t, &DeviceId::random(), &[a], t0 + 2 * s, &ended);
        begin(&mut t, &d, &[addr("192.168.1.6:47920")], t0 + 2 * s, &ended);
        assert_eq!(ended.lock().unwrap().len(), 1);
    }

    #[test]
    fn a_try_that_got_a_connection_has_four_seconds_before_it_makes_room() {
        let (mut t, d) = (Tries::default(), DeviceId::random());
        let (a, t0) = (addr("192.168.1.5:47920"), Instant::now());
        let s = Duration::from_secs(1);
        let (first, _) = t.begin(&d, &[a], APART, t0);
        first[0].reached.store(true, Ordering::Relaxed); // slow, but there
        let (second, _) = t.begin(&d, &[a], APART, t0 + s);
        // The one that got nowhere makes room, though it's the newer
        let (third, _) = t.begin(&d, &[a], APART, t0 + 2 * s);
        assert!(t.has(first[0].number) && !t.has(second[0].number) && t.live.len() == PER_ADDRESS);
        // With two that got a connection there's nothing to add…
        third[0].reached.store(true, Ordering::Relaxed);
        assert!(t.begin(&d, &[a], APART, t0 + 3 * s).0.is_empty());
        // …until one of them has had its time
        assert_eq!(t.begin(&d, &[a], APART, t0 + 4 * s).0.len(), 1);
        assert!(!t.has(first[0].number) && t.live.len() == PER_ADDRESS);
    }

    #[test]
    fn a_network_change_drops_what_started_on_the_old_network() {
        let (mut t, d, ended) = (Tries::default(), DeviceId::random(), Default::default());
        let started =
            begin(&mut t, &d, &[addr("192.168.1.5:47920"), addr("192.168.1.9:47920")], Instant::now(), &ended);
        t.network_changed();
        assert!(!t.any(&d));
        let mut gone = ended.lock().unwrap().clone();
        gone.sort();
        assert_eq!(gone, started);
        assert!(!t.has(started[0]), "a late answer isn't one of ours any more");
    }

    #[test]
    fn a_link_ends_every_other_try_to_that_computer_and_no_one_elses() {
        let (mut t, d, other, ended) =
            (Tries::default(), DeviceId::random(), DeviceId::random(), Arc::<Mutex<Vec<u64>>>::default());
        let a = addr("192.168.1.5:47920");
        begin(&mut t, &d, &[a, addr("192.168.1.9:47920")], Instant::now(), &ended);
        begin(&mut t, &other, &[a], Instant::now(), &ended);
        t.made(&d);
        assert!(!t.any(&d) && t.any(&other));
        assert_eq!(ended.lock().unwrap().len(), 2);
    }

    #[test]
    fn a_round_has_failed_when_its_last_try_has_and_says_what_each_address_did() {
        let (mut t, d) = (Tries::default(), DeviceId::random());
        let (a, b) = (addr("192.168.1.5:47920"), addr("192.168.1.9:47920"));
        let (starts, _) = t.begin(&d, &[a, b], APART, Instant::now());
        assert_eq!(t.failed(starts[1].number, "refused", "Not open".into()), None, "one is still trying");
        let over = t.failed(starts[0].number, "no answer", "Nobody there".into()).expect("the round is over");
        let tried = vec![(b, "refused".into()), (a, "no answer".into())];
        assert_eq!(over, Failed { device: d, tried, plain: "Nobody there".into() });
        assert_eq!(t.failed(starts[0].number, "again", String::new()), None, "told once");
    }

    #[test]
    fn a_try_that_never_reports_back_does_not_hold_a_computer_up_for_good() {
        let (mut t, d) = (Tries::default(), DeviceId::random());
        let t0 = Instant::now();
        t.begin(&d, &[addr("192.168.1.5:47920")], APART, t0);
        assert_eq!(t.forget_lost(t0 + Duration::from_secs(30)), 0, "a slow honest one is kept");
        assert_eq!(t.forget_lost(t0 + FORGET_AFTER), 1);
        assert!(!t.any(&d));
    }
}
