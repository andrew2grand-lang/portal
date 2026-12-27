# Lane 1: One Ithmo

Branch `mission-12-one`. Brief and plan: see `docs/PLAN-12.md`.

## Items

| Item | State | Cause (file and line) | Proof (test, run, what it was tried on) |
|---|---|---|---|
| **32** several Ithmos, the black window | done | **Several:** `tauri-plugin-single-instance` 2.5.2, `platform_impl/windows.rs`: mutex there, hidden window not, and it goes on as a second whole app (three starts at once: 11 of 20 times on GitHub's Windows). `instance.rs` `decide` asked only that same window. **Corrected:** on the owner's PC the hidden window hadn't gone by WM_CLOSE. It was still there 1.2 s after End task (8400 waited 0.46 s for its answer) and went with the dying process, whose mutex lived a moment longer. WM_CLOSE to every window does worse: it takes the framework's own (`Tao Thread Event Target`, the tray's, the shortcut's) along, and Ithmo runs on and hears nothing. **Black window, proved:** `webviews.rs` tied the one WebView2 to each copy's own end; ended by hand it gives his picture on GitHub's Windows (one colour, 100 % black) and his error, 0x8007139F. **"Ignored Shelf items", 13 times:** all between 09:30 and 10:06, with several connections open at once; the other side had told only one of them that it shares. With one Ithmo there's one. | CI on real Windows, red first and green after: both below. |
| **5** its goodbye | done | Proved as the brief says: only `shell.rs` `quits` told the core; the end of the session went past it (`lib.rs` `RunEvent::Exit`). tao does call that on Windows for WM_ENDSESSION. On a Mac a logout came as "quit" with its reason and did say goodbye, but could take 4 s. | Green on GitHub's real Windows with a second computer (e2e runs 52141441960 and 52143308142, `closing`): Quit beside the clock and the end of the session (what Windows sends to every window), each during a send: the other side shows "closed there" and not "reconnecting", Ithmo holds Windows up for less than 1.5 s, and after the next start the rest arrives whole. Core, loopback: `tests/shutdown.rs`, a goodbye and a saved send within 0.9 s. **On a Mac:** the same check sends the Mac's own "quit, because somebody logs out"; it runs with the main session's `mac.yml`, not seen yet |
| **31** files and folders in one go | done | Proved in the code: `CoreProvider.tsx` `pickFiles` opens the plugin's dialog (`rfd`), which reads `GetResults`: files only. With a folder alone the dialog never says "picked" at all, it goes into the folder: `OnFileOk` alone couldn't have mended that, so the key itself is heard first (`portal-sys/src/pick.rs`). | Green on GitHub's real Windows with the system's own dialog, marked by its accessibility interface and pressed with the mouse (e2e run 52149210789, `sendList`): two files; a file and two folders; two folders; a folder alone; one file; a folder that's double-clicked opens; what's typed counts. That it opens again where something was added last: next run. What has no place on a disk (a phone's folder): the note's words are tested, the case itself is **untested on real hardware** |
| **45** Open at login says it's quiet | done | `auto-launch` 0.6.0 `windows.rs`: `format!("{} {}", path, args)`, no quotation marks. It does look at Task Manager's word, but the window asked only once, at its start. | Green on GitHub's real Windows (e2e runs 52141441960 and 52143308142, `settings`; build run 52143397469): the entry with quotation marks; exactly that line started as Windows does it: one Ithmo, icon, no window; opened then: one window, the same Ithmo; off in Task Manager is off in Settings; an entry without quotation marks gets them, also after an update from beta.4 in "C:\Program Files". Mac: the second line is there, the rest as before (`mac.yml`). **Never tried on this Mac, in no form** |

### The red run (item 32, before any fix)
e2e run 52138003819 on `22c5b21`, beta.5's code and only the new checks: 13 of 33 failed on GitHub's real Windows.
- **Two whole Ithmos, or one on a random port (the fault itself), 6 checks:** three starts at the same moment, 11 of 20 times (two copies, each with window and icon, "port 47920 is taken"); End task and opened again after 200, 500, 1000 and 1500 ms, 3 of 3 times each; every window asked to close and no force, 3 of 3 (the first one runs on without its icon, the second start is a whole second one).
- **The black window (the fault itself), 3 checks:** WebView2 ended by hand: one colour, 100 % black for as long as anybody looked (15 s); nothing says it was mended; the error 0x8007139F again and again.
- **Not there yet, 2 checks:** the log doesn't say that Quit was pressed; a second quiet start (`--hidden`) brings the window.
- **Only because of the one before, 2 checks:** "The page crashes" found the window still black, and the part after it stopped at that. Each of them starts with a fresh Ithmo now.
- What passed on the old code, too: Quit, or ended by force at once, and opened again after 0 to 2 s (50 times), and `taskkill` without /F (it closes only the window people see).

### The red run (items 5, 31 and 45, before any fix)
e2e run 52146100116: beta.5's code with only the new checks (branch `mission-12-one-red2`), GitHub's real Windows.
- **31:** a file and two folders marked: "1 item" on the list, and not a word. (The checks after it stopped at the list that was still there.)
- **5:** the session ends during a send: the other computer shows "reconnecting", and not that it's closed there. Quit beside the clock did say goodbye, on the old code, too: he had never pressed it, and no log showed one.
- **45:** nothing says that it starts quietly; the entry in Windows' list has no quotation marks.
- (An earlier try, 52143370308, says nothing: dialogs that stayed open held up everything after them.)

### The green runs (item 32), all on GitHub's real Windows with the real app
- e2e run 52141420184: 36 of 37. The one that failed was the check's own (a page that crashes is mended without the line it looked for); the run also showed that the WebView2 that came anew wasn't tied to Ithmo any more. Both mended.
- e2e run 52143311788, all of `e2e/launch.mjs`: **76 of 76.** Quit and ended by force, opened again after 0, 200, 500, 1000 and 2000 ms, 5 times each; three starts at the same moment, 20 times; End task as the brief says it (every window asked, ended by force after 1.7 s) with a start 0.2 to 3 s later, 3 times each; `taskkill` without /F with a start 0.2 to 7 s later; every window asked and no force; **End task in the real Task Manager** with a start 0.3 and 1.2 s later; quiet starts, also one that had to wait; WebView2 ended by hand: the window is there again after 0.6 s (the log) and 1.1 s (a picture of it: 1810 colours, nothing black), and again ends with Ithmo; the page crashed; WebView2 ended while the window is closed: it stays closed. Always one process, one window, one icon, port 47920. Afterwards every setting is as it was.
- build run 52143397469, the installer: 29 of 29, among them three older Ithmos (beta.4) at the same time, which the new one ends in good order, 40 ms each, and then it's the only one.
- What the real Task Manager showed: it closes the window as Alt+F4 does and ends Ithmo 0.9 s later. The start had already opened the window in the one that was being ended, saw it die and took its place: right, but the window flashed. Since then a start waits 2.2 s after a close from outside.
- e2e run 52146773937 on the item's own commit, `85ea2abe`: **78 of 78,** all of `e2e/launch.mjs`; after End task in the real Task Manager the window now opens once.
- Not tried: the owner's own PC ("untested on real hardware"). His step 2 is that.
- "Restart Ithmo to update": it's the same way out (`app.restart()` ends this one before the next gets its turn; the installer starts the new one after this one has ended). Tried with the installer here; the update from the real beta.4 and beta.5 is the last round's.

## Decisions (the main session numbers them in DECISIONS.md)
- **32: who runs has the turn**, a lock that Windows itself hands on when whoever has it ends (`portal_sys::one`), not the plugin's hidden window or its mark: it's the only thing that's true also after End task and a crash. The plugin (2.5.5) stays for older versions and the installer.
- **32: a start is handed over by Ithmo's own way,** a window that isn't on the desktop, so no End task or taskkill finds it. Closed from outside less than 2.2 s ago (End task, but also Alt+F4 and the taskbar: from inside they look the same), a start waits, because End task ends Ithmo 0.9 to 1.8 s after that; then it opens the window and watches up to the 5th second whether it's ended all the same. After Ithmo's own × nobody waits.
- **32: the framework's hidden windows stay when another program asks them to close** (`stay`): without them Ithmo ran on and heard nothing. × and Alt+F4 are as before.
- **32: Ithmos up to beta.5 that still run when this version starts end the way Windows ends them at shutdown,** by force only if that does nothing in 3 s; what they sent goes on. Also a single one: the plugin's 2.5.5 speaks to 2.5.2 in words that one ignores, so nothing would open.
- **5: at the end of the session nobody is asked about a text on the Shelf** (as before on a Mac): Ithmo never holds that up. 0.9 s at most, then the system goes on.
- **31: Windows has a dialog of its own for "Add files",** the system's, called by Ithmo itself: title "Add files and folders", key "Add". "Add folder" and the Mac's dialogs stay the plugin's.
- **45: an old entry gets its quotation marks when the window reads the switch** (at each start), only if it's there and on. What Task Manager says is read again each time Settings opens and when somebody comes back to it.
- **32: an empty window comes back at most three times a minute at once,** then with a pause of 10 s and more, so that something that ends again and again isn't started without end.

## Needs the owner

## For the next one who carries on
