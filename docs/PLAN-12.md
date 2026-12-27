# Mission 12 plan: the last beta

> **For whoever carries on:** the brief is `docs/design-refs-12/MISSION-12-the-last-beta.md` (git-ignored with its refs and
> logs, in the main folder only); it is the design and the approved plan. This file says who does what, and settles where
> the lanes touch. State and proof: `docs/PROGRESS.md`, top section, and the five files in `docs/progress-12/`.

**Goal:** every item of the brief, each fault with a test that failed first; then stop and ask before 0.6.0-beta.6.

## How the lanes work
- **Five helpers, five worktrees** under `.claude/worktrees/m12-<n>-…`, branches `mission-12-one`, `-connection`, `-files`,
  `-clipboard`, `-window`. Each reads the brief's §0 and §5 and its own items, this file, and `CLAUDE.md`.
- **Never on this Mac** (CLAUDE.md, brief §0.1): Open at login in any form, `GITHUB_ACTIONS`, builds into ~/Applications,
  a release build, the updater, `npm ci` or `npm install`, installing tools or browsers, `cargo install`, changing toolchains,
  `sudo`, `xattr`, keychain, anything that asks about open windows, the lock or idle time, network scans, the owner's own
  copies of Ithmo, `e2e/` (GitHub's computers only), tests marked for GitHub's computers, the two in `tests/bundle.rs` that
  start `xattr`. Nothing is deleted with `rm`. **If the security software reacts, or a file disappears: stop, run nothing more, report.**
- **One heavy job at a time.** Everything that compiles Rust, runs a browser suite or the whole unit tests goes through one
  lock (`lockf`). Each worktree builds into `target/lanes/<worktree>`. Rust here: only the test file somebody is on. The whole
  suites run on GitHub.
- **Every item:** find the cause (file and line) → a test that fails on today's code → the smallest fix → green → the quick
  round (types, lint, `npm test`, `check:bridge`, `cargo fmt --check`) → commit naming files → push once → write item, state
  and proof into the lane's file → merge `origin/main` in → the next item. Nobody waits for a run: it's looked at when the next item is done.
  A red one gets a verdict within ten minutes.
- **Only the main session** writes `docs/PROGRESS.md`, `docs/DECISIONS.md`, `CHANGELOG.md` and the version, starts GitHub's Macs and
  merges to `main` (about hourly, what's green). Lanes put their decisions, and what needs the owner, into their own file.
- **Shared files** (`node/mod.rs`, `node/xfer.rs`, `buildWorld.ts`, `mockCore.ts`, `CoreProvider.tsx`, `bridge.ts`, `Settings.tsx`,
  `Stage.module.css`, `tokens.css`, `noteWords.ts`, `help.ts`): add in place, never move or reformat.
- A new log line needs its sentence in `report/says.txt`; a new key is pressed by the walk or stands in `e2e/expected.mjs` with the
  reason; a new call is known to `bridge.ts`, `contract.test.ts`, `ui-invokes.json`, `answers.json` and `mockCore.ts`; what's
  replaced for good goes on the list in `scripts/old-parts.test.ts`.

## Messages between two computers (done first, `61df03c`)
Optional or ignored by beta.4 and beta.5 (`tests/proto.rs`); nobody says them until lane 3 adds the two words to the hello's `can`.
`Status.one_folder` (15) · `Added`, `TakeOff` with `can: take_off` (17) · `FromCloud` with `can: cloud` (36) · `why` and `cloud` on
`Skip` and `SkipNote` (37). A goodbye's reasons are there already (`ByeWhy`, for 5 and 12). Another shape needed? The main session adds it.

## The items

| Item | Lane | Files | Proof |
|---|---|---|---|
| 32 one Ithmo, black window | 1 | `instance.rs`, `launch.rs`, `webviews.rs`, `quit.rs`, `window.rs`, `Cargo.toml` | `e2e/launch.mjs` on Windows: 50 × quit and open, 20 × three at once, WM_CLOSE then a start, `taskkill` without /F, WebView2 ended by hand; first red on today's code |
| 31 files and folders in one go | 1 | `CoreProvider.tsx` `pickFiles`, a picker of our own for Windows | real Windows in CI: files, folders, both, a folder alone |
| 5 goodbye at the end of the session | 1 | `shell.rs`, `lib.rs`, `quit.rs` | the end of a session sent to the real app, and Quit from the tray: "closed there" on the other side |
| 45 Open at login says it's quiet | 1 | `Settings.tsx`, `login_item.rs`, `lib.rs` | `e2e/walk/settings.mjs`, GitHub's computers only |
| 35 a send is never thrown away | 2 | `node/links.rs`, `node/mod.rs` `adopt_link`, `node/resume.rs`, `node/xfer.rs` | `two_links.rs`: a second program with the same key connects ten times in 1 GB; the outage table stays green |
| 5, 4 at rest after 10 s, Try again now | 2 | `transfer/shown.rs`, `transferState.ts`, `Transfer.tsx`, `tray.rs` | `shown.rs`, `outages.rs`, `states.json`, `walk/away.mjs` |
| 12 four words, only what's known | 2 | `deviceWords.ts`, `net/networks.rs`, `tray.rs`, `help.ts` | `deviceWords.test.ts`, `states.json`, six places, light and dark |
| 21 no flicker of a shut computer | 2 | `node/links.rs`, `node/system.rs`, `node/effort.rs` | `system.rs`: wakes of 3, 24 and 41 s; a waiting send starts within 1 s; the 863 tries |
| 14, 13 any network, another address | 2 | tests; `help.ts`, `Welcome.tsx` words | `addresses.rs`, `outages.rs`: both move, also in the middle of a send |
| 42 a log that holds a day | 2 | `node/attempts.rs`, `src-tauri` log | a made-up day in one log |
| 2, 43 after a Wi-Fi drop; slow starts | 2 | `node/outage.rs`, `node/speedline.rs`, `portal-sys` | one line for each point in the lane's file; the speed lines in a test |
| 37 "Sent" when nothing was sent | 3 | `transfer/send.rs`, `finish.rs`, `node/xfer.rs`, `Done.tsx`, `history.rs` | `nothing_lost.rs`: none of 1, 25 of 27, a cloud that's closed; both sides |
| 36 the cloud first, then send | 3 | a step of its own before the send (`transfer/cloud.rs`), `portal-sys/src/fs.rs`, `Transfer.tsx`, ref 07 | made-up cloud files (27 small, one large, one that never comes, 500), every way round, Cancel, Pause, Quit and a lost connection meanwhile |
| 15 more than 50: one folder | 3 | `store.rs`, `node/put_away.rs`, `recv.rs`, `Settings.tsx`, `Done.tsx` | `put_away.rs`, `news.rs`, `received.mjs` |
| 17 what was added opens; × then Remove | 3 | `node/join.rs`, `TransferItems.tsx` | `join.rs`: one of three, all, the one on its way, a lost connection; beta.5 on either side |
| 7, 16, 8 never asked again; three names; a folder of one's own | 3 | `store.rs`, `where.ts`, `WhereAsk.tsx`, `Settings.tsx`, ref 06 | real beta.4 and beta.5 settings; `walk/where.mjs` |
| 20 a tiny first picture | 3 | `node/xfer.rs`, `Done.tsx` | pictures of 1, 16, 95 and 96 px, alone and first of 600 |
| 24 passwords from browsers | 4 | `clip.rs`, `portal-sys/src/clipboard/`, `browser-markers.mjs` | real Chrome and Edge on GitHub's Mac and Windows first; then the same clipboards made up |
| 3 an old copy goes over again | 4 | `node/before.rs`, `node/clip.rs`, a listener on Windows | `dictation.rs`: 0.4 s after three quiet minutes; Copy on Received |
| 23, 11, 39 every private copy; done is said; no bar after "arrived" | 4 | `clip.rs`, `news.rs`, `popup/mod.rs`, `moment.ts` | `news.rs`, `walk/popup.mjs` |
| 38, 25 always dark, 60 px | 4 | `popup/mod.rs`, `popup/place.rs`, `Popup.tsx` | `popup.mjs`, `walk/popup.mjs` |
| 18, 19, 28, 29 the Clipboard page | 4 | `Clipboard.tsx`, `node/clip.rs`, `Stage.module.css`, ref 05 | preview and walk; the real clipboards on GitHub; `overlap.mjs` looks for sideways scrolling |
| 27, 26 the Shelf's text stays; make it small | 5 | `ShelfBox.tsx`, `ShelfPage.tsx`, `QuitAsk.tsx`, `RestartAsk.tsx`, ref 04 | the real app ended by force while typing; `shelf-note.mjs`, `Shelf.test.tsx` |
| 6 the wide window | 5 | `ReadyGrid.tsx`, `readyLogic.ts`, `Stage.module.css`, `tokens.css`, refs 01–03 | `overlap.mjs`, `ready-grid.mjs`, sheets, five sizes |
| 1 three rings | 5 | `WaitingCard.tsx`, `Connection.tsx`, `tokens.css`, ref 08 | every size, the greys test |
| 10 Received comes from every page | 5 | `views.ts` | six pages, a name being typed |
| 34, 40 the welcome's keys, the tips | 5 | `Welcome.tsx`, `tips.ts`, `Help.tsx` | `tips.test.ts`, `walk/start.mjs` |
| 33, 41, 9, 30 one place for notes; Clear all; red; arrows to Add more | 5 | `freeSpot.ts`, `History.tsx`, `Transfer.tsx`, `readyLogic.ts` | `overlap.mjs`, `walk/history.mjs`, contrast, `ready-grid.mjs` |
| 22, 44 the logs' small things; what worked | main | `docs/PROGRESS.md` | a table: every sentence of §0.4 with its test |

## Where items touch (brief §5), and who settles it

| What | Settled as | Test, by |
|---|---|---|
| 32 and the updater, 45 | the restart waits for the one that ends; only a person's start brings the window; `--hidden` stays quiet, also when it had to wait | `launch.mjs`, lane 1 |
| 32 and 35 | each proved with the other one still broken: lane 1 against today's core, lane 2 with two programs on one key | both |
| 35 and a dead connection | "moves" = bytes confirmed in the last 2 s, not that a send is under way | `two_links.rs`, outage cases 1, 3, 9, 13, lane 2 |
| 36, 5, 35 | getting files from the cloud is a sign of life every 2 s (`FromCloud`, or `Progress` for older ones) and never "moves": a real loss is still seen in the usual time | `outages.rs`, lane 3 |
| 36, 37, 17 | one place in the core makes the list of what didn't go with its reasons (lane 3); Sent, Received, pop-up, History and log read it. The pop-up's sentence is joined by whichever of lanes 3 and 4 comes second | `nothing_lost.rs`, lane 3 |
| 15, 36 and 6 | `readyNotes()` in `readyLogic.ts` gives the lines under "ready to send". Lane 3 fills it, lane 5's layout shows whatever it says; whoever is first makes it | `readyLogic.test.ts` |
| 15, 16, 7 | a new computer's first delivery with more than 50: one folder, and the first question with it. Settings from an older version: never the question | `put_away.rs`, lane 3 |
| 10, 11, 39 | Ithmo in front: its window goes to Received (lane 5), no pop-up; another app in front: the pop-up (lane 4) | `walk/popup.mjs`, `views.test.ts` |
| 23, 24 | one pill that changes | `news.rs`, lane 4 |
| 18, 35 | the clipboard takes the connection in use, in small parts between the data | `two_links.rs`, lane 4 |
| 21 and what waits | the 5 s are only in what the screen reads (`PeerView`), never in what a send, the clipboard or the Shelf ask | `system.rs`, lane 2 |
| 3 and doing nothing | the change number only, twice a second on the Mac; the system says it on Windows | `idle.mjs` on GitHub, main |
| 5, 12 and the menu | `states.json` is read by both; lane 2 owns `tray.rs` and `deviceWords.ts`. Lane 5 changes the waiting card's form, never its words | lane 2 |
| 27 and the update | `RestartAsk` and `QuitAsk` ask only for a private text | `Shelf.test.tsx`, lane 5 |
| 38 and Appearance | the pop-up never hears of it | `popup.mjs`, lane 4 |
| × then red Remove (17, 28, 41) | the Shelf's own mechanism, used again, not three new ones | each lane |
| Everything new and old versions | the cores of both tags, both ways round (`long-outages`, `ITHMO_BEFORE`) | lanes 2 and 3 |

## What's different from the brief
- `windows-core` had no cache in its last green runs: Rust itself had changed. With one it still needs 8 min 41 s only to link 65 test programs.
- beta.5 as the older version needed its own `driven.rs`, and two tests held habits only beta.4 has (it renames "A:B", it waits for its person after a crash).
- `cargo fmt --check` wasn't clean on `main` (a newer rustfmt, 25 places): formatted once before the lanes began.
- **One build folder for all worktrees (brief §0.6) tests the wrong code:** cargo names our crates by their place inside the checkout, so a lane's tests were linked
  with whichever lane's core was built last (proved with two small folders: the second one ran the first one's code). Each worktree has a folder of its own now, with the
  outside libraries cloned into it (35 MB each instead of gigabytes). Every Rust result made here before 18:05 on 27 Dec is repeated.
- In a worktree the preview was refused its own font (`node_modules` is a link there): mended in `vite.config.ts`.
