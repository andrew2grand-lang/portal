/* Where the site points. One place to change when Ithmo gets its own
   domain and a stable (non-beta) release. */

/** The download keys: the releases page, for now (the experiment brief) */
export const RELEASES_URL = 'https://github.com/andrew2grand-lang/ithmo-releases/releases/latest'

/** The footer's GitHub link: the app's public repository */
export const GITHUB_URL = 'https://github.com/andrew2grand-lang/portal'

/** The beta feed the app reads (src-tauri/src/updates.rs BETA_FEED): the
    page reads it live for the version beside the download keys */
export const BETA_FEED = 'https://raw.githubusercontent.com/andrew2grand-lang/ithmo-releases/main/beta.json'

export const SYSTEMS = 'macOS 11+ · Windows 10/11'
