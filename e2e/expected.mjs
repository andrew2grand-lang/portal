/* What the end-to-end test (smoke.mjs) knows about before it starts. Both lists are held to: an
   entry that isn't needed any more fails the run.

   `on`: only on these systems (`process.platform`); everywhere when it's left out. */

const WINDOWS = ['win32']
const LINUX = ['linux']

/** Faults that are known and not mended yet. The check has to fail, for the reason in `says`; once
    it passes, the run fails until the line is gone from here. */
export const expected = [
  {
    check: 'All of the window is on the screen, above the taskbar or the Dock',
    section: 'new: found by this walk',
    says: /pixels at its bottom can’t be seen: it’s 552 × 780/,
    why: 'the window is 780 high whatever the screen is. On GitHub’s (1024 × 768) its foot, with Details and History, is under the taskbar; by the same sum also on a laptop with 1366 × 768, or with 1920 × 1080 at 150 %. (A Mac makes it fit by itself.)',
    on: WINDOWS,
  },
  {
    check: 'What was offered is gone, and Send again is pressed: it says that it still isn’t there',
    section: '§2.7',
    says: /the window says: .*“That didn’t work\. Try again\.”/,
    why: 'the core says which file still isn’t there, and the window keeps that to itself (the words are only in Details)',
  },
  ...['one file', 'several files', 'a folder'].map((what) => ({
    check: `Received, ${what}: Copy`,
    section: '§4.2',
    says: /isn’t in History any more/,
    why: 'the screen asks for the transfer’s own number, and the core looks for that of its line in History',
  })),
  ...['after files were offered while it was closed', 'after files arrived while it was closed'].flatMap((how) =>
    ['Minimise', 'Maximise', 'Close'].map((key) => ({
      check: `${key}, ${how}`,
      section: '§12.4',
      says: /pressing “Title bar · (Minimise|Maximise|Close)”/,
      why: 'what arrives brings the window forward behind the back of the window library, which goes on believing that it’s hidden: the next × does nothing, and the other two make it vanish',
      on: WINDOWS,
    })),
  ),
  ...[
    ['while it was minimised', ['win32', 'darwin']],
    ['while another program was in front', WINDOWS],
  ].map(([how, on]) => ({
    check: `In front of the others, and the keyboard stays where it was, after files were offered ${how}`,
    section: '§12.4',
    says: /it’s there, behind “/,
    why: 'Windows lets no program put its window above the one somebody works in just like that (SetWindowPos with HWND_TOP): it’s there, behind it, and only its key on the taskbar blinks. On a Mac it comes out of the Dock behind it (it’s told to come in front while it’s still on its way)',
    on,
  })),
]

/** Keys that are on screen in the walk and aren't pressed, each with the reason. `rare`: not on
    screen in every run. The names are as in the report ("place · name (role)", numbers as N). */
export const exceptions = [
  // The system's own dialog can't be closed from outside on Linux, and it would stay on top of everything
  ...[
    'Menu “Add more” · Add files (menuitem)',
    'Menu “Add more” · Add folder (menuitem)',
    ...['Send to <computer>', 'Send to N computers', 'No computer to send to', 'Send something else'].flatMap((place) => [`${place} · Add files`, `${place} · Add folder`]),
    'Send to <computer> · Drop or click to choose',
    'Send to N computers · Drop or click to choose',
    'Settings, Received files · Change…',
  ].map((key) => ({ key, on: LINUX, why: 'it opens the system’s own dialog, which nothing can close there (pressed on Windows and macOS)' })),
  { key: 'Settings, Received files · Open', on: LINUX, why: 'GitHub’s Linux has no file manager to open the folder with (pressed on Windows and macOS)' },
  // The walk doesn't come by these at all, or only for a moment
  { key: '<computer> is back · Cancel', rare: true, why: 'it’s there only while what arrived before is read once more, too short to press it on purpose (the same key is pressed on every other screen of a transfer)' },
  ...['Settings, General', 'Update <this computer>'].flatMap((place) =>
    ['Restart Ithmo to update', 'Update and restart Ithmo'].map((name) => ({ key: `${place} · ${name}`, rare: true, why: 'only a newer release brings it up, and it would put that in the place of the Ithmo that’s walked through' })),
  ),
  ...['Try again', 'OK'].map((name) => ({ key: `Window · ${name}`, rare: true, why: 'only an update that couldn’t be installed brings it up' })),
]
