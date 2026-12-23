//! A launch must never hand over to a copy of Ithmo that has stopped
//! answering (Mission 10 §1.0).
//!
//! The single-instance plugin hands a second launch's request to the first
//! copy and exits. On Windows that is `SendMessageW`, which waits as long as it
//! takes; on macOS it only needs a socket to accept, and the socket is served
//! by a thread that has nothing to do with the window thread. Either way, a
//! first copy whose window thread is stuck swallows every later launch: the new
//! one waits forever, or quietly exits, and nothing ever appears. That is what
//! the owner met on the PC after the Appearance freeze ("won't open at all,
//! even after ending it in Task Manager").
//!
//! So the running copy keeps a small file (its process id, whether it is still
//! starting, and when its window thread last got a step further), written when
//! one of them changes. A new launch reads it before the plugin runs. If the
//! copy it names is still running and is this very program, it's asked whether
//! its window thread answers (`answers`): Windows can say that of any program,
//! and on a Mac a socket that sleeps until somebody asks does. Silent for longer
//! than it should be, it's ended (and, on Windows, the WebView2 helpers it
//! started), and the new launch starts normally. One that answers gets the
//! hand-over as before.
//!
//! Up to beta.4 the file was a heartbeat, written every second, all day (Mission
//! 11 §12.2). A copy of that kind is still judged by it, and one that nobody
//! could ask still writes it.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::launch::now_secs;

/// Starting: the window thread may be slow to answer (the WebView2 runtime on
/// a cold machine); running: it answers every second.
const STALE_STARTING: u64 = 45;
const STALE_RUNNING: u64 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Starting,
    Running,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Beat {
    pub pid: u32,
    /// When the window thread last proved it was alive (seconds since 1970)
    pub alive_at: u64,
    pub phase: Phase,
    /// It's running and can be asked: its file says nothing about how it is now
    pub asked: bool,
}

impl Beat {
    pub fn render(&self) -> String {
        let phase = match self.phase {
            Phase::Starting => "starting",
            Phase::Running => "running",
        };
        format!("{} {} {phase}{}\n", self.pid, self.alive_at, if self.asked { " ask" } else { "" })
    }

    pub fn parse(text: &str) -> Option<Beat> {
        let mut parts = text.split_whitespace();
        let pid = parts.next()?.parse().ok()?;
        let alive_at = parts.next()?.parse().ok()?;
        let phase = match parts.next()? {
            "starting" => Phase::Starting,
            "running" => Phase::Running,
            _ => return None,
        };
        Some(Beat { pid, alive_at, phase, asked: parts.next() == Some("ask") })
    }

    fn stale_after(&self) -> u64 {
        match self.phase {
            Phase::Starting => STALE_STARTING,
            Phase::Running => STALE_RUNNING,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Nothing to end: start (the single-instance plugin hands over to a copy that answers)
    Start,
    /// A copy of this program is running and has stopped answering: end it first
    TakeOver { pid: u32, silent: u64 },
    /// A running copy has gone quiet but isn't stuck yet (more than 3 s, not yet
    /// the 8 s): look again in a moment rather than hand over to it
    Hesitate { silent: u64 },
}

/// A running copy answers every second; quieter than this is worth a second look
const QUIET_AFTER: u64 = 3;

/// Is the copy still stuck? Looked at twice, a moment apart: a stuck copy's proof of life
/// hasn't moved; a healthy copy whose watchdog was only paused (sleep and wake, a VM pause)
/// has answered again, and ending it mid-transfer would be a bug.
pub fn still_stuck(first: &Beat, again: Option<&Beat>) -> bool {
    again.is_some_and(|b| b.pid == first.pid && b.alive_at <= first.alive_at)
}

/// Decides from the heartbeat file. `running(pid)`: is there such a process;
/// `ours(pid)`: does it run this very program (an id can be reused).
pub fn verdict(beat: Option<&Beat>, now: u64, me: u32, running: impl Fn(u32) -> bool, ours: impl Fn(u32) -> bool) -> Verdict {
    let Some(beat) = beat else { return Verdict::Start };
    let silent = now.saturating_sub(beat.alive_at);
    if beat.pid == me || !running(beat.pid) || !ours(beat.pid) {
        return Verdict::Start;
    }
    if silent > beat.stale_after() {
        return Verdict::TakeOver { pid: beat.pid, silent };
    }
    if beat.phase == Phase::Running && silent > QUIET_AFTER {
        return Verdict::Hesitate { silent };
    }
    Verdict::Start
}

/// What a new launch has found out by asking, over several questions.
#[derive(Default)]
struct Asking {
    /// Since the first of these questions nothing has come back (seconds since 1970)
    silent_since: Option<u64>,
}

impl Asking {
    /// The copy as it is now: what it answered stands in for what its file says.
    fn learn(&mut self, beat: Beat, now: impl Fn() -> u64, ask: impl FnOnce() -> Option<bool>) -> Beat {
        if !beat.asked || beat.phase != Phase::Running {
            return beat;
        }
        let asked_at = now();
        let alive_at = match ask() {
            Some(false) => *self.silent_since.get_or_insert(asked_at.saturating_sub(1)),
            // It answers; or nobody can say (it's just ending): never a reason to end it
            Some(true) | None => {
                self.silent_since = None;
                now()
            }
        };
        Beat { alive_at, ..beat }
    }

    /// The running copy, if its file names one, as it is at this moment.
    fn look(&mut self, identifier: &str) -> Option<Beat> {
        let beat = Beat::parse(&std::fs::read_to_string(file(identifier)).ok()?)?;
        let there = beat.pid != std::process::id() && portal_sys::process::is_running(beat.pid);
        if !there || !runs_this_program(beat.pid) {
            return Some(beat);
        }
        Some(self.learn(beat, now_secs, || answers(identifier, beat.pid)))
    }
}

/// How long the window thread of a running copy has for its answer.
const ANSWERS_WITHIN: Duration = Duration::from_secs(3);

/// Does it answer? None: it can't be asked.
#[cfg(windows)]
fn answers(identifier: &str, pid: u32) -> Option<bool> {
    // The hand-over's own window (tauri-plugin-single-instance): it belongs to the window thread
    portal_sys::windows::window_answers(&format!("{identifier}-sic"), &format!("{identifier}-siw"), pid, ANSWERS_WITHIN)
}

#[cfg(unix)]
fn answers(identifier: &str, _pid: u32) -> Option<bool> {
    use std::io::Read;
    let mut there = std::os::unix::net::UnixStream::connect(socket(identifier)).ok()?;
    there.set_read_timeout(Some(ANSWERS_WITHIN)).ok()?;
    Some(there.read(&mut [0]).is_ok_and(|n| n == 1))
}

/// Where a running copy can be asked: beside its file, for this user only.
#[cfg(unix)]
fn socket(identifier: &str) -> PathBuf {
    std::env::temp_dir().join(format!("{identifier}.ask"))
}

/// From now on this copy can be asked whether its window thread answers. The
/// thread for it sleeps until somebody does. False: it can't be.
#[cfg(unix)]
fn can_be_asked(app: &tauri::AppHandle, identifier: &str) -> bool {
    use std::io::Write;
    let path = socket(identifier);
    // (one that a crash left behind: nobody listens there any more)
    let _ = std::fs::remove_file(&path);
    let listener = match std::os::unix::net::UnixListener::bind(&path) {
        Ok(listener) => listener,
        Err(e) => {
            tracing::warn!(target: "launch", "nobody can ask whether this copy answers: {e}");
            return false;
        }
    };
    let app = app.clone();
    let spawned = std::thread::Builder::new().name("ithmo-answers".into()).spawn(move || {
        for mut somebody in listener.incoming().flatten() {
            let (tx, answer) = std::sync::mpsc::channel();
            let asked = app.run_on_main_thread(move || {
                let _ = tx.send(());
            });
            if asked.is_ok() && answer.recv_timeout(ANSWERS_WITHIN).is_ok() {
                let _ = somebody.write_all(b"y");
            }
        }
    });
    spawned.is_ok()
}

#[cfg(windows)]
fn can_be_asked(_app: &tauri::AppHandle, _identifier: &str) -> bool {
    true
}

/// The file: in the temporary folder (per user on both systems), named
/// for the app so two builds don't share one.
pub fn file(identifier: &str) -> PathBuf {
    std::env::temp_dir().join(format!("{identifier}.alive"))
}

fn runs_this_program(pid: u32) -> bool {
    let (Some(theirs), Ok(mine)) = (portal_sys::process::exe_path(pid), std::env::current_exe()) else { return false };
    let canon = |p: PathBuf| p.canonicalize().unwrap_or(p).to_string_lossy().to_lowercase();
    canon(theirs) == canon(mine)
}

/// Is another copy of Ithmo running? (The file names a live process of this program that is
/// not us. Whether it answers isn't asked: it writes to the log either way.)
pub fn copy_running(identifier: &str) -> bool {
    let beat = std::fs::read_to_string(file(identifier)).ok().and_then(|t| Beat::parse(&t));
    beat.is_some_and(|b| b.pid != std::process::id() && portal_sys::process::is_running(b.pid) && runs_this_program(b.pid))
}

/// Before the single-instance plugin: ends a copy that has stopped answering.
/// A running copy that has only just gone quiet (3 to 8 s) is looked at again a second
/// later, for up to 12 s: handing over to it would be swallowed (macOS: the socket
/// accepts for a frozen process) or wait forever (Windows), and ending it too early
/// could end one that is only busy.
pub fn before_start(identifier: &'static str) {
    let _ = ID.set(identifier);
    decide(identifier);
    // Only now: while `decide` is still looking at a quiet copy, a second decision-maker would
    // race it (CI on real systems showed a watcher start a replacement while this was still
    // confirming, and the replacement then handed over to the stuck copy). The watcher is for
    // a launch that goes on to be blocked inside the plugin's handover.
    watch_handover(identifier);
}

fn decide(identifier: &'static str) {
    let deadline = Instant::now() + Duration::from_secs(12);
    let mut asking = Asking::default();
    loop {
        let beat = asking.look(identifier);
        match verdict(beat.as_ref(), now_secs(), std::process::id(), portal_sys::process::is_running, runs_this_program) {
            Verdict::TakeOver { pid, silent } => {
                tracing::warn!(target: "launch", "the running Ithmo (process {pid}) has not answered for {silent} s: checking again before ending it");
                std::thread::sleep(Duration::from_secs(2));
                let again = asking.look(identifier);
                if !beat.as_ref().is_some_and(|first| still_stuck(first, again.as_ref())) {
                    // answered again, or its file is gone (it ended, or another launch ended it)
                    tracing::info!(target: "launch", "it {}: not ending it", if again.is_some() { "answered again" } else { "is already gone" });
                    return;
                }
                tracing::warn!(target: "launch", "still nothing: ending it and starting fresh");
                let gone = portal_sys::process::terminate_tree(pid);
                tracing::info!(target: "launch", "ended process {pid}: {}", if gone { "gone" } else { "still there" });
                // Only a copy that is really gone clears the file; one we couldn't end (another
                // user's, elevated) stays judged by it
                if gone {
                    let _ = std::fs::remove_file(file(identifier));
                    end_orphan_webviews();
                }
                return;
            }
            Verdict::Hesitate { silent } if Instant::now() < deadline => {
                tracing::info!(target: "launch", "the running Ithmo has been quiet for {silent} s: looking again");
                std::thread::sleep(Duration::from_secs(1));
            }
            _ => {
                // The last run left a heartbeat but its process is gone: it was ended, or crashed.
                // Whatever WebView2 helpers it left behind are cleared before a window is built.
                if let Some(b) = &beat
                    && b.pid != std::process::id()
                    && !portal_sys::process::is_running(b.pid)
                {
                    tracing::info!(target: "launch", "the last run didn't end cleanly (process {} is gone)", b.pid);
                    end_orphan_webviews();
                }
                tracing::info!(target: "launch", "single instance: nothing to end");
                return;
            }
        }
    }
}

static ID: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();

/// This process got past the single-instance check and is the one that runs.
static PRIMARY: AtomicBool = AtomicBool::new(false);

pub fn primary() {
    PRIMARY.store(true, Ordering::SeqCst);
}

/// Set in the environment of a launch that started itself again after ending a
/// stuck copy, so it never does that twice.
const RELAUNCHED: &str = "ITHMO_RELAUNCHED";

/// A launch within the first seconds of a hang can still sit inside the
/// plugin's handover (on Windows `SendMessageW` waits as long as it takes), long
/// before the heartbeat says the copy is stuck. While this process hasn't
/// become the running copy, look again every second; when the copy it would
/// hand over to turns out to be stuck, end it and start this launch again (the
/// plugin would otherwise exit this process once the handover returns).
pub fn watch_handover(identifier: &'static str) {
    let spawned = std::thread::Builder::new().name("ithmo-handover".into()).spawn(move || {
        let (began, mut asking) = (Instant::now(), Asking::default());
        while began.elapsed() < Duration::from_secs(90) {
            std::thread::sleep(Duration::from_secs(1));
            if PRIMARY.load(Ordering::SeqCst) {
                return;
            }
            let beat = asking.look(identifier);
            let me = std::process::id();
            if let Verdict::TakeOver { pid, silent } = verdict(beat.as_ref(), now_secs(), me, portal_sys::process::is_running, runs_this_program) {
                tracing::warn!(target: "launch", "this launch was waiting on process {pid}, silent for {silent} s");
                // The replacement is started FIRST and ends the stuck copy itself (its own check, above):
                // the plugin exits this process the moment the stuck copy dies, which could cut a
                // restart that came after the kill short, and this launch (a "Send with Ithmo"
                // path, say) would vanish.
                if std::env::var_os(RELAUNCHED).is_none() && let Ok(exe) = std::env::current_exe() {
                    tracing::info!(target: "launch", "starting again");
                    let started = std::process::Command::new(exe).args(std::env::args_os().skip(1)).env(RELAUNCHED, "1").spawn();
                    if started.is_ok() {
                        std::process::exit(0);
                    }
                }
                // already a restart, or it couldn't start: end the copy here
                if portal_sys::process::terminate_tree(pid) {
                    let _ = std::fs::remove_file(file(identifier));
                }
                return;
            }
        }
    });
    if let Err(e) = spawned {
        tracing::warn!(target: "launch", "couldn't start the handover watcher: {e}");
    }
}

static RUNNING: AtomicBool = AtomicBool::new(false);
/// Another launch can ask this copy whether it answers.
static ASKED: AtomicBool = AtomicBool::new(false);

/// The start is over: from now on the window thread has to answer. That's written
/// at once: a copy that froze a moment later must not look like one still starting
/// (45 s) to the next launch.
pub fn running(app: &tauri::AppHandle) {
    let Some(id) = ID.get() else { return };
    ASKED.store(can_be_asked(app, id), Ordering::SeqCst);
    RUNNING.store(true, Ordering::SeqCst);
    beat(id);
}

/// The start got one step further (`launch::step`). Later steps are no news here.
pub fn step() {
    if let Some(id) = ID.get().filter(|_| PRIMARY.load(Ordering::SeqCst) && !RUNNING.load(Ordering::SeqCst)) {
        beat(id);
    }
}

/// It runs and nobody can ask it: only its file can say that it's well.
pub fn has_to_beat() -> bool {
    RUNNING.load(Ordering::SeqCst) && !ASKED.load(Ordering::SeqCst)
}

/// Writes down how this copy is.
pub fn beat(identifier: &str) {
    let phase = if RUNNING.load(Ordering::SeqCst) { Phase::Running } else { Phase::Starting };
    let (pid, asked) = (std::process::id(), ASKED.load(Ordering::SeqCst));
    let beat = Beat { pid, alive_at: crate::launch::alive_at(), phase, asked };
    let path = file(identifier);
    // written whole or not at all: a reader never sees an empty file (it would read as "no copy")
    let tmp = path.with_extension("alive.tmp");
    if std::fs::write(&tmp, beat.render()).and_then(|()| std::fs::rename(&tmp, &path)).is_err() {
        let _ = std::fs::write(&path, beat.render());
    }
}

/// A launch after a crash or an End task (the heartbeat names a process that's gone): the
/// WebView2 helpers the dead copy left behind can keep holding Ithmo's data folder, and a
/// new window that attaches to a hung one hangs too ("won't open, even after ending it in
/// Task Manager", Mission 10 §1.0; plausible, not proven). Only helpers whose command line holds
/// THIS user's Ithmo data folder, nothing else: other apps (Teams, Widgets) use WebView2 too.
pub fn end_orphan_webviews() {
    // Windows only; compiled everywhere so a mistake here shows on any machine
    if !cfg!(windows) {
        return;
    }
    let script = "$p = Join-Path $env:LOCALAPPDATA 'com.ithmo.desktop'; \
        Get-CimInstance Win32_Process -Filter \"Name='msedgewebview2.exe'\" | \
        Where-Object { $_.CommandLine -like \"*$p*\" } | \
        ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }";
    let mut cmd = std::process::Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    if let Ok(mut child) = cmd.spawn() {
        // bounded: a launch never waits on this for long
        let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while std::time::Instant::now() < until {
            if child.try_wait().ok().flatten().is_some() {
                tracing::info!(target: "launch", "looked for WebView2 helpers left behind");
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        let _ = child.kill();
    }
}

/// A clean exit leaves no file behind (a stale one for a dead process is
/// ignored anyway, but it also tells the next launch the last run ended cleanly).
pub fn gone(identifier: &str) {
    let _ = std::fs::remove_file(file(identifier));
}

#[cfg(test)]
mod tests {
    use super::*;

    const ME: u32 = 100;
    const IT: u32 = 200;

    fn beat(alive_at: u64, phase: Phase) -> Beat {
        Beat { pid: IT, alive_at, phase, asked: false }
    }

    /// What a launch at `began` makes of a running copy that can be asked: each question
    /// takes three seconds without an answer, and none with one.
    fn asked(answers: &[Option<bool>]) -> Vec<Verdict> {
        let (clock, mut asking) = (std::cell::Cell::new(9000), Asking::default());
        let written = Beat { asked: true, ..beat(1000, Phase::Running) };
        let ask = |a: &Option<bool>| {
            let now = asking.learn(written, || clock.get(), || {
                if *a == Some(false) {
                    clock.set(clock.get() + 3);
                }
                *a
            });
            let v = verdict(Some(&now), clock.get(), ME, |_| true, |_| true);
            clock.set(clock.get() + 1);
            v
        };
        answers.iter().map(ask).collect()
    }

    /// The file is hours old: that says nothing about a copy that can be asked (Mission 11 §12.2).
    #[test]
    fn a_copy_that_can_be_asked_is_judged_by_its_answer_not_by_its_file() {
        assert_eq!(asked(&[Some(true)]), [Verdict::Start]);
        assert_eq!(asked(&[None]), [Verdict::Start], "nobody can say: never a reason to end it");
        let silent = [Verdict::Hesitate { silent: 4 }, Verdict::Hesitate { silent: 8 }, Verdict::TakeOver { pid: IT, silent: 12 }];
        assert_eq!(asked(&[Some(false); 3]), silent);
        // Busy for some seconds, or only just awake
        let back = [Verdict::Hesitate { silent: 4 }, Verdict::Hesitate { silent: 8 }, Verdict::Start];
        assert_eq!(asked(&[Some(false), Some(false), Some(true)]), back);
        let anew = [Verdict::Hesitate { silent: 4 }, Verdict::Start, Verdict::Hesitate { silent: 4 }];
        assert_eq!(asked(&[Some(false), Some(true), Some(false)]), anew, "counted from the start again");
    }

    #[test]
    fn one_that_is_still_starting_or_older_is_judged_by_its_file_as_before() {
        let mut asking = Asking::default();
        for b in [beat(1000, Phase::Running), Beat { asked: true, ..beat(1000, Phase::Starting) }] {
            assert_eq!(asking.learn(b, || 9000, || panic!("not asked")), b);
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_question_nobody_answers_is_a_no_and_one_nobody_hears_is_none() {
        let id = format!("ithmo-test-{}", std::process::id());
        assert_eq!(answers(&id, 1), None, "nobody there");
        let listener = std::os::unix::net::UnixListener::bind(socket(&id)).unwrap();
        // A frozen process: the system takes the call, and nobody ever speaks
        let began = Instant::now();
        assert_eq!(answers(&id, 1), Some(false));
        assert!(began.elapsed() >= ANSWERS_WITHIN);
        std::thread::spawn(move || {
            use std::io::Write;
            // (the first one has hung up by now)
            for mut s in listener.incoming().flatten().take(2) {
                let _ = s.write_all(b"y");
            }
        });
        assert_eq!(answers(&id, 1), Some(true));
        let _ = std::fs::remove_file(socket(&id));
    }

    fn decide(b: Option<Beat>, now: u64, running: bool, ours: bool) -> Verdict {
        verdict(b.as_ref(), now, ME, |_| running, |_| ours)
    }

    #[test]
    fn a_copy_that_answers_gets_the_handover() {
        assert_eq!(decide(Some(beat(1000, Phase::Running)), 1003, true, true), Verdict::Start);
    }

    #[test]
    fn a_running_copy_silent_for_more_than_8_seconds_is_ended() {
        assert_eq!(decide(Some(beat(1000, Phase::Running)), 1009, true, true), Verdict::TakeOver { pid: IT, silent: 9 });
        assert_eq!(decide(Some(beat(1000, Phase::Running)), 5000, true, true), Verdict::TakeOver { pid: IT, silent: 4000 });
    }

    #[test]
    fn a_copy_still_starting_gets_longer() {
        assert_eq!(decide(Some(beat(1000, Phase::Starting)), 1030, true, true), Verdict::Start, "a slow start isn't a hang");
        assert_eq!(decide(Some(beat(1000, Phase::Starting)), 1045, true, true), Verdict::Start);
        assert_eq!(decide(Some(beat(1000, Phase::Starting)), 1046, true, true), Verdict::TakeOver { pid: IT, silent: 46 });
    }

    #[test]
    fn nothing_to_end_when_the_process_is_gone_or_isnt_ours_or_is_us() {
        // a crash left the file: the process is gone, the plugin starts as the first copy
        assert_eq!(decide(Some(beat(1000, Phase::Running)), 9000, false, true), Verdict::Start);
        // the id was reused by some other program: never end it
        assert_eq!(decide(Some(beat(1000, Phase::Running)), 9000, true, false), Verdict::Start);
        // our own id (a restart reusing it)
        let own = Beat { pid: ME, ..beat(1000, Phase::Running) };
        assert_eq!(verdict(Some(&own), 9000, ME, |_| true, |_| true), Verdict::Start);
        // no file at all
        assert_eq!(decide(None, 9000, true, true), Verdict::Start);
    }

    #[test]
    fn a_running_copy_gone_quiet_but_not_yet_stale_makes_a_new_launch_look_again() {
        // quiet for 4 to 8 s: not yet "stuck", no longer "answering": wait and look again,
        // so a launch a few seconds after a freeze is neither swallowed nor kills a busy copy
        assert_eq!(decide(Some(beat(1000, Phase::Running)), 1004, true, true), Verdict::Hesitate { silent: 4 });
        assert_eq!(decide(Some(beat(1000, Phase::Running)), 1008, true, true), Verdict::Hesitate { silent: 8 });
        // answering (within 3 s): hand over as before
        assert_eq!(decide(Some(beat(1000, Phase::Running)), 1003, true, true), Verdict::Start);
        // a copy still starting is allowed to be slow: no waiting on it
        assert_eq!(decide(Some(beat(1000, Phase::Starting)), 1010, true, true), Verdict::Start);
        // and only for a copy that is really there and ours
        assert_eq!(decide(Some(beat(1000, Phase::Running)), 1006, false, true), Verdict::Start);
        assert_eq!(decide(Some(beat(1000, Phase::Running)), 1006, true, false), Verdict::Start);
    }

    #[test]
    fn a_copy_is_ended_only_if_it_is_still_stuck_a_moment_later() {
        // a healthy copy whose watchdog was paused (sleep and wake, a VM pause) answers again
        // within seconds: its proof of life moves on, so it is never ended
        let first = beat(1000, Phase::Running);
        assert!(still_stuck(&first, Some(&beat(1000, Phase::Running))), "no sign of life: still stuck");
        assert!(!still_stuck(&first, Some(&beat(1012, Phase::Running))), "it answered: leave it");
        assert!(!still_stuck(&first, None), "the file is gone: it ended itself");
        let other = Beat { pid: 999, ..first };
        assert!(!still_stuck(&first, Some(&other)), "another process now: not the one we judged");
    }

    #[test]
    fn a_clock_set_back_is_not_a_hang() {
        assert_eq!(decide(Some(beat(5000, Phase::Running)), 1000, true, true), Verdict::Start);
    }

    #[test]
    fn the_file_round_trips_and_garbage_is_ignored() {
        let b = Beat { pid: 4242, ..beat(1_700_000_000, Phase::Running) };
        assert_eq!(Beat::parse(&b.render()), Some(b));
        let s = Beat { pid: 7, ..beat(5, Phase::Starting) };
        assert_eq!(Beat::parse(&s.render()), Some(s));
        let a = Beat { asked: true, ..b };
        assert_eq!(Beat::parse(&a.render()), Some(a));
        for bad in ["", "x", "1 2", "1 2 sleeping", "a b running", "1 2 running extra"] {
            let parsed = Beat::parse(bad);
            if bad == "1 2 running extra" {
                assert!(parsed.is_some(), "trailing words are ignored");
            } else {
                assert_eq!(parsed, None, "{bad:?}");
            }
        }
    }
}
