# Themes: the old look, the calm look, and a dark one later

The app's look lives in one tokens file, `src/styles/tokens.css`. Components read
only its **semantic** tokens (`--text-*`, `--surface-*`, `--key-*`, `--glow-*`,
`--radius-*`, …), never the raw palette at the top of that file. A look is a set of
values for those tokens, plus the few component files that give it its shapes.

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

## Bring the old SeamDrop look back

The look before Mission 06 is the tag **`look-seamdrop-0.5`** (pushed to GitHub).
It has exactly the same behaviour; only the look differs. To restore it, check out
these files from the tag (they're every UI file Mission 06 touched):

```sh
git checkout look-seamdrop-0.5 -- \
  src/styles/tokens.css src/styles/base.css src/styles/motion.ts \
  src/components/Key src/components/Checkbox src/components/ModeSwitch \
  src/components/TextField src/components/EdgeGlow src/components/Orb \
  src/components/BrandMark/BrandMark.tsx \
  src/core/CoreProvider.tsx \
  src/window/AppWindow.tsx src/window/AppWindow.module.css \
  src/window/PortalWindow.tsx src/window/PortalWindow.module.css \
  src/window/Details.tsx src/window/Details.module.css \
  src/window/MiniWindow.module.css src/window/AcceptWindow.module.css \
  src/window/UpdateNotice.module.css src/window/picture/DevicePicture.module.css \
  src/window/stage
git rm -r src/components/Lockup src/components/EdgeGlow/EdgeGlow.test.ts
```

That brings back the old tokens (light and dark), the keycap buttons, the title-bar
keys, the frosted stage, Appearance in Settings, and receiving's anticlockwise light
(which the owner didn't like, so keep `EdgeGlow.tsx` and `EdgeGlow.module.css` from
the calm look if you restore the rest). `git diff look-seamdrop-0.5 -- src` shows
everything that changed.

## Add a dark version of the calm look later

It's one more token set, not a second set of components:

1. In `tokens.css`, add a `:root[data-theme='dark'] { … }` block that redefines the
   **semantic** half only (everything under "SEMANTIC TOKENS"): `--window-ground`,
   `--text-*`, `--surface-*`, `--key-*`, `--line*`, `--focus-ring*`, `--blob-*`,
   `--edge-*`, `--ring-track`, `--nav-*`, `--log-*`. The black cards
   (`--surface-ink`) can stay near-black on a dark ground, with a lighter edge.
2. In `src/core/CoreProvider.tsx`, put back
   `useThemeEffect(appearance === 'system' ? ui.dev.theme : appearance)` (from the
   tag) instead of `useThemeEffect('light')`.
3. In `src/window/stage/Settings.tsx`, put the Appearance `Choice` back (it's in the
   tag, beside the comment that marks where it was).
4. In `src/components/Orb/Orb.tsx`, change the orb's `theme="light"` to `"auto"`, so
   it draws light ink on the dark ground.
5. Check both looks with `npm run shots` and `node scripts/overlap.mjs --engine=chrome`.
