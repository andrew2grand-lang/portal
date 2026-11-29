# Themes: the old look, the calm look, and a dark one later

The app's look lives in one tokens file, `src/styles/tokens.css`. Components read
only its **semantic** tokens (`--text-*`, `--surface-*`, `--key-*`, `--glow-*`,
`--radius-*`, …), never the raw palette at the top of that file. A look is a set of
values for those tokens, plus the few component files that give it its shapes.

## Where the old SeamDrop look is kept

Three copies, none of which may be deleted or changed (`CLAUDE.md`):

| What | Where |
|---|---|
| The code, exactly as it was | the git tag **`look-seamdrop-0.5`** (on GitHub; commit `204ec5b`, whose `src/` is identical to the last commit before Mission 06) |
| Its stylesheets, light and dark, readable without git | `src/styles/legacy/` (not imported by the app; see its README) |
| Every screen, light and dark, Mac and Windows, default and minimum size | `docs/screens/legacy/light/` and `docs/screens/legacy/dark/` |

## The calm look (Mission 06, now)

From the owner's approved boards in `docs/design/ithmo-calm/`. Cream only: the
window is always light (`useThemeEffect('light')` in `src/core/CoreProvider.tsx`),
and Settings → Appearance is hidden. Its stored value is kept, so it can come back.

Small changes are one line in `tokens.css`:

| Want | Change |
|---|---|
| Less (or more) glow | `--glow-strength` (0.7 now) |
| Smaller device tiles | `--device-tile-icon`, `--device-tile-min` |
| Rounder or squarer | the `--radius-*` steps (16 code boxes, 20 rows, 22/26 cards, 30 the send card) |
| A different accent | `--yellow` (raw) or `--accent` (where it's used) |
| Quieter background light | the `--blob-*` gradients |
| A smaller transfer ring | `--ring-size` |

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
branch, never on the tag:

1. `git switch -c old-look`
2. Restore every UI file Mission 06 touched from the tag:

   ```sh
   git checkout look-seamdrop-0.5 -- \
     src/styles/tokens.css src/styles/base.css \
     src/components/Key src/components/Checkbox src/components/ModeSwitch \
     src/components/TextField src/components/Orb src/components/BrandMark/BrandMark.tsx \
     src/core/CoreProvider.tsx \
     src/window/AppWindow.tsx src/window/AppWindow.module.css \
     src/window/PortalWindow.tsx src/window/PortalWindow.module.css \
     src/window/Details.tsx src/window/Details.module.css \
     src/window/MiniWindow.module.css src/window/AcceptWindow.module.css \
     src/window/UpdateNotice.module.css src/window/picture/DevicePicture.module.css \
     src/window/stage
   ```

3. Remove what only the calm look uses: `git rm -r src/components/Lockup`.
4. **Keep** `src/components/EdgeGlow/` and `src/styles/motion.ts` from the calm look:
   together they make the receiving light run clockwise, as the owner wants (the
   tag's turns it anticlockwise). The tag's `motion.ts` differs only in a blur on
   view changes and a bouncier key release.
5. Keep `src/styles/legacy/` and `docs/screens/legacy/` as they are.
6. Check: `npm test`, `node scripts/overlap.mjs --engine=chrome`, and compare
   `npm run shots -- --out=/tmp/old --scheme=dark` with `docs/screens/legacy/dark/`.

That brings back the old tokens (light and dark), the keycap buttons, the title-bar
keys, the frosted stage and Appearance in Settings. It also drops two calm-look
extras: Inter (the import in `base.css`) and the preview's `&panel=` links (in
`CoreProvider.tsx`). `git diff look-seamdrop-0.5 -- src` shows everything that changed.

## Add a dark version of the calm look later

It's one more token set, not a second set of components:

1. In `tokens.css`, add a `:root[data-theme='dark'] { … }` block that redefines the
   **semantic** half only (everything under "SEMANTIC TOKENS"): `--window-ground`,
   `--text-*`, `--surface-*`, `--key-*`, `--line*`, `--focus-ring*`, `--blob-*`,
   `--edge-*`, `--ring-track`, `--nav-*`, `--log-*`. The black cards
   (`--surface-ink`) can stay near-black on a dark ground, with a lighter edge.
   The old dark tokens in `src/styles/legacy/tokens.css` show how SeamDrop did it.
2. In `src/core/CoreProvider.tsx`, put back
   `useThemeEffect(appearance === 'system' ? ui.dev.theme : appearance)` (from the
   tag) instead of `useThemeEffect('light')`.
3. In `src/window/stage/Settings.tsx`, put the Appearance `Choice` back (it's in the
   tag, beside the comment that marks where it was).
4. In `src/components/Orb/Orb.tsx`, change the orb's `theme="light"` to `"auto"`, so
   it draws light ink on the dark ground.
5. Check both looks with `npm run shots -- --scheme=dark` and
   `node scripts/overlap.mjs --engine=chrome`.
