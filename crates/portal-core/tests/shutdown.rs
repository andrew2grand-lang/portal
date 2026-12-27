//! Mission 08 §7.2: when `shutdown()` returns, the core's port is free, so
//! the next app to start (after an update, or a test's own app) can listen
//! on it at once. On Windows CI the launch test's first app sometimes failed
//! with "address in use" (error 10048) on the port its pairing core had just
//! shut down: `stop()` only asked the listening task to end (`abort`), and
//! the socket closed whenever a worker next got to it.

mod common;

use std::time::{Duration, Instant};

use common::{Transfers, pair, start, start_in};
use portal_core::events::TransferPhase;
use portal_core::transfer::journal::Stopped;
use portal_core::transfer::shown::Shown;

/// Listens on `port` the way the next app would: 127.0.0.1 only, so it
/// fails while anything still listens there (std sets SO_REUSEADDR on Unix,
/// which doesn't cover a listening socket).
fn port_is_free(port: u16) -> bool {
    std::net::TcpListener::bind(("127.0.0.1", port)).is_ok()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_port_is_free_as_soon_as_shutdown_returns() {
    let mut taken = Vec::new();
    for round in 0..20 {
        let mut a = start(&format!("A{round}"), |_| {}).await;
        let mut b = start(&format!("B{round}"), |_| {}).await;
        pair(&mut a, &mut b).await;
        let (pa, pb) = (a.port, b.port);
        a.core.shutdown().await;
        let a_free = port_is_free(pa);
        b.core.shutdown().await;
        let b_free = port_is_free(pb);
        if !a_free || !b_free {
            taken.push(round);
        }
    }
    assert!(taken.is_empty(), "the port was still listening after shutdown in rounds {taken:?}");
}

/// Mission 12, item 5: the computer is being shut down, and Ithmo has a second. The other side hears that
/// it's closed there, instead of a connection that breaks; and the send goes on after the next start, as
/// after Quit.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn when_the_computer_is_shut_down_a_second_is_enough_to_say_goodbye_and_save_a_send() {
    const A_SECOND: Duration = Duration::from_millis(900);
    let slow = |c: &mut portal_core::Config| c.fault_rate = Some(8 * 1024 * 1024);
    let mut mac = start("MacBook Pro", |_| {}).await;
    let mut pc = start("Desk PC", slow).await;
    pair(&mut mac, &mut pc).await;
    let film = pc.dir.path().join("film.mov");
    let bytes: Vec<u8> = (0..24 * 1024 * 1024u32).map(|n| (n.wrapping_mul(2_654_435_761) >> 24) as u8).collect();
    std::fs::write(&film, &bytes).unwrap();
    pc.core.send(&mac.id().await, vec![film]).await.unwrap();
    mac.wait_for("offer", |s| s.transfer().is_some_and(|t| t.phase == TransferPhase::Offered)).await;
    mac.accept(false).await;
    mac.wait_for("moving", |s| s.transfer().is_some_and(|t| t.bytes > 4 * 1024 * 1024)).await;

    let began = Instant::now();
    assert!(pc.core.shutdown_within(Stopped::Quit, A_SECOND).await, "it was enough");
    assert!(began.elapsed() < Duration::from_secs(1), "it took {:?}", began.elapsed());
    let said = |s: &portal_core::events::Snapshot| s.transfer().and_then(|t| t.shown) == Some(Shown::Closed);
    mac.wait_for_within(Duration::from_secs(3), "it says that it's closed there", said).await;

    let _pc = start_in("Desk PC", pc.dir, |_| {}).await;
    let done = |s: &portal_core::events::Snapshot| s.transfer().is_some_and(|t| t.phase == TransferPhase::Done);
    mac.wait_for_within(Duration::from_secs(60), "the rest came by itself", done).await;
    assert!(std::fs::read(mac.received().join("film.mov")).unwrap() == bytes, "it's the same film");
}
