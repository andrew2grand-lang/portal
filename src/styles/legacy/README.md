# The old SeamDrop look, frozen

Every stylesheet of the look before Mission 06, copied unchanged from the tag
`look-seamdrop-0.5`: the tokens (light **and** dark), `base.css`, and each
component's CSS module, at the same paths relative to `src/` (`src/styles/` →
here, `src/components/…` → `components/…`, `src/window/…` → `window/…`).

- **The app doesn't import anything here.** It's a reference copy, so the old look
  can be read, compared or restored without digging through git.
- **Never edit or delete these files** (`CLAUDE.md`). The tag is the source of truth,
  and this copy must stay identical to it. To check one, this prints nothing:
  `git show look-seamdrop-0.5:src/styles/tokens.css | diff - src/styles/legacy/tokens.css`
- The markup that went with this look (the title-bar keys, the frosted stage, the
  keycap buttons) is in the tag's `.tsx` files. `docs/design/THEMES.md` says how to
  switch the app back, file by file.
- Screenshots of every screen in this look, light and dark: `docs/screens/legacy/`.
