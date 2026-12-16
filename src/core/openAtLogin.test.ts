/* "Open at login" registers a login item with the system. It starts off and
   only the person turns it on, with the switch in Settings → General: nothing
   at startup, on first run or in the core may switch it on by itself (CLAUDE.md,
   "This Mac": nothing in dev or test builds may set itself to start
   automatically). */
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
})
