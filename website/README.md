# Ithmo website: a first look (experiment)

A local experiment to see what an Ithmo website could look and feel like.
No domain, no deploying, no analytics, no forms. It lives on the branch
`website-first-look`, and nothing in the app imports from this folder.

```sh
cd website
npm install
npm run dev          # http://localhost:5190/  (pages are prerendered in dev too)
```

| Command | What it does |
|---|---|
| `npm run dev` | The site with live reload. `?font=inter` (or `?font=system`) switches the face for the visit. |
| `npm run build` | Builds every page, renders each to static HTML (`scripts/prerender.mjs`), inlines its CSS. Output in `dist/`. |
| `npm run serve` | Serves `dist/` as a host would: brotli/gzip, hashed files cached for a year. http://localhost:5192/ |
| `npm run measure` | First-load size and request count, cold, split into the page and the hero's windows (`-- --view=phone`). |
| `npm run lighthouse` | Lighthouse mobile and desktop against `npm run serve`, 3 runs each (median), summary in `shots/lighthouse.json`. |
| `npm run shots` | Screenshots in `shots/`: home at 1440 and 390 wide, the live demo, FAQ, changelog. |

## The pages

- **Home** (`index.html`): header (lockup, FAQs, Changelog, Download), the
  headline, the two download keys with the version read live, the live hero,
  eight features, the keys again with "macOS 11+ · Windows 10/11", the footer
  with GitHub and the huge faded lockup.
- **FAQs** (`faq/`) and **Changelog** (`changelog/`, read from the app's
  `CHANGELOG.md` at build time). Page to page: a 300 ms fade and 12 px rise
  (cross-document view transitions, no script).

### The headline

Three options were written; the first is on the page (`src/pages/Home.tsx`):

1. **AirDrop, *finally* for Windows and Mac.** Chosen: it says what Ithmo is in five words.
2. Your Mac and your PC, *finally* on speaking terms.
3. Mac to PC in seconds. No cloud in between.

AirDrop is Apple's trademark: check that use before the site goes public.

## The hero: the real Ithmo window, live

Each of the two windows is the app's own UI (`src/window/PortalWindow`,
`src/core/CoreProvider` and everything under them) running against the app's
mock core (`src/dev/mockCore.ts`, scenario `online`, with `shelf=1` and
`clip=history`), one iframe per computer (`hero/index.html`,
`src/hero/main.ts`). Nothing in the app was changed for it.

**Why iframes:** the mock core installs itself as the page's Tauri IPC
(`window.__TAURI_INTERNALS__`), and the app reads which system it runs on
once, from the browser (`src/platform.ts`). Both are one per page, so a Mac
window and a Windows window need a page each. Inside its iframe each window
is told its system through `navigator.userAgent`, because `platform.ts`'s
`?os=` override only works in the app's dev build.

**The link** (`src/hero/link.ts`): on its own the mock knows one computer,
so a send stays "offered" forever. The link sits on the same seam the real
app uses (the IPC `invoke`), adds to what the mock says and never changes
it, and joins the two windows over a `BroadcastChannel`:

- Add files → Send on one window: the other computer accepts (Always accept,
  the default), and the transfer runs in both, with the orb and the ring, in
  step, then lands ("every file checked") on the other side;
- Pause, Resume and Cancel work from either side;
- Automatic clipboard sync switched on in one window asks the other ("MacBook
  Pro asks to sync the clipboard"); Turn on there, and it's on in both;
- Send clipboard puts an item in the other window's list;
- the Shelf and Clipboard tabs show the mock's items.

The hint under the desk follows along ("Psst… it's live", "On its way",
"Landed and checked. Now try Clipboard or the Shelf"). On a phone the desk
shows one screen at a time (swipe, or The Mac / The PC); when a transfer
starts it scrolls to the computer receiving it.

**Loading:** the iframes start after the page's `load` event, when the
browser is idle; the Mac's first, the PC's once the Mac's has painted, so it
comes from the cache. Until a window paints, a still outline of it holds its
place (no layout shift), then it fades in.

Limits (it's a demo): whatever you pick, the mock sends its own three items
(Site photos, Floor plan.dwg, Résumé Q3.pdf); the Shelf doesn't sync between
the two windows; the wallpaper and the menu bar and taskbar are drawn, with no
Apple or Windows logos (PRODUCT.md's brand commitments).

## What it takes from the app

| From | For |
|---|---|
| `brand/` (lockup, mark, tray mark, app icon SVGs) | The header, the footer, the desk's menu bar and taskbar, the favicon (a copy in `public/`). |
| `src/styles/tokens.css` | Every colour, key, glow and shadow: imported whole into `src/styles/site.css`. The site adds a few of its own (page, desk, springs) at the top of that file. |
| `src/dev/mockCore.ts` and the app's window components | The hero, inside its iframes only. |
| `CHANGELOG.md` | The changelog page. |

## Decisions

- **The font is one variable**, `--site-font` in `src/styles/site.css`:
  `system-ui` by default (SF Pro on Apple devices, Segoe UI on Windows), or
  `var(--font-inter)`. Inter is only downloaded when chosen.
- **Keys are the app's keycaps rebuilt in CSS** (`.key` in `site.css`), so
  the page needs no motion library: the cap travels down on press and
  springs back on a CSS `linear()` curve sampled from a real spring (the
  app's `spring.release`, bounce 0.35). Main key: the ink cap with the blue
  and orange backlight. No yellow, no LED dots.
- **Squircles** from `figma-squircle` (MIT): a `clip-path` traced at each
  element's real size (`src/lib/squircle.ts`), on the keys, the feature
  tiles, the taskbar icons and the desk; a plain `border-radius` first and
  for anyone without script. The feature tiles' shape is in the HTML.
- **The wallpaper is drawn** (inline SVG, about 1.5 KB): dusk in the app's
  two transfer colours, blue where files leave, orange where they land.
- **The version** beside the keys is the app's own beta feed
  (`raw.githubusercontent.com/…/ithmo-releases/main/beta.json`, open CORS):
  read when the page is built (so the first paint says it), then live. If
  both fail it says "Free beta". The feed has no file size, so none is shown.
- **The download keys** go to the `ithmo-releases` latest release page; the
  footer's GitHub link goes to the app's repository. Both in `src/site.ts`.
- **The CSS is inlined** in each page (10 KB compressed): one round trip
  fewer before first paint. React is its own long-cached file, shared with
  the hero.
- **Motion:** springs on press and hover, a quiet rise for the desk, page
  transitions; the orb only turns while a demo transfer runs. Reduced
  motion: nothing travels, rises or springs.

## Measured (3 Dec 2026)

Built site, `npm run serve` (compressed like a host), headless Chrome, a
fresh profile:

- **Home, first load:** 97.6 KB in 8 requests (HTML with inline CSS 16 KB,
  React 57 KB, the page's script 22 KB, the live feed 1.6 KB, favicon).
- **The hero's windows, after first paint:** 190 KB more in 11 requests
  (the app 113 KB, its CSS 14.5 KB, Inter 47 KB, the mock and the link 15 KB);
  the second window reads it all from the cache.
- **Lighthouse** (5 runs each, median; `shots/lighthouse.json`): mobile
  100 performance, 100 accessibility, 100 best practices, 100 SEO (first
  paint 0.8 s on its simulated slow 4G, 10 ms blocking, no layout shift);
  desktop 100 / 100 / 100 / 100 (first paint 0.2 s; one run of five scored
  99 for performance).

The references, measured the same way that day: tryklack.com 176 KB in 12
requests; tryalcove.com turns headless browsers away.

To get the spring curves again:

```js
const spring = (zeta, w0, dur, n = 30) => {
  const wd = w0 * Math.sqrt(1 - zeta * zeta)
  return `linear(${Array.from({ length: n + 1 }, (_, i) => {
    const t = (dur * i) / n
    return +(1 - Math.exp(-zeta * w0 * t) * (Math.cos(wd * t) + ((zeta * w0) / wd) * Math.sin(wd * t))).toFixed(4)
  }).join(', ')})`
}
spring(0.62, (2 * Math.PI) / 0.34, 0.5) // --spring-release
spring(0.78, (2 * Math.PI) / 0.55, 0.8) // --spring-soft
```
