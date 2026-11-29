//! The Windows taskbar's theme, for the tray icon (Mission 07 §2): a black
//! mark on a light taskbar, a white one on a dark taskbar. The taskbar follows
//! "Choose your default Windows mode" (`SystemUsesLightTheme`), not the apps'
//! mode the window follows, so it's read from the registry and watched.
//! Elsewhere these are fixed answers (macOS recolours a template image).

/// The taskbar uses the light theme. Windows 10's default (no value) is dark.
#[cfg(windows)]
pub fn is_light() -> bool {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
    use windows::core::w;
    let mut value = 0u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    // SAFETY: value/size describe a valid u32 buffer.
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("SystemUsesLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut value as *mut u32).cast()),
            Some(&mut size),
        )
    };
    result.is_ok() && value == 1
}

#[cfg(not(windows))]
pub fn is_light() -> bool {
    false
}

/// The notification area's icon size in pixels at the current scaling
/// (16 at 100 %, 24 at 150 %, 32 at 200 %).
#[cfg(windows)]
pub fn icon_px() -> u32 {
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSMICON};
    // SAFETY: no arguments to get wrong.
    let px = unsafe { GetSystemMetrics(SM_CXSMICON) };
    u32::try_from(px).ok().filter(|p| *p > 0).unwrap_or(16)
}

#[cfg(not(windows))]
pub fn icon_px() -> u32 {
    32
}

/// Calls `changed(light)` whenever the taskbar's theme changes, from a thread
/// that waits on the registry key (no polling). Returns at once; the thread
/// lives as long as the app.
#[cfg(windows)]
pub fn watch(changed: impl Fn(bool) + Send + 'static) {
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_NOTIFY, KEY_READ, REG_NOTIFY_CHANGE_LAST_SET, RegCloseKey,
        RegNotifyChangeKeyValue, RegOpenKeyExW,
    };
    use windows::core::w;
    std::thread::Builder::new()
        .name("taskbar-theme".into())
        .spawn(move || {
            let mut key = HKEY::default();
            // SAFETY: key receives an open handle, closed below.
            let opened = unsafe {
                RegOpenKeyExW(
                    HKEY_CURRENT_USER,
                    w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
                    Some(0),
                    KEY_NOTIFY | KEY_READ,
                    &mut key,
                )
            };
            if opened.is_err() {
                return;
            }
            let mut last = is_light();
            loop {
                // SAFETY: a valid key; synchronous wait (no event handle).
                let waited = unsafe { RegNotifyChangeKeyValue(key, false, REG_NOTIFY_CHANGE_LAST_SET, None, false) };
                if waited.is_err() {
                    break;
                }
                let now = is_light();
                if now != last {
                    last = now;
                    changed(now);
                }
            }
            // SAFETY: opened above.
            unsafe {
                let _ = RegCloseKey(key);
            }
        })
        .map(|_| ())
        .unwrap_or_default();
}

#[cfg(not(windows))]
pub fn watch(_changed: impl Fn(bool) + Send + 'static) {}
