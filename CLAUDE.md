# Ithmo: standing rules

Ithmo was called SeamDrop up to 0.5 (and Portal before that).

These hold in every session, for every change.

## This Mac: what to avoid
This Mac is managed and its security software flags what looks risky. Everything we've done for months has been fine, but it has flagged three things: an attempt to "install source code", a "persistence" alert (something set to start automatically), and on 21 Dec 2026 a "persistence_deceptions" threat warning right after Ithmo's "Open at login" was turned on by hand (see 2). A repeat puts the owner at risk, so avoid exactly these:

1. Installing or building other people's tools from source. No cargo install, brew installs, cloning and building another project, or downloading programs or install scripts (curl … | sh). Normal project work is fine: npm ci, our own npm/cargo builds, tauri dev, the tests, the browser mock (and tauri build, when the owner asks for it: see 3). A new npm or Cargo dependency is fine if it's ordinary; if it runs an install script or compiles native code while installing, ask the owner first.

2. Anything that starts automatically. No launch agents, login items, background helpers or cron jobs, and no edits to ~/.zshrc or other shell startup files. **Ithmo's "Open at login" does not exist in any build made on this Mac**, `tauri dev` and a local release build included: its switch in Settings is greyed out ("Not available in this build"), and the app never registers the autostart plugin, so nothing, not the window and not the core, can register a login item. Only builds made on GitHub's computers have a working switch (`src-tauri/build.rs` counts a build as theirs only when `GITHUB_ACTIONS` is `true` while it compiles; never set that variable here to get around this). In those builds it starts off, and only its switch in Settings turns it on, never the app by itself. `src/core/openAtLogin.test.ts`, `src/window/stage/OpenAtLoginRow.test.tsx` and `src-tauri/src/login_item.rs` check all of this. The end-to-end test's "Open at login" step runs only on GitHub's computers, never on this Mac.

   *What happened (21 Dec 2026, the owner's account):* the switch was turned on by hand in Ithmo's Settings in a build made on this Mac; at about 12:20 the security software showed a "persistence_deceptions" threat warning; at the same time (12:23 by the file system) `npm-cli.js` in this Mac's global npm install, and the program file inside `target/release/bundle/macos/Ithmo.app` (`Contents/MacOS/` was left empty), were gone. A listing on 22 Dec showed that the same minute also took `node_modules/vite/bin/vite.js`, `node_modules/typescript/bin/tsc` and `node_modules/@tauri-apps/cli/tauri.js` (the scripts that start those tools) and one file in `target/release/bundle/dmg/` (not seen which; the build writes `bundle_dmg.sh` there). The folders listed for that minute (`node_modules`, the Node install, `~/.cargo/bin`, `src-tauri/src`, `target/release/bundle`) showed no other change, and `git status` was clean; nothing wider was searched. The owner removed Ithmo from Login Items. The security software's own record has not been seen here, so what removed the files is the owner's reading of the timing, not something checked.

   *Put back (22 Dec 2026, at the owner's request):* the four scripts, from copies already on this Mac and with nothing downloaded: `npm-cli.js` from the Node 24.21.0 download nvm kept in `~/.nvm/.cache/bin/` (every other file of that npm matched it), the other three from npm's own cache (each package's checksum matched `package-lock.json`). No `npm ci`, no reinstall of npm or Node, and the owner is the only one who decides on that. The owner then approved one release build here, run as `node node_modules/@tauri-apps/cli/tauri.js build …` (not `npx`, which auto mode blocks), and the app was opened from the build folder; no alert and no removed file followed. For the Recent fix on 21 Dec the owner had asked that node, vitest, tsc and Chrome not be run here and that GitHub's CI be the checker; on 22 Dec he allowed them here again (`npm ci`, the tests, `npm run dev`, `cargo test` and the browser preview). Ask before a release build or any other risky local step, and stop at once if the security software reacts again.

3. Copying builds into ~/Applications. The security software deleted the program file from every copy of a new build put there; that was the only thing that kept getting deleted, and very likely what it flagged as "installing source code". Never copy a build into ~/Applications on this Mac: the owner runs Ithmo from the build folder, `target/release/bundle/macos/Ithmo.app`. Ask the owner before any release build.

4. The in-app updater. It replaces the app on disk, which could look like the same kind of install, so don't use it on this Mac: the updater is tested on the MacBook Air and the PC only. This Mac stays on builds run from the build folder.

Also leave security settings alone (no sudo, quarantine/xattr or keychain changes).

If the security software ever reacts to something (deletes a file, shows an alert), stop immediately and tell the owner. Never repeat it, not even once to test or measure it.

If a task seems to need any of these, stop and ask in one short message instead of finding a workaround.

## The design

- **The old SeamDrop look is saved** at the git tag `look-seamdrop-0.5` and in
  `src/styles/legacy/`. Never delete, move, re-tag or change either.
  `docs/design/THEMES.md` says how to switch back.
- **The approved new design is in `docs/design/restyle/`** (boards 01–11, as HTML
  with exact values and as PNG, and the brief `RESTYLE.md`; 09–11 are round 2 from
  Mission 07): Portal's white theme and keycaps. Its boards are light; dark came with
  Mission 09 and got its present values in Mission 11 (`tokens.css` has both, and a test
  holds that dark greys have no colour of their own). Check every design change against
  it, in light and dark. It replaced the cream pass in `docs/design/ithmo-calm/`, kept as
  a record on the `design-pass` branch.
- **All colours, glows, radii and sizes live in the one tokens file**,
  `src/styles/tokens.css`. Components read its semantic tokens and never hard-code
  them.
- **Design tweaks are look-only.** Don't change how the app works unless the owner
  asks.

## Secrets

- **Never put any API key in the app or repo.** The updater signing key lives only in
  GitHub Actions secrets and `~/.tauri/`: never print, read or commit it.

## The name and the logo

- The name is **Ithmo**, capital I, wherever the system or a sentence shows it
  (a test enforces it). The logo is the brand kit's SVG (`brand/`): never type
  "ithmo" in a font to stand for it. The title bar's brand is `TitleBrand`; one
  setting, `TITLEBAR_BRAND` in `src/brand.ts`, picks the lockup or the mark.

## Branches and builds

- Work happens on **`main`** (the restyle was merged into it at Mission 07's first CI
  milestone). Keep **`design-pass`** as it is (the cream attempt: pushed, never
  merged). The repo is public, so Actions minutes are free, but GitHub has few Macs: a
  push runs Linux and Windows only (`ui.yml`, and `check.yml` for Rust changes); the
  browser suites run on `main` and on demand (`gh workflow run ui.yml --ref <branch>`).
  **For the holidays (24 Dec 2026, the owner; DECISIONS 714) the Mac's tests run here first,
  one heavy job at a time:** the steps of `check.yml`'s `mac-core` and `ui.yml`'s `look-mac`,
  without the tests marked for GitHub's computers only and without the two in `bundle.rs` that
  start `xattr`. GitHub's Macs are asked once, before a release
  (`gh workflow run mac.yml --ref <branch>`: the walk through the real app and macOS 15 are
  only there). Nothing is merged before it's green. Collect small fixes: a push cancels the
  run before it.
- **For tweaking, run the real app with `npm run tauri dev`.** It compiles the Rust
  part once; after that every design edit shows up live in the real window. Quit the
  installed Ithmo first: both are the same app, and the second one to open hands
  over to the first. If `npm run dev` already serves port 5180, run
  `npx tauri dev --config '{"build":{"beforeDevCommand":""}}'` so it uses that server.
- **Only do a full release build when the owner asks for one:**
  `npx tauri build --config '{"bundle":{"createUpdaterArtifacts":false}}'`. On this
  Mac Ithmo then runs from `target/release/bundle/macos/Ithmo.app`: never copy it
  into `~/Applications` (see "This Mac: what to avoid").

## Checking a change

- Browser preview: `npm run dev`, then `http://localhost:5180/?mock=<scenario>&os=mac|win`
  (scenarios in `src/dev/scenarioList.ts`; `&devices=3`, `&clip=history`, `&shelf=1`,
  `&update=ready` add to them).
- `npm test` (UI tests, including the old-name guard). Against the preview, with
  `--engine=chrome|webkit|msedge` and `--only=<case>`: `overlap.mjs` (nothing overlaps, is
  cut off or leaves a hole, from 420 × 560 to 1920 × 1040), `frames.mjs` (every frame of a
  change of screens), `slow-keys.mjs` (every key shows something within a tenth of a
  second), and one for each part with rules of its own (`popup`, `window-note`,
  `ready-grid`, `long-list`…). The real app is pressed by `e2e/` on GitHub's computers only.
- Pictures to look at: `gh workflow run ui.yml --ref <branch> -f run=sheets`, or
  `npm run shots` here (`docs/screens/m09/` unless `--out` says otherwise).
- Nothing in Ithmo, and no test on this Mac, asks the system about the desktop: which windows
  there are, whether the screen is locked, how long nobody has touched it, whether the
  display is kept on (the owner's decision, DECISIONS 657; `scripts/old-parts.test.ts`).
- **Screenshots stay out of git.** `docs/screens/` is in `.gitignore`: commit a handful only
  when the owner asks, and never rewrite history to remove old ones. `docs/screens/legacy/`
  stays tracked (the saved old look). Commit by naming paths, not `git add -A docs`.
- Decisions go in `docs/DECISIONS.md`, with a one-line reason.
