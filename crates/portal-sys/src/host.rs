//! The computer's user-facing name ("Sam's MacBook Pro", "DESK-PC") and
//! which version of its OS it runs (for the technical log).

/// Returns the name the user gave this computer, if the OS has one.
pub fn computer_name() -> Option<String> {
    imp::computer_name().map(|n| n.trim().to_owned()).filter(|n| !n.is_empty())
}

/// "macOS 15.1 (24B83)", "Windows 11 23H2 (build 22631)"; the bare OS name
/// when the version can't be read.
pub fn os_version() -> String {
    imp::os_version().unwrap_or_else(|| std::env::consts::OS.to_owned())
}

/// The version of macOS this is, as numbers; None on another system.
pub fn macos() -> Option<Version> {
    #[cfg(target_os = "macos")]
    {
        imp::version()
    }
    #[cfg(not(target_os = "macos"))]
    {
        None
    }
}

/// A version of macOS: "14", "15.1" and "14.6.1" are written as people write them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl Version {
    /// "14.0", "15", "14.6.1". None for anything else.
    pub fn parse(text: &str) -> Option<Version> {
        let mut parts = [0u32; 3];
        let mut given = text.trim().split('.');
        for (i, part) in parts.iter_mut().enumerate() {
            match given.next() {
                Some(digits) => *part = digits.parse().ok()?,
                None if i == 0 => return None,
                None => {}
            }
        }
        let [major, minor, patch] = parts;
        given.next().is_none().then_some(Version { major, minor, patch })
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.major)?;
        if self.minor > 0 || self.patch > 0 {
            write!(f, ".{}", self.minor)?;
        }
        if self.patch > 0 {
            write!(f, ".{}", self.patch)?;
        }
        Ok(())
    }
}

/// The day it is here: (year, month 1 to 12, day).
pub fn today() -> (i32, u32, u32) {
    #[cfg(windows)]
    {
        // SAFETY: takes nothing and returns a plain struct.
        let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        (i32::from(now.wYear), u32::from(now.wMonth), u32::from(now.wDay))
    }
    #[cfg(unix)]
    {
        // SAFETY: `time` and `localtime_r` only write to what they're given here.
        let day = unsafe {
            let now = libc::time(std::ptr::null_mut());
            let mut day: libc::tm = std::mem::zeroed();
            libc::localtime_r(&now, &mut day);
            day
        };
        (day.tm_year + 1900, day.tm_mon as u32 + 1, day.tm_mday as u32)
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use std::ffi::{CStr, c_void};

    use objc2::rc::Retained;
    use objc2_foundation::{NSProcessInfo, NSString};

    use super::Version;

    #[link(name = "SystemConfiguration", kind = "framework")]
    unsafe extern "C" {
        /// The name in System Settings → General → Sharing; ours to release.
        /// (`scutil --get ComputerName`, which this replaces, prints the same.)
        fn SCDynamicStoreCopyComputerName(store: *const c_void, encoding: *mut u32) -> *mut NSString;
    }

    pub fn computer_name() -> Option<String> {
        // SAFETY: no store and no encoding wanted: both may be null. The CFString it
        // returns is an NSString, and "Copy" means that it's ours.
        let name =
            unsafe { Retained::from_raw(SCDynamicStoreCopyComputerName(std::ptr::null(), std::ptr::null_mut())) };
        name.map(|n| n.to_string())
    }

    /// A text the kernel knows about itself
    fn kernel(name: &CStr) -> Option<String> {
        let mut text = [0u8; 256];
        let mut size = text.len();
        // SAFETY: `size` says how long `text` is, and the kernel writes no more than that.
        let answer =
            unsafe { libc::sysctlbyname(name.as_ptr(), text.as_mut_ptr().cast(), &mut size, std::ptr::null_mut(), 0) };
        (answer == 0).then(|| CStr::from_bytes_until_nul(&text).ok()?.to_str().ok().map(str::to_owned)).flatten()
    }

    pub fn version() -> Option<Version> {
        let said = NSProcessInfo::processInfo().operatingSystemVersion();
        let part = |n: isize| u32::try_from(n).ok();
        let said = Version {
            major: part(said.majorVersion)?,
            minor: part(said.minorVersion)?,
            patch: part(said.patchVersion)?,
        };
        let darwin = kernel(c"kern.osrelease").and_then(|r| r.split('.').next()?.parse().ok());
        Some(really(said, darwin))
    }

    /// macOS says an older version of itself to a program built with older tools than its
    /// own: 10.16 for 11 and later, 16 for 26 and later. The kernel's number doesn't pretend:
    /// 20 to 24 are macOS 11 to 15, and from 25 on it's one less than macOS's own.
    pub(super) fn really(said: Version, darwin: Option<u32>) -> Version {
        let major = match darwin {
            Some(d @ 20..=24) => d - 9,
            Some(d @ 25..) => d + 1,
            _ => return said,
        };
        if major == said.major { said } else { Version { major, ..said } }
    }

    pub fn os_version() -> Option<String> {
        let v = version()?;
        // (As macOS writes it itself: "26.0", but "26.0.1")
        let patch = if v.patch > 0 { format!(".{}", v.patch) } else { String::new() };
        Some(format!("macOS {}.{}{patch} ({})", v.major, v.minor, kernel(c"kern.osversion")?))
    }
}

#[cfg(windows)]
mod imp {
    use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
    use windows::Win32::System::SystemInformation::{ComputerNameDnsHostname, GetComputerNameExW};
    use windows::core::{PCWSTR, PWSTR, w};

    /// A string value under HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion
    fn current_version(name: PCWSTR) -> Option<String> {
        let mut buf = [0u16; 128];
        let mut size = std::mem::size_of_val(&buf) as u32;
        // SAFETY: buf/size describe a valid buffer of `size` bytes.
        unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"),
                name,
                RRF_RT_REG_SZ,
                None,
                Some(buf.as_mut_ptr().cast()),
                Some(&mut size),
            )
        }
        .ok()
        .ok()?;
        let len = (size as usize / 2).saturating_sub(1).min(buf.len());
        Some(String::from_utf16_lossy(&buf[..len]))
    }

    pub fn os_version() -> Option<String> {
        let build = current_version(w!("CurrentBuildNumber"))?;
        // Windows 11 still says "Windows 10" in ProductName; the build tells.
        let name = if build.parse::<u32>().is_ok_and(|b| b >= 22000) { "Windows 11" } else { "Windows 10" };
        Some(match current_version(w!("DisplayVersion")) {
            Some(v) => format!("{name} {v} (build {build})"),
            None => format!("{name} (build {build})"),
        })
    }

    pub fn computer_name() -> Option<String> {
        let mut buf = [0u16; 256];
        let mut len = buf.len() as u32;
        // SAFETY: buf is valid for `len` UTF-16 units; the OS writes at most that many.
        unsafe { GetComputerNameExW(ComputerNameDnsHostname, Some(PWSTR(buf.as_mut_ptr())), &mut len) }.ok()?;
        Some(String::from_utf16_lossy(&buf[..len as usize]))
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
mod imp {
    pub fn computer_name() -> Option<String> {
        std::fs::read_to_string("/etc/hostname").ok()
    }

    pub fn os_version() -> Option<String> {
        let text = std::fs::read_to_string("/etc/os-release").ok()?;
        let line = text.lines().find(|l| l.starts_with("PRETTY_NAME="))?;
        Some(line.trim_start_matches("PRETTY_NAME=").trim_matches('"').to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_which_os_version_this_is() {
        let v = os_version();
        eprintln!("{v}");
        #[cfg(target_os = "macos")]
        assert!(v.starts_with("macOS 1") || v.starts_with("macOS 2"), "{v}");
        #[cfg(windows)]
        assert!(v.starts_with("Windows 1") && v.contains("build "), "{v}");
        assert!(!v.is_empty());
        assert_eq!(macos().is_some(), cfg!(target_os = "macos"));
    }

    #[test]
    fn a_version_is_read_compared_and_written_as_people_do() {
        let v = |t: &str| Version::parse(t).unwrap_or_else(|| panic!("{t}"));
        assert_eq!(v("14"), v("14.0"));
        assert_eq!(v("14.0.0"), Version { major: 14, minor: 0, patch: 0 });
        assert!(v("13.7.8") < v("14.0") && v("14.6") < v("14.10") && v("15.1") < v("26"));
        for (given, said) in [("14.0", "14"), ("14.6", "14.6"), ("14.6.1", "14.6.1"), ("14.0.1", "14.0.1")] {
            assert_eq!(v(given).to_string(), said);
        }
        for bad in ["", "14.", ".5", "Sonoma", "14.0.0.1", "14-beta", "-14"] {
            assert_eq!(Version::parse(bad), None, "{bad:?}");
        }
    }

    /// What macOS tells a program that was built with older tools.
    #[cfg(target_os = "macos")]
    #[test]
    fn an_older_number_said_for_old_programs_isnt_believed() {
        let v = |major, minor| Version { major, minor, patch: 0 };
        assert_eq!(imp::really(v(16, 6), Some(25)), v(26, 6));
        assert_eq!(imp::really(v(26, 6), Some(25)), v(26, 6));
        assert_eq!(imp::really(v(15, 1), Some(24)), v(15, 1));
        assert_eq!(imp::really(v(14, 6), Some(23)), v(14, 6));
        assert_eq!(imp::really(v(14, 6), None), v(14, 6), "no kernel number: as said");
    }

    /// The same words as the two tools it replaces: they're started here, and only on
    /// GitHub's computers (check.yml).
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "starts scutil and sw_vers: GitHub's computers only"]
    fn says_what_scutil_and_sw_vers_say() {
        let run = |tool: &str, args: &[&str]| {
            let out = std::process::Command::new(tool).args(args).output().unwrap();
            assert!(out.status.success(), "{tool}: {out:?}");
            String::from_utf8(out.stdout).unwrap().trim().to_owned()
        };
        let (version, build) =
            (run("/usr/bin/sw_vers", &["-productVersion"]), run("/usr/bin/sw_vers", &["-buildVersion"]));
        eprintln!("{} | sw_vers: {version} ({build}) | NSProcessInfo's own word: {}", os_version(), {
            let v = objc2_foundation::NSProcessInfo::processInfo().operatingSystemVersion();
            format!("{}.{}.{}", v.majorVersion, v.minorVersion, v.patchVersion)
        });
        assert_eq!(os_version(), format!("macOS {version} ({build})"));
        assert_eq!(macos(), Version::parse(&version));
        assert_eq!(computer_name().unwrap(), run("/usr/sbin/scutil", &["--get", "ComputerName"]));
    }
}
