# Mission 10 plan: smooth, steady and sleek

> **For the executor (this session, native, with one background agent for the core reconnect work):** each task is
> test-first where it has logic, mock-first where it has a look. Check boxes as they land. The brief is
> `docs/design-refs-10/MISSION-10-smooth-steady-and-sleek.md` (git-ignored with its refs, screenshots and logs);
> read it with this plan. The owner's brief says "work autonomously", so this plan is not held for review.

**Goal:** fix what the beta.3 test round found (the Windows freeze and won't-start, the load-in glitch, slow
reconnect, mixed status words, oversized Windows keys), drop the tour for first-time tips, add the clipboard
switch, the "Not shared" pop-up and overlay, speed info, the Shelf's double-press Remove, a better Help, dark mode
B, and Ready to send as a grid; then ask before 0.6.0-beta.4.

**Architecture:** no new subsystem. The native shell (`src-tauri`) gets a lock-free appearance path, a launch guard
and a hung-instance takeover; `portal-sys` gets small process helpers; `portal-core` gets a faster, better-logged
reconnect; the window gets one new bottom pop-up component shared by tips, "Not shared" and the speed popover; the
dark tokens are replaced; Ready to send gets a grid layout beside the old list, chosen by `READY_LAYOUT` in
`src/brand.ts`.

**Tech:** React + CSS modules, Rust (`portal-core`, `portal-sys`, `src-tauri`), Vitest, cargo test, the Playwright
already installed (Chrome channel, no downloads), the repo's own scripts.

**Spec:** `docs/design-refs-10/MISSION-10-smooth-steady-and-sleek.md` (+ Appendix A, the owner's words).

## Global constraints (verbatim where it matters)
- CLAUDE.md "This Mac: what to avoid" and brief §0.1: nothing installed or built from source, no downloads, no
  Playwright upgrade, nothing that starts automatically ("Open at login" off), no builds into ~/Applications, no
  in-app update here, no sudo/xattr/keychain, don't look around the system, **ask before any release build**
  (0.6.0-beta.4), stop at the first reaction from the security software. A new dependency that runs an install script
  or compiles native code: ask first. Say "this Mac", never where it is; the pack and its logs stay out of git (quote times
  and messages only, no addresses, names or file names).
- Keep working: device kinds, the welcome and Change sheet, light/dark following the system, Waiting for your
  computers, the 5-line Mac menu and menu-bar drops, clipboard both ways, direct sends, resume after a drop (nothing
  sent twice), the private-copy blocking. All existing tests pass; a test changes only where the brief changes the
  behaviour (named in DECISIONS).
- Quality bar (§0.3): no layout jumps from the first frame; the same size on Windows 100–175 % as on the Mac; one
  status, one message; nothing dims or blocks unless a sheet is open; light and dark with WCAG AA (`tokens.test.ts`).
- All colours, glows, radii, sizes in `src/styles/tokens.css`; every new string through the strings file; the name
  is "Ithmo"; the old SeamDrop look and tag stay; screenshots stay out of git; commit by naming files.
- Results are labelled: "CI on real macOS/Windows", "loopback between processes", "this Mac only", "untested on
  real hardware". Reconnect timing over real Wi-Fi is confirmed only by the owner's round.
- Decisions go in `docs/DECISIONS.md` with a one-line reason, including the four replaced earlier decisions (§0.5).

## What the investigation found so far (cause first, §0.2.5)
| § | Finding | State |
|---|---|---|
| 1.1 | **Proven, reproduced.** Mission 09 added an inline `<style>` to `index.html` (the dark first-paint rule). Tauri's build puts a nonce on every `<style>` and adds it to the CSP's `style-src` (`tauri-2.12.2/src/manager/mod.rs:140`), and a nonce makes browsers ignore `'unsafe-inline'`. Motion's `popLayout` pins the outgoing screen with a `<style>` it creates at run time (`PopChild.mjs`); blocked, `style.sheet` is null and nothing is pinned, so old and new screens share the card's flex row at half width. beta.2 had no `<style>` element, so no nonce. Reproduced in Chrome by adding that CSP to the mock page: two `static` views at 256 px each. | fix: no inline style in `index.html`, and screens stacked in CSS so layout never depends on injected styles |
| 1.0 | **Provable deadlock:** `shell.rs:33` `apply_appearance` holds the `APPEARANCE` mutex across `set_theme` and, for System, the blocking getter `w.theme()` (waits forever: `tauri-runtime-wry` `getter!`), while the main thread's `ThemeChanged` handler (`lib.rs:185` → `shell.rs:48`) takes the same mutex. **Provable hang at every launch:** the single-instance plugin hands over with `SendMessageW(WM_COPYDATA)` (no timeout) and the unix one only needs a socket to accept, so a new launch never gets past a hung first copy. **Not proven:** which native call hung the PC on System → Light; no log from the freeze exists. | fix all three; breadcrumbs make the next one show |
| 1.2 | Design already says "dial every second for 20 s, then 2, 4, 8, 15 s; a sighting dials at once" (`reach.rs`), yet the PC's log has 2 min 1 s between "found … via mDNS" and "Connected", with no line in between. Candidates to prove or disprove with loopback tests: a sighting is dropped while a dial is in flight (`node/mod.rs:1581`); a dial walks stale addresses (`candidates.truncate(6)`, `PATH_TTL` 90 s); only the last failure of a cycle is logged; no per-attempt log, so the cause can't be read from a log. Both computers failed in both directions for the same ~2.5 min, so part of it may be the network, not the app. | an agent works it test-first, in a worktree |

## Files (what each is responsible for)
- `src-tauri/src/shell.rs` — appearance state machine (`AppearanceState`), applied on the main thread, never holding a lock across a native call; breadcrumb helper.
- `src-tauri/src/instance.rs` (new) — heartbeat file, hung-instance detection and takeover, used before the single-instance plugin.
- `crates/portal-sys/src/process.rs` (new) — `is_running`, `exe_path`, `terminate_tree`, per OS.
- `src-tauri/src/lib.rs` — logging first, breadcrumbs around each native step, the launch guard, the saved appearance as a builder option.
- `src-tauri/windows/hooks.nsh` — installer ends Ithmo's own processes (tree + WebView2 children by data folder).
- `index.html`, `src/window/stage/Stage.tsx` + `.module.css`, `scripts/frames.mjs` (new), `src/window/indexHtml.test.ts` (new) — §1.1.
- `crates/portal-core/src/node/{mod,reach,trust,netwatch,resume}.rs`, `net/iface.rs`, `pairing.rs`, `proto.rs` — §1.2, 1.3 (core side), 1.5, 1.6.
- `src/engine/*`, `src/window/**`, `src/components/**` — UI sections; `src/brand.ts` — `READY_LAYOUT`; `src/styles/tokens.css` — dark B; `docs/*`.

## Review focus (failure modes the tests must pin)
1. A saved appearance of Light/Dark/System at launch, on a system that is dark: the window shows, never hangs (shell state-machine test with a fake host that behaves like tao: a posted message plus a blocking getter).
2. A hung first copy of Ithmo still alive: the new launch ends it and starts (`instance` decision tests; Windows CI spawns a real child process to end).
3. Switching tabs and starting a transfer during a screen change, every theme and skin: the card never changes size after its first frame (`frames.mjs`, run with and without the CSP nonce).
4. A paired computer seen while a dial is already in flight, and a pause that outlasts the backoff: it connects within seconds (loopback tests).
5. 500 photos in the grid, a RAW or HEIC with no preview, an unreadable file: no blank tile, no stutter (thumbnail tests).

---

## Task 0: Setup — done
- [x] `.gitignore` gets `docs/design-refs-10/`; the pack unzipped there; the brief and Appendix A read; the logs read.
- [x] This plan; PROGRESS.md gets the Mission 10 section with the skills list.

## Task 1: §1.0 the Windows freeze and won't-start (first, test-first)
**Files:** `src-tauri/src/{shell,lib,instance}.rs`, `crates/portal-sys/src/{lib,process}.rs`, `src-tauri/windows/hooks.nsh`, tests beside each.
**Interfaces — produces:** `shell::AppearanceState { fn apply(&self, a: Appearance) -> Option<ThemeJob>; fn system_changed(&self, t: Theme) -> Option<Color> }` (pure, lock held only inside); `instance::decide(Heartbeat, now, exe_matches, pid_alive) -> Handover | TakeOver | StartFresh`; `portal_sys::process::{is_running(pid), exe_path(pid), terminate_tree(pid)}`.
- [ ] Write the failing test: a fake host (a thread acting as the UI thread: queued messages, a blocking getter, `ThemeChanged` calling `system_changed`) drives `apply(System)` after `apply(Light)`; with today's code it deadlocks (the test's watchdog fails it), after the fix it finishes in under a second.
- [ ] Move all window/theme calls onto the main thread in one `run_on_main_thread` job; the state machine never holds its lock across a call; the saved value is applied by the window builder at launch (`.theme(...)`, `.background_color(...)`), so no runtime `set_theme` happens before the window shows.
- [ ] Launch guard: a marker file written before the native steps and removed after the window shows; if it is still there at the next start, ignore the saved appearance, save System, log it (test: guard logic with a temp dir).
- [ ] Breadcrumbs: logging starts first in `setup`; a line before and after the window, theme, tray, single-instance and core-start steps; a watchdog thread logs "the window thread has not answered for N s (last step: …)".
- [ ] `instance`: a heartbeat file (pid, time) touched every second by a thread that only writes when the main thread answered a ping; before the plugin runs, a stale heartbeat whose pid is alive and whose exe is ours is ended (`terminate_tree`) and the stale socket or mutex cleared; a fresh one hands over as today. Decision table tested on this Mac; a real child process ended on macOS and on Windows CI.
- [ ] Installer: `NSIS_HOOK_PREINSTALL` ends `Ithmo.exe` with its tree and any `msedgewebview2.exe` whose command line holds Ithmo's data folder, nothing else.
- [ ] Run: `cargo test -p portal-sys -p portal-app`, `cargo clippy`; push for Windows CI (**CI milestone 1** covers 1.0–1.3). Report honestly what CI could not reproduce.
- [ ] Commit (named files); DECISIONS row; "Needs the owner": the hand-install steps and the evidence to collect first (the log folder, Event Viewer).

## Task 2: §1.1 the load-in glitch
**Files:** `index.html`, `src/styles/base.css`, `src/window/stage/{Stage.tsx,Stage.module.css}`, `scripts/frames.mjs`, `src/window/indexHtml.test.ts`, `.github/workflows/ui.yml`.
- [ ] Failing tests first: `indexHtml.test.ts` asserts `index.html` has no `<style>` element and no inline `<script>` (the CSP rule, with the cause in a comment); `frames.mjs` steps every screen change (Send ↔ Clipboard ↔ Shelf, Send → transfer → done, sheets) sampling every animation frame and fails if the card's box changes after the first frame or two views share the row; it runs twice, plain and with the nonce'd CSP added.
- [ ] Move the dark first-paint rule into `base.css`; make each screen a stacked layer (`position: absolute; inset: 0`) with `AnimatePresence mode="sync"`, so nothing depends on `popLayout`'s injected style; check the first paint at launch the same way.
- [ ] Run `frames.mjs` light and dark, Mac and Windows skins; add it to `ui.yml`.

## Task 3: §1.2, 1.5, 1.6 core (background agent, worktree)
**Files:** `crates/portal-core/**`. **Tests:** loopback between processes.
- [ ] Per-attempt technical log lines (which addresses, why each failed, capped), so the next log shows the cause.
- [ ] A sighting during an in-flight dial dials any new address at once; after the network returns try known computers at about 1, 2, 4, 8 and 15 s; a paused transfer retries every ≤ 5 s while the computer has a network; backoff cap 15–20 s for the first minutes, then 60 s; the both-sides-dial guard stays. "Try now" command for a paused transfer.
- [ ] Keep pings flowing during resume checks and give a fresh link a short grace; no "0.0 MB/s" right after a resume.
- [ ] §1.5: an expiry always reads "The code expired", whichever side's timer fires second (the stop says why, readable by older versions). §1.6: virtual adapters (172.x WSL/Hyper-V) ignored as a network change and never named "Ethernet"; one decision per copy when a copy is read twice.
- [ ] Failing test first for each; a three-process test for no reconnect storm.

## Task 4: §1.3 one status, §1.4 Windows sizing
- [ ] A single `reachWord(peer)` the tile, Clipboard line, menu, Waiting card and Details all use; "Connecting…" only during a real attempt after a sighting; else "Asleep or off". Reach-state unit tests plus mock scenarios.
- [ ] Windows keys: find the cause (a size class that scales twice, or fixed px keys) with the Windows skin at 100/125/150/175 %, fix it in tokens, screenshots beside the Mac.

## Task 5: §2 no tour, first-time tips; §3 clipboard switch and "Not shared"; §4 speed info; §5 Shelf
- [ ] Remove the tour (spotlight, tip cards, menu-bar pulse, "1 of 4", "Show the tour again") with its tests, mock scenarios and strings; welcome → Get started → pairing → app.
- [ ] One `BottomNote` component (icon, title, one line, ×; never blocks; ~8 s; one at a time, newest wins); tips once per screen per computer, "Show tips again" in Help.
- [ ] Clipboard switch at the right of Send/Clipboard/Shelf on every tab (master on/off, "with Desk PC" line opens the per-computer popover; same state as Clipboard's own switches; shrinks on small windows).
- [ ] "Not shared": in-app note with the window open; a small Ithmo overlay window (never focused, click-through, no taskbar/Dock, corner of the active screen, ~3 s) with the window closed; once per copy, once per app per 10 min, never for the background-marking apps; three mocked styles, one built.
- [ ] Speed ⓘ popover with "Report it"; Shelf: first press "Remove" (red), second removes, 3 s/Esc/elsewhere resets, nothing moves, Undo row gone.

## Task 6: §7 dark B, §10 Ready to send grid, §6 Help, §8 test builds
- [ ] Dark B tokens from `refs/04`; header comment updated; `tokens.test.ts` for every pair; recheck every surface and the new pieces.
- [ ] `READY_LAYOUT = 'grid' | 'list'` in `src/brand.ts`; tag `ready-list-0.6` before the change; the grid per ref `05` (header, tiles, thumbnails made off the main thread with type-icon fallback, × on hover/focus, scrolling inside the card, Clear and Send, arrow keys and Delete); the Waiting card under a one-row grid; list kept with its tests and scenarios; `THEMES.md` says how to switch back.
- [ ] Help in seven topics with small icons; "Show tips again" and the report link there. Test builds on by default in betas with the switch hidden; Check for updates at the top of its section; RELEASING.md notes the stable-release plan.
- [ ] **CI milestone 2.**

## Task 7: §10b dig, §9 tray (time-boxed), review, release hand-off
- [ ] Dig (must): every native call for thread and blocking waits, every saved setting for missing/old/unreadable, every wait on the other computer for a timeout; run the mock and loopback hard; code-review and systematic-debugging on what the mission touched; "Found while digging" in PROGRESS.
- [ ] §9 Windows tray menu: check what it shows, match the Mac where Windows allows (skipped, listed, if past ~5 hours).
- [ ] Fresh-eyes review (must): three subagents with only new screenshots and frame recordings; fix "blocks use", "confuses", "looks broken".
- [ ] Final CI; MANUAL-TESTS.md round at the top; final message in the brief's order; **ask the owner before the 0.6.0-beta.4 release build.**
