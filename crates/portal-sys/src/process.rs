//! Other processes, by id: is it running, whose program is it, end it.
//!
//! Mission 10 §1.0: a copy of Ithmo that stopped answering (its window thread
//! stuck) kept a new launch from ever opening, because the new launch handed
//! over to it. The launch now ends a copy that has stopped answering; these
//! are the pieces it needs. Only the process that is asked about is touched,
//! plus, on Windows, the WebView2 helpers it started (matched by their parent
//! process and their program name, never `msedgewebview2.exe` in general:
//! Teams, Widgets and other apps use it too).

use std::path::PathBuf;

/// How long [`terminate_tree`] waits for the process to be gone.
pub const EXIT_WAIT_MS: u64 = 3000;

/// Is there a running process with this id?
pub fn is_running(pid: u32) -> bool {
    imp::is_running(pid)
}

/// The full path of the program a process runs, if it can be read.
pub fn exe_path(pid: u32) -> Option<PathBuf> {
    imp::exe_path(pid)
}

/// Ends a process, and on Windows the WebView2 helpers it started, then waits
/// (up to [`EXIT_WAIT_MS`]) for it to be gone. True when it is.
pub fn terminate_tree(pid: u32) -> bool {
    imp::terminate_tree(pid)
}

/// One row of a process list (Windows' snapshot): enough to find a process's
/// WebView2 helpers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProcRow {
    pub pid: u32,
    pub parent: u32,
    pub exe: String,
}

/// The WebView2 helpers that belong to `root`: processes named
/// `msedgewebview2.exe` whose parent chain leads to `root`, however deep (the
/// browser process starts renderers and a GPU process). Anything else that
/// is a child of `root` is left to `root` itself. A cycle in the rows (a
/// reused id) ends the walk.
pub fn webview_helpers(rows: &[ProcRow], root: u32) -> Vec<u32> {
    let mut victims = Vec::new();
    for row in rows {
        if !row.exe.eq_ignore_ascii_case("msedgewebview2.exe") || row.pid == root {
            continue;
        }
        let mut at = row.parent;
        let mut steps = 0;
        while at != 0 && steps < 64 {
            if at == root {
                victims.push(row.pid);
                break;
            }
            at = rows.iter().find(|r| r.pid == at).map_or(0, |r| r.parent);
            steps += 1;
        }
    }
    victims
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

    pub fn terminate_tree(pid: u32) -> bool {
        if pid == 0 || pid > i32::MAX as u32 || pid == std::process::id() {
            return false;
        }
        // SAFETY: SIGKILL to one process id; nothing else is touched.
        unsafe { libc::kill(pid as i32, libc::SIGKILL) };
        let until = Instant::now() + Duration::from_millis(super::EXIT_WAIT_MS);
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
    use std::path::PathBuf;

    use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT};
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
        QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject,
    };
    use windows::core::PWSTR;

    use super::{EXIT_WAIT_MS, ProcRow, webview_helpers};

    /// A process handle that closes itself.
    struct Handle(HANDLE);
    impl Drop for Handle {
        fn drop(&mut self) {
            // SAFETY: the handle came from OpenProcess and is closed once.
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }

    fn open(pid: u32, access: windows::Win32::System::Threading::PROCESS_ACCESS_RIGHTS) -> Option<Handle> {
        if pid == 0 {
            return None;
        }
        // SAFETY: a plain OpenProcess; the result is wrapped to be closed.
        unsafe { OpenProcess(access, false, pid).ok().map(Handle) }
    }

    pub fn is_running(pid: u32) -> bool {
        let Some(h) = open(pid, PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION) else { return false };
        // SAFETY: the handle is open for synchronising.
        unsafe { WaitForSingleObject(h.0, 0) == WAIT_TIMEOUT }
    }

    pub fn exe_path(pid: u32) -> Option<PathBuf> {
        let h = open(pid, PROCESS_QUERY_LIMITED_INFORMATION)?;
        let mut buf = vec![0u16; 32_768];
        let mut len = buf.len() as u32;
        // SAFETY: `buf` is `len` wide characters long; the call updates `len`.
        unsafe { QueryFullProcessImageNameW(h.0, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).ok()? };
        Some(PathBuf::from(String::from_utf16_lossy(&buf[..len as usize])))
    }

    fn rows() -> Vec<ProcRow> {
        let mut out = Vec::new();
        // SAFETY: a snapshot of the process list, walked with the documented
        // First/Next pair and closed after.
        unsafe {
            let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
            let snap = Handle(snap);
            let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
            let mut more = Process32FirstW(snap.0, &mut entry).is_ok();
            while more {
                let name = &entry.szExeFile;
                let len = name.iter().position(|c| *c == 0).unwrap_or(name.len());
                out.push(ProcRow {
                    pid: entry.th32ProcessID,
                    parent: entry.th32ParentProcessID,
                    exe: String::from_utf16_lossy(&name[..len]),
                });
                more = Process32NextW(snap.0, &mut entry).is_ok();
            }
        }
        out
    }

    fn end(pid: u32) {
        if let Some(h) = open(pid, PROCESS_TERMINATE | PROCESS_SYNCHRONIZE) {
            // SAFETY: the handle allows terminating; exit code 1 marks "ended by Ithmo".
            unsafe {
                let _ = TerminateProcess(h.0, 1);
            }
        }
    }

    pub fn terminate_tree(pid: u32) -> bool {
        if pid == 0 || pid == std::process::id() {
            return false;
        }
        // The helpers first (their parent id disappears from the list once it's gone)
        for helper in webview_helpers(&rows(), pid) {
            end(helper);
        }
        let Some(h) = open(pid, PROCESS_TERMINATE | PROCESS_SYNCHRONIZE) else { return !is_running(pid) };
        // SAFETY: the handle allows terminating and waiting.
        unsafe {
            let _ = TerminateProcess(h.0, 1);
            WaitForSingleObject(h.0, EXIT_WAIT_MS as u32) == WAIT_OBJECT_0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(pid: u32, parent: u32, exe: &str) -> ProcRow {
        ProcRow { pid, parent, exe: exe.into() }
    }

    #[test]
    fn webview_helpers_are_the_webview2_processes_below_the_root_only() {
        let rows = [
            row(10, 1, "Ithmo.exe"),
            row(11, 10, "msedgewebview2.exe"), // the browser process Ithmo started
            row(12, 11, "msedgewebview2.exe"), // its renderer
            row(13, 12, "msedgewebview2.exe"), // deeper
            row(14, 10, "helper.exe"),         // Ithmo's own child: not ours to end
            row(20, 2, "Teams.exe"),
            row(21, 20, "msedgewebview2.exe"), // Teams' WebView2: never
            row(22, 4, "MSEDGEWEBVIEW2.EXE"),  // someone else's, any case
        ];
        assert_eq!(webview_helpers(&rows, 10), vec![11, 12, 13]);
        assert_eq!(webview_helpers(&rows, 99), Vec::<u32>::new());
    }

    #[test]
    fn a_cycle_in_the_rows_ends_the_walk() {
        let rows = [row(5, 6, "msedgewebview2.exe"), row(6, 5, "msedgewebview2.exe")];
        assert_eq!(webview_helpers(&rows, 1), Vec::<u32>::new());
    }
}
