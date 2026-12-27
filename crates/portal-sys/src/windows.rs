//! Windows-only helpers.

use std::io;

use windows::Win32::Foundation::{HLOCAL, LocalFree};
use windows::Win32::Security::Cryptography::{
    CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
};
use windows::core::PCWSTR;

/// Maps a `windows::core::Error` to an `io::Error`, keeping Win32 codes so
/// `kind()` works (e.g. ERROR_ALREADY_EXISTS -> AlreadyExists).
pub(crate) fn to_io_error(e: windows::core::Error) -> io::Error {
    let hr = e.code().0 as u32;
    if hr & 0xFFFF_0000 == 0x8007_0000 {
        io::Error::from_raw_os_error((hr & 0xFFFF) as i32)
    } else {
        io::Error::other(e)
    }
}

pub(crate) fn dpapi(input: &[u8], seal: bool) -> io::Result<Vec<u8>> {
    let len =
        u32::try_from(input.len()).map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "secret too large"))?;
    let data_in = CRYPT_INTEGER_BLOB { cbData: len, pbData: input.as_ptr() as *mut u8 };
    let mut data_out = CRYPT_INTEGER_BLOB::default();
    // SAFETY: data_in points at `input` for the duration of the call; data_out
    // is filled by the OS and released with LocalFree below.
    unsafe {
        if seal {
            CryptProtectData(&data_in, PCWSTR::null(), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut data_out)
        } else {
            CryptUnprotectData(&data_in, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut data_out)
        }
        .map_err(to_io_error)?;
        let out = std::slice::from_raw_parts(data_out.pbData, data_out.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(data_out.pbData.cast())));
        Ok(out)
    }
}

// ---- Connection doctor probes ---------------------------------------------

use std::path::Path;

use windows::Win32::NetworkManagement::WindowsFirewall::{
    INetFwPolicy2, INetFwRule, INetFwRules, NET_FW_ACTION_ALLOW, NET_FW_ACTION_BLOCK, NET_FW_RULE_DIR_IN, NetFwPolicy2,
};
use windows::Win32::Networking::NetworkListManager::{
    INetworkListManager, NLM_ENUM_NETWORK_CONNECTED, NLM_NETWORK_CATEGORY_DOMAIN_AUTHENTICATED,
    NLM_NETWORK_CATEGORY_PRIVATE, NetworkListManager,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize, IDispatch,
};
use windows::Win32::System::Ole::IEnumVARIANT;
use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::System::Variant::{VARIANT, VT_DISPATCH, VariantClear};
use windows::core::{Interface, w};

/// COM for the current thread, for as long as this lives.
pub(crate) struct Com(bool);

impl Com {
    pub(crate) fn init(how: COINIT) -> Com {
        // S_OK and S_FALSE need balancing; RPC_E_CHANGED_MODE means the
        // thread already has COM in another mode, which is fine to use.
        let hr = unsafe { CoInitializeEx(None, how) };
        Com(hr.is_ok())
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetCategory {
    Public,
    Private,
    Domain,
}

/// One connected network as Windows classifies it.
#[derive(Clone, Debug)]
pub struct NetProfile {
    /// "Home Wi-Fi", "Unidentified network"
    pub name: String,
    pub category: NetCategory,
    /// Adapter GUIDs, `{XXXXXXXX-...}` upper case (netdev's `name` on Windows).
    pub adapters: Vec<String>,
}

pub fn network_profiles() -> io::Result<Vec<NetProfile>> {
    let _com = Com::init(COINIT_MULTITHREADED);
    let mut out = Vec::new();
    // SAFETY: plain COM calls on interfaces we own; all out-params are checked.
    unsafe {
        let nlm: INetworkListManager = CoCreateInstance(&NetworkListManager, None, CLSCTX_ALL).map_err(to_io_error)?;
        let networks = nlm.GetNetworks(NLM_ENUM_NETWORK_CONNECTED).map_err(to_io_error)?;
        loop {
            let mut slot = [None];
            let mut fetched = 0u32;
            if networks.Next(&mut slot, Some(&mut fetched)).is_err() || fetched == 0 {
                break;
            }
            let Some(net) = slot[0].take() else { break };
            let name = net.GetName().map(|b| b.to_string()).unwrap_or_default();
            let category = match net.GetCategory().map_err(to_io_error)? {
                c if c == NLM_NETWORK_CATEGORY_PRIVATE => NetCategory::Private,
                c if c == NLM_NETWORK_CATEGORY_DOMAIN_AUTHENTICATED => NetCategory::Domain,
                _ => NetCategory::Public,
            };
            let mut adapters = Vec::new();
            if let Ok(conns) = net.GetNetworkConnections() {
                loop {
                    let mut c = [None];
                    let mut got = 0u32;
                    if conns.Next(&mut c, Some(&mut got)).is_err() || got == 0 {
                        break;
                    }
                    if let Some(conn) = c[0].take()
                        && let Ok(guid) = conn.GetAdapterId()
                    {
                        adapters.push(format!("{{{guid:?}}}").to_uppercase());
                    }
                }
            }
            out.push(NetProfile { name, category, adapters });
        }
    }
    Ok(out)
}

/// Windows Firewall inbound rules that name this program.
#[derive(Clone, Debug, Default)]
pub struct FirewallRules {
    /// Union of NET_FW_PROFILE2_* bits (1 Domain, 2 Private, 4 Public) of
    /// enabled inbound Allow rules.
    pub allow_profiles: i32,
    /// Names of enabled inbound Block rules (these beat any Allow rule).
    pub block: Vec<String>,
}

pub fn firewall_rules_for(exe: &Path) -> io::Result<FirewallRules> {
    let _com = Com::init(COINIT_MULTITHREADED);
    let mut out = FirewallRules::default();
    // SAFETY: plain COM calls on interfaces we own.
    unsafe {
        let policy: INetFwPolicy2 = CoCreateInstance(&NetFwPolicy2, None, CLSCTX_ALL).map_err(to_io_error)?;
        let rules = policy.Rules().map_err(to_io_error)?;
        for rule in rules_that_name(&rules, exe).map_err(to_io_error)? {
            let enabled = rule.Enabled().map(|b| b.as_bool()).unwrap_or(false);
            let inbound = rule.Direction().map(|d| d == NET_FW_RULE_DIR_IN).unwrap_or(false);
            if !enabled || !inbound {
                continue;
            }
            match rule.Action() {
                Ok(a) if a == NET_FW_ACTION_ALLOW => out.allow_profiles |= rule.Profiles().unwrap_or(0),
                Ok(a) if a == NET_FW_ACTION_BLOCK => {
                    out.block.push(rule.Name().map(|b| b.to_string()).unwrap_or_else(|_| "(unnamed rule)".into()))
                }
                _ => {}
            }
        }
    }
    Ok(out)
}

/// Every rule for this program, in both directions, on or off.
pub(crate) fn rules_that_name(rules: &INetFwRules, exe: &Path) -> windows::core::Result<Vec<INetFwRule>> {
    let want = exe.to_string_lossy().to_lowercase();
    let mut found = Vec::new();
    // SAFETY: COM enumeration; each VARIANT is cleared after use.
    unsafe {
        let en: IEnumVARIANT = rules._NewEnum()?.cast()?;
        loop {
            let mut var = [VARIANT::default()];
            let mut fetched = 0u32;
            let hr = en.Next(&mut var, &mut fetched);
            if hr.is_err() || fetched == 0 {
                break;
            }
            let rule: Option<INetFwRule> = if var[0].Anonymous.Anonymous.vt == VT_DISPATCH {
                let disp: Option<IDispatch> = (*var[0].Anonymous.Anonymous.Anonymous.pdispVal).clone();
                disp.and_then(|d| d.cast().ok())
            } else {
                None
            };
            let _ = VariantClear(&mut var[0]);
            let Some(rule) = rule else { continue };
            if rule.ApplicationName().is_ok_and(|b| b.to_string().to_lowercase() == want) {
                found.push(rule);
            }
        }
    }
    Ok(found)
}

/// Windows Security → Ransomware protection → Controlled folder access.
/// `None` if it can't be read.
pub fn controlled_folder_access() -> Option<bool> {
    let mut value = 0u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    // SAFETY: value/size describe a valid u32 buffer.
    let result = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!("SOFTWARE\\Microsoft\\Windows Defender\\Windows Defender Exploit Guard\\Controlled Folder Access"),
            w!("EnableControlledFolderAccess"),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut value as *mut u32).cast()),
            Some(&mut size),
        )
    };
    result.is_ok().then_some(value == 1)
}

/// Does the program with this window answer? Asked of Windows itself, so the
/// program needs to do nothing for it, not even be awake for the question. None:
/// there's no such window, or it's another process's.
pub fn window_answers(class: &str, title: &str, pid: u32, within: std::time::Duration) -> Option<bool> {
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, GetWindowThreadProcessId, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_NULL,
    };
    let (class, title) = (windows::core::HSTRING::from(class), windows::core::HSTRING::from(title));
    // SAFETY: plain Win32 calls; WM_NULL does nothing but come back.
    unsafe {
        let hwnd = FindWindowW(&class, &title).ok()?;
        let mut whose = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut whose));
        if whose != pid {
            return None;
        }
        let ms = within.as_millis() as u32;
        Some(SendMessageTimeoutW(hwnd, WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, ms, None).0 != 0)
    }
}

/// A plain message of the system's own, for a program that has no window yet and won't get one. Comes back
/// once somebody has read it.
///
/// It stands above every other window. A program that has waited for a while isn't let to the front any more:
/// its message lay behind what was open, with only a mark on the taskbar, and `MB_TOPMOST` changed nothing
/// (both seen on GitHub's Windows). A window that's there already may be put above the others, though, as in
/// `raise_without_focus`.
pub fn say(title: &str, words: &str) {
    use windows::Win32::UI::WindowsAndMessaging::{MB_ICONINFORMATION, MB_OK, MB_SETFOREGROUND, MessageBoxW};
    let (title, words) = (windows::core::HSTRING::from(title), windows::core::HSTRING::from(words));
    let its_title = title.clone();
    let _ = std::thread::Builder::new().name("ithmo-message".into()).spawn(move || {
        for _ in 0..100 {
            std::thread::sleep(std::time::Duration::from_millis(50));
            if keep_our_message_above(&its_title) {
                return;
            }
        }
    });
    // SAFETY: two texts that live until it's closed, and no window it belongs to.
    unsafe { MessageBoxW(None, &words, &title, MB_OK | MB_ICONINFORMATION | MB_SETFOREGROUND) };
}

/// This program's own message with this title: from now on above all ordinary windows. False: it isn't on
/// screen yet. (Looked up by the name of its kind and its title; one of another program's is passed over.)
fn keep_our_message_above(title: &windows::core::HSTRING) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowExW, GetWindowThreadProcessId, HWND_TOPMOST, IsWindowVisible, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
        SetWindowPos,
    };
    let kind = windows::core::HSTRING::from("#32770");
    let mut after = None;
    // SAFETY: plain Win32 calls; only a window of this very program is changed.
    unsafe {
        // (never without end: one that goes while this looks can send it back to the beginning)
        for _ in 0..200 {
            let Ok(hwnd) = FindWindowExW(None, after, &kind, title) else { break };
            let mut whose = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut whose));
            if whose == std::process::id() && IsWindowVisible(hwnd).as_bool() {
                let still = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
                return SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, still).is_ok();
            }
            after = Some(hwnd);
        }
    }
    false
}

/// Brings a window that's shown already in front of the others without
/// activating it (Mission 08 §2.4): whatever the person is typing in keeps the
/// keyboard. A hidden one is shown by the window's owner (`tao`), never here:
/// it keeps a note of its own of what's shown, and one that it knows nothing of
/// ignored ×, while − and □ hid it (Mission 11 §12.4).
///
/// Windows doesn't let a program in the background put its window above the one
/// somebody works in: with `HWND_TOP` it stayed behind that. It does let it
/// make the window one of those that are always on top, and then not any more,
/// which leaves it above all the ordinary ones.
pub fn raise_without_focus(hwnd: isize) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        HWND_NOTOPMOST, HWND_TOPMOST, IsIconic, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
        SetWindowPos, ShowWindow,
    };
    let hwnd = HWND(hwnd as *mut core::ffi::c_void);
    // SAFETY: plain Win32 calls on a window handle Tauri gave us.
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
        for above in [HWND_TOPMOST, HWND_NOTOPMOST] {
            let _ = SetWindowPos(hwnd, Some(above), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }
}
