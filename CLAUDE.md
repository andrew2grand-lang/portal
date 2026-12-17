# Ithmo: standing rules

Ithmo was called SeamDrop up to 0.5 (and Portal before that).

These hold in every session, for every change.

## This Mac: what to avoid
This Mac is managed and its security software flags what looks risky. Everything we've done for months has been fine, but recently it flagged two things: an attempt to "install source code", and a "persistence" alert (something set to start automatically). A repeat puts the owner at risk, so avoid exactly these:

1. Installing or building other people's tools from source. No cargo install, brew installs, cloning and building another project, or downloading programs or install scripts (curl … | sh). Normal project work is fine: npm ci, our own npm/cargo builds, tauri dev, the tests, the browser mock (and tauri build, when the owner asks for it: see 3). A new npm or Cargo dependency is fine if it's ordinary; if it runs an install script or compiles native code while installing, ask the owner first.

2. Anything that starts automatically. No launch agents, login items, background helpers or cron jobs, and no edits to ~/.zshrc or other shell startup files. Ithmo's "Open at login" stays off and unregistered in dev and test builds on this Mac. It starts off and only its switch in Settings turns it on, never the app by itself (`src/core/openAtLogin.test.ts` checks this). The end-to-end test's "Open at login" step runs only on GitHub's computers, never on this Mac.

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
  Mission 07): Portal's white theme and keycaps, light only. Check every design change against it. It replaced the
  cream pass in `docs/design/ithmo-calm/`, kept as a record on the `design-pass`
  branch.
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
  merged). The repo is public, so Actions minutes are free; a push starts the cheap
  checks (`ui.yml`, and `check.yml` for Rust changes); the heavy suites run on
  `main` and on demand. Check CI at a mission's milestones, not after every push.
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
- `npm test` (UI tests, including the old-name guard), `node scripts/overlap.mjs --engine=chrome`
  (nothing overlaps or is cut off, at six sizes from the 420 × 560 minimum),
  `npm run shots` (screenshots in `docs/screens/m09/`).
- **Screenshots stay out of git.** `docs/screens/` is in `.gitignore`: commit a handful only
  when the owner asks, and never rewrite history to remove old ones. `docs/screens/legacy/`
  stays tracked (the saved old look). Commit by naming paths, not `git add -A docs`.
- Decisions go in `docs/DECISIONS.md`, with a one-line reason.
