//! Mission 10 §1.0: ending a copy of Ithmo that has stopped answering. Real
//! child processes, on macOS and on Windows CI.

use std::process::{Child, Command, Stdio};

use portal_sys::process::{exe_path, is_running, terminate_tree};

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

#[test]
fn terminate_tree_ends_a_running_process() {
    let mut c = sleeper();
    let pid = c.id();
    assert!(is_running(pid));
    assert!(exe_path(pid).is_some());
    // our own child stays a zombie until it's collected: collect it from a thread
    let reaper = std::thread::spawn(move || c.wait());
    assert!(terminate_tree(pid), "the process is gone after terminate_tree");
    reaper.join().unwrap().unwrap();
    assert!(!is_running(pid));
}

#[test]
fn terminate_tree_never_ends_the_caller() {
    assert!(!terminate_tree(std::process::id()));
    assert!(!terminate_tree(0));
    assert!(is_running(std::process::id()));
}
