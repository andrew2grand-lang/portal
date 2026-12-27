/* The window's settings live in three files: tauri.conf.json and the macOS
   and Windows ones, whose window list replaces the base one whole. beta.2
   found two things set only in the base: "create": false (the setup hook
   builds the window, so it was made twice and the app quit) and the minimum
   size. These must agree everywhere. Mission 07 §4.1: no mini mode; the
   minimum is the smallest size the restyled layout works at, 420 × 560. */
import { readdirSync, readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { startTheme } from './startTheme'

const read = (f: string) => JSON.parse(readFileSync(`src-tauri/${f}`, 'utf8')) as { app?: { windows?: Record<string, unknown>[] } }
const main = (f: string) => read(f).app?.windows?.find((w) => w.label === 'main')

describe('the main window, on every system', () => {
  const base = main('tauri.conf.json')
  for (const f of ['tauri.macos.conf.json', 'tauri.windows.conf.json']) {
    it(`${f} keeps what the base sets`, () => {
      const w = main(f)
      expect(w, `${f} has no main window`).toBeDefined()
      expect(w?.create).toBe(false)
      expect([w?.minWidth, w?.minHeight]).toEqual([base?.minWidth, base?.minHeight])
      expect([w?.width, w?.height]).toEqual([base?.width, base?.height])
    })
  }
  // Mission 07 §5: no flash when the window opens: it starts in the ground's colour
  it('opens in the colour the window is painted', () => {
    const token = readFileSync('src/styles/tokens.css', 'utf8').match(/--window-first-paint:\s*(#[0-9a-f]{6})/)?.[1]
    expect(token).toBeDefined()
    for (const f of ['tauri.conf.json', 'tauri.macos.conf.json', 'tauri.windows.conf.json']) expect(main(f)?.backgroundColor, f).toBe(token)
    expect(readFileSync('index.html', 'utf8')).toContain(`background: ${token}`)
  })
  // Mission 09 §8.3: no white flash in dark, the native window and the page
  // both start in the theme's ground
  it('opens in the dark ground when the window is dark', () => {
    const tokens = readFileSync('src/styles/tokens.css', 'utf8')
    const paint = (from: number) => tokens.slice(from).match(/--window-first-paint:\s*#([0-9a-f]{6})/)?.[1]
    const light = paint(0)
    const dark = paint(tokens.indexOf(":root[data-theme='dark'] {"))
    const shell = readFileSync('src-tauri/src/shell.rs', 'utf8')
    const rust = (name: string) =>
      shell
        .match(new RegExp(`${name}: \\(u8, u8, u8\\) = \\(0x(..), 0x(..), 0x(..)\\)`))
        ?.slice(1)
        .join('')
    expect(dark).toMatch(/^[0-9a-f]{6}$/)
    expect(dark).not.toBe(light)
    expect(rust('FIRST_PAINT_LIGHT')).toBe(light)
    expect(rust('FIRST_PAINT_DARK')).toBe(dark)
    // the rule moved from index.html to base.css (Mission 10 §1.1: no inline <style>)
    expect(readFileSync('src/styles/base.css', 'utf8')).toContain(`background: #${dark} !important`)
  })
  // Mission 11 §10: on a dark computer the page was dark for one frame, then light (`body` had a colour
  // of its own, the light one until the app had loaded), then faded back. scripts/first-paint.mjs
  // looks at the real thing; these hold the parts it is made of.
  it('has one ground from the first moment to the app: the root’s, in the theme’s own colour', () => {
    const css = readFileSync('src/styles/base.css', 'utf8').replace(/\/\*[\s\S]*?\*\//g, '')
    const rule = (selector: RegExp) => [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)].filter(([, sel]) => selector.test(sel.trim())).map(([, , body]) => body)
    // index.html gives the root the light one inline, for the moment before the stylesheet is there
    expect(rule(/^html$/).join()).toMatch(/background:\s*var\(--window-first-paint\)\s*!important/)
    // nothing paints over it, and nothing fades from one ground to another
    expect(rule(/(^|,\s*)body$/).join()).not.toMatch(/background|transition/)
  })
  it('says which theme it is in before it waits for anything, and index.html doesn’t claim one', () => {
    expect(readFileSync('index.html', 'utf8')).not.toMatch(/<html[^>]*data-theme/)
    expect(readFileSync('src/styles/base.css', 'utf8')).toMatch(/prefers-color-scheme:\s*dark\)\s*\{\s*html:not\(\[data-theme\]\)/)
    const main = readFileSync('src/main.tsx', 'utf8')
    const says = main.indexOf('dataset.theme = startTheme(')
    expect(says).toBeGreaterThan(0)
    expect(says).toBeLessThan(main.indexOf('await '))
  })
  it('starts in the theme its window is drawn in: the computer’s', () => {
    expect(startTheme(true)).toBe('dark')
    expect(startTheme(false)).toBe('light')
  })
  // Mission 12, item 38 (decided; it was Mission 11 §7.1's, light and dark as Ithmo is): the pop-up is always
  // dark, whatever Ithmo or the computer is set to, and so it has its colours once
  it('the pop-up is dark from its first moment, and nobody tells it otherwise', () => {
    const main = readFileSync('src/main.tsx', 'utf8')
    const says = main.indexOf("if (popup) Object.assign(document.documentElement.dataset, { view: 'popup', theme: 'dark' })")
    expect(says).toBeGreaterThan(main.indexOf('dataset.theme = startTheme('))
    expect(says).toBeLessThan(main.indexOf('await '))
    for (const file of ['src/window/Popup.tsx', 'src/window/popupLogic.ts', 'src/core/popup.ts']) expect(readFileSync(file, 'utf8'), file).not.toMatch(/prefers-color-scheme|\bdark\b|dataset\.theme/)
    const tokens = readFileSync('src/styles/tokens.css', 'utf8')
    for (const name of ['--pop-bg', '--pop-hair', '--pop-text', '--pop-key-face', '--pop-main-face']) expect(tokens.match(new RegExp(`^\\s*${name}:`, 'gm')), name).toHaveLength(1)
    expect(tokens).toMatch(/--pop-bg: #0b0b0c;/)
  })
  // Mission 11 §7.1: the pop-up stands on the desktop itself, in a window that's see-through
  it('the pop-up’s page has no ground at all, and says so before it waits for anything', () => {
    const css = readFileSync('src/styles/base.css', 'utf8').replace(/\/\*[\s\S]*?\*\//g, '')
    expect(css).toMatch(/html\[data-view='popup'\] \{\s*background: none !important;\s*\}/)
    // …after the others, which weigh as much
    expect(css.indexOf("html[data-view='popup']")).toBeGreaterThan(css.lastIndexOf('html:not([data-theme])'))
    const main = readFileSync('src/main.tsx', 'utf8')
    const says = main.indexOf("dataset, { view: 'popup'")
    expect(says).toBeGreaterThan(0)
    expect(says).toBeLessThan(main.indexOf('await '))
  })
  it('gives every window that shows at once a ground of its own', () => {
    const files = readdirSync('src-tauri/src', { recursive: true, encoding: 'utf8' }).filter((f) => f.endsWith('.rs'))
    const built = files.flatMap((f) =>
      [...readFileSync(`src-tauri/src/${f}`, 'utf8').matchAll(/WebviewWindowBuilder::new\([\s\S]*?\.build\(\)/g)].map(([chain]) => ({ f, chain })),
    )
    expect(built.length).toBeGreaterThan(1)
    for (const { f, chain } of built) expect(chain, `${f}: shows at once, white until its page has painted`).toMatch(/\.background_color\(|\.visible\(false\)/)
    // the main window follows the computer: only once it's built can it say which of the two that is
    expect(readFileSync('src-tauri/src/lib.rs', 'utf8')).toMatch(/let window = builder\.build\(\)\?;[\s\S]*?shell::opening_ground\(/)
  })
  it('is built by the setup hook (create: false), at least 420 × 560', () => {
    expect(base?.create).toBe(false)
    expect([base?.minWidth, base?.minHeight]).toEqual([420, 560])
  })
  // Mission 10 §1.0: the log folder and the heartbeat file are named before the app exists
  it('the identifier the shell starts logging with is the configured one', () => {
    const id = readFileSync('src-tauri/src/lib.rs', 'utf8').match(/const IDENTIFIER: &str = "([^"]+)"/)?.[1]
    expect(id).toBe((JSON.parse(readFileSync('src-tauri/tauri.conf.json', 'utf8')) as { identifier: string }).identifier)
  })
})
