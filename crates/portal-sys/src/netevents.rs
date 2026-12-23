//! Hearing about a change of network the moment it happens (Mission 11 §2.2):
//! an address came or went, a Wi-Fi network or a cable too.
//!
//! It only says that something changed; whoever wants to know what looks at
//! the interfaces. The systems report one real change as a handful of small
//! ones within a second, so the listener waits a moment before it looks.
//!
//! - macOS: the routing socket, where the kernel announces every change.
//! - Windows: `NotifyIpInterfaceChange` and `NotifyUnicastIpAddressChange`.

use std::io;

/// Listens until it's dropped.
pub struct NetworkEvents {
    _listener: imp::Listener,
}

impl NetworkEvents {
    /// `changed` runs on another thread for every change, and must be quick.
    pub fn listen(changed: impl Fn() + Send + Sync + 'static) -> io::Result<NetworkEvents> {
        imp::Listener::start(Box::new(changed)).map(|l| NetworkEvents { _listener: l })
    }
}

type Changed = Box<dyn Fn() + Send + Sync>;

#[cfg(target_vendor = "apple")]
mod imp {
    use std::fs::File;
    use std::io::{self, Read, Write};
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    use std::thread::JoinHandle;

    use super::Changed;

    /// RTM_NEWADDR, RTM_DELADDR and RTM_IFINFO (`net/route.h`; `libc` has them
    /// for the Mac, not for the phones, where the core has to compile as well).
    const ADDRESS_CHANGES: [i32; 3] = [0xc, 0xd, 0xe];
    // <net/route.h>: a route was added, deleted or changed; it goes through a
    // router; it's for a single computer (one of the many the kernel keeps)
    const ROUTE_CHANGES: [i32; 3] = [0x1, 0x2, 0x3];
    const THROUGH_ROUTER: i32 = 0x2;
    const ONE_HOST: i32 = 0x4;

    pub struct Listener {
        stop: Option<io::PipeWriter>,
        thread: Option<JoinHandle<()>>,
    }

    impl Listener {
        pub fn start(changed: Changed) -> io::Result<Listener> {
            // SAFETY: a new socket, checked before it's owned.
            let fd = unsafe { libc::socket(libc::PF_ROUTE, libc::SOCK_RAW, libc::AF_UNSPEC) };
            if fd < 0 {
                return Err(io::Error::last_os_error());
            }
            // SAFETY: `fd` is open and nobody else's.
            let socket = unsafe { OwnedFd::from_raw_fd(fd) };
            // SAFETY: plain flags on our own descriptor.
            unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) };
            let (stopped, stop) = io::pipe()?;
            let thread = std::thread::Builder::new()
                .name("network changes".into())
                .spawn(move || listen(File::from(socket), stopped, changed))?;
            Ok(Listener { stop: Some(stop), thread: Some(thread) })
        }
    }

    impl Drop for Listener {
        fn drop(&mut self) {
            if let Some(mut stop) = self.stop.take() {
                let _ = stop.write_all(&[0]);
            }
            if let Some(t) = self.thread.take() {
                let _ = t.join();
            }
        }
    }

    fn listen(mut socket: File, stopped: io::PipeReader, changed: Changed) {
        let mut buf = [0u8; 4096];
        loop {
            let wait = |fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 };
            let mut fds = [wait(stopped.as_raw_fd()), wait(socket.as_raw_fd())];
            // SAFETY: two valid entries, waited for without a time limit.
            let ready = unsafe { libc::poll(fds.as_mut_ptr(), 2, -1) };
            if ready < 0 && io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
                return;
            }
            if fds[0].revents != 0 {
                return;
            }
            if fds[1].revents != 0 {
                match socket.read(&mut buf) {
                    Ok(n) if is_change(&buf[..n]) => changed(),
                    Ok(_) => {}
                    // More came than it could hold: something changed for sure
                    Err(e) if e.raw_os_error() == Some(libc::ENOBUFS) => changed(),
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                    Err(_) => return,
                }
            }
        }
    }

    /// Is this message about an address, an interface or a router? (The kernel
    /// also reports every single computer it talks to.)
    pub(super) fn is_change(msg: &[u8]) -> bool {
        // struct rt_msghdr: length u16, version u8, type u8, index u16, (2), flags i32
        let Some(kind) = msg.get(3).map(|k| *k as i32) else { return false };
        if ADDRESS_CHANGES.contains(&kind) {
            return true;
        }
        let flags = msg.get(8..12).map_or(0, |f| i32::from_ne_bytes(f.try_into().expect("four bytes")));
        ROUTE_CHANGES.contains(&kind) && flags & THROUGH_ROUTER != 0 && flags & ONE_HOST == 0
    }
}

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;
    use std::io;

    use windows::Win32::Foundation::{HANDLE, NO_ERROR};
    use windows::Win32::NetworkManagement::IpHelper::{
        CancelMibChangeNotify2, MIB_IPINTERFACE_ROW, MIB_NOTIFICATION_TYPE, MIB_UNICASTIPADDRESS_ROW,
        NotifyIpInterfaceChange, NotifyUnicastIpAddressChange,
    };
    use windows::Win32::Networking::WinSock::AF_UNSPEC;

    use super::Changed;

    pub struct Listener {
        handles: Vec<HANDLE>,
        /// What the system calls; freed once nothing can call it any more.
        changed: *mut Changed,
    }

    // SAFETY: the handles may be cancelled from any thread, and `Changed` is
    // `Send + Sync`.
    unsafe impl Send for Listener {}
    unsafe impl Sync for Listener {}

    unsafe extern "system" fn on_interface(to: *const c_void, _: *const MIB_IPINTERFACE_ROW, _: MIB_NOTIFICATION_TYPE) {
        // SAFETY: `to` is the box below, which outlives the registration.
        unsafe { (*(to as *const Changed))() }
    }

    unsafe extern "system" fn on_address(
        to: *const c_void,
        _: *const MIB_UNICASTIPADDRESS_ROW,
        _: MIB_NOTIFICATION_TYPE,
    ) {
        // SAFETY: as above.
        unsafe { (*(to as *const Changed))() }
    }

    impl Listener {
        pub fn start(changed: Changed) -> io::Result<Listener> {
            let mut listener = Listener { handles: Vec::new(), changed: Box::into_raw(Box::new(changed)) };
            let to = Some(listener.changed as *const c_void);
            let (mut interfaces, mut addresses) = (HANDLE::default(), HANDLE::default());
            // SAFETY: the callbacks and what they're given live until `drop`.
            let first = unsafe { NotifyIpInterfaceChange(AF_UNSPEC, Some(on_interface), to, false, &mut interfaces) };
            if first == NO_ERROR {
                listener.handles.push(interfaces);
            }
            // SAFETY: as above.
            let second =
                unsafe { NotifyUnicastIpAddressChange(AF_UNSPEC, Some(on_address), to, false, &mut addresses) };
            if second == NO_ERROR {
                listener.handles.push(addresses);
            }
            match listener.handles.is_empty() {
                true => Err(io::Error::from_raw_os_error(first.0 as i32)),
                false => Ok(listener),
            }
        }
    }

    impl Drop for Listener {
        fn drop(&mut self) {
            for h in &self.handles {
                // SAFETY: our own registration. It returns once no callback runs.
                let _ = unsafe { CancelMibChangeNotify2(*h) };
            }
            // SAFETY: made by `Box::into_raw` in `start`; nothing calls it any more.
            drop(unsafe { Box::from_raw(self.changed) });
        }
    }
}

#[cfg(not(any(target_vendor = "apple", windows)))]
mod imp {
    pub struct Listener;

    impl Listener {
        pub fn start(_: super::Changed) -> std::io::Result<Listener> {
            Err(std::io::ErrorKind::Unsupported.into())
        }
    }
}

#[cfg(all(test, any(target_vendor = "apple", windows)))]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::{Duration, Instant};

    use super::*;

    #[test]
    fn listening_starts_and_ends_at_once() {
        let heard = Arc::new(AtomicU32::new(0));
        for _ in 0..20 {
            let h = heard.clone();
            let began = Instant::now();
            let events = NetworkEvents::listen(move || {
                h.fetch_add(1, Ordering::SeqCst);
            })
            .expect("listens");
            drop(events);
            assert!(began.elapsed() < Duration::from_secs(1), "{:?}", began.elapsed());
        }
    }

    #[cfg(target_vendor = "apple")]
    #[test]
    fn addresses_interfaces_and_routers_are_changes_and_single_computers_arent() {
        let msg = |kind: i32, flags: i32| {
            let mut m = vec![0u8; 92];
            m[3] = kind as u8;
            m[8..12].copy_from_slice(&flags.to_ne_bytes());
            m
        };
        for kind in [0xc, 0xd, 0xe] {
            assert!(imp::is_change(&msg(kind, 0)));
        }
        assert!(imp::is_change(&msg(0x1, 0x3)), "the router's route came");
        assert!(imp::is_change(&msg(0x2, 0x3)), "…or went");
        assert!(!imp::is_change(&msg(0x1, 0x3 | 0x4)), "a route to one computer");
        assert!(!imp::is_change(&msg(0x1, 0x1 | 0x400)), "a neighbour on this network");
        assert!(!imp::is_change(&[0; 3]), "too short to say");
    }
}
