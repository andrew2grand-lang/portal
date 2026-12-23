//! Ithmo's Windows Firewall rules, written by Ithmo itself (Mission 11 §12.1).
//!
//! Two rules let the other computers in: TCP for files, UDP for finding each
//! other, on every kind of network (plenty of home networks end up marked
//! Public). Pressing Cancel on Windows' "allow this app?" question leaves an
//! inbound Block rule for the program, and Block always wins, so writing them
//! also takes away every other inbound rule for the program.
//!
//! Only an administrator may change rules. So "Fix it" starts Ithmo a second
//! time as one, with [`ALLOW_ARG`] and nothing else: Windows asks about
//! "Ithmo", and that start does this one thing and ends. The installer, which
//! is an administrator already, starts it the same way after it has written the
//! files, and the uninstaller with [`FORGET_ARG`] before it removes them. (Up to
//! beta.4 it was a hidden, encoded PowerShell, and `netsh` in the installer: what
//! virus scanners look for.)
//!
//! Neither argument takes a path or a name: the rules are always for the very
//! program that's running, so nobody can use Ithmo to open the firewall for
//! something else.

use std::ffi::{OsStr, OsString};

pub const ALLOW_ARG: &str = "--allow-in-firewall";
pub const FORGET_ARG: &str = "--forget-in-firewall";

/// The arguments ask for one of the two, but there's something else beside it.
pub const REFUSED: i32 = 87; // Windows' own "the parameter is incorrect"

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Job {
    Allow,
    Forget,
}

/// What this start is for, by its arguments (without the program's own name).
/// None: an ordinary start.
pub fn asked(args: &[OsString]) -> Option<Result<Job, i32>> {
    let job = match args.first()? {
        a if a == OsStr::new(ALLOW_ARG) => Job::Allow,
        a if a == OsStr::new(FORGET_ARG) => Job::Forget,
        _ => return None,
    };
    Some(if args.len() == 1 { Ok(job) } else { Err(REFUSED) })
}

/// One of the two rules: its protocol, and what Windows shows about it.
pub struct Rule {
    /// As the firewall counts them (IANA's numbers)
    pub protocol: i32,
    pub about: &'static str,
}

pub const RULES: [Rule; 2] = [
    Rule { protocol: 6, about: "receive files from your other computer" },
    Rule { protocol: 17, about: "find your other computer (mDNS and broadcast)" },
];

#[cfg(windows)]
pub use imp::{FirewallFix, do_it_if_asked, fix};

#[cfg(windows)]
mod imp {
    use std::io;
    use std::path::Path;
    use std::time::Duration;

    use windows::Win32::Foundation::{CloseHandle, E_FAIL, ERROR_CANCELLED, VARIANT_TRUE, WAIT_OBJECT_0};
    use windows::Win32::NetworkManagement::WindowsFirewall::{
        INetFwPolicy2, INetFwRule, INetFwRules, NET_FW_ACTION_ALLOW, NET_FW_PROFILE2_ALL, NET_FW_RULE_DIR_IN,
        NetFwPolicy2, NetFwRule,
    };
    use windows::Win32::System::Com::{
        CLSCTX_ALL, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, COINIT_MULTITHREADED, CoCreateInstance,
    };
    use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
    use windows::Win32::UI::Shell::{
        SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW,
    };
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::{BSTR, HSTRING, PCWSTR, w};

    use super::{ALLOW_ARG, Job, RULES, asked};
    use crate::windows::{Com, firewall_rules_for, rules_that_name, to_io_error};

    /// First thing in a start: if it's one for the firewall, this does it. The
    /// answer is the code to end with; None: an ordinary start, go on.
    pub fn do_it_if_asked(name: &str) -> Option<i32> {
        let args: Vec<_> = std::env::args_os().skip(1).collect();
        let job = match asked(&args)? {
            Ok(job) => job,
            Err(code) => return Some(code),
        };
        let Ok(exe) = std::env::current_exe() else { return Some(E_FAIL.0) };
        let done = match job {
            Job::Allow => allow(&exe, name),
            Job::Forget => forget(&exe),
        };
        Some(done.map_or_else(|e| e.code().0, |()| 0))
    }

    /// Ithmo's two rules, and no other inbound rule for this program.
    pub(super) fn allow(exe: &Path, name: &str) -> windows::core::Result<()> {
        let _com = Com::init(COINIT_MULTITHREADED);
        // SAFETY: plain COM calls on interfaces we own.
        unsafe {
            let policy: INetFwPolicy2 = CoCreateInstance(&NetFwPolicy2, None, CLSCTX_ALL)?;
            let rules = policy.Rules()?;
            // The new ones come before the old ones go: if Windows says no half way, nothing is lost
            let before = inbound(&rules, exe)?;
            for about in &RULES {
                let rule: INetFwRule = CoCreateInstance(&NetFwRule, None, CLSCTX_ALL)?;
                rule.SetName(&BSTR::from(name))?;
                rule.SetDescription(&BSTR::from(format!("{name}: {}", about.about)))?;
                rule.SetApplicationName(&BSTR::from(&*exe.to_string_lossy()))?;
                rule.SetProtocol(about.protocol)?;
                rule.SetDirection(NET_FW_RULE_DIR_IN)?;
                rule.SetProfiles(NET_FW_PROFILE2_ALL.0)?;
                rule.SetAction(NET_FW_ACTION_ALLOW)?;
                rule.SetEnabled(VARIANT_TRUE)?;
                rules.Add(&rule)?;
            }
            remove(&rules, &before);
        }
        // What counts is how it is now (a rule of the company's can't be removed, say)
        let now = firewall_rules_for(exe).map_err(|_| E_FAIL)?;
        if now.block.is_empty() && now.allow_profiles & 7 == 7 { Ok(()) } else { Err(E_FAIL.into()) }
    }

    /// No inbound rule for this program any more.
    pub(super) fn forget(exe: &Path) -> windows::core::Result<()> {
        let _com = Com::init(COINIT_MULTITHREADED);
        // SAFETY: as above.
        unsafe {
            let policy: INetFwPolicy2 = CoCreateInstance(&NetFwPolicy2, None, CLSCTX_ALL)?;
            let rules = policy.Rules()?;
            remove(&rules, &inbound(&rules, exe)?);
            if inbound(&rules, exe)?.is_empty() { Ok(()) } else { Err(E_FAIL.into()) }
        }
    }

    fn inbound(rules: &INetFwRules, exe: &Path) -> windows::core::Result<Vec<INetFwRule>> {
        let mut all = rules_that_name(rules, exe)?;
        // SAFETY: a question to a rule we hold.
        all.retain(|r| unsafe { r.Direction() }.is_ok_and(|d| d == NET_FW_RULE_DIR_IN));
        Ok(all)
    }

    /// The firewall removes a rule by its name, and names aren't unique: Ithmo's two have
    /// the same one, and another copy of Ithmo somewhere else has it too. So each gets a
    /// name of its own first, and goes by that.
    fn remove(rules: &INetFwRules, which: &[INetFwRule]) {
        for (i, rule) in which.iter().enumerate() {
            let own = BSTR::from(format!("Ithmo removes this rule ({}-{i})", std::process::id()));
            // SAFETY: plain COM calls. One that can't be renamed isn't removed either.
            unsafe {
                if rule.SetName(&own).is_ok() {
                    let _ = rules.Remove(&own);
                }
            }
        }
    }

    /// How "Fix it" went.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub enum FirewallFix {
        Fixed,
        /// The administrator question was answered No.
        Declined,
        Failed(String),
    }

    /// "Fix it": this program once more, as an administrator (Windows asks), only to
    /// write its rules. Waits until that's done.
    pub fn fix(exe: &Path) -> FirewallFix {
        match as_administrator(exe, ALLOW_ARG, Duration::from_secs(60)) {
            Ok(0) => FirewallFix::Fixed,
            Ok(code) => FirewallFix::Failed(format!("Windows’ firewall said no (code {code:#x})")),
            Err(e) if e.raw_os_error() == Some(ERROR_CANCELLED.0 as i32) => FirewallFix::Declined,
            Err(e) => FirewallFix::Failed(format!("the repair didn’t start or didn’t finish ({e})")),
        }
    }

    /// Starts a program as an administrator and waits for its code. The question to
    /// the person takes as long as it takes; `within` counts from their Yes.
    pub(super) fn as_administrator(exe: &Path, arg: &str, within: Duration) -> io::Result<u32> {
        // The Windows shell does this start, and wants a thread of the older kind for it
        let _com = Com::init(COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let (file, arg) = (HSTRING::from(exe), HSTRING::from(arg));
        let mut how = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            // (NO_UI: what goes wrong is said in Ithmo's window, not in a box of the shell's that
            // waits for somebody to press OK. The question for an administrator comes all the same)
            fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
            lpVerb: w!("runas"),
            lpFile: PCWSTR(file.as_ptr()),
            lpParameters: PCWSTR(arg.as_ptr()),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        // SAFETY: the strings outlive the call; the process handle is ours to close.
        unsafe {
            ShellExecuteExW(&mut how).map_err(to_io_error)?;
            if how.hProcess.is_invalid() {
                return Err(io::Error::other("Windows didn’t say which program it started"));
            }
            let ended = WaitForSingleObject(how.hProcess, within.as_millis() as u32) == WAIT_OBJECT_0;
            let mut code = 0u32;
            let asked = GetExitCodeProcess(how.hProcess, &mut code);
            let _ = CloseHandle(how.hProcess);
            if !ended {
                return Err(io::Error::from(io::ErrorKind::TimedOut));
            }
            asked.map_err(to_io_error)?;
            Ok(code)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<OsString> {
        list.iter().map(OsString::from).collect()
    }

    #[test]
    fn an_ordinary_start_isnt_one_for_the_firewall() {
        for list in [&[][..], &["--hidden"], &["--send", r"C:\Users\Sam\--allow-in-firewall"], &["--send", ALLOW_ARG]] {
            assert_eq!(asked(&args(list)), None, "{list:?}");
        }
    }

    #[test]
    fn each_argument_asks_for_one_thing() {
        assert_eq!(asked(&args(&[ALLOW_ARG])), Some(Ok(Job::Allow)));
        assert_eq!(asked(&args(&[FORGET_ARG])), Some(Ok(Job::Forget)));
    }

    /// It would be a way to open the firewall for another program, with Ithmo's name on the question.
    #[test]
    fn it_takes_no_path_and_no_name() {
        assert_eq!(asked(&args(&[ALLOW_ARG, r"C:\Temp\other.exe"])), Some(Err(REFUSED)));
        assert_eq!(asked(&args(&[ALLOW_ARG, FORGET_ARG])), Some(Err(REFUSED)));
        assert_eq!(asked(&args(&[&format!("{ALLOW_ARG}=other.exe")])), None);
    }

    #[test]
    fn files_come_over_tcp_and_computers_are_found_over_udp() {
        assert_eq!(RULES.map(|r| r.protocol), [6, 17]);
        assert!(RULES.iter().all(|r| !r.about.is_empty()));
    }
}

/// On a real firewall: GitHub's computers only (their account is an administrator).
#[cfg(all(test, windows))]
mod real {
    use std::path::Path;
    use std::time::Duration;

    use windows::Win32::NetworkManagement::WindowsFirewall::{
        INetFwPolicy2, INetFwRule, NET_FW_ACTION_ALLOW, NET_FW_ACTION_BLOCK, NET_FW_PROFILE2_ALL, NET_FW_RULE_DIR_IN,
        NetFwPolicy2, NetFwRule,
    };
    use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance};
    use windows::core::BSTR;

    use super::imp::{allow, as_administrator, forget};
    use crate::windows::{Com, firewall_rules_for};

    /// A rule somebody else made: Windows' own after Cancel, or another program's.
    fn made(exe: &Path, name: &str, block: bool) {
        let _com = Com::init(COINIT_MULTITHREADED);
        // SAFETY: plain COM calls on interfaces we own.
        unsafe {
            let policy: INetFwPolicy2 = CoCreateInstance(&NetFwPolicy2, None, CLSCTX_ALL).unwrap();
            let rule: INetFwRule = CoCreateInstance(&NetFwRule, None, CLSCTX_ALL).unwrap();
            rule.SetName(&BSTR::from(name)).unwrap();
            rule.SetApplicationName(&BSTR::from(&*exe.to_string_lossy())).unwrap();
            rule.SetDirection(NET_FW_RULE_DIR_IN).unwrap();
            rule.SetProfiles(NET_FW_PROFILE2_ALL.0).unwrap();
            rule.SetAction(if block { NET_FW_ACTION_BLOCK } else { NET_FW_ACTION_ALLOW }).unwrap();
            rule.SetEnabled(true.into()).unwrap();
            policy.Rules().unwrap().Add(&rule).unwrap();
        }
    }

    /// A made-up program: what blocks it goes, both of its rules arrive, and a rule
    /// of the same name for another program stays, the first time and the second.
    #[test]
    #[ignore = "changes Windows Firewall rules; needs an administrator"]
    fn real_firewall_fix() {
        let ours = Path::new(r"C:\Ithmo Test\it's ithmo.exe");
        let other = Path::new(r"C:\Ithmo Test\another ithmo.exe");
        let (_, _) = (forget(ours), forget(other));
        made(ours, "Ithmo Test", true);
        made(ours, "it's ithmo.exe", true);
        made(other, "Ithmo Test", false);
        assert_eq!(firewall_rules_for(ours).unwrap().block.len(), 2);

        for time in ["first", "second"] {
            allow(ours, "Ithmo Test").unwrap();
            let after = firewall_rules_for(ours).unwrap();
            assert!(after.block.is_empty(), "{time}: {after:?}");
            assert_eq!(after.allow_profiles & 7, 7, "{time}: allowed on every kind of network: {after:?}");
            assert_eq!(
                firewall_rules_for(other).unwrap().allow_profiles & 7,
                7,
                "{time}: the other program's is still there"
            );
        }

        forget(ours).unwrap();
        assert_eq!(firewall_rules_for(ours).unwrap().allow_profiles, 0, "nothing left of it");
        assert_eq!(firewall_rules_for(other).unwrap().allow_profiles & 7, 7);
        forget(other).unwrap();
    }

    /// The way there: a program started as an administrator, waited for, its code brought
    /// back. (This test program stands in for Ithmo; the real one is in e2e/launch.mjs.)
    #[test]
    #[ignore = "starts a program as an administrator: Windows asks, except on GitHub's computers"]
    fn real_firewall_fix_starts_as_an_administrator_and_brings_the_code_back() {
        let me = std::env::current_exe().unwrap();
        let minute = Duration::from_secs(60);
        assert_eq!(as_administrator(&me, "--list", minute).unwrap(), 0);
        assert_eq!(as_administrator(&me, "--no-such-option", minute).unwrap(), 101, "its code comes back as it is");
        let nowhere = as_administrator(Path::new(r"C:\Ithmo Test\not there.exe"), "", minute).unwrap_err();
        assert_eq!(nowhere.kind(), std::io::ErrorKind::NotFound);
    }
}
