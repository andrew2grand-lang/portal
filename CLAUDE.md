# SeamDrop: standing rules

These hold in every session, for every change.

## The design

- **The old SeamDrop look is saved** at the git tag `look-seamdrop-0.5` and in
  `src/styles/legacy/`. Never delete, move, re-tag or change either.
  `docs/design/THEMES.md` says how to switch back.
- **The approved new design is in `docs/design/ithmo-calm/`** (five boards, as HTML
  with exact values and as PNG). Check every design change against it.
- **All colours, glows, radii and sizes live in the one tokens file**,
  `src/styles/tokens.css`. Components read its semantic tokens and never hard-code
  them.
- **Design tweaks are look-only.** Don't change how the app works unless the owner
  asks.

## Secrets

- **Never put any API key in the app or repo.** The updater signing key lives only in
  GitHub Actions secrets and `~/.tauri/`: never print, read or commit it.

## Branches and builds

- Design work is on the **`design-pass`** branch, backed up on GitHub. Don't merge it
  into `main` (that waits for Mission 07).
- **For tweaking, run the real app with `npm run tauri dev`.** It compiles the Rust
  part once; after that every design edit shows up live in the real window. Quit the
  installed SeamDrop first: both are the same app, and the second one to open hands
  over to the first.
- **Only do a full release build and install when the owner says a round of tweaks
  is done:** `npx tauri build --config '{"bundle":{"createUpdaterArtifacts":false}}'`,
  then replace `~/Applications/SeamDrop.app` (zip the installed one first if it's a
  version worth keeping).

## Checking a change

- Browser preview: `npm run dev`, then `http://localhost:5180/?mock=<scenario>&os=mac|win`
  (scenarios in `src/dev/scenarioList.ts`; `&panel=settings|clipboard|shelf|help|details`
  opens a place).
- `npm test` (UI tests), `node scripts/overlap.mjs --engine=chrome` (nothing overlaps or
  is cut off, at six sizes), `npm run shots` (screenshots in `docs/screens/m06/`).
- Decisions go in `docs/DECISIONS.md`, with a one-line reason.
