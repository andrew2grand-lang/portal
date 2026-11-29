# Ithmo: standing rules

Ithmo was called SeamDrop up to 0.5 (and Portal before that).

These hold in every session, for every change.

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
- **Only do a full release build and install when the owner says a round of tweaks
  is done:** `npx tauri build --config '{"bundle":{"createUpdaterArtifacts":false}}'`,
  then replace `~/Applications/Ithmo.app` (zip the installed one first if it's a
  version worth keeping).

## Checking a change

- Browser preview: `npm run dev`, then `http://localhost:5180/?mock=<scenario>&os=mac|win`
  (scenarios in `src/dev/scenarioList.ts`; `&devices=3`, `&clip=history`, `&shelf=1`,
  `&update=ready` add to them).
- `npm test` (UI tests, including the old-name guard), `node scripts/overlap.mjs --engine=chrome`
  (nothing overlaps or is cut off, at six sizes from the 420 × 560 minimum),
  `npm run shots` (screenshots in `docs/screens/m07/`).
- Decisions go in `docs/DECISIONS.md`, with a one-line reason.
