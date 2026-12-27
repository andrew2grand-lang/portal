//! "Open at login" exists only in builds made on GitHub's computers.
//!
//! On 2026-12-21 the switch was turned on by hand in a build made on the owner's Mac, and that
//! Mac's security software raised a persistence warning (CLAUDE.md, "This Mac: what to avoid").
//! So `build.rs` marks a build `ITHMO_CI_BUILD=1` only when GitHub says it is building
//! (`GITHUB_ACTIONS=true`). In every other build, `tauri dev` and a release built by hand
//! included, the autostart plugin is never registered (`lib.rs`): nothing in the window or the
//! core can register a login item, whatever it asks for.

/// Whether this build was made on GitHub's computers, the only builds with a working
/// "Open at login" switch.
pub fn available() -> bool {
    option_env!("ITHMO_CI_BUILD") == Some("1")
}

/// Windows: whether it really starts Ithmo at login (`portal_sys::startup`). An entry that an older
/// version wrote without quotation marks gets them, if it's on; none is ever made here. None: ask the
/// plugin.
pub fn starts() -> Result<Option<bool>, String> {
    if !available() {
        return Ok(Some(false));
    }
    #[cfg(windows)]
    {
        let name = portal_core::consts::APP_NAME;
        portal_sys::startup::starts(name, &format!("{name}.exe")).map(Some).map_err(|e| e.to_string())
    }
    #[cfg(not(windows))]
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::{available, starts};

    #[test]
    fn a_build_that_cant_have_it_says_that_its_off_and_asks_nobody() {
        if !available() {
            assert_eq!(starts(), Ok(Some(false)));
        }
    }

    /// `build.rs` and this test see the same environment: on GitHub's computers (where this runs
    /// in CI) the build has the switch; anywhere else, this Mac included, it never does.
    #[test]
    fn only_a_build_made_on_githubs_computers_has_it() {
        let on_github = std::env::var("GITHUB_ACTIONS").is_ok_and(|v| v == "true");
        assert_eq!(available(), on_github);
    }
}
