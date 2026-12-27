//! Mission 08 §7.2: when `shutdown()` returns, the core's port is free, so
//! the next app to start (after an update, or a test's own app) can listen
//! on it at once. On Windows CI the launch test's first app sometimes failed
//! with "address in use" (error 10048) on the port its pairing core had just
//! shut down: `stop()` only asked the listening task to end (`abort`), and
//! the socket closed whenever a worker next got to it.

mod common;

use common::{pair, start};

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
