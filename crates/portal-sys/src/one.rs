//! One Ithmo at a time, on Windows (Mission 12, item 32).
//!
//! Up to beta.5 a start asked for the first one's hidden window. A program that's being ended has none
//! any more, but still runs for a moment: the start then went on as a second whole Ithmo, and from then
//! on every later one did too, because the first one's mark was there and its window never again.
//!
//! So what counts is whether the other one lives, not what's left of its windows:
//!
//! - [`Turn`]: a lock that Windows itself hands on when whoever has it ends, however it ends. Whoever has
//!   the turn is the Ithmo that runs.
//! - [`hear`] and [`Runs`]: the one that runs is asked how it is, and is handed what a start was given. The
//!   window for that is one that no program finds when it asks all of Ithmo's windows to close.
//! - [`stay`] and [`hear_closing`]: "End task" and taskkill ask politely first. The framework's hidden
//!   windows went by that, and with them the program was deaf; they stay now. And it's known when it was.
//! - [`session_ends`] and [`when_it_does`]: the same windows hear when the computer is being shut down.

use std::time::Duration;

/// How the Ithmo that runs is, by its own word.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    /// It isn't through with its start: it can't take anything yet.
    pub starts: bool,
    /// It's on its way out.
    pub ends: bool,
    /// So long ago it was asked to close, and not with its own ×: "End task" does that, and ends it by
    /// force up to two seconds later.
    pub asked: Option<Duration>,
    /// So long ago its window was closed, by whomever.
    pub closed: Option<Duration>,
}

/// It fits into the one number that a window answers with. Never 0: that's what a window says that
/// doesn't know the question. A time counts in hundredths, up to 40 s; more is as good as never.
impl State {
    const LONGEST: u128 = 0xffe;

    pub fn number(&self) -> u32 {
        let time = |t: Option<Duration>| match t.map(|t| t.as_millis() / 10) {
            Some(n) if n <= Self::LONGEST => n as u32 + 1,
            _ => 0,
        };
        1 | u32::from(self.starts) << 1 | u32::from(self.ends) << 2 | time(self.asked) << 8 | time(self.closed) << 20
    }

    pub fn from_number(n: u32) -> Option<State> {
        let time = |n: u32| (n > 0).then(|| Duration::from_millis(u64::from(n - 1) * 10));
        (n & 1 == 1).then(|| State {
            starts: n & 2 != 0,
            ends: n & 4 != 0,
            asked: time(n >> 8 & 0xfff),
            closed: time(n >> 20),
        })
    }
}

#[cfg(windows)]
pub use imp::{
    Asked, Runs, Turn, Whole, asked_to_end, hear, hear_closing, session_ends, stay, there, when_it_does, who,
    whole_ones,
};

#[cfg(windows)]
mod imp {
    use std::cell::Cell;
    use std::ffi::c_void;
    use std::io;
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant};

    use windows::Win32::Foundation::{
        CloseHandle, ERROR_ACCESS_DENIED, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, WAIT_ABANDONED, WAIT_OBJECT_0,
        WPARAM,
    };
    use windows::Win32::System::DataExchange::COPYDATASTRUCT;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Threading::{
        CreateMutexW, OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE, WaitForSingleObject,
    };
    use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
    use windows::Win32::UI::WindowsAndMessaging::{
        AllowSetForegroundWindow, ChangeWindowMessageFilterEx, CreateWindowExW, DefWindowProcW, ENDSESSION_CLOSEAPP,
        FindWindowExW, GetSystemMetrics, GetWindowThreadProcessId, HWND_MESSAGE, MSGFLT_ALLOW, RegisterClassW,
        SM_SHUTTINGDOWN, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP, WM_CLOSE,
        WM_COPYDATA, WM_ENDSESSION, WM_QUERYENDSESSION, WNDCLASSW,
    };
    use windows::core::{HSTRING, PCWSTR};

    use super::State;
    use crate::windows::to_io_error;

    fn millis(t: Duration) -> u32 {
        t.as_millis().min(u128::from(u32::MAX - 1)) as u32
    }

    // ---- The turn ---------------------------------------------------------------

    /// A lock with a name, one for everybody at this desktop. It's never given back: Windows hands it on
    /// when the thread that has it ends, and with "End task" or in a crash it does so all the same.
    pub struct Turn {
        name: HSTRING,
        /// None: it's there, and this program may not even wait for it.
        lock: Cell<Option<HANDLE>>,
    }

    impl Turn {
        pub fn named(name: &str) -> io::Result<Turn> {
            let name = HSTRING::from(name);
            Ok(Turn { lock: Cell::new(lock(&name)?), name })
        }

        /// Has this program the turn, at the latest after this long? Always asked on the same thread, and
        /// one that lives as long as the program: the turn is that thread's.
        pub fn ours(&self, within: Duration) -> bool {
            let Some(lock) = self.lock.get() else {
                // It goes with whoever has it: then a new one can be made
                std::thread::sleep(within);
                self.lock.set(lock(&self.name).ok().flatten());
                return self.lock.get().is_some() && self.ours(Duration::ZERO);
            };
            // SAFETY: a handle of our own, that's never closed.
            let got = unsafe { WaitForSingleObject(lock, millis(within)) };
            got == WAIT_OBJECT_0 || got == WAIT_ABANDONED
        }
    }

    /// The lock of this name; made, if there's none. The one of an Ithmo that was started as an administrator
    /// isn't there for a plain start with all its rights: up to beta.5 that start became a second whole Ithmo.
    /// It may be waited for, and that's all it takes. None: not even that.
    fn lock(name: &HSTRING) -> io::Result<Option<HANDLE>> {
        // SAFETY: a plain lock without special rights; its handle is kept until the process ends.
        unsafe {
            match CreateMutexW(None, false, name) {
                Err(e) if e.code() == ERROR_ACCESS_DENIED.to_hresult() => {
                    Ok(OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, name).ok())
                }
                made => made.map(Some).map_err(to_io_error),
            }
        }
    }

    /// Does any program still hold a lock of this name? (The framework's own mark of the first copy.)
    pub fn there(name: &str) -> bool {
        // SAFETY: opened to see whether it's there, and closed at once: held, it would be there because of us.
        unsafe {
            match OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, &HSTRING::from(name)) {
                Ok(h) => {
                    let _ = CloseHandle(h);
                    true
                }
                Err(e) => e.code() == ERROR_ACCESS_DENIED.to_hresult(),
            }
        }
    }

    // ---- The one that runs, asked -------------------------------------------------

    /// "How are you?": nothing comes with it.
    const HOW: u32 = WM_APP + 0x12;
    /// What a start was given, its words one after the other with a 0 between them.
    const OPEN: usize = 0x4974_686d;

    /// What it's asked.
    pub enum Asked {
        How,
        /// Somebody has started Ithmo once more, with these words.
        Open(Vec<String>),
    }

    type Hears = Box<dyn Fn(Asked) -> State + Send + Sync>;
    static HEARS: OnceLock<Hears> = OnceLock::new();

    unsafe extern "system" fn answers(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        let say = |asked| LRESULT(HEARS.get().map_or(0, |hears| hears(asked).number() as isize));
        match message {
            HOW => say(Asked::How),
            WM_COPYDATA => {
                // SAFETY: with this message Windows hands over a COPYDATASTRUCT that lives until it's answered.
                // (Another program may send it with nothing at all.)
                let Some(what) = (unsafe { (l.0 as *const COPYDATASTRUCT).as_ref() }) else {
                    return LRESULT(0);
                };
                if what.dwData != OPEN || what.lpData.is_null() {
                    return LRESULT(0);
                }
                // SAFETY: so many bytes lie there, a copy that Windows has made.
                let words = unsafe { std::slice::from_raw_parts(what.lpData.cast::<u8>(), what.cbData as usize) };
                say(Asked::Open(String::from_utf8_lossy(words).split('\0').map(str::to_owned).collect()))
            }
            WM_CLOSE => LRESULT(0),
            // SAFETY: passed on as it came.
            _ => unsafe { DefWindowProcW(hwnd, message, w, l) },
        }
    }

    /// From now on this program can be asked, on this thread and by this name. Its window isn't one of the
    /// desktop's, so whoever asks all of those to close never comes by it. Once in a program.
    pub fn hear(name: &str, hears: impl Fn(Asked) -> State + Send + Sync + 'static) -> io::Result<()> {
        let _ = HEARS.set(Box::new(hears));
        let name = HSTRING::from(name);
        // SAFETY: a class and a window of our own; the name lives longer than the calls.
        unsafe {
            let program = HINSTANCE(GetModuleHandleW(PCWSTR::null()).map_err(to_io_error)?.0);
            let class = WNDCLASSW {
                lpfnWndProc: Some(answers),
                hInstance: program,
                lpszClassName: PCWSTR(name.as_ptr()),
                ..Default::default()
            };
            RegisterClassW(&class);
            let (plain, none) = (WINDOW_EX_STYLE(0), WINDOW_STYLE(0));
            let hwnd =
                CreateWindowExW(plain, &name, &name, none, 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(program), None)
                    .map_err(to_io_error)?;
            // One that was started as an administrator hears a plain start, too
            for message in [HOW, WM_COPYDATA] {
                let _ = ChangeWindowMessageFilterEx(hwnd, message, MSGFLT_ALLOW, None);
            }
        }
        Ok(())
    }

    /// The program that has the turn, as another one finds it.
    #[derive(Clone, Copy)]
    pub struct Runs {
        hwnd: HWND,
        pub pid: u32,
    }

    /// Who can be asked by this name, if anybody.
    pub fn who(name: &str) -> Option<Runs> {
        // SAFETY: looks up a window by the name of its kind, among those that aren't on any desktop.
        let hwnd = unsafe { FindWindowExW(Some(HWND_MESSAGE), None, &HSTRING::from(name), PCWSTR::null()) }.ok()?;
        Some(Runs { hwnd, pid: whose(hwnd) })
    }

    fn whose(hwnd: HWND) -> u32 {
        let mut pid = 0;
        // SAFETY: fills in a number of ours.
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
        pid
    }

    impl Runs {
        #[cfg(test)]
        pub(super) fn hwnd(&self) -> HWND {
            self.hwnd
        }

        fn ask(&self, message: u32, l: LPARAM, within: Duration) -> Option<State> {
            let mut said = 0usize;
            // SAFETY: what `l` points to, if anything, lives until this returns.
            let heard = unsafe {
                SendMessageTimeoutW(self.hwnd, message, WPARAM(0), l, SMTO_ABORTIFHUNG, millis(within), Some(&mut said))
            };
            (heard.0 != 0).then(|| State::from_number(said as u32)).flatten()
        }

        /// How it is. None: no answer within this time.
        pub fn how(&self, within: Duration) -> Option<State> {
            self.ask(HOW, LPARAM(0), within)
        }

        /// It's handed what this start was given, and may come to the front. How it is says whether it took it.
        pub fn open(&self, words: &[String], within: Duration) -> Option<State> {
            let words = words.join("\0");
            let what = COPYDATASTRUCT {
                dwData: OPEN,
                cbData: u32::try_from(words.len()).ok()?,
                lpData: words.as_ptr().cast_mut().cast(),
            };
            // SAFETY: only says that this program may do it; Windows knows who has the right to say so.
            let _ = unsafe { AllowSetForegroundWindow(self.pid) };
            self.ask(WM_COPYDATA, LPARAM(&raw const what as isize), within)
        }
    }

    // ---- Asked to close -------------------------------------------------------------

    /// Windows of this kind, whosever they are, one after the other. (Only these are looked up, never all
    /// that there are.)
    fn of_kind(kind: &str) -> Vec<HWND> {
        let (kind, mut found, mut after) = (HSTRING::from(kind), Vec::new(), None);
        // SAFETY: looks up windows by the name of their kind.
        while let Ok(hwnd) = unsafe { FindWindowExW(None, after, &kind, PCWSTR::null()) } {
            // (one that goes while this looks can send it back to the beginning)
            if found.contains(&hwnd) || found.len() > 1000 {
                break;
            }
            found.push(hwnd);
            after = Some(hwnd);
        }
        found
    }

    type Heard = fn();

    /// This program's windows of these kinds, which nobody ever sees, stay when somebody asks them to
    /// close. `heard`: somebody did. On their own thread.
    pub fn stay(kinds: &[&str], heard: Heard) {
        for hwnd in kinds.iter().flat_map(|k| of_kind(k)).filter(|h| whose(*h) == std::process::id()) {
            // SAFETY: a window of this thread; what the procedure gets is a function.
            let _ = unsafe { SetWindowSubclass(hwnd, Some(stays), 2, heard as usize) };
        }
    }

    unsafe extern "system" fn stays(h: HWND, message: u32, w: WPARAM, l: LPARAM, _: usize, heard: usize) -> LRESULT {
        if message == WM_CLOSE {
            // SAFETY: it's the function that `stay` was given.
            unsafe { std::mem::transmute::<usize, Heard>(heard)() };
            return LRESULT(0);
        }
        hear_of_the_session(message, w);
        // SAFETY: passed on as it came.
        unsafe { DefSubclassProc(h, message, w, l) }
    }

    /// The window that people see closes as ever. `heard`: it was asked to from outside: by Task Manager,
    /// another program, the taskbar or Alt+F4, which all look the same from in here. (Its own × doesn't
    /// come by.) On its own thread.
    pub fn hear_closing(window: isize, heard: Heard) {
        // SAFETY: a window of this thread; what the procedure gets is a function.
        let _ = unsafe { SetWindowSubclass(HWND(window as *mut c_void), Some(closes), 2, heard as usize) };
    }

    unsafe extern "system" fn closes(h: HWND, message: u32, w: WPARAM, l: LPARAM, _: usize, heard: usize) -> LRESULT {
        if message == WM_CLOSE {
            // SAFETY: it's the function that `hear_closing` was given.
            unsafe { std::mem::transmute::<usize, Heard>(heard)() };
        }
        hear_of_the_session(message, w);
        // SAFETY: passed on as it came.
        unsafe { DefSubclassProc(h, message, w, l) }
    }

    // ---- The end of the session --------------------------------------------------------

    /// When Windows (or an installer) last asked whether this program may be ended, if it hasn't said since
    /// that nothing comes of it.
    static SESSION_ASKED: Mutex<Option<Instant>> = Mutex::new(None);
    /// Whoever asks says what came of it within this time. (Windows itself can take longer: another program
    /// may hold it up. Then it's known from Windows.)
    const SAYS_WITHIN: Duration = Duration::from_secs(20);

    /// What this program does when the session ends.
    static LAST: OnceLock<fn()> = OnceLock::new();

    /// The session ends, and this is done first, on the window thread. The framework hears of the end only after
    /// that: while a window is being built it can't, and it ends the program on the spot, without a word to
    /// anybody. `does` may be called more than once.
    pub fn when_it_does(does: fn()) {
        let _ = LAST.set(does);
    }

    fn hear_of_the_session(message: u32, w: WPARAM) {
        let asked = match (message, w.0) {
            (WM_QUERYENDSESSION, _) => Some(Instant::now()),
            // (nothing comes of it)
            (WM_ENDSESSION, 0) => None,
            (WM_ENDSESSION, _) => {
                if let Some(does) = LAST.get() {
                    does();
                }
                return;
            }
            _ => return,
        };
        *SESSION_ASKED.lock().unwrap_or_else(|e| e.into_inner()) = asked;
    }

    /// Is the computer being shut down, or its person being logged out, right now?
    pub fn session_ends() -> bool {
        let asked = *SESSION_ASKED.lock().unwrap_or_else(|e| e.into_inner());
        // SAFETY: a plain question about the session.
        asked.is_some_and(|at| at.elapsed() < SAYS_WITHIN) || unsafe { GetSystemMetrics(SM_SHUTTINGDOWN) } != 0
    }

    // ---- Older ones, which don't know the turn -----------------------------------------

    /// A whole program of this framework, not one that only hands something over and goes.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Whole {
        pub pid: u32,
        window: isize,
    }

    /// Those that run from a file with the name of this program's own, without this one.
    pub fn whole_ones() -> Vec<Whole> {
        let name = |p: std::path::PathBuf| p.file_name().map(|n| n.to_string_lossy().to_lowercase());
        let ours = std::env::current_exe().ok().and_then(name);
        of_kind("Tao Thread Event Target")
            .into_iter()
            .map(|h| Whole { pid: whose(h), window: h.0 as isize })
            .filter(|o| o.pid != std::process::id())
            .filter(|o| ours.is_some() && crate::process::exe_path(o.pid).and_then(name) == ours)
            .collect()
    }

    /// It's asked to end the way Windows asks when it shuts down. False: it didn't hear.
    pub fn asked_to_end(it: &Whole, within: Duration) -> bool {
        let hwnd = HWND(it.window as *mut c_void);
        let why = LPARAM(ENDSESSION_CLOSEAPP as isize);
        // SAFETY: the system's own two messages for that; nothing is pointed to.
        unsafe {
            let ask =
                |message, w| SendMessageTimeoutW(hwnd, message, WPARAM(w), why, SMTO_ABORTIFHUNG, millis(within), None);
            // (it ends while it answers the second one, so there's no answer to that)
            let heard = ask(WM_QUERYENDSESSION, 0).0 != 0;
            ask(WM_ENDSESSION, 1);
            heard
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn how_it_is_fits_into_one_number_and_comes_out_again() {
        let ms = |n| Some(Duration::from_millis(n));
        for s in [
            State::default(),
            State { starts: true, ..State::default() },
            State { ends: true, asked: ms(0), closed: ms(10), ..State::default() },
            State { starts: true, ends: true, asked: ms(1230), closed: ms(40_000) },
            State { closed: ms(5000), ..State::default() },
        ] {
            assert_eq!(State::from_number(s.number()), Some(s));
        }
        assert_eq!(State::from_number(0), None, "a window that doesn't know the question says 0");
        let long_ago = State { asked: ms(41_000), closed: ms(86_400_000), ..State::default() };
        assert_eq!(State::from_number(long_ago.number()), Some(State::default()), "that's as good as never");
    }

    #[cfg(windows)]
    mod on_windows {
        use std::sync::mpsc::channel;

        use super::*;

        fn name(of: &str) -> String {
            format!("ithmo-test-{of}-{}", std::process::id())
        }

        /// The thread that has it ends without a word, as a program does that's ended by force.
        #[test]
        fn the_turn_is_handed_on_when_whoever_has_it_has_gone() {
            let name = name("turn");
            let (has, had) = channel();
            let (go, goes) = channel::<()>();
            let of_the_first = name.clone();
            let first = std::thread::spawn(move || {
                has.send(Turn::named(&of_the_first).unwrap().ours(Duration::ZERO)).unwrap();
                let _ = goes.recv();
            });
            assert!(had.recv().unwrap(), "nobody else has it");
            let second = Turn::named(&name).unwrap();
            assert!(!second.ours(Duration::from_millis(50)), "one at a time");
            assert!(there(&name));
            drop(go);
            first.join().unwrap();
            assert!(second.ours(Duration::from_secs(2)), "and at once when it's free");
        }

        /// A lock that somebody else has, with no more rights to it for anybody than these: as a plain start
        /// finds the one of an Ithmo that was started as an administrator. (GitHub's account is one itself.)
        fn locked(name: &str, rights: u32) -> impl FnOnce() {
            use windows::Win32::Foundation::CloseHandle;
            use windows::Win32::Security::*;
            use windows::Win32::System::Threading::CreateMutexW;
            use windows::core::HSTRING;
            let (has, had) = channel();
            let (go, goes) = channel::<()>();
            let name = HSTRING::from(name);
            let holds = std::thread::spawn(move || {
                let (mut list, mut who) = ([0u32; 32], [0u32; 32]);
                let mut size = size_of_val(&who) as u32;
                let mut about = SECURITY_DESCRIPTOR::default();
                // SAFETY: Windows' own way to write down who may do what, into memory of ours that's large enough.
                let lock = unsafe {
                    let who = PSID(who.as_mut_ptr().cast());
                    CreateWellKnownSid(WinWorldSid, None, Some(who), &mut size).unwrap();
                    let list = list.as_mut_ptr().cast::<ACL>();
                    InitializeAcl(list, 128, ACL_REVISION).unwrap();
                    AddAccessAllowedAce(list, ACL_REVISION, rights, who).unwrap();
                    let described = PSECURITY_DESCRIPTOR((&raw mut about).cast());
                    InitializeSecurityDescriptor(described, 1).unwrap();
                    SetSecurityDescriptorDacl(described, true, Some(list), false).unwrap();
                    let with = SECURITY_ATTRIBUTES {
                        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
                        lpSecurityDescriptor: described.0,
                        bInheritHandle: false.into(),
                    };
                    CreateMutexW(Some(&with), true, &name).unwrap()
                };
                has.send(()).unwrap();
                let _ = goes.recv();
                // SAFETY: our own, and closed once.
                unsafe { CloseHandle(lock).unwrap() };
            });
            had.recv().unwrap();
            move || {
                drop(go);
                holds.join().unwrap();
            }
        }

        #[test]
        fn the_turn_of_one_that_runs_as_an_administrator_is_waited_for_like_any_other() {
            const WAITS: u32 = 0x0010_0000;
            const ONLY_LOOKS: u32 = 0x0002_0000;
            for (rights, what) in [(WAITS, "it may be waited for"), (ONLY_LOOKS, "not even that")] {
                let name = name(what);
                let ends = locked(&name, rights);
                assert!(there(&name), "{what}: it's there");
                let turn = Turn::named(&name).unwrap_or_else(|e| panic!("{what}: {e}"));
                assert!(!turn.ours(Duration::from_millis(50)), "{what}: somebody has it");
                ends();
                assert!(turn.ours(Duration::from_secs(2)), "{what}: and now it's free");
            }
        }

        #[test]
        fn a_mark_that_nobody_holds_isnt_there() {
            assert!(!there(&name("nobody")));
        }

        /// (A test program has no Ithmo beside it, and none is ever looked for by anything but its own name.)
        #[test]
        fn who_can_be_asked_hears_what_a_start_was_given_and_isnt_closed() {
            use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, GetMessageW, MSG, PostMessageW, WM_CLOSE};
            let name = name("hears");
            assert!(who(&name).is_none());
            let (says, said) = channel();
            let (ready, is_ready) = channel();
            let its = name.clone();
            std::thread::spawn(move || {
                let says = std::sync::Mutex::new(says);
                hear(&its, move |asked| {
                    if let Asked::Open(words) = asked {
                        says.lock().unwrap().send(words).unwrap();
                    }
                    State { closed: Some(Duration::from_millis(70)), ..State::default() }
                })
                .unwrap();
                ready.send(()).unwrap();
                let mut message = MSG::default();
                // SAFETY: an ordinary message loop on the window's own thread.
                while unsafe { GetMessageW(&mut message, None, 0, 0) }.as_bool() {
                    unsafe { DispatchMessageW(&message) };
                }
            });
            is_ready.recv().unwrap();
            let it = who(&name).expect("it's there");
            assert_eq!(it.pid, std::process::id());
            // SAFETY: our own window.
            unsafe { PostMessageW(Some(it.hwnd()), WM_CLOSE, Default::default(), Default::default()) }.unwrap();
            let within = Duration::from_secs(5);
            assert_eq!(it.how(within).unwrap().closed, Some(Duration::from_millis(70)));
            let words = ["C:\\Ithmo.exe".to_owned(), "--send".into(), "C:\\a|b\\日本.txt".into()];
            assert!(it.open(&words, within).is_some());
            assert_eq!(said.recv().unwrap(), words);
            assert!(who(&name).is_some(), "it was asked to close, and is still there");
        }
    }
}
