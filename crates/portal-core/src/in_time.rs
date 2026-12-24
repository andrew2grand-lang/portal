//! A time limit that also runs out while the core is stuck.
//!
//! tokio's clock is driven by whichever of its workers waits for the network
//! at that moment. When that one wakes up for the core's task and the core
//! gets stuck, no `tokio::time::timeout` anywhere runs out until it's free
//! again. (tokio can pass the clock on first, but only in its unstable build:
//! `enable_eager_driver_handoff`.) So whoever waits for the core, and has to go
//! on without it, waits by a clock of its own.

use std::future::Future;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

use tokio::sync::oneshot;

/// What `work` gives, or None when it takes longer than `limit`.
pub async fn within<T>(limit: Duration, work: impl Future<Output = T>) -> Option<T> {
    let (over, time_is_up) = oneshot::channel();
    // (gone as soon as this function ends, and the thread with it)
    let (_waiting, ended) = mpsc::channel::<()>();
    let clock = move || {
        if ended.recv_timeout(limit) == Err(RecvTimeoutError::Timeout) {
            let _ = over.send(());
        }
    };
    // (no thread to be had: tokio's clock has to do)
    if std::thread::Builder::new().name("time limit".into()).spawn(clock).is_err() {
        return tokio::time::timeout(limit, work).await.ok();
    }
    tokio::select! {
        biased;
        given = work => Some(given),
        Ok(()) = time_is_up => None,
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;

    /// One worker, and something that blocks it: nobody drives tokio's clock then.
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn the_time_runs_out_also_while_the_only_worker_is_stuck() {
        let (tell, stuck) = std::sync::mpsc::channel();
        tokio::spawn(async move {
            tell.send(()).unwrap();
            std::thread::sleep(Duration::from_secs(4));
        });
        stuck.recv().unwrap();
        let began = Instant::now();
        assert_eq!(within(Duration::from_millis(200), std::future::pending::<()>()).await, None);
        assert!(began.elapsed() < Duration::from_secs(2), "{:?}", began.elapsed());
    }

    #[tokio::test]
    async fn what_comes_in_time_is_given_at_once() {
        let began = Instant::now();
        assert_eq!(within(Duration::from_secs(30), async { 7 }).await, Some(7));
        let later = async {
            tokio::time::sleep(Duration::from_millis(50)).await;
            8
        };
        assert_eq!(within(Duration::from_secs(30), later).await, Some(8));
        assert!(began.elapsed() < Duration::from_secs(5), "{:?}", began.elapsed());
    }
}
