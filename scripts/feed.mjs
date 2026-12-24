// What the update feed says (latest.json, beta.json: publish-release.mjs writes them), and which systems
// Ithmo runs on: one number, in src-tauri/tauri.conf.json (Mission 11 §12.6; scripts/feed.test.ts).

const needed = (config) => {
  const v = config.bundle?.macOS?.minimumSystemVersion
  if (!/^\d+(\.\d+){0,2}$/.test(v ?? '')) throw new Error('src-tauri/tauri.conf.json has no bundle.macOS.minimumSystemVersion')
  return v
}

/** The oldest macOS, as people write it: 14.0 → "14" */
export const oldestMac = (config) => needed(config).replace(/(\.0)+$/, '')

/** For the release page */
export const runsOn = (config) => `Runs on macOS ${oldestMac(config)} or later (Apple silicon and Intel), and on Windows 10 or 11 (64-bit).`

/** `needs` is read by src-tauri/src/updates.rs from 0.6.0-beta.5 on: an older Mac is told, and nothing is
    put in. Copies before that don't know the line and take whatever is newer. */
export function feedFor({ version, notes, date, mac, win }, config) {
  return {
    version,
    notes,
    pub_date: date.toISOString().replace(/\.\d+Z$/, 'Z'),
    needs: { macos: needed(config) },
    // One universal Mac build serves both chips; the -app/-nsis keys are what
    // the updater looks for first (by installer type).
    platforms: {
      'darwin-aarch64': mac,
      'darwin-x86_64': mac,
      'darwin-aarch64-app': mac,
      'darwin-x86_64-app': mac,
      'windows-x86_64': win,
      'windows-x86_64-nsis': win,
    },
  }
}
