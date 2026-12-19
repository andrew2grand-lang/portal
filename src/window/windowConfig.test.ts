/* The window's settings live in three files: tauri.conf.json and the macOS
   and Windows ones, whose window list replaces the base one whole. beta.2
   found two things set only in the base: "create": false (the setup hook
   builds the window, so it was made twice and the app quit) and the minimum
   size. These must agree everywhere. Mission 07 §4.1: no mini mode; the
   minimum is the smallest size the restyled layout works at, 420 × 560. */
import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'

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
