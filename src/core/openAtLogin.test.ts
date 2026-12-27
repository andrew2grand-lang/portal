/* "Open at login" registers a login item with the system. It starts off and
   only the person turns it on, with the switch in Settings → General: nothing
   at startup, on first run or in the core may switch it on by itself (CLAUDE.md,
   "This Mac": nothing in dev or test builds may set itself to start
   automatically).

   And it exists only in a build made on GitHub's computers (21 Dec 2026: turned
   on by hand in a build made on this Mac, which the security software flagged).
   Any other build, `tauri dev` and a release built by hand included, never
   registers the plugin, greys the switch out ("Not available in this build"), and
   never asks the system for a login item. */
import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { defaultUi } from './buildWorld'

const files = (dir: string, ext: RegExp) =>
  (readdirSync(dir, { recursive: true }) as string[])
    .map((f) => join(dir, f))
    .filter((f) => ext.test(f) && !/\.test\.tsx?$/.test(f))
const source = (f: string) => readFileSync(f, 'utf8')
const window = files('src', /\.tsx?$/)

describe('Open at login', () => {
  it('starts off', () => {
    expect(defaultUi().openAtLogin).toBe(false)
  })

  it('is switched on only by the switch in Settings', () => {
    const importers = window.filter((f) => source(f).includes('@tauri-apps/plugin-autostart'))
    expect(importers).toEqual([join('src', 'core', 'CoreProvider.tsx')])

    const provider = source(join('src', 'core', 'CoreProvider.tsx'))
    expect(provider.match(/\benable\(/g)).toHaveLength(1)
    const branch = provider.slice(provider.indexOf("case 'setOpenAtLogin':"))
    expect(branch.slice(0, branch.indexOf('return')), 'enable() is only in the setOpenAtLogin action').toContain('enable()')

    const dispatchers = window.filter((f) => /dispatch\(\{\s*type:\s*'setOpenAtLogin'/.test(source(f)))
    expect(dispatchers).toEqual([join('src', 'window', 'stage', 'Settings.tsx')])
    expect(source(dispatchers[0])).toMatch(/onChange=\{\(value\) => dispatch\(\{ type: 'setOpenAtLogin', value \}\)\}/)
  })

  it('is never switched on by the app’s Rust side', () => {
    for (const f of files(join('src-tauri', 'src'), /\.rs$/)) {
      expect(source(f), f).not.toMatch(/autolaunch\(\)/)
    }
  })

  describe('in a build not made on GitHub’s computers (this Mac’s dev and release builds)', () => {
    it('starts as unavailable until the shell says this build can have a login item', () => {
      expect(defaultUi().openAtLoginAvailable).toBe(false)
    })

    it('never reads or sets the system’s login item without that answer', () => {
      const provider = source(join('src', 'core', 'CoreProvider.tsx'))
      // reading it: only after the shell's answer
      const ask = provider.indexOf('core.loginItemAvailable()')
      expect(ask).toBeGreaterThan(-1)
      expect(provider.indexOf('isEnabled()')).toBeGreaterThan(ask)
      expect(provider.slice(ask, provider.indexOf('isEnabled()'))).toContain('if (ok)')
      // setting it: enable() and disable() are behind the answer, in the setOpenAtLogin action
      const branch = provider.slice(provider.indexOf("case 'setOpenAtLogin':"))
      const body = branch.slice(0, branch.indexOf('return'))
      expect(body).toContain('openAtLoginAvailable')
      expect(body.indexOf('openAtLoginAvailable')).toBeLessThan(body.indexOf('enable()'))
      expect(body.indexOf('openAtLoginAvailable')).toBeLessThan(body.indexOf('disable()'))
    })

    it('greys the switch out in Settings, through the one row that knows how', () => {
      const settings = source(join('src', 'window', 'stage', 'Settings.tsx'))
      expect(settings).toMatch(/<OpenAtLoginRow on=\{st\.openAtLogin\} available=\{st\.openAtLoginAvailable\}/)
      // no plain switch with those words that skips it
      expect(settings).not.toMatch(/<Switch[^>]*>\s*Open at login/)
    })

    it('has no autostart plugin registered by the Rust side, but behind login_item::available()', () => {
      const lib = source(join('src-tauri', 'src', 'lib.rs'))
      expect(lib.match(/tauri_plugin_autostart::init\(/g)).toHaveLength(1)
      const at = lib.indexOf('tauri_plugin_autostart::init(')
      expect(lib.slice(lib.lastIndexOf('if ', at), at)).toContain('login_item::available()')
      for (const f of files(join('src-tauri', 'src'), /\.rs$/).filter((f) => !f.endsWith('lib.rs'))) {
        expect(source(f), f).not.toContain('tauri_plugin_autostart')
      }
    })

    it('looks at Windows’ own list only behind login_item::available(), and never makes an entry there', () => {
      const users = [...files(join('src-tauri', 'src'), /\.rs$/), ...files(join('crates', 'portal-core', 'src'), /\.rs$/)].filter((f) => /\bstartup::/.test(source(f)))
      expect(users).toEqual([join('src-tauri', 'src', 'login_item.rs')])
      const starts = source(users[0]).slice(source(users[0]).indexOf('pub fn starts'))
      expect(starts.indexOf('if !available()')).toBeLessThan(starts.indexOf('startup::starts('))
      expect(starts.indexOf('if !available()')).toBeGreaterThan(-1)
      // (what's written is the line that was read, with quotation marks: no line, nothing written)
      const own = source(join('crates', 'portal-sys', 'src', 'startup.rs'))
      expect(own.match(/\bRegSetKeyValueW\(/g)).toHaveLength(1)
      expect(own.match(/\bwrite\(root,/g)).toHaveLength(1)
      expect(own.slice(own.lastIndexOf('let Some(line) = read(', own.indexOf('write(root,')), own.indexOf('write(root,'))).toContain('else { continue }')
    })

    it('counts a build as made on GitHub’s computers only when GITHUB_ACTIONS is "true"', () => {
      const build = source(join('src-tauri', 'build.rs'))
      expect(build).toMatch(/std::env::var\("GITHUB_ACTIONS"\)\.is_ok_and\(\|v\| v == "true"\)/)
      // "1" only for that; every other build is "0"
      expect(build).toMatch(/ITHMO_CI_BUILD=\{\}", if ci \{ "1" \} else \{ "0" \}/)
      expect(build.match(/ITHMO_CI_BUILD/g)).toHaveLength(1)
      const module = source(join('src-tauri', 'src', 'login_item.rs'))
      expect(module).toContain('option_env!("ITHMO_CI_BUILD") == Some("1")')
    })
  })
})
