# Themes: the old look, the restyle (light and dark), the calm attempt

The app's look lives in one tokens file, `src/styles/tokens.css`. Components read
only its **semantic** tokens (`--text-*`, `--surface-*`, `--key-*`, `--tile-*`,
`--glow-*`, `--radius-*`, …), never the raw palette at the top of that file. A look
is a set of values for those tokens, plus the few component files that give it its
shapes.

## Where the old SeamDrop look is kept

Three copies, none of which may be deleted or changed (`CLAUDE.md`):

| What | Where |
|---|---|
| The code, exactly as it was | the git tag **`look-seamdrop-0.5`** (on GitHub; commit `204ec5b`, whose `src/` is identical to `main`'s) |
| Its stylesheets, light and dark, readable without git | `src/styles/legacy/` (not imported by the app; see its README) |
| Every screen, light and dark, Mac and Windows, default and minimum size | `docs/screens/legacy/light/` and `docs/screens/legacy/dark/` |

## The restyle (now, on `main` since Mission 07)

From the owner's approved boards in `docs/design/restyle/` (`RESTYLE.md` is the
brief; each board is an exact `.html` and a `.png`; boards 09–11 are round 2,
from Mission 07). It's Portal's original white
theme and keycaps, calmer and tidier. Screens: `docs/screens/restyle/`, and
`docs/screens/m07/` from Mission 07.

## Dark (Mission 09; near-black since Mission 10)

The second token set in `tokens.css`, `:root[data-theme='dark']`, overrides the
same semantic tokens, so no component knows which theme it's in. **Settings →
General → Appearance: System / Light / Dark**, default System; with System the
window follows the computer live (`themeFor` in `src/engine/theme.ts`,
`useThemeEffect` in `CoreProvider`). Opening never flashes: the native window's
background follows too (`shell.rs`, `FIRST_PAINT_LIGHT` / `FIRST_PAINT_DARK`), the
page's root has the theme's own ground from the first moment (`base.css`) and is in
its theme before anything is drawn (`main.tsx`). `scripts/first-paint.mjs` looks at
the pixels.

The dark rules: same layout as light; near-black greys **without a tint** (red,
green and blue within 4 of each other), so only the brand and status colours have
one; the main action is the one white thing on a screen (the ink key turns into a
white keycap with dark words, `--key-ink-*`); a list's repeated keys (a row's Copy)
stay dark (`Key`'s `row`, `--key-row-*`); small keys a step lighter (`--key-sm-*`);
no yellow, no LED dots; shadows are black. In both themes every edge is a true
pixel, and a shape a person has to find or press is seen: its edge at least 3:1, or
its face at least 1.3:1, against what's behind it. `src/styles/tokens.neutral.test.ts`
checks those; `src/styles/tokens.test.ts` checks every text colour for WCAG AA on the
dark card and ground. Screens: `docs/screens/m09/` (each file name ends in `-light`
or `-dark`; `npm run shots -- --themes=dark`).

A file and a folder are our own drawings (`src/components/FileArt`, `FolderArt`), the
same on Received, on Sent and in the send list, in the colours `--page-*` and
`--folder-*`. Their edge is one true pixel at whatever size they're drawn (how, is in
`FileArt/Piece.tsx`): a 1080p monitor can’t show half of one, and that’s how a
received file came to have no edge at all. `scripts/drawn-edges.mjs` looks at the pixels,
at Windows' 100, 125 and 150 % and a Mac's 1× and 2×.

Small changes are one line in `tokens.css`:

| Want | Change |
|---|---|
| Less (or more) backlight under the main keys | the alphas in `--key-lit-glow` and `--key-lit-face` |
| Rounder or squarer | the `--radius-*` steps (30 the stage, 20 the drop well, 16 lists and tiles, 15/12/10 the keys) |
| Bigger or smaller device tile | `--tile-size` (56), `--tile-state` (64), `--drop-tile` (76) |
| A smaller transfer ring | `--ring-size`, `--ring-stroke` |
| More or less room around the stage | `--window-pad`, `--stage-margin`, `--stage-pad` |
| The ring's and the backlight's colours | `--brand-blue`, `--brand-violet`, `--brand-orange` |
| The window's soft washes | `--window-ground` |

## Ready to send: switching back to the list (Mission 10 §10)

Ready to send (the files waiting to be sent) is a **grid of tiles** since Mission 10:
the owner picked "version C, the grid" from three, "with Claude Code ready to switch
it back to how it is now if I ever want". Today's list, a row per file, is still in
the code, one setting away.

**To go back to the list:** in `src/brand.ts` change

```ts
export const READY_LAYOUT: ReadyLayout = 'grid'
```

to `'list'`, then rebuild (`npm run tauri dev` picks it up live; a release build
needs a rebuild). That is the only change. To see both side by side in a browser
preview, add `?ready=list` or `?ready=grid` to the address (development only, like
`?brand=`): `http://localhost:5180/?mock=online&pick=mixed&ready=list`, then press
Add files.

| | The grid (default) | The list |
|---|---|---|
| Screen | `src/window/stage/ReadyGrid.tsx` and `ReadyGrid.module.css` | `QueueView` in `src/window/stage/Idle.tsx`, its styles `.queueItems`, `.queueItem` … in `Stage.module.css` |
| Logic and tests | `readyLogic.ts`, `thumbLoader.ts` (with `.test.ts`); `scripts/ready-grid.mjs` | the existing tests |
| Pictures | `portal_thumbnail`: a thumbnail of at most 256 px, only for tiles in view | `portal_preview`: a 160 px picture of the first 50 images |
| Sizes and colours | `--ready-*` in `tokens.css` (the tile is 124 × 96, light and dark) | `--queue-item-*` |
| Layout checks | `overlap.mjs --only=ready-six,ready-nobody,…`, `frames.mjs --only=ready-grid,…` | `overlap.mjs --only=ready-six-list,ready-nobody-list`, `frames.mjs --only=ready-list`, and the older `queue` and `queue-mixed` |

Both are kept working and checked; neither is to be deleted. The list's look is also
saved at the git tag **`ready-list-0.6`** (never move it).

## The calm look (a record, not in use)

The cream "ithmo calm" pass (Mission 06) is on the branch **`design-pass`** (on
GitHub, never merged), with its boards in `docs/design/ithmo-calm/`. The owner
preferred the original Portal look, so the restyle replaced it. Its decisions are
numbered 310–333 in that branch's `docs/DECISIONS.md`.

## Just look at the old design

Run the tag's preview beside the current one, without touching your checkout:

```sh
git worktree add --detach ../portal-old-look look-seamdrop-0.5
cd ../portal-old-look && npm ci && npx vite --port 5181
# open http://localhost:5181/?mock=online&os=mac  (dark: set your system to dark)
# afterwards: cd ../portal && git worktree remove ../portal-old-look
```

## Switch the app back to the old look

The old look has exactly the same behaviour; only the look differs. Do it on a new
branch from `restyle`, never on the tag:

1. `git switch -c old-look`
2. Restore every file the restyle touched from the tag:

   ```sh
   git checkout look-seamdrop-0.5 -- \
     src/styles/tokens.css src/styles/base.css \
     src/components/Key src/components/Choice src/components/ModeSwitch \
     src/components/TextField \
     src/core/CoreProvider.tsx src/engine/types.ts src/engine/views.ts \
     src/engine/shortcut.ts src/engine/shortcut.test.ts \
     src/window/AppWindow.tsx src/window/AppWindow.module.css \
     src/window/PortalWindow.tsx src/window/PortalWindow.module.css \
     src/window/Details.tsx src/window/Details.module.css \
     src/window/MiniWindow.tsx src/window/MiniWindow.module.css \
     src/window/AcceptWindow.tsx src/window/AcceptWindow.module.css \
     src/window/UpdateNotice.module.css \
     src/window/stage
   ```

3. Remove what only the restyle uses:
   `git rm -r src/components/IthmoMark src/components/Switch src/window/stage/useTransfer.ts`
   (the last one only if `git checkout` above didn't already drop it).
4. **Keep** `src/components/EdgeGlow/` and `src/styles/motion.ts` as they are now:
   together they make the receiving light run clockwise, as the owner wants (the
   tag's turns it anticlockwise), and views change without an animated blur. The
   tag's `motion.ts` differs only in that blur and a bouncier key release.
5. Keep `src/styles/legacy/` and `docs/screens/legacy/` as they are.
6. Check: `npm test`, `node scripts/overlap.mjs --engine=chrome`, and compare
   `npm run shots -- --out=/tmp/old --scheme=dark` with `docs/screens/legacy/dark/`.

That brings back the old tokens (light and dark), Mona Sans, the title-bar
Clipboard and Shelf keys, the device strip, the frosted stage, the picture
chooser and Appearance in Settings. `git diff look-seamdrop-0.5 -- src` shows
everything that changed.

## Changing the dark look

Done in Mission 09 (see "Dark" above), the way this section once planned: one
token set, not a second set of components. To tune it, change the values in the
`:root[data-theme='dark']` block, then check with `npm run shots -- --themes=dark`,
`node scripts/overlap.mjs --engine=chrome --themes=light,dark` and `npm test`
(the contrast test). The orb follows `data-theme` by itself
(`src/components/Orb/Orb.tsx`).
