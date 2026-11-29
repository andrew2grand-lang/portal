# Plan: Mission 07, Ithmo ready

Spec: `MISSION-07-ithmo-ready.md` (repo root). Boards: `docs/design/restyle/` (01–08 from the restyle, 09–11 round 2).
Started 2026-11-29 17:02 GMT. Executed natively (one session, no per-task subagents; §9's three reviewers are subagents).

## Global constraints (from the spec)
- Light only, no yellow, no LED dots; the blue/orange glow only as a main key's backlight. Every new screen follows the restyle.
- Keep the thinking orb; receiving edge light clockwise; no banners for expected behaviour (§4.6).
- Spend nothing; betas only; no API key anywhere; never print or commit the updater key.
- No migration from SeamDrop or Portal: new identifier `com.ithmo.desktop`, new data folder.
- Keep ALPN `portal/1` and the other protocol ids; one `PROTOCOL_VERSION` bump (4 → 5) for Pause.
- No build links to a website or email (`confirmed: false`).
- Every existing test passes; a test changes only when this brief changes its behaviour (said per test).
- Results labelled: CI on real macOS/Windows · loopback between processes · this Mac only · untested on real hardware.

## Review focus (failure modes no single step's tests cover)
1. Pause racing the other side's pause, a drop, or the re-hash after a resume: both sides must end in the same state.
2. A long manual pause must never be taken for a stall (transfer `STALL` 60 s, link liveness) and never resume by itself.
3. "Send with Ithmo" with 200 items on Windows: one Explorer launch per item must become one staged list, not 200 sends.
4. The rename leaving the old name in something the system shows (bundle, NSIS, registry, notifications, mDNS, Info.plist).
5. History pointing at moved files: Send again must check, never send a missing path.

## Steps (spec §11), with what each touches

### 1. Plan, boards (done first)
Boards 09–11 copied into `docs/design/restyle/`; the brief at the repo root.

### 2. Rename, links, brand kit (§1, §2)
- `tauri.conf.json` (+ macOS, Windows): productName/mainBinaryName/title **Ithmo**, identifier `com.ithmo.desktop`. `build.rs` (portal-core) sets `ITHMO_APP_NAME` (one source).
- `consts.rs`: `_ithmo._tcp.local.`, `ithmo-` host prefix, `.ithmo-incoming`, `BUNDLE_ID`; Info.plist `NSBonjourServices`, Local Network text.
- Remove the Portal migration: `migrate.rs`, `LEGACY_*`, `src-tauri/src/legacy.rs`, `tests/migrate.rs` (the brief removes the behaviour). No SeamDrop migration.
- Every UI string, Help, notifications, errors, README; CHANGELOG heading for 0.6.0-beta.1.
- `links.ts`: `https://ithmo.com`, `feedback@ithmo.com`, `confirmed: false`; capabilities allowlist.
- A test (`scripts/no-old-name.test.ts`, vitest) fails on `SeamDrop`/`seamdrop` in shipped source/config/UI, with a short allowlist.
- Internal names kept: crates `portal-core`/`portal-sys`/`portal-scan`/`portal-app`, the repo, `portal_*` IPC command names, `?mock=` — renaming them is not free (the contract test, every invoke, CI cache keys) and nobody sees them.
- Icons: `brand/05-app-icon/app-icon-dark.svg` → `npx tauri icon` (local CLI) for `.icns`, `.ico`, PNGs. Tray: macOS `04-tray` black as a template image; Windows white/black from `SystemUsesLightTheme`, watched live (`RegNotifyChangeKeyValue` in `portal-sys`).

### 3. Round 2 of the look (§3), then merge `restyle` → `main`, CI milestone 1
- Device panel (boards 09, 10): one translucent rounded panel; overlapping tiles (max 4, then "+N") with the drop shadow; one target: name + "Windows · Connected"; several: "3 computers" + names + dot (green only if all connected); a **Change ▾** keycap (no key with one paired device).
- Chooser: a full-width card under the header, the window dimmed; "Send to" + Select all; rows with tile, name, "macOS · Wi-Fi" + dot, keycap tick box; selected rows on a faint card; unreachable rows greyed and not tickable; Pair another computer + Done; Esc / outside click / Done close it.
- Settings tabs (board 11): General · Devices · Received files · Clipboard in the raised tray; Devices as one card per computer with a ⋯ key (Rename, Disconnect, Remove); Advanced gets Save technical log; the website line and the tray Appearance switch go (§3.3).
- Full suites, merge, push `main`, check CI.

### 4. The tool set (§4.1–4.3, §4.4 items 1–2, §4.5, §4.6), CI milestone 2
- Cuts: device pictures (core `picture.rs`, `Msg::Picture` → an old peer's message lands in `Msg::Unknown`, stored field ignored), mini mode (`MiniWindow`, `useMini`, tests; new minimum window size in all three configs + overlap sizes), the private-copy notice, the Shelf's name field and Share buttons (names dropped from display, format still read).
- Quieter: no Change key with one device; the queue as one line ("Next for Desk PC: 2 files" ✕ on Send, "Up next" on the transfer); new pairings **Always accept** and **Shelf shared**; received-file options only in Settings (first-arrival note gone; the offer says only "saves to <folder>").
- Shelf: one box, lock, Add; rows text / "<device> · time" / Copy; ✕ on hover or focus and right-click → Remove, both ask first with Undo.
- **Pause** (test-first, loopback): new `Msg::Pause { tid, on }` (node-level, never the transfer stream), protocol 5. Pressing Pause stops the run on both sides without a cancel (the sender discards what's queued; the receiver's checkpoint stays), marks the transfer paused-by-here/there; neither side resumes it by itself (link back, ResumeAsk answered with `Pause on`); Resume on either side sends `Pause off` and both go through today's resume (re-hash, verified ranges). Journal records a manual pause, so quitting while paused asks Continue / Cancel. Tests: pause/resume from each side; pause → quit → relaunch asks; pause → drop → back still paused; long pause past the stall and liveness limits; pause during the re-hash; Cancel while paused from either side.
- **History** (core `history.rs`): local JSON, ≤ 200 entries, newest first, written when a transfer finishes delivered; paths and names only. Snapshot carries entries with `available` (sent: every path still exists) / `present` (received). Commands: send again (checks paths), reveal, clear. UI: Recent (2–3) under the drop area with See all → a History panel; Clear history in Settings → General.
- §4.5: the receiving light's direction test for both modes, checked in the built app.
- §4.6: audit every banner/notice/toast; remove expected-behaviour ones; before/after list in PROGRESS with screenshots; nothing pending shows inside Settings.

### 5. "Send with Ithmo" (§4.4 item 3)
- macOS: an `NSServices` entry (files and folders) handled by a services provider (`objc2`), plus `CFBundleDocumentTypes` (Alternate) so the Dock icon takes drops (`RunEvent::Opened`).
- Windows: per-user verbs `HKCU\Software\Classes\*\shell\Ithmo` and `Directory\shell\Ithmo` (MultiSelectModel Player), written by the NSIS post-install hook, removed with the autostart value by the uninstall hook; `--send <path>` arguments.
- Both: paths arrive (first launch or the single-instance hand-over), are gathered for 400 ms into one list, and staged in the window for the current target (or the chooser). Tests: spaces and Unicode, 200 files, a folder, a mix.

### 6. §9 fresh-eyes review; fix "blocks use", "confuses", "looks broken"
### 7. Should-haves within the 6-hour limit (drop on the menu-bar and Dock icons)
### 8. Final CI, `ithmo-releases`, local install, 0.6.0-beta.1, the summary and the §8 test round
