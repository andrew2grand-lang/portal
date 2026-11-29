# Themes: the old look, the restyle, the calm attempt, and a dark one later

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
theme and keycaps, calmer and tidier. Light only: the window is always light
(`useThemeEffect('light')` in `src/core/CoreProvider.tsx`), Settings → Appearance
is hidden, and its stored value is kept. Screens: `docs/screens/restyle/`, and
`docs/screens/m07/` from Mission 07.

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

## Add a dark version of the restyle later

It's one more token set, not a second set of components:

1. In `tokens.css`, rewrite the `:root[data-theme='dark'] { … }` block (kept from
   the old look, unused now) so it redefines the restyle's **semantic** tokens:
   `--window-ground`, `--text-*`, `--surface-*` (`--surface-card` above all),
   `--shadow-card`, `--sunken-shadow`, `--tile-*`, `--well-*`, `--key-*` (the
   plain cap goes dark; the ink cap can turn light, as the old dark theme did),
   `--tray-*`, `--switch-*`, `--toggle-*`, `--chip-*`, `--code-box-*`, `--panel-*`,
   `--dot-*`, `--focus-ring`, `--ring-track`, `--log-*`. The old dark values show
   how SeamDrop did it.
2. In `src/core/CoreProvider.tsx`, put back
   `useThemeEffect(appearance === 'system' ? ui.dev.theme : appearance)` (from the
   tag, and in the comment above it) instead of `useThemeEffect('light')`.
3. In `src/window/stage/Settings.tsx`, put the Appearance `Choice` back in "This
   computer" (it's in the tag, where the comment marks it).
4. The orb follows `data-theme` by itself (`src/components/Orb/Orb.tsx`).
5. Check both looks with `npm run shots -- --scheme=dark` and
   `node scripts/overlap.mjs --engine=chrome --themes=light,dark`.
