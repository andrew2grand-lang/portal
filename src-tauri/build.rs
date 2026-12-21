fn main() {
    // "Open at login" exists only in builds made on GitHub's computers (CLAUDE.md, "This Mac:
    // what to avoid"). GitHub sets GITHUB_ACTIONS=true in every job; a dev run or a release built
    // by hand has no such variable, so it is compiled as "not a CI build" and never registers a
    // login item (src/login_item.rs).
    println!("cargo:rerun-if-env-changed=GITHUB_ACTIONS");
    let ci = std::env::var("GITHUB_ACTIONS").is_ok_and(|v| v == "true");
    println!("cargo:rustc-env=ITHMO_CI_BUILD={}", if ci { "1" } else { "0" });
    tauri_build::build()
}
