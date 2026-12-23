/* What the end-to-end test (smoke.mjs) knows about before it starts. Both lists are held to: an
   entry that isn't needed any more fails the run.

   `on`: only on these systems (`process.platform`); everywhere when it's left out. */

const LINUX = ['linux']

/** Faults that are known and not mended yet. The check has to fail, for the reason in `says`; once
    it passes, the run fails until the line is gone from here (`sometimes`: it depends on the moment, and
    may pass as well). */
export const expected = [
  {
    check: 'A pop-up stays its time, however long ago the one before it was',
    section: '§7.1',
    says: /were gone again at once: “/,
    why: 'the clock of a pop-up counts from the last time anybody looked, which was while the one before it showed (`ticked` in src-tauri/src/popup/stage.rs isn’t set anew when a message comes). If that’s longer ago than the new one stays, it’s over at its first look, and nobody sees more than a flash. (Only when its page has answered before that look, 33 ms after it came: so not every time.)',
    on: ['win32', 'darwin'],
    sometimes: true,
  },
  {
    check: 'What was offered went on by itself: the note that it can’t go on yet goes, too',
    section: '§7.2',
    says: /the note still says “The transfer can’t go on yet”/,
    why: 'a note with a key stays until somebody deals with it, and nothing takes this one back when the file is there again and the transfer goes on by itself: it still offers Try again when all of it was sent',
  },
  {
    check: 'Pairing is allowed again: nothing says any more that it’s locked',
    section: '§7.2',
    says: /a note still says “Pairing is locked”/,
    why: 'while the line “Pairing is locked” stands over the screen, the note about it isn’t shown (`onScreen` in engine/notes.ts). Once Allow pairing again is pressed that line goes, and the note comes up instead and says that it’s locked',
    // (elsewhere the pop-up over the desktop says it in this walk, because another program is in front)
    on: LINUX,
  },
]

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
  ].map((key) => ({ key, on: LINUX, why: 'it opens the system’s own dialog, which nothing can close there (pressed on Windows and macOS)' })),
  { key: 'Note “It wasn’t sent again” · Add files', on: LINUX, why: 'it opens the system’s own dialog, which nothing can close there (pressed on Windows and macOS)' },
  ...['That couldn’t be shown', 'That file didn’t open'].map((title) => ({ key: `Note “${title}” · Open the folder`, on: LINUX, why: 'GitHub’s Linux has no file manager to open the folder with' })),
  { key: 'Note “Pairing is locked” · Open', on: LINUX, rare: true, why: 'this note isn’t to be there (see the expected failures)' },
  { key: 'Settings, Received files · Open', on: LINUX, why: 'GitHub’s Linux has no file manager to open the folder with (pressed on Windows and macOS)' },
  // The walk doesn't come by these at all, or only for a moment
  ...['Settings, General', 'Update <this computer>'].flatMap((place) =>
    ['Restart Ithmo to update', 'Update and restart Ithmo'].map((name) => ({ key: `${place} · ${name}`, rare: true, why: 'only a newer release brings it up, and it would put that in the place of the Ithmo that’s walked through' })),
  ),
  ...['Try again', 'OK'].map((name) => ({ key: `Window · ${name}`, rare: true, why: 'only an update that couldn’t be installed brings it up' })),
]
