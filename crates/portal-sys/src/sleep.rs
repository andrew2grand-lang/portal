//! Hearing that the computer is about to sleep, and that it woke (Mission 11
//! §2.8): the other computers are told goodbye first, instead of having to
//! guess for a minute why nothing comes any more.
//!
//! - macOS: `IORegisterForSystemPower`. The system waits for an answer before
//!   it sleeps (up to 30 s; we take one at most).
//! - Windows: `PowerRegisterSuspendResumeNotification`. It waits two seconds.

use std::io;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Power {
    /// The computer sleeps as soon as the listener has returned.
    WillSleep,
    Woke,
}

/// Listens until it's dropped.
pub struct SleepEvents {
    _listener: imp::Listener,
}

impl SleepEvents {
    /// `heard` runs on another thread. For `WillSleep` the computer waits for
    /// it: a second is as much as it may take.
    pub fn listen(heard: impl Fn(Power) + Send + Sync + 'static) -> io::Result<SleepEvents> {
        imp::Listener::start(Box::new(heard)).map(|l| SleepEvents { _listener: l })
    }
}

type Heard = Box<dyn Fn(Power) + Send + Sync>;

#[cfg(target_os = "macos")]
mod imp {
    use std::ffi::{c_char, c_int, c_void};
    use std::io;

    use super::{Heard, Power};

    // <IOKit/IOMessage.h>
    pub(super) const CAN_SLEEP: u32 = 0xe000_0270;
    pub(super) const WILL_SLEEP: u32 = 0xe000_0280;
    pub(super) const POWERED_ON: u32 = 0xe000_0300;

    type Callback = unsafe extern "C" fn(to: *mut c_void, service: u32, message: u32, argument: *mut c_void);

    #[link(name = "IOKit", kind = "framework")]
    unsafe extern "C" {
        fn IORegisterForSystemPower(to: *mut c_void, port: *mut *mut c_void, call: Callback, notifier: *mut u32)
        -> u32;
        fn IODeregisterForSystemPower(notifier: *mut u32) -> c_int;
        fn IOAllowPowerChange(root: u32, change: isize) -> c_int;
        fn IONotificationPortSetDispatchQueue(port: *mut c_void, queue: *mut c_void);
        fn IONotificationPortDestroy(port: *mut c_void);
        fn IOServiceClose(root: u32) -> c_int;
    }
    unsafe extern "C" {
        fn dispatch_queue_create(label: *const c_char, attr: *const c_void) -> *mut c_void;
        fn dispatch_sync_f(queue: *mut c_void, context: *mut c_void, work: unsafe extern "C" fn(*mut c_void));
        fn dispatch_release(queue: *mut c_void);
    }

    /// What the callback needs: whom to tell, and where the answer goes.
    struct To {
        heard: Heard,
        root: u32,
    }

    pub struct Listener {
        to: *mut To,
        port: *mut c_void,
        notifier: u32,
        queue: *mut c_void,
    }

    // SAFETY: the system's calls all come on `queue`, one at a time, and what
    // they use is `Send + Sync`; the rest is only touched when it's dropped.
    unsafe impl Send for Listener {}
    unsafe impl Sync for Listener {}

    unsafe extern "C" fn on_power(to: *mut c_void, _: u32, message: u32, change: *mut c_void) {
        // SAFETY: `to` is `Listener::to`, freed only once no call can come.
        let to = unsafe { &*(to as *const To) };
        if let Some(what) = meaning(message) {
            (to.heard)(what);
        }
        if message == CAN_SLEEP || message == WILL_SLEEP {
            // SAFETY: the answer it waits for, with the number it came with.
            unsafe { IOAllowPowerChange(to.root, change as isize) };
        }
    }

    pub(super) fn meaning(message: u32) -> Option<Power> {
        match message {
            WILL_SLEEP => Some(Power::WillSleep),
            POWERED_ON => Some(Power::Woke),
            _ => None,
        }
    }

    impl Listener {
        pub fn start(heard: Heard) -> io::Result<Listener> {
            let to = Box::into_raw(Box::new(To { heard, root: 0 }));
            let (mut port, mut notifier) = (std::ptr::null_mut(), 0);
            // SAFETY: out-pointers to locals, and `to` lives until `drop`. No
            // call comes before the queue is set below.
            let root = unsafe { IORegisterForSystemPower(to.cast(), &mut port, on_power, &mut notifier) };
            if root == 0 || port.is_null() {
                // SAFETY: nothing was registered, so nothing else has it.
                drop(unsafe { Box::from_raw(to) });
                return Err(io::Error::other("the system doesn't tell when it sleeps"));
            }
            // SAFETY: a new serial queue; the port is ours; `to` isn't read by
            // anyone until the queue is set.
            let queue = unsafe {
                (*to).root = root;
                let queue = dispatch_queue_create(c"Ithmo: sleep and wake".as_ptr(), std::ptr::null());
                IONotificationPortSetDispatchQueue(port, queue);
                queue
            };
            Ok(Listener { to, port, notifier, queue })
        }
    }

    impl Drop for Listener {
        fn drop(&mut self) {
            unsafe extern "C" fn nothing(_: *mut c_void) {}
            // SAFETY: everything here was made in `start`. After an empty piece
            // of work has passed through the queue no call can be running.
            unsafe {
                IODeregisterForSystemPower(&mut self.notifier);
                IONotificationPortDestroy(self.port);
                dispatch_sync_f(self.queue, std::ptr::null_mut(), nothing);
                let to = Box::from_raw(self.to);
                IOServiceClose(to.root);
                dispatch_release(self.queue);
            }
        }
    }
}

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;
    use std::io;

    use windows::Win32::Foundation::{HANDLE, NO_ERROR};
    use windows::Win32::System::Power::{
        DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS, HPOWERNOTIFY, PowerRegisterSuspendResumeNotification,
        PowerUnregisterSuspendResumeNotification,
    };
    use windows::Win32::UI::WindowsAndMessaging::{DEVICE_NOTIFY_CALLBACK, PBT_APMRESUMEAUTOMATIC, PBT_APMSUSPEND};

    use super::{Heard, Power};

    pub struct Listener {
        heard: *mut Heard,
        /// The system may read it for as long as it's registered.
        params: *mut DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS,
        handle: HPOWERNOTIFY,
    }

    // SAFETY: `Heard` is `Send + Sync`; the rest is only touched when dropped.
    unsafe impl Send for Listener {}
    unsafe impl Sync for Listener {}

    unsafe extern "system" fn on_power(to: *const c_void, what: u32, _: *const c_void) -> u32 {
        if let Some(what) = meaning(what) {
            // SAFETY: `to` is `Listener::heard`, which outlives the registration.
            unsafe { (*(to as *const Heard))(what) };
        }
        0
    }

    pub(super) fn meaning(what: u32) -> Option<Power> {
        match what {
            PBT_APMSUSPEND => Some(Power::WillSleep),
            // (Always comes; "resumed by a person" comes after it, or never)
            PBT_APMRESUMEAUTOMATIC => Some(Power::Woke),
            _ => None,
        }
    }

    impl Listener {
        pub fn start(heard: Heard) -> io::Result<Listener> {
            let heard = Box::into_raw(Box::new(heard));
            let params = Box::into_raw(Box::new(DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS {
                Callback: Some(on_power),
                Context: heard.cast(),
            }));
            let mut handle = std::ptr::null_mut();
            // SAFETY: both boxes live until `drop`.
            let r = unsafe {
                PowerRegisterSuspendResumeNotification(DEVICE_NOTIFY_CALLBACK, HANDLE(params.cast()), &mut handle)
            };
            let listener = Listener { heard, params, handle: HPOWERNOTIFY(handle as isize) };
            match r == NO_ERROR {
                true => Ok(listener),
                false => Err(io::Error::from_raw_os_error(r.0 as i32)),
            }
        }
    }

    impl Drop for Listener {
        fn drop(&mut self) {
            if self.handle.0 != 0 {
                // SAFETY: our own registration; no call comes after it returned.
                let _ = unsafe { PowerUnregisterSuspendResumeNotification(self.handle) };
            }
            // SAFETY: both made by `Box::into_raw` in `start`.
            unsafe {
                drop(Box::from_raw(self.params));
                drop(Box::from_raw(self.heard));
            }
        }
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
mod imp {
    pub struct Listener;

    impl Listener {
        pub fn start(_: super::Heard) -> std::io::Result<Listener> {
            Err(std::io::ErrorKind::Unsupported.into())
        }
    }
}

#[cfg(all(test, any(target_os = "macos", windows)))]
mod tests {
    use super::*;

    #[test]
    fn listening_starts_and_ends() {
        for _ in 0..5 {
            drop(SleepEvents::listen(|_| {}).expect("listens"));
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn only_going_to_sleep_and_waking_are_told() {
        assert_eq!(imp::meaning(imp::WILL_SLEEP), Some(Power::WillSleep));
        assert_eq!(imp::meaning(imp::POWERED_ON), Some(Power::Woke));
        assert_eq!(imp::meaning(imp::CAN_SLEEP), None, "it only asks");
    }

    #[cfg(windows)]
    #[test]
    fn only_going_to_sleep_and_waking_are_told() {
        assert_eq!(imp::meaning(4), Some(Power::WillSleep));
        assert_eq!(imp::meaning(18), Some(Power::Woke));
        assert_eq!(imp::meaning(7), None);
        assert_eq!(imp::meaning(10), None, "the charger");
    }
}
