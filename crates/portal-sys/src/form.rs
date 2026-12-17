//! Laptop or desktop (Mission 09 §2.3; docs/research/device-kind.md).
//!
//! macOS: a built-in battery means a laptop (IOKit power sources, a source of
//! type "InternalBattery"); the model name isn't used, newer Macs have generic
//! ones like `Mac15,3`. Windows: the system enclosure's chassis type from the
//! SMBIOS table, and when that says nothing useful, whether Windows reports a
//! system battery (a desktop on a UPS can look like it has one, so the chassis
//! type comes first). When nothing can be read, `form_factor` says None and the
//! core guesses.
//!
//! The decisions are plain functions tested on made-up inputs; the tests never
//! ask the computer they run on (Mission 09 §0.1).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Laptop,
    Desktop,
}

/// What the decision was based on
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Evidence {
    Battery,
    NoBattery,
    ChassisLaptop,
    ChassisDesktop,
}

/// This computer's form, and why; None when the system can't say.
pub fn form_factor() -> Option<(Form, Evidence)> {
    #[cfg(target_os = "macos")]
    {
        mac::power_source_types().map(|types| mac_form(&types))
    }
    #[cfg(windows)]
    {
        win_form(&win::chassis_types(), win::has_battery())
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        None
    }
}

/// macOS: the power sources IOKit lists, by type ("InternalBattery", "UPS")
pub fn mac_form(types: &[String]) -> (Form, Evidence) {
    if types.iter().any(|t| t == "InternalBattery") {
        (Form::Laptop, Evidence::Battery)
    } else {
        (Form::Desktop, Evidence::NoBattery)
    }
}

/// SMBIOS chassis types (DMTF DSP0134, 7.4.1) that are carried around
const LAPTOP_CHASSIS: [u8; 8] = [
    8,  // Portable
    9,  // Laptop
    10, // Notebook
    11, // Hand Held
    14, // Sub Notebook
    30, // Tablet
    31, // Convertible
    32, // Detachable
];
/// …and those that stay on a desk
const DESKTOP_CHASSIS: [u8; 15] = [
    3,  // Desktop
    4,  // Low Profile Desktop
    5,  // Pizza Box
    6,  // Mini Tower
    7,  // Tower
    13, // All in One
    15, // Space-saving
    16, // Lunch Box
    17, // Main Server Chassis
    23, // Rack Mount Chassis
    24, // Sealed-case PC
    25, // Multi-system chassis
    28, // Blade Enclosure
    35, // Mini PC
    36, // Stick PC
];

/// Windows: the chassis types first, then the battery (None: Windows couldn't say)
pub fn win_form(chassis: &[u8], battery: Option<bool>) -> Option<(Form, Evidence)> {
    for &c in chassis {
        if LAPTOP_CHASSIS.contains(&c) {
            return Some((Form::Laptop, Evidence::ChassisLaptop));
        }
        if DESKTOP_CHASSIS.contains(&c) {
            return Some((Form::Desktop, Evidence::ChassisDesktop));
        }
    }
    match battery? {
        true => Some((Form::Laptop, Evidence::Battery)),
        false => Some((Form::Desktop, Evidence::NoBattery)),
    }
}

/// The chassis types in a raw SMBIOS table as `GetSystemFirmwareTable('RSMB')`
/// returns it: an 8-byte header (its last four bytes the table's length),
/// then structures, each a formatted area (type, length, handle, …) followed
/// by strings ending in two NULs. Type 3 (System Enclosure) has the chassis
/// type at offset 5, its top bit the lock flag.
pub fn smbios_chassis(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let Some(len) = raw.get(4..8).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize) else {
        return out;
    };
    let table = &raw[8.min(raw.len())..raw.len().min(len.saturating_add(8))];
    let mut at = 0;
    while at + 4 <= table.len() {
        let (kind, size) = (table[at], table[at + 1] as usize);
        if kind == 127 || size < 4 {
            break;
        }
        if kind == 3
            && size > 5
            && let Some(&c) = table.get(at + 5)
        {
            out.push(c & 0x7f);
        }
        // Past the formatted area, then past its strings (two NULs)
        let mut end = at + size;
        while end + 1 < table.len() && !(table[end] == 0 && table[end + 1] == 0) {
            end += 1;
        }
        at = end + 2;
    }
    out
}

#[cfg(target_os = "macos")]
mod mac {
    use std::ffi::c_void;

    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2_foundation::{NSArray, NSDictionary, NSString};

    type CFTypeRef = *const c_void;

    #[link(name = "IOKit", kind = "framework")]
    unsafe extern "C" {
        fn IOPSCopyPowerSourcesInfo() -> CFTypeRef;
        /// A CFArray of power sources (owned)
        fn IOPSCopyPowerSourcesList(blob: CFTypeRef) -> CFTypeRef;
        /// A CFDictionary describing one (not owned)
        fn IOPSGetPowerSourceDescription(blob: CFTypeRef, ps: CFTypeRef) -> CFTypeRef;
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFRelease(cf: CFTypeRef);
    }

    /// Each power source's "Type" (kIOPSTypeKey); None if IOKit can't say
    pub fn power_source_types() -> Option<Vec<String>> {
        // SAFETY: IOKit's documented calls; the CF array and dictionaries are
        // toll-free bridged to NSArray / NSDictionary and only borrowed while
        // `blob` and `list` are alive; both are released once.
        unsafe {
            let blob = IOPSCopyPowerSourcesInfo();
            if blob.is_null() {
                return None;
            }
            let list = IOPSCopyPowerSourcesList(blob);
            if list.is_null() {
                CFRelease(blob);
                return None;
            }
            let sources = &*(list as *const NSArray<AnyObject>);
            let key = NSString::from_str("Type");
            let mut types = Vec::new();
            for ps in sources.iter() {
                let desc = IOPSGetPowerSourceDescription(blob, Retained::as_ptr(&ps) as CFTypeRef);
                if desc.is_null() {
                    continue;
                }
                let desc = &*(desc as *const NSDictionary<NSString, AnyObject>);
                if let Some(t) = desc.objectForKey(&key).and_then(|t| t.downcast::<NSString>().ok()) {
                    types.push(t.to_string());
                }
            }
            CFRelease(list);
            CFRelease(blob);
            Some(types)
        }
    }
}

#[cfg(windows)]
mod win {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    use windows::Win32::System::SystemInformation::{GetSystemFirmwareTable, RSMB};

    /// The System Enclosure chassis types from the raw SMBIOS table
    pub fn chassis_types() -> Vec<u8> {
        // SAFETY: the documented two-call pattern: the size, then the table
        unsafe {
            let size = GetSystemFirmwareTable(RSMB, 0, None);
            if size == 0 {
                return Vec::new();
            }
            let mut raw = vec![0u8; size as usize];
            let got = GetSystemFirmwareTable(RSMB, 0, Some(&mut raw));
            if got == 0 || got > size {
                return Vec::new();
            }
            raw.truncate(got as usize);
            super::smbios_chassis(&raw)
        }
    }

    /// Whether Windows reports a system battery (BatteryFlag 128: none; 255: unknown)
    pub fn has_battery() -> Option<bool> {
        let mut status = SYSTEM_POWER_STATUS::default();
        // SAFETY: fills the struct we own
        unsafe { GetSystemPowerStatus(&mut status) }.ok()?;
        match status.BatteryFlag {
            255 => None,
            128 => Some(false),
            _ => Some(true),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mac_with_an_internal_battery_is_a_laptop_and_one_without_a_desktop() {
        assert_eq!(mac_form(&["InternalBattery".into()]), (Form::Laptop, Evidence::Battery));
        // A Mac mini on a UPS: still a desktop
        assert_eq!(mac_form(&["UPS".into()]), (Form::Desktop, Evidence::NoBattery));
        assert_eq!(mac_form(&[]), (Form::Desktop, Evidence::NoBattery));
    }

    #[test]
    fn windows_goes_by_the_chassis_first_then_the_battery() {
        assert_eq!(win_form(&[10], Some(false)), Some((Form::Laptop, Evidence::ChassisLaptop)));
        assert_eq!(win_form(&[31], None), Some((Form::Laptop, Evidence::ChassisLaptop)));
        // A tower on a UPS reports a battery: the chassis wins
        assert_eq!(win_form(&[7], Some(true)), Some((Form::Desktop, Evidence::ChassisDesktop)));
        // "Other" / "Unknown" chassis: the battery decides
        assert_eq!(win_form(&[1, 2], Some(true)), Some((Form::Laptop, Evidence::Battery)));
        assert_eq!(win_form(&[2], Some(false)), Some((Form::Desktop, Evidence::NoBattery)));
        assert_eq!(win_form(&[], None), None);
    }

    /// A made-up table: a BIOS structure (type 0) with strings, a System
    /// Enclosure (type 3) of chassis type 9 with its lock bit set, the end marker
    fn table() -> Vec<u8> {
        let mut t = Vec::new();
        t.extend([0u8, 6, 0x00, 0x00, 1, 2]);
        t.extend(b"Vendor\0Version\0\0");
        t.extend([3u8, 9, 0x01, 0x00, 1, 0x80 | 9, 3, 3, 3]);
        t.extend(b"Maker\0\0");
        t.extend([127u8, 4, 0xff, 0xff, 0, 0]);
        let mut raw = vec![0, 3, 4, 0];
        raw.extend((t.len() as u32).to_le_bytes());
        raw.extend(t);
        raw
    }

    #[test]
    fn the_chassis_type_is_read_from_the_smbios_table() {
        assert_eq!(smbios_chassis(&table()), vec![9]);
    }

    #[test]
    fn a_short_or_broken_table_reads_as_nothing() {
        assert_eq!(smbios_chassis(&[]), Vec::<u8>::new());
        assert_eq!(smbios_chassis(&[0, 3, 4, 0, 200, 0, 0, 0, 3]), Vec::<u8>::new());
        // A structure with an impossible length stops the walk
        assert_eq!(smbios_chassis(&[0, 3, 4, 0, 6, 0, 0, 0, 3, 2, 0, 0, 0, 0]), Vec::<u8>::new());
    }
}
