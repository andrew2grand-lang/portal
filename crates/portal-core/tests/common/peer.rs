//! `examples/peer.rs`: Ithmo's core in a process of its own, for tests that
//! have to kill it, or that start two at different times.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The profile folder (`target/debug`): the nearest folder above this test's
/// executable whose parent is the target folder. Cargo used to put test
/// executables in `target/debug/deps`; newer Cargo puts them deeper, in
/// `target/debug/build/<package>/<hash>/out`.
fn profile_dir() -> PathBuf {
    let exe = std::env::current_exe().unwrap();
    let target = std::env::var_os("CARGO_TARGET_DIR").map(PathBuf::from);
    exe.ancestors()
        .find(|p| match (&target, p.parent()) {
            (Some(t), Some(parent)) => parent == t.as_path(),
            (None, Some(parent)) => parent.file_name().is_some_and(|n| n == "target"),
            _ => false,
        })
        .map(Path::to_path_buf)
        .unwrap_or_else(|| exe.parent().unwrap().parent().unwrap().to_path_buf())
}

/// `examples/peer.rs`, built once if it isn't there yet.
pub fn peer_binary() -> PathBuf {
    static BIN: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    BIN.get_or_init(|| {
        let bin = profile_dir().join("examples").join(format!("peer{}", std::env::consts::EXE_SUFFIX));
        if !bin.exists() {
            let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
            let ok = Command::new(cargo)
                .args(["build", "-p", "portal-core", "--example", "peer"])
                .status()
                .expect("cargo build --example peer");
            assert!(ok.success(), "building examples/peer.rs failed");
        }
        assert!(bin.exists(), "examples/peer.rs isn't at {}", bin.display());
        bin
    })
    .clone()
}
