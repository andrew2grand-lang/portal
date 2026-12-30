//! How long this computer has slept (Mission 12 §21).
//!
//! Each system has a clock that runs on while it sleeps and one that stands
//! still. What the one is ahead of the other is how long it has slept since it
//! was started: nothing else changes that. The clock on the wall can be set, and
//! a program that was held up for a few seconds has only been slow; both used to
//! look like a sleep.

use std::time::Duration;

/// In all, since the computer was started. (Zero where the system doesn't say.)
pub fn asleep_so_far() -> Duration {
    imp::asleep_so_far()
}

#[cfg(unix)]
mod imp {
    use std::time::Duration;

    // (phones are of the same two families: portal-core has to build for them)
    #[cfg(target_vendor = "apple")]
    const CLOCKS: (libc::clockid_t, libc::clockid_t) = (libc::CLOCK_MONOTONIC_RAW, libc::CLOCK_UPTIME_RAW);
    #[cfg(any(target_os = "linux", target_os = "android"))]
    const CLOCKS: (libc::clockid_t, libc::clockid_t) = (libc::CLOCK_BOOTTIME, libc::CLOCK_MONOTONIC);

    fn read(clock: libc::clockid_t) -> Option<Duration> {
        let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
        // SAFETY: a struct of ours, for the system to fill in.
        let ok = unsafe { libc::clock_gettime(clock, &mut t) } == 0;
        ok.then(|| Duration::new(t.tv_sec as u64, t.tv_nsec as u32))
    }

    pub fn asleep_so_far() -> Duration {
        // (the one that stands still first: then the time between the two reads never counts against it)
        let awake = read(CLOCKS.1);
        read(CLOCKS.0).zip(awake).map(|(all, awake)| all.saturating_sub(awake)).unwrap_or_default()
    }
}

#[cfg(windows)]
mod imp {
    use std::time::Duration;

    use windows::Win32::System::WindowsProgramming::{QueryInterruptTime, QueryUnbiasedInterruptTime};

    pub fn asleep_so_far() -> Duration {
        let mut awake = 0u64;
        // SAFETY: a number of ours, for the system to fill in.
        let (known, all) = unsafe { (QueryUnbiasedInterruptTime(&mut awake).as_bool(), QueryInterruptTime()) };
        // (in tenths of a microsecond)
        if known { Duration::from_nanos(all.saturating_sub(awake).saturating_mul(100)) } else { Duration::ZERO }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Awake it stands still, however busy the program is.
    #[test]
    fn it_stands_still_while_the_computer_is_awake() {
        let before = asleep_so_far();
        std::thread::sleep(Duration::from_millis(300));
        let after = asleep_so_far();
        eprintln!("asleep so far: {before:?}, then {after:?}");
        assert!(after.abs_diff(before) < Duration::from_millis(50), "{before:?}, {after:?}");
    }
}
