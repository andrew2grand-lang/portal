/* What the end-to-end test (smoke.mjs) knows about before it starts. Both lists are held to: an
   entry that isn't needed any more fails the run.

   `on`: only on these systems (`process.platform`); everywhere when it's left out. */

const LINUX = ['linux']

/** Faults that are known and not mended yet. The check has to fail, for the reason in `says`; once
    it passes, the run fails until the line is gone from here. */
export const expected = []

/** Keys that are on screen in the walk and aren't pressed, each with the reason. `rare`: not on
    screen in every run. The names are as in the report ("place · name (role)", numbers as N). */
export const exceptions = [
  // The system's own dialog can't be closed from outside on Linux, and it would stay on top of everything
  ...[
    'Menu “Add more” · Add files (menuitem)',
    'Menu “Add more” · Add folder (menuitem)',
    'Menu “Add to this send” · Add files (menuitem)',
    'Menu “Add to this send” · Add folder (menuitem)',
    ...['Send to <computer>', 'Send to N computers', 'No computer to send to'].flatMap((place) => [`${place} · Add files`, `${place} · Add folder`]),
    ...['Sending to <computer>', 'Paused', 'Paused here and on <computer>', 'Several transfers'].flatMap((place) => [`${place} · Files`, `${place} · Folder`]),
    'Send to <computer> · Drop or click to choose',
    'Send to N computers · Drop or click to choose',
    'Settings, Received files · Change…',
    'Received · Change…',
  ].map((key) => ({ key, on: LINUX, why: 'it opens the system’s own dialog, which nothing can close there (pressed on Windows and macOS)' })),
  { key: 'Note “It wasn’t sent again” · Add files', on: LINUX, why: 'it opens the system’s own dialog, which nothing can close there (pressed on Windows and macOS)' },
  ...['That couldn’t be shown', 'That file didn’t open'].map((title) => ({ key: `Note “${title}” · Open the folder`, on: LINUX, why: 'GitHub’s Linux has no file manager to open the folder with' })),
  { key: 'Settings, Received files · Open', on: LINUX, why: 'GitHub’s Linux has no file manager to open the folder with (pressed on Windows and macOS)' },
  // The walk doesn't come by these at all, or only for a moment
  ...['Settings, General', 'Update <this computer>'].flatMap((place) =>
    ['Restart Ithmo to update', 'Update and restart Ithmo'].map((name) => ({ key: `${place} · ${name}`, rare: true, why: 'only a newer release brings it up, and it would put that in the place of the Ithmo that’s walked through' })),
  ),
  ...['iCloud', 'OneDrive'].map((cloud) => ({ key: `Downloading from ${cloud} · Send the rest`, rare: true, why: 'only a cloud that hasn’t answered for ten minutes brings it up' })),
  // Mission 12 §36: GitHub's computers have no cloud of their own; the core's tests play one (tests/cloud.rs, cloud_windows.rs)
  ...['Try again', 'Send the rest', 'Cancel', 'Show all N'].flatMap((name) =>
    ['file', 'files'].map((what) => ({ key: `N ${what} didn’t come from ${process.platform === 'win32' ? 'OneDrive' : 'iCloud'} · ${name}`, rare: true, why: 'only a file that’s in the cloud and doesn’t come brings it up' })),
  ),
  ...['Try again', 'OK'].map((name) => ({ key: `Window · ${name}`, rare: true, why: 'only an update that couldn’t be installed brings it up' })),
]
