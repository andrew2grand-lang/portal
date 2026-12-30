//! Mission 10 §1.0: ending a copy of Ithmo that has stopped answering. Real
//! child processes, on macOS and on Windows CI. And, on Windows, that WebView2's
//! helpers end with Ithmo and nothing else does (Mission 11 §12.1).

use std::process::{Child, Command, Stdio};

use portal_sys::process::{end_webviews_left_behind, exe_path, is_running, terminate};

/// A process that just waits, on any system.
fn sleeper() -> Child {
    #[cfg(unix)]
    let mut c = {
        let mut c = Command::new("sleep");
        c.arg("60");
        c
    };
    #[cfg(windows)]
    let mut c = {
        let mut c = Command::new("ping");
        c.args(["-n", "60", "127.0.0.1"]);
        c
    };
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().expect("a child process")
}

#[test]
fn this_process_is_running_and_knows_its_program() {
    assert!(is_running(std::process::id()));
    let ours = std::env::current_exe().unwrap();
    let theirs = exe_path(std::process::id()).expect("our own path is readable");
    assert_eq!(theirs.canonicalize().unwrap(), ours.canonicalize().unwrap());
}

#[test]
fn a_process_that_isnt_there_isnt_running() {
    assert!(!is_running(0));
    // a child that already exited and was collected: its id is free
    let mut c = sleeper();
    let pid = c.id();
    c.kill().unwrap();
    c.wait().unwrap();
    assert!(!is_running(pid));
    assert_eq!(exe_path(pid), None);
}

/// An Ithmo that was started as an administrator, as a plain start finds it: there, and nobody may ask about
/// it. It took that for gone. (GitHub's account is an administrator itself. So the rights to a program of our
/// own are taken away by hand, and this test gives up its own right to look into any program all the same.)
#[cfg(windows)]
#[test]
fn one_that_is_closed_to_us_is_still_running() {
    use std::os::windows::io::AsRawHandle;
    use std::time::Duration;

    use portal_sys::process::wait_for_end;
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Security::{
        ACL, ACL_REVISION, AdjustTokenPrivileges, DACL_SECURITY_INFORMATION, InitializeAcl,
        InitializeSecurityDescriptor, LookupPrivilegeValueW, PSECURITY_DESCRIPTOR, SE_DEBUG_NAME, SECURITY_DESCRIPTOR,
        SetKernelObjectSecurity, SetSecurityDescriptorDacl, TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES,
    };
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    use windows::core::PCWSTR;
    let mut c = sleeper();
    let pid = c.id();
    let (mut nobody, mut about) = ([0u32; 2], SECURITY_DESCRIPTOR::default());
    // SAFETY: a right of this very program, given up; no pointer outlives its call.
    unsafe {
        let mut ours = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES, &mut ours).unwrap();
        // (its attributes are 0: switched off)
        let mut without = TOKEN_PRIVILEGES { PrivilegeCount: 1, ..Default::default() };
        LookupPrivilegeValueW(PCWSTR::null(), SE_DEBUG_NAME, &mut without.Privileges[0].Luid).unwrap();
        AdjustTokenPrivileges(ours, false, Some(&without), 0, None, None).unwrap();
        CloseHandle(ours).unwrap();
    }
    // SAFETY: Windows' own way to write down that nobody may do anything, into memory of ours that's large
    // enough; and the handle is our child's.
    unsafe {
        let list = nobody.as_mut_ptr().cast::<ACL>();
        InitializeAcl(list, 8, ACL_REVISION).unwrap();
        let described = PSECURITY_DESCRIPTOR((&raw mut about).cast());
        InitializeSecurityDescriptor(described, 1).unwrap();
        SetSecurityDescriptorDacl(described, true, Some(list), false).unwrap();
        SetKernelObjectSecurity(HANDLE(c.as_raw_handle()), DACL_SECURITY_INFORMATION, described).unwrap();
    }
    assert_eq!(exe_path(pid), None, "(the test itself: it can't be opened any more)");
    let (runs, ended) = (is_running(pid), wait_for_end(pid, Duration::from_millis(60)));
    c.kill().unwrap();
    c.wait().unwrap();
    // (as long as somebody holds on to it, Windows keeps its number, and nobody may ask whether it has ended)
    drop(c);
    assert!(runs, "it's there");
    assert!(!ended, "and hasn't ended");
    assert!(wait_for_end(pid, Duration::from_secs(1)) && !is_running(pid), "now it has");
}

#[test]
fn terminate_ends_a_running_process() {
    let mut c = sleeper();
    let pid = c.id();
    assert!(is_running(pid));
    assert!(exe_path(pid).is_some());
    // our own child stays a zombie until it's collected: collect it from a thread
    let reaper = std::thread::spawn(move || c.wait());
    assert!(terminate(pid), "the process is gone after terminate");
    reaper.join().unwrap().unwrap();
    assert!(!is_running(pid));
}

#[test]
fn terminate_never_ends_the_caller() {
    assert!(!terminate(std::process::id()));
    assert!(!terminate(0));
    assert!(is_running(std::process::id()));
}

/// Anywhere but on Windows there are no such helpers, and nobody looks.
#[cfg(not(windows))]
#[test]
fn there_is_nothing_left_behind_to_look_for() {
    assert_eq!(end_webviews_left_behind(std::path::Path::new("/nowhere/com.ithmo.desktop")), 0);
}

#[cfg(windows)]
mod with_us {
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    use portal_sys::process::EndsWithUs;

    use super::*;

    fn gone_within(pid: u32, long: Duration) -> bool {
        let until = Instant::now() + long;
        while Instant::now() < until {
            if !is_running(pid) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        !is_running(pid)
    }

    #[test]
    fn what_was_taken_in_ends_with_the_job_and_what_it_started_too() {
        // cmd starts ping: only cmd is taken in, before it gets there
        let mut outer = Command::new("cmd")
            .args(["/c", "ping -n 2 127.0.0.1 >nul & ping -n 60 127.0.0.1"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let mut beside = sleeper();
        let job = EndsWithUs::new().unwrap();
        job.take_in(outer.id()).unwrap();
        std::thread::sleep(Duration::from_secs(2));
        assert!(is_running(outer.id()));
        drop(job); // as Windows does with every handle of a program that's gone
        assert!(gone_within(outer.id(), Duration::from_secs(2)), "it ended with the job");
        assert!(is_running(beside.id()), "what this program started otherwise goes on");
        beside.kill().unwrap();
        let _ = (outer.wait(), beside.wait());
    }

    #[test]
    fn ithmo_itself_never_goes_in() {
        let job = EndsWithUs::new().unwrap();
        assert!(job.take_in(std::process::id()).is_err());
        assert!(job.take_in(0).is_err());
        drop(job);
        assert!(is_running(std::process::id()));
    }

    #[test]
    fn after_a_clean_end_they_end_by_themselves() {
        let mut child = sleeper();
        let job = EndsWithUs::new().unwrap();
        job.take_in(child.id()).unwrap();
        job.let_go().unwrap();
        drop(job);
        assert!(!gone_within(child.id(), Duration::from_millis(500)), "nobody ended it");
        child.kill().unwrap();
        child.wait().unwrap();
    }

    #[test]
    fn nothing_of_ithmos_was_left_behind_here_and_looking_is_quick() {
        let began = Instant::now();
        assert_eq!(end_webviews_left_behind(std::path::Path::new(r"C:\Nobody\com.ithmo.desktop")), 0);
        let took = began.elapsed();
        eprintln!("looked for WebView2 helpers left behind in {took:?}");
        assert!(took < Duration::from_millis(500), "{took:?}");
    }
}
