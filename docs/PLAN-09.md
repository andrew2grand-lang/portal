# Mission 09 plan: first run, dark mode and the polish

> For the executor (this session, native): each task is test-first where it has logic, mock-first where it has a
> look. Check boxes as they land. The brief is `docs/design-refs-09/MISSION-09-first-run-dark-mode-and-polish.md`
> (git-ignored with its refs); read it with this plan.

**Goal:** a first run (welcome, Change sheet, 4-step tour), dark mode as approved on 7 Dec, device kinds, the
"Waiting for your computers" card, a 5-line menu, the two-arc Wi-Fi symbol, Shelf × with Undo only, and the
version message from app versions. Then ask before beta.3.

**Architecture:** one more token set in `src/styles/tokens.css` (`:root[data-theme='dark']`, rebuilt from §8.2),
chosen by Settings → Appearance (already stored by the core, default System) and followed live through
`prefers-color-scheme`. Three shared components (`IthmoTile`, `WifiIcon`, `Spotlight`). Device kind is a stored
setting plus detection in `portal-sys`, shared as optional wire fields. The first-run state is a stored setting.

**Tech:** React + CSS modules (window), Rust (`portal-core`, `portal-sys`, `src-tauri`), Vitest, cargo test,
Playwright scripts already in the repo (shots, overlap) with the browsers already downloaded.

## Global constraints (from the brief, verbatim where it matters)
- CLAUDE.md "This Mac: what to avoid" and brief §0.1: no installing other people's tools, no downloads, no
  Playwright upgrade, nothing that starts automatically, nothing copied into ~/Applications, no in-app update here,
  no probing this Mac (`ioreg`, `pmset`, `system_profiler`), ask before any release build, stop at the first
  reaction from the security software. Never mention the school in the repo.
- "Keep the app simple and uncluttered." Short titles, at most one helper line, no banners; "computer",
  "clipboard", never "copies" or "device" in the UI (Windows wording may say "PC").
- All colours in `tokens.css`; components use semantic tokens only.
- Every existing test keeps passing; a test changes only where this brief changes the behaviour (named in
  DECISIONS). Transfer engine, pairing crypto and the clipboard privacy gate untouched beyond §2.3 and §9.2.
- Screenshots in `docs/screens/m09/`: 552 × 780 and the minimum (420 × 560), Mac and Windows, light and dark.
- Results labelled: "CI on real macOS/Windows", "loopback between processes", "this Mac only", "untested on
  real hardware".

## Review focus (what a person meets that no task's test would otherwise catch)
1. A computer switches appearance while Ithmo is open: every surface follows at once (System), nothing stays
   light. Test: the theme hook follows a `matchMedia` change (Task 1).
2. The window at its minimum size during the welcome, the tour and the Waiting card: nothing cut, the tip card
   never off-screen. Test: overlap states for each (Tasks 5–7).
3. An older peer (no `kind`, no `app` in its announcement): keeps today's icon and is treated as older. Tests:
   decoding an old announcement and hello (Task 3), `behind()` with no version (Task 4).
4. Quitting in the middle of the tour, or two computers on first launch at once: the welcome comes back, both
   tours finish when they pair. Test: the tour reducer (Task 6).
5. Reduced motion: no pulsing rings, no spotlight animation, no tray icon animation. Test: the components read
   the reduced-motion flag (Tasks 2, 6) and the tray pulse is skipped (Task 9).

---

### Task 0: Start (done with this file)
- [x] Pack unzipped into `docs/design-refs-09/`, folder in `.gitignore`.
- [x] PROGRESS.md: Mission 09 section with the skills.

### Task 1: Dark tokens and Settings → Appearance (§8.2, §8.3, §2.4)
- Rebuild `:root[data-theme='dark']` from §8.2 for every colour token the light block defines (ground, shells,
  text, lines, keycaps, the white main key, wells, tiles, popovers, switches, status, link, drop tile, log).
- `useThemeEffect(appearance)` in `src/engine/theme.ts`: System follows `prefers-color-scheme` live; Light/Dark
  fixed. CoreProvider passes the stored `me.appearance` (today it forces light).
- Settings → Appearance shown again: System / Light / Dark (`Choice`), default System.
- Mock: `&theme=dark|light|system`; dev panel keeps working.
- Contrast: a test computes WCAG ratios for text tokens on `#1A1D25` and on the dark ground (≥ 4.5, and ≥ 3 for
  large text/icons), parsing `tokens.css`.
- Native window background follows the theme before the webview paints (`shell.rs`, and the window's
  `backgroundColor` in the three tauri configs stays the light ground; dark set from `apply_appearance`).
- **CI milestone 1** after Task 2.

### Task 2: Shared pieces (§1)
- `src/components/IthmoTile/`: graphite tile, base, glow, white mark (`brand/` SVG), `rings` 3 | 1 | 0, sizes
  `lg` (96, rings 150/215/280) / `md` (72) / `sm` (40–52), pulsing while `searching`, still with reduced motion,
  dark edge. Ring colours as tokens (`--ring-1..3`). Replace every bare-mark use.
- `src/components/WifiIcon.tsx`: two arcs and a dot (24 × 24, round caps), tuned to Phosphor light weight.
- `src/components/Spotlight/`: scrim with a rounded cut-out (gradient edge, glow) around a target rect, a 300 px
  tip card (pill "n of 4", title, one or two lines, dots, Skip tour, optional key), placed above or below to fit,
  repositions on resize, Esc = Skip, Return = key, focus to the card, `role="dialog"` + `aria-describedby`, the
  target stays clickable (the cut-out passes pointer events through).
- Tests: placement maths (fits above/below/clamped) on fake rects; the tile's ring count by prop.

### Task 3: Device kinds on the wire and in settings (§2.3), test-first
- `portal-core`: `DeviceKind { Laptop, Desktop }` on the wire, with room for `Phone`, `Tablet`
  (`#[serde(other)] Unknown` so a future kind reads as unknown); setting `device_kind: KindChoice { Auto, Laptop,
  Desktop }`. Optional `kind` in `Announce` (+ TXT `kind`) and `Hello` (serde default, skipped when none). No
  protocol bump. `PeerView.kind: Option<DeviceKind>`; `me.kind` + `me.kind_reason`.
- `portal-sys::host::form_factor()`: macOS IOKit power sources (internal battery → laptop), Windows SMBIOS chassis
  type via `GetSystemFirmwareTable('RSMB')` then `GetSystemPowerStatus` battery flag as the fallback. Pure
  decision functions tested on fake inputs only; the real calls are never made by a test (§0.1).
- `docs/research/device-kind.md`: the APIs and their limits.
- Window: `DeviceIcon` uses the peer's kind first, then today's name guess. Pairing list "Mac laptop · nearby".

### Task 4: The version message from app versions (§9.2), test-first
- `behind()`: semver of both apps first; a peer with no version is older; equal versions → `Neither` (neutral
  "<device> isn't compatible with this version", details logged); protocol numbers only when neither side has a
  version.
- Words: older side "Update this computer to use Ithmo with <device>" + Check for updates; newer side "<device>
  needs an update to work with this one." Core, window (`deviceWords.ts`, Connection, Idle) and tray agree.
- Loopback tests both directions, equal versions, no version. Existing version tests change wording only (named
  in DECISIONS).

### Task 5: Welcome and the Change sheet (§2.1, §2.2, §2.4)
- Stored `first_run: FirstRun { Welcome, Done }` (old settings files read as `Done`: existing installs don't get
  the welcome by themselves; Help → "Show the tour again" brings it back).
- `Welcome.tsx` (refs 01, 02): large tile, title, line, "Others will see this Mac/PC as <name> · Laptop", Change,
  Get started, Skip link. Light splashes blue/orange only; dark ground with toned-down splashes.
- `KindSheet.tsx` (ref 03): name field (today's rename validation), Laptop / Desktop choices, the reason line,
  Cancel / Done. Same sheet from Settings → General "Shows as <name> · Laptop · Change".
- Mock scenarios `first-run`, `first-run-change`; shots light and dark, Mac and Windows, both sizes.

### Task 6: The tour (§3)
- A small reducer `src/engine/tour.ts` (steps 1–4, step-aside while the pairing sheet is open, moves on when
  pairing (incl. "Is this your computer?") finishes, when a send starts, Show me, Done; Skip anywhere; starts at
  step 2 when a computer is already paired). Tested.
- Step 1 strip on the pairing sheet (ref 05); steps 2–4 spotlights (refs 06–08, 14). Step 4: card top-right with
  an arrow up (Mac) / bottom-right (Windows, "may be under the ^ arrow"), and the tray icon pulses a few frames
  (skipped with reduced motion). Windows wording depends on whether dropping on the tray icon works (recorded).
- Drop tile label "Drop or click to choose".
- Help: "Show the tour again".

### Task 7: Waiting for your computers, Ready to send rows (§4)
- Card when ≥ 1 paired and none reachable, on empty Send and Ready to send; rings 3/1/0 by the free height
  (container query); words for one / two / three or more; Send greyed, Clear usable; no jump when one wakes.
- "Away" → "Asleep or off" (deviceWords, tray, Settings).
- File rows: type tile left (previews and Office icons kept; other files a glyph + extension tile), size under the
  name, × right; "Drop more here, or Add files Add folder" on one line.

### Task 8: Wi-Fi symbol everywhere the refs show it (§7)
- No Wi-Fi icon exists today: add `WifiIcon` to the pairing sheet's permission note, No computers found's network
  check and Help's "If no computers are found" (DECISIONS). Screenshot each.

### Task 9: The 5-line menu (§6)
- `tray.rs`: pure `menu_lines(name, snapshot)` (tested): Open Ithmo; Review incoming files n (only when some);
  sep; Send clipboard to ▸ (reachable paired computers; one → a single line; hidden when none); Pause clipboard
  sync ▸ / Resume (hidden when sync is off for all); sep; Quit. "No computers nearby" greyed at the top when
  nobody is reachable. Drop on the menu bar icon unchanged, with a test of the drop hand-over if there isn't one.
- Tour step 4 pulse frames.

### Task 10: Shelf × with Undo only (§9.1)
- × removes at once; "Removed · Undo" for about 5 s; private items the same; no question. Update the Help line
  and the memory note on Shelf ×.

### Task 11: Dark mode over every screen (§8.3) and the screenshots
- Every screen and state in both themes; `shots.mjs` and `overlap.mjs` get `--themes=light,dark`; contrast test
  green. **CI milestone 2.**

### Task 12: Fresh-eyes review (§13.7)
- Three subagents with no mission files, only the new screenshots and the Help text: a non-technical person with
  two laptops, a developer moving snippets between Mac and PC, a designer. Fix "blocks use", "confuses",
  "looks broken".

### Task 13: Finish
- **Final CI milestone.** MANUAL-TESTS.md top: §12's round. PROGRESS: status, Needs the owner. **Ask the owner
  before the release build** and which step of the key rotation it's at (§10).
