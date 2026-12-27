//! Other processes, by id: is it running, whose program is it, end it. And
//! Ithmo's own WebView2 helpers on Windows: that they end with it, and what an
//! earlier run left of them.
//!
//! Mission 10 §1.0: a copy of Ithmo that stopped answering (its window thread
//! stuck) kept a new launch from ever opening, because the new launch handed
//! over to it. The launch now ends a copy that has stopped answering.
//!
//! WebView2 draws Ithmo's window in processes of its own. They normally go when
//! Ithmo does, but one that hangs can't notice that it's gone, and a new window
//! that attaches to a hung one hangs too. Two things against that (Mission 11
//! §12.1), both plain Windows calls where a hidden PowerShell used to be:
//!
//! - [`EndsWithUs`]: a job that Windows itself ends together with Ithmo.
//! - [`end_webviews_left_behind`]: for what an older Ithmo left behind. The one
//!   place that looks at the list of processes, once, after a run that didn't
//!   end cleanly, and only at the ones called `msedgewebview2.exe`.

use std::path::{Path, PathBuf};

#[cfg(windows)]
pub use imp::{EndsWithUs, is_closed_to_us};

/// How long [`terminate`] waits for the process to be gone.
pub const EXIT_WAIT_MS: u64 = 3000;

/// Is there a running process with this id?
pub fn is_running(pid: u32) -> bool {
    imp::is_running(pid)
}

/// The full path of the program a process runs, if it can be read.
pub fn exe_path(pid: u32) -> Option<PathBuf> {
    imp::exe_path(pid)
}

/// Ends a process, then waits (up to [`EXIT_WAIT_MS`]) for it to be gone. True
/// when it is.
pub fn terminate(pid: u32) -> bool {
    imp::terminate(pid)
}

/// Waits until a process has ended, with all it held: its port, its locks, its helpers. True when it
/// has. False: it still runs after this long.
pub fn wait_for_end(pid: u32, within: std::time::Duration) -> bool {
    imp::wait_for_end(pid, within)
}

/// Ends the WebView2 helpers an earlier run left behind: named
/// `msedgewebview2.exe`, with `folder` (this person's Ithmo data) on their
/// command line, and the program that started them gone. Teams, Widgets and
/// other apps have such helpers too, and so has an Ithmo that's running: those
/// are never touched. How many it ended. Nothing to do anywhere but on Windows.
pub fn end_webviews_left_behind(folder: &Path) -> usize {
    #[cfg(windows)]
    {
        imp::end_webviews_left_behind(folder)
    }
    #[cfg(not(windows))]
    {
        let _ = folder;
        0
    }
}

/// A WebView2 helper that belongs to an Ithmo of this person.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Helper {
    pub pid: u32,
    pub parent: u32,
    /// When it started, in the system's own count
    pub started: u64,
}

/// Which of them were left behind. One browser process starts all the others,
/// so what counts is who started that one. `lives(pid, since)`: is the process
/// with this id running, and was it there already at `since`? (Ids are used
/// again: a later program with the id of a dead Ithmo has nothing to do with it.)
pub fn left_behind(helpers: &[Helper], lives: impl Fn(u32, u64) -> bool) -> Vec<u32> {
    let started_by =
        |h: &Helper| helpers.iter().find(|up| up.pid == h.parent && up.pid != h.pid && up.started <= h.started);
    let orphan = |h: &&Helper| {
        let mut top = *h;
        // (Two of them can't have started each other; if the ids say so, the walk ends)
        for _ in 0..helpers.len() {
            match started_by(top) {
                Some(up) => top = up,
                None => break,
            }
        }
        !lives(top.parent, top.started)
    };
    helpers.iter().filter(orphan).map(|h| h.pid).collect()
}

/// Does this command line name the folder, or something in it? Not one that
/// only begins like it ("…\com.ithmo.desktop2").
pub fn names_folder(command: &str, folder: &str) -> bool {
    let (command, folder) = (command.to_lowercase(), folder.trim_end_matches(['\\', '/']).to_lowercase());
    !folder.is_empty()
        && command
            .match_indices(&folder)
            .any(|(at, _)| matches!(command[at + folder.len()..].chars().next(), None | Some('\\' | '/' | '"' | ' ')))
}

#[cfg(unix)]
mod imp {
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    pub fn is_running(pid: u32) -> bool {
        if pid == 0 || pid > i32::MAX as u32 {
            return false;
        }
        // SAFETY: signal 0 only checks that the process exists.
        let found = unsafe { libc::kill(pid as i32, 0) } == 0;
        // EPERM: it exists, it's just not ours to signal
        found || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
    }

    #[cfg(target_os = "macos")]
    pub fn exe_path(pid: u32) -> Option<PathBuf> {
        use std::os::unix::ffi::OsStringExt;
        let mut buf = vec![0u8; 4096];
        // SAFETY: the buffer is 4096 bytes long, which is what we say it is.
        let n = unsafe { libc::proc_pidpath(pid as i32, buf.as_mut_ptr().cast(), buf.len() as u32) };
        (n > 0).then(|| {
            buf.truncate(n as usize);
            PathBuf::from(std::ffi::OsString::from_vec(buf))
        })
    }

    #[cfg(not(target_os = "macos"))]
    pub fn exe_path(pid: u32) -> Option<PathBuf> {
        std::fs::read_link(format!("/proc/{pid}/exe")).ok()
    }

    pub fn terminate(pid: u32) -> bool {
        if pid == 0 || pid > i32::MAX as u32 || pid == std::process::id() {
            return false;
        }
        // SAFETY: SIGKILL to one process id; nothing else is touched.
        unsafe { libc::kill(pid as i32, libc::SIGKILL) };
        wait_for_end(pid, Duration::from_millis(super::EXIT_WAIT_MS))
    }

    pub fn wait_for_end(pid: u32, within: Duration) -> bool {
        let until = Instant::now() + within;
        while Instant::now() < until {
            if !is_running(pid) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        !is_running(pid)
    }
}

#[cfg(windows)]
mod imp {
    use std::io;
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};

    use windows::Wdk::System::Threading::{NtQueryInformationProcess, ProcessCommandLineInformation};
    use windows::Win32::Foundation::{
        CloseHandle, ERROR_INVALID_PARAMETER, FILETIME, HANDLE, UNICODE_STRING, WAIT_OBJECT_0, WAIT_TIMEOUT,
    };
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT, JOB_OBJECT_LIMIT_BREAKAWAY_OK,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
        SetInformationJobObject,
    };
    use windows::Win32::System::Threading::{
        GetProcessTimes, OpenProcess, PROCESS_ACCESS_RIGHTS, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        PROCESS_SET_QUOTA, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, QueryFullProcessImageNameW, TerminateProcess,
        WaitForSingleObject,
    };
    use windows::core::{PCWSTR, PWSTR};

    use super::{EXIT_WAIT_MS, Helper, left_behind, names_folder};
    use crate::windows::to_io_error;

    /// A handle that closes itself.
    struct Handle(HANDLE);
    impl Drop for Handle {
        fn drop(&mut self) {
            // SAFETY: the handle came from the system and is closed once.
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }

    fn try_open(pid: u32, access: PROCESS_ACCESS_RIGHTS) -> windows::core::Result<Handle> {
        // SAFETY: a plain OpenProcess; the result is wrapped to be closed.
        unsafe { OpenProcess(access, false, pid).map(Handle) }
    }

    fn open(pid: u32, access: PROCESS_ACCESS_RIGHTS) -> Option<Handle> {
        if pid == 0 { None } else { try_open(pid, access).ok() }
    }

    impl Handle {
        fn runs(&self) -> bool {
            // SAFETY: the handle is open for synchronising.
            unsafe { WaitForSingleObject(self.0, 0) == WAIT_TIMEOUT }
        }

        fn started(&self) -> Option<u64> {
            let (mut began, mut rest) = (FILETIME::default(), [FILETIME::default(); 3]);
            let [ended, kernel, user] = &mut rest;
            // SAFETY: four FILETIMEs of ours for the call to fill.
            unsafe { GetProcessTimes(self.0, &mut began, ended, kernel, user).ok()? };
            Some(u64::from(began.dwHighDateTime) << 32 | u64::from(began.dwLowDateTime))
        }

        /// What it was started with. `NtQueryInformationProcess` hands it over for the
        /// right to ask about a process at all (Windows 8.1 and later; Task Manager's
        /// column comes from there). The two other ways are WMI, a service that takes
        /// a second to answer, and reading the other process's memory, which is what
        /// a virus scanner looks for. This question isn't in Microsoft's documentation,
        /// so it may stop answering one day: then nothing is ended.
        fn command_line(&self) -> Option<String> {
            let mut size = 0u32;
            // SAFETY: asked with no room at all, it only says how much it needs.
            let _ = unsafe {
                NtQueryInformationProcess(self.0, ProcessCommandLineInformation, std::ptr::null_mut(), 0, &mut size)
            };
            if (size as usize) < size_of::<UNICODE_STRING>() {
                return None;
            }
            // (u64s: the string's own description at the front holds a pointer)
            let mut room = vec![0u64; (size as usize).div_ceil(8)];
            // SAFETY: `room` is at least `size` bytes; the call writes no more than that.
            let answer = unsafe {
                NtQueryInformationProcess(
                    self.0,
                    ProcessCommandLineInformation,
                    room.as_mut_ptr().cast(),
                    size,
                    &mut size,
                )
            };
            answer.ok().ok()?;
            // SAFETY: it's filled with a UNICODE_STRING whose text lies behind it in `room`,
            // `Length` bytes of it.
            let text = unsafe {
                let text = &*room.as_ptr().cast::<UNICODE_STRING>();
                if text.Buffer.is_null() {
                    return None;
                }
                std::slice::from_raw_parts(text.Buffer.0, usize::from(text.Length) / 2)
            };
            Some(String::from_utf16_lossy(text))
        }
    }

    pub fn is_running(pid: u32) -> bool {
        // (0 is Windows' own idling)
        pid != 0
            && match try_open(pid, PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION) {
                Ok(h) => h.runs(),
                // No such id: gone. Any other answer: it's there and closed to us (an administrator's, say)
                Err(e) => e.code() != ERROR_INVALID_PARAMETER.to_hresult(),
            }
    }

    /// Is it the system's, or an administrator's: there, and nothing more to be learned of it?
    pub fn is_closed_to_us(pid: u32) -> bool {
        pid != 0 && try_open(pid, PROCESS_SYNCHRONIZE).is_err_and(|e| e.code() != ERROR_INVALID_PARAMETER.to_hresult())
    }

    pub fn exe_path(pid: u32) -> Option<PathBuf> {
        let h = open(pid, PROCESS_QUERY_LIMITED_INFORMATION)?;
        let mut buf = vec![0u16; 32_768];
        let mut len = buf.len() as u32;
        // SAFETY: `buf` is `len` wide characters long; the call updates `len`.
        unsafe { QueryFullProcessImageNameW(h.0, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).ok()? };
        Some(PathBuf::from(String::from_utf16_lossy(&buf[..len as usize])))
    }

    pub fn terminate(pid: u32) -> bool {
        if pid == 0 || pid == std::process::id() {
            return false;
        }
        let Some(h) = open(pid, PROCESS_TERMINATE | PROCESS_SYNCHRONIZE) else { return !is_running(pid) };
        // SAFETY: the handle allows terminating and waiting; exit code 1 marks "ended by Ithmo".
        unsafe {
            let _ = TerminateProcess(h.0, 1);
            WaitForSingleObject(h.0, EXIT_WAIT_MS as u32) == WAIT_OBJECT_0
        }
    }

    pub fn wait_for_end(pid: u32, within: Duration) -> bool {
        let Some(h) = open(pid, PROCESS_SYNCHRONIZE) else {
            // (it may only be looked at)
            let until = Instant::now() + within;
            while is_running(pid) && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(25));
            }
            return !is_running(pid);
        };
        // SAFETY: the handle allows waiting. (It's signalled once everything the process held is let go.)
        unsafe { WaitForSingleObject(h.0, within.as_millis() as u32) == WAIT_OBJECT_0 }
    }

    // ---- What an earlier run left behind ----------------------------------------

    /// The WebView2 helpers that run now, by id, with who started them. The list
    /// can only be had whole; everything with another name is passed over unread.
    fn webviews() -> Vec<(u32, u32)> {
        let mut found = Vec::new();
        // SAFETY: a snapshot of the process list, walked with the documented
        // First/Next pair and closed after.
        unsafe {
            let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return found };
            let snap = Handle(snap);
            let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
            let mut more = Process32FirstW(snap.0, &mut entry).is_ok();
            while more {
                let name = entry.szExeFile.split(|c| *c == 0).next().unwrap_or_default();
                if String::from_utf16_lossy(name).eq_ignore_ascii_case("msedgewebview2.exe") {
                    found.push((entry.th32ProcessID, entry.th32ParentProcessID));
                }
                more = Process32NextW(snap.0, &mut entry).is_ok();
            }
        }
        found
    }

    /// Is this process running, and was it already at `since`?
    fn lives(pid: u32, since: u64) -> bool {
        match try_open(pid, PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION) {
            Ok(h) => h.runs() && h.started().is_none_or(|t| t <= since),
            // No such id: gone. Any other answer: it's there and closed to us
            Err(e) => e.code() != ERROR_INVALID_PARAMETER.to_hresult(),
        }
    }

    pub fn end_webviews_left_behind(folder: &Path) -> usize {
        let folder = folder.to_string_lossy();
        // Each is kept open from here on: its id can't become somebody else's meanwhile.
        // (Another person's can't be opened at all.)
        let ours: Vec<(Helper, Handle)> = webviews()
            .into_iter()
            .filter_map(|(pid, parent)| {
                let h = open(pid, PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE | PROCESS_SYNCHRONIZE)?;
                let ithmos = names_folder(&h.command_line()?, &folder);
                ithmos.then_some((Helper { pid, parent, started: h.started()? }, h))
            })
            .collect();
        let gone = left_behind(&ours.iter().map(|(h, _)| *h).collect::<Vec<_>>(), lives);
        let ended: Vec<&Handle> = ours.iter().filter(|(h, _)| gone.contains(&h.pid)).map(|(_, h)| h).collect();
        for h in &ended {
            // SAFETY: the handle allows terminating.
            unsafe {
                let _ = TerminateProcess(h.0, 1);
            }
        }
        // The new window must not attach to one that's just going
        let until = Instant::now() + Duration::from_millis(EXIT_WAIT_MS);
        for h in &ended {
            let left = until.saturating_duration_since(Instant::now());
            // SAFETY: the handle allows waiting.
            unsafe { WaitForSingleObject(h.0, left.as_millis() as u32) };
        }
        ended.len()
    }

    // ---- What ends with Ithmo -----------------------------------------------------

    /// Processes that end when this one does, whatever ends it: a crash and "End
    /// task" too. Windows does that itself, the moment the last handle to the job
    /// is closed, also to a process that hangs.
    ///
    /// Ithmo itself never goes in. Everything it starts would be in there with it
    /// and end with it: the document somebody opened from Received, the installer
    /// of an update, Ithmo's own next start.
    pub struct EndsWithUs(Handle);

    // SAFETY: a job's handle may be used from any thread.
    unsafe impl Send for EndsWithUs {}
    unsafe impl Sync for EndsWithUs {}

    impl EndsWithUs {
        pub fn new() -> io::Result<EndsWithUs> {
            // SAFETY: a job without a name, whose handle nobody inherits.
            let job = unsafe { CreateJobObjectW(None, PCWSTR::null()) }.map_err(to_io_error)?;
            let job = EndsWithUs(Handle(job));
            job.limit(JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE)?;
            Ok(job)
        }

        fn limit(&self, how: JOB_OBJECT_LIMIT) -> io::Result<()> {
            let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            // (One that asks to start something outside the job may: without this its start would fail)
            limits.BasicLimitInformation.LimitFlags = how | JOB_OBJECT_LIMIT_BREAKAWAY_OK;
            // SAFETY: the structure that this question asks for, with its size.
            unsafe {
                SetInformationJobObject(
                    self.0.0,
                    JobObjectExtendedLimitInformation,
                    (&raw const limits).cast(),
                    size_of_val(&limits) as u32,
                )
            }
            .map_err(to_io_error)
        }

        /// This process, and whatever it starts from now on.
        pub fn take_in(&self, pid: u32) -> io::Result<()> {
            if pid == 0 || pid == std::process::id() {
                return Err(io::Error::new(io::ErrorKind::InvalidInput, "never this program itself"));
            }
            let h = try_open(pid, PROCESS_SET_QUOTA | PROCESS_TERMINATE).map_err(to_io_error)?;
            // SAFETY: both handles are open, with the rights this needs.
            unsafe { AssignProcessToJobObject(self.0.0, h.0) }.map_err(to_io_error)
        }

        /// From now on they end by themselves, in good order, as without the job.
        pub fn let_go(&self) -> io::Result<()> {
            self.limit(JOB_OBJECT_LIMIT::default())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BROWSER: Helper = Helper { pid: 11, parent: 10, started: 100 };
    const DRAWS: Helper = Helper { pid: 12, parent: 11, started: 101 };
    const DEEPER: Helper = Helper { pid: 13, parent: 12, started: 102 };

    #[test]
    fn helpers_are_left_behind_when_the_ithmo_that_started_them_is_gone() {
        let all = [BROWSER, DRAWS, DEEPER];
        assert_eq!(left_behind(&all, |_, _| false), vec![11, 12, 13]);
        assert_eq!(left_behind(&all, |pid, _| pid == 10), Vec::<u32>::new(), "it runs: all of them are its own");
        // its browser process has gone already, the others hang
        assert_eq!(left_behind(&[DRAWS, DEEPER], |_, _| false), vec![12, 13]);
    }

    #[test]
    fn a_later_program_with_a_dead_ithmos_id_doesnt_keep_them() {
        // the id 10 is in use again, by something that started long after the browser process
        let lives = |pid: u32, since: u64| pid == 10 && 5000 <= since;
        assert_eq!(left_behind(&[BROWSER, DRAWS], lives), vec![11, 12]);
        // and a helper with the id of an older one's dead parent isn't that parent
        let newer = Helper { pid: 10, parent: 9, started: 7000 };
        assert_eq!(left_behind(&[BROWSER, newer], |pid, _| pid == 9), vec![11]);
    }

    #[test]
    fn two_ithmos_at_once_keep_their_own() {
        let theirs = Helper { pid: 21, parent: 20, started: 200 };
        assert_eq!(left_behind(&[BROWSER, DRAWS, theirs], |pid, _| pid == 20), vec![11, 12]);
    }

    #[test]
    fn ids_that_go_round_in_a_circle_end_the_walk() {
        let (a, b) = (Helper { pid: 5, parent: 6, started: 1 }, Helper { pid: 6, parent: 5, started: 1 });
        assert_eq!(left_behind(&[a, b], |_, _| true), Vec::<u32>::new());
    }

    #[test]
    fn only_a_command_line_with_this_folder_counts() {
        let folder = r"C:\Users\Sam\AppData\Local\com.ithmo.desktop";
        let run =
            |dir: &str| format!(r#""C:\Edge\msedgewebview2.exe" --type=renderer --user-data-dir="{dir}" --lang=en"#);
        assert!(names_folder(&run(&format!(r"{folder}\EBWebView")), folder));
        assert!(names_folder(&run(folder), folder));
        assert!(names_folder(&run(&folder.to_uppercase()), folder), "Windows doesn't tell them apart");
        assert!(names_folder(&format!("--user-data-dir={folder}"), &format!("{folder}\\")));
        assert!(!names_folder(&run(&format!(r"{folder}2\EBWebView")), folder), "another app's, that begins the same");
        assert!(!names_folder(&run(r"C:\Users\Sam\AppData\Local\Teams\EBWebView"), folder));
        assert!(
            !names_folder(&run(r"C:\Users\Kim\AppData\Local\com.ithmo.desktop\EBWebView"), folder),
            "somebody else's"
        );
        assert!(!names_folder(&run(folder), ""), "no folder known: nothing is ours");
    }
}
