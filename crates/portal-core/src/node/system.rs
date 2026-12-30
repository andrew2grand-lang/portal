//! What the system tells by itself (Mission 11 §2.2, §2.8): the network
//! changed, the computer is about to sleep, it woke.
//!
//! - **A change of network** is looked at a tenth of a second later: the
//!   systems report one change as a handful of small ones. The look every 3 s
//!   stays as a safety net, and of two looks the one that began last counts.
//! - **Before it sleeps**, every other computer is told goodbye ("asleep").
//!   Until it wakes nothing is tried and nobody is let in: a connection made
//!   now would only go silent in a moment.
//! - **It woke:** the system says so, or the clock has jumped (`netwatch`),
//!   whichever is noticed first.
//! - **It's awake for a moment** (Mission 12 §21): a Mac with its lid shut wakes
//!   every few minutes for some seconds, and macOS tells apps like this one
//!   neither that it did nor that it's over (22 to 26 Dec: 108 wakes in the log,
//!   and "going to sleep" twice). So a jump of the clock that the system says
//!   nothing about is such a wake. The Mac then looks for nobody but whom a
//!   transfer waits for, lets everybody in, and sends away whom nothing waits
//!   for. If nobody says otherwise it counts as awake after a minute, and at
//!   once when somebody presses something.

use std::future::Future;
use std::time::{Duration, Instant};

use portal_sys::netevents::NetworkEvents;
use portal_sys::sleep::{Power, SleepEvents};
use tokio::sync::{mpsc, watch};

use super::{Internal, Node, netwatch};
use crate::net::iface::{self, Iface};
use crate::proto::ByeWhy;

/// One change comes as several within this time.
const MOMENT: Duration = Duration::from_millis(100);
/// So many looks in a row; on a network that keeps changing, then…
const IN_A_ROW: u32 = 20;
/// …one every so often (which is also how fast that many are earned back).
const THEN: Duration = Duration::from_secs(3);
/// The router's hardware address isn't known yet: look again this soon.
const ASK_AGAIN: Duration = Duration::from_millis(400);
/// The computer waits this long at most for the goodbyes to be on their way.
const GOODBYE: Duration = Duration::from_millis(900);
/// It said it would sleep and is still up after this long: it isn't going to.
const STAYED_UP: Duration = Duration::from_secs(30);
/// A Mac that woke without a word from the system counts as awake after this long.
const HALF_FOR: Duration = Duration::from_secs(60);
/// The system and the clock both tell of a wake: within this time it's one.
const TWICE: Duration = Duration::from_secs(10);

/// Called once every goodbye is on its way.
pub(super) type Told = Box<dyn FnOnce() + Send>;

#[derive(Default)]
pub(super) struct System {
    listeners: Option<(Option<NetworkEvents>, Option<SleepEvents>)>,
    /// When the look at the interfaces that counts began.
    looked: Option<Instant>,
    /// Another look is booked, because the router isn't known yet.
    booked: bool,
    /// Going to sleep, since then.
    asleep: Option<Instant>,
    /// Awake for a moment only, as far as it can be told, since then.
    half: Option<Instant>,
    woke: Option<Instant>,
}

/// How long to wait before each look: when the looks so far are all earned back.
#[derive(Default)]
struct Pace(Option<tokio::time::Instant>);

impl Pace {
    fn wait(&mut self, now: tokio::time::Instant) -> Duration {
        let earned = self.0.map_or(now, |t| t.max(now));
        self.0 = Some(earned + THEN);
        (earned - now).saturating_sub(THEN * (IN_A_ROW - 1)).max(MOMENT)
    }
}

/// Looks once for every handful of changes, until nobody tells of any more.
async fn follow<L, F>(mut changes: watch::Receiver<()>, look: L)
where
    L: Fn() -> F,
    F: Future<Output = ()>,
{
    let mut pace = Pace::default();
    while changes.changed().await.is_ok() {
        tokio::time::sleep(pace.wait(tokio::time::Instant::now())).await;
        changes.mark_unchanged();
        look().await;
    }
}

/// Looks at the interfaces (off the node's task: on Windows it can take a moment).
async fn look(to: mpsc::Sender<Internal>) {
    let began = Instant::now();
    if let Ok(list) = tokio::task::spawn_blocking(iface::snapshot).await {
        let _ = to.send(Internal::Ifaces(began, list)).await;
    }
}

impl Node {
    /// Listens to the system from here on.
    pub(super) fn listen_to_system(&mut self) {
        let (changed, changes) = watch::channel(());
        let network = NetworkEvents::listen(move || {
            changed.send_replace(());
        });
        let to = self.internal_tx.clone();
        tokio::spawn(follow(changes, move || look(to.clone())));
        let to = self.internal_tx.clone();
        let power = SleepEvents::listen(move |what| {
            let (told, wait) = std::sync::mpsc::sync_channel(1);
            let told: Told = Box::new(move || {
                let _ = told.try_send(());
            });
            if to.try_send(Internal::Power(what, told)).is_ok() && what == Power::WillSleep {
                let _ = wait.recv_timeout(Duration::from_secs(1));
            }
        });
        for (what, e) in [("network changes", network.as_ref().err()), ("sleep", power.as_ref().err())] {
            if let Some(e) = e {
                self.tech("net", format!("the system doesn't tell of {what}: {e}"));
            }
        }
        self.system.listeners = Some((network.ok(), power.ok()));
        self.look_again_if_asking();
    }

    /// The look every few seconds.
    pub(super) fn look_at_ifaces(&self) {
        tokio::spawn(look(self.internal_tx.clone()));
    }

    /// A look at the interfaces that began at `began` is back.
    pub(super) fn on_look(&mut self, began: Instant, list: Vec<Iface>) {
        self.system.booked = false;
        if self.system.looked.is_none_or(|t| began >= t) {
            self.system.looked = Some(began);
            self.on_ifaces(list);
        }
        self.look_again_if_asking();
    }

    /// Right after joining a network the system doesn't know the router's
    /// hardware address yet, and until it does nothing is tried there.
    fn look_again_if_asking(&mut self) {
        if self.system.booked || !self.networks.asking(Instant::now()) {
            return;
        }
        self.system.booked = true;
        let to = self.internal_tx.clone();
        tokio::spawn(async move {
            tokio::time::sleep(ASK_AGAIN).await;
            look(to).await;
        });
    }

    pub(super) fn on_power(&mut self, what: Power, told: Told) {
        match what {
            Power::WillSleep => self.going_to_sleep(told),
            Power::Woke => {
                self.woke(Instant::now(), true);
                told();
            }
        }
    }

    fn going_to_sleep(&mut self, told: Told) {
        self.system.asleep = Some(Instant::now());
        self.shut.set(Some(ByeWhy::Asleep));
        self.tech("net", "going to sleep");
        self.tries.network_changed();
        let links = self.open_links();
        for link in &links {
            link.close_saying(Some(ByeWhy::Asleep));
        }
        tokio::spawn(async move {
            let all = async {
                for link in &links {
                    link.socket_closed().await;
                }
            };
            let _ = tokio::time::timeout(GOODBYE, all).await;
            told();
        });
    }

    /// About to sleep, or asleep.
    pub(super) fn asleep(&self) -> bool {
        self.system.asleep.is_some()
    }

    /// It said it would sleep, and is still here.
    pub(super) fn stayed_up(&self, now: Instant) -> bool {
        self.system.asleep.is_some_and(|t| now.saturating_duration_since(t) >= STAYED_UP)
    }

    /// The system tells of every real wake (macOS; Windows says "resumed" of each,
    /// however short).
    fn hears_wakes(&self) -> bool {
        let listens = || self.system.listeners.as_ref().is_some_and(|(_, power)| power.is_some());
        self.cfg.fault_hears_wakes || (cfg!(target_os = "macos") && listens())
    }

    /// Awake only for a moment, with its lid shut.
    pub(super) fn half_awake(&self) -> bool {
        self.system.half.is_some()
    }

    /// Every second: awake for so long, it's awake, whatever the system said.
    pub(super) fn half_awake_for_long(&self, now: Instant) -> bool {
        self.system.half.is_some_and(|t| now.saturating_duration_since(t) >= HALF_FOR)
    }

    /// It woke. `told`: the system says so, or a person does by being there;
    /// else only the clock.
    pub(super) fn woke(&mut self, now: Instant, told: bool) {
        let so_far = self.asleep_so_far();
        let gap = netwatch::slept(self.slept, so_far);
        self.slept = so_far;
        self.last_tick = self.clocks(); // (a wake that the system told of isn't seen once more at the next tick)
        let half = self.system.half.take().is_some();
        let slept = self.system.asleep.take().is_some() || gap.is_some() || half;
        self.shut.set(None);
        if !told && gap.is_some() && self.hears_wakes() {
            self.system.half = Some(now);
            return self.look_only_for_who_is_waited_for();
        }
        if !slept && self.system.woke.is_some_and(|t| now.saturating_duration_since(t) < TWICE) {
            return; // told twice
        }
        self.system.woke = Some(now);
        let detail = gap.map(|gap| format!("after about {} min", (gap.as_secs() + 30) / 60));
        self.on_network_change("Woke from sleep", detail, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// Follows changes and counts the looks.
    fn counted() -> (watch::Sender<()>, Arc<AtomicUsize>, tokio::task::JoinHandle<()>) {
        let (changed, changes) = watch::channel(());
        let looks: Arc<AtomicUsize> = Default::default();
        let count = looks.clone();
        let task = tokio::spawn(follow(changes, move || {
            count.fetch_add(1, Ordering::Relaxed);
            std::future::ready(())
        }));
        (changed, looks, task)
    }

    #[tokio::test(start_paused = true)]
    async fn a_handful_of_changes_is_one_look_a_tenth_of_a_second_later() {
        let (changed, looks, _task) = counted();
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert_eq!(looks.load(Ordering::Relaxed), 0, "nothing changed yet");
        for _ in 0..5 {
            changed.send_replace(());
            tokio::time::sleep(Duration::from_millis(15)).await;
        }
        assert_eq!(looks.load(Ordering::Relaxed), 0, "still coming in");
        tokio::time::sleep(Duration::from_millis(30)).await;
        assert_eq!(looks.load(Ordering::Relaxed), 1);
        tokio::time::sleep(Duration::from_secs(5)).await;
        assert_eq!(looks.load(Ordering::Relaxed), 1, "and that's all");
    }

    #[tokio::test(start_paused = true)]
    async fn a_change_during_a_look_is_looked_at_too() {
        let (changed, changes) = watch::channel(());
        let looks: Arc<AtomicUsize> = Default::default();
        let count = looks.clone();
        tokio::spawn(follow(changes, move || {
            count.fetch_add(1, Ordering::Relaxed);
            tokio::time::sleep(Duration::from_secs(2)) // a slow one
        }));
        changed.send_replace(());
        tokio::time::sleep(Duration::from_secs(1)).await;
        changed.send_replace(());
        tokio::time::sleep(Duration::from_secs(5)).await;
        assert_eq!(looks.load(Ordering::Relaxed), 2);
    }

    #[tokio::test(start_paused = true)]
    async fn a_network_that_never_settles_is_soon_looked_at_only_every_three_seconds() {
        let (changed, looks, _task) = counted();
        for _ in 0..6000 {
            changed.send_replace(());
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let looks = looks.load(Ordering::Relaxed);
        assert!((35..=42).contains(&looks), "{looks} looks in a minute");
    }

    #[tokio::test(start_paused = true)]
    async fn it_ends_with_whoever_tells() {
        let (changed, _, task) = counted();
        drop(changed);
        tokio::time::timeout(Duration::from_secs(1), task).await.expect("ended").unwrap();
    }
}
