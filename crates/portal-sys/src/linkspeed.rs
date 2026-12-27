//! How fast a network card says its connection is, and for Wi-Fi in which band
//! (Mission 12 §43). A send that began at 3 MB/s and rose to 20 by itself would
//! fit a Mac that sat on the slower band and changed, and the log couldn't say.
//!
//! Only what the systems tell anybody: no permission is asked for, nothing is
//! scanned, and never the network's name. (Windows 11 asks the person before it
//! tells a program about the Wi-Fi's channel, so there the band isn't asked for.)

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Band {
    Ghz2,
    Ghz5,
    Ghz6,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LinkSpeed {
    /// Megabits per second, as it sends just now.
    pub mbit: u64,
    pub band: Option<Band>,
}

impl std::fmt::Display for LinkSpeed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let band = match self.band {
            Some(Band::Ghz2) => "2.4 GHz, ",
            Some(Band::Ghz5) => "5 GHz, ",
            Some(Band::Ghz6) => "6 GHz, ",
            None => "",
        };
        write!(f, "{band}{} Mbit/s", self.mbit)
    }
}

/// Of the card with this name (macOS: `en0`) and number (Windows). None: it
/// doesn't say. Can take a moment: never on the core's task.
pub fn link_speed(name: &str, index: u32) -> Option<LinkSpeed> {
    imp::link_speed(name, index)
}

#[cfg(target_os = "macos")]
mod imp {
    use objc2::rc::{Retained, autoreleasepool};
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};
    use objc2_foundation::NSString;

    use super::{Band, LinkSpeed};

    #[link(name = "CoreWLAN", kind = "framework")]
    unsafe extern "C" {}

    pub fn link_speed(name: &str, _: u32) -> Option<LinkSpeed> {
        wifi(name).or_else(|| card(name))
    }

    /// The Wi-Fi's own numbers (`CWInterface`): the rate and the channel are for
    /// everybody, the network's name isn't and isn't asked for.
    fn wifi(name: &str) -> Option<LinkSpeed> {
        autoreleasepool(|_| {
            // SAFETY: documented calls of CoreWLAN, each answer checked for nil.
            unsafe {
                let client: Option<Retained<AnyObject>> = msg_send![class!(CWWiFiClient), sharedWiFiClient];
                let name = NSString::from_str(name);
                let card: Option<Retained<AnyObject>> = msg_send![&*client?, interfaceWithName: &*name];
                let card = card?;
                let rate: f64 = msg_send![&*card, transmitRate];
                let channel: Option<Retained<AnyObject>> = msg_send![&*card, wlanChannel];
                let band = channel.and_then(|c| {
                    let band: isize = msg_send![&*c, channelBand];
                    [Band::Ghz2, Band::Ghz5, Band::Ghz6].get(usize::try_from(band).ok()?.checked_sub(1)?).copied()
                });
                (rate >= 1.0).then_some(LinkSpeed { mbit: rate as u64, band })
            }
        })
    }

    /// Any other card: what the kernel has about it.
    fn card(name: &str) -> Option<LinkSpeed> {
        let mut all = std::ptr::null_mut();
        // SAFETY: the list is read before it's freed, and each pointer checked.
        unsafe {
            if libc::getifaddrs(&mut all) != 0 {
                return None;
            }
            let (mut at, mut found) = (all, None);
            while let Some(i) = at.as_ref() {
                let link = i.ifa_addr.as_ref().is_some_and(|a| i32::from(a.sa_family) == libc::AF_LINK);
                if link && !i.ifa_data.is_null() && std::ffi::CStr::from_ptr(i.ifa_name).to_bytes() == name.as_bytes() {
                    found = Some(u64::from((*(i.ifa_data as *const libc::if_data)).ifi_baudrate) / 1_000_000);
                }
                at = i.ifa_next;
            }
            libc::freeifaddrs(all);
            found.filter(|mbit| *mbit > 0).map(|mbit| LinkSpeed { mbit, band: None })
        }
    }
}

#[cfg(windows)]
mod imp {
    use windows::Win32::Foundation::NO_ERROR;
    use windows::Win32::NetworkManagement::IpHelper::{GetIfEntry2, MIB_IF_ROW2};

    use super::LinkSpeed;

    pub fn link_speed(_: &str, index: u32) -> Option<LinkSpeed> {
        let mut row = MIB_IF_ROW2 { InterfaceIndex: index, ..Default::default() };
        // SAFETY: a row of ours, with the number of the card that's asked about.
        let found = unsafe { GetIfEntry2(&mut row) } == NO_ERROR;
        let mbit = row.TransmitLinkSpeed / 1_000_000;
        // (a card without a connection says all ones)
        (found && (1..1_000_000).contains(&mbit)).then_some(LinkSpeed { mbit, band: None })
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
mod imp {
    pub fn link_speed(_: &str, _: u32) -> Option<super::LinkSpeed> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_words() {
        assert_eq!(LinkSpeed { mbit: 866, band: Some(Band::Ghz5) }.to_string(), "5 GHz, 866 Mbit/s");
        assert_eq!(LinkSpeed { mbit: 1000, band: None }.to_string(), "1000 Mbit/s");
    }

    /// Whatever this computer has: an answer or none, and quickly.
    #[test]
    fn asking_is_harmless() {
        let began = std::time::Instant::now();
        for name in ["en0", "en1", "lo0", "nothing like this"] {
            eprintln!("{name}: {:?}", link_speed(name, 1));
        }
        assert_eq!(link_speed("nothing like this", 4_000_000), None);
        assert!(began.elapsed().as_secs() < 5, "{:?}", began.elapsed());
    }
}
