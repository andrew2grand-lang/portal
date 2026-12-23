//! Hearing sooner whether anybody answers (Mission 11 §2.4).
//!
//! Windows sends the first packet of a connection again after a second, and
//! when the other computer says that nobody listens there it asks again for
//! two seconds before it passes that on. A try to reach a computer is replaced
//! by a newer one after two, so it never heard "refused" and could only say
//! "no answer". Here the first packet goes again after half a second, and a
//! refusal is passed on after about one. macOS passes it on at once.

use std::io;

#[cfg(windows)]
pub fn ask_again_soon(socket: &impl std::os::windows::io::AsRawSocket) -> io::Result<()> {
    use windows::Win32::Networking::WinSock::{
        SIO_TCP_INITIAL_RTO, SOCKET, TCP_INITIAL_RTO_PARAMETERS, WSAGetLastError, WSAIoctl,
    };

    let how = TCP_INITIAL_RTO_PARAMETERS { Rtt: 500, MaxSynRetransmissions: 2 };
    let mut out = 0;
    // SAFETY: `how` is read before the call returns; the socket is open.
    let r = unsafe {
        WSAIoctl(
            SOCKET(socket.as_raw_socket() as usize),
            SIO_TCP_INITIAL_RTO,
            Some(std::ptr::from_ref(&how).cast()),
            size_of::<TCP_INITIAL_RTO_PARAMETERS>() as u32,
            None,
            0,
            &mut out,
            None,
            None,
        )
    };
    match r {
        0 => Ok(()),
        // SAFETY: reads this thread's last error.
        _ => Err(io::Error::from_raw_os_error(unsafe { WSAGetLastError() }.0)),
    }
}

/// (Nothing to change here.)
#[cfg(not(windows))]
pub fn ask_again_soon<T>(_: &T) -> io::Result<()> {
    Ok(())
}
