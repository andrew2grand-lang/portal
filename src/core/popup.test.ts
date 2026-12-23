/* The pop-up's page and the app agree (Mission 11 §7.1): what each command sends, and, once the app's
   side is there (src-tauri/src/popup), the same names on both sides and the same place in the same
   window. The page ignores an answer that fails, so a difference here would show nowhere else. */
import { existsSync, readdirSync, readFileSync } from 'node:fs'
import { describe, expect, it, vi } from 'vitest'

const calls: { cmd: string; args: Record<string, unknown> }[] = []
vi.mock('@tauri-apps/api/core', () => ({
  invoke: (cmd: string, args: Record<string, unknown> = {}) => {
    calls.push({ cmd, args })
    return Promise.resolve(null)
  },
}))
const { popup } = await import('./popup')

const MOD = 'src-tauri/src/popup/mod.rs'
const there = existsSync(MOD)
const waits = `${MOD} isn’t there yet: the app’s side of the pop-up is still to come`

describe('what the page says', () => {
  it('four commands, with these names and nothing else', async () => {
    await popup.ready()
    await popup.size(7, 112, 412)
    await popup.press(7, 'send_anyway')
    await popup.gone(7)
    expect(calls).toEqual([
      { cmd: 'popup_ready', args: {} },
      { cmd: 'popup_size', args: { id: 7, small: 112, open: 412 } },
      { cmd: 'popup_press', args: { id: 7, does: 'send_anyway' } },
      { cmd: 'popup_gone', args: { id: 7 } },
    ])
  })
})

describe('the app’s side', () => {
  it('has the same window, and the pop-up at the same place in it', ({ skip }) => {
    skip(!there, waits)
    const css = readFileSync('src/styles/tokens.css', 'utf8')
    const rust = readFileSync(MOD, 'utf8')
    const token = (name: string) => Number(css.match(new RegExp(`--${name}: ([\\d.]+)px;`))?.[1])
    const number = (name: string) => Number(rust.match(new RegExp(`\\bconst ${name}: \\w+ = ([\\d._]+);`))?.[1].replaceAll('_', ''))
    expect([number('WINDOW_W'), number('WINDOW_H'), number('FOOT')]).toEqual([token('popup-window-w'), token('popup-window-h'), token('popup-foot')])
  })

  it('knows the four commands by these names, with these arguments', ({ skip }) => {
    skip(!there, waits)
    const files = readdirSync('src-tauri/src', { recursive: true, encoding: 'utf8' }).filter((f) => f.endsWith('.rs'))
    const rust = files.map((f) => readFileSync(`src-tauri/src/${f}`, 'utf8')).join('\n')
    for (const { cmd, args } of calls) {
      const declared = rust.match(new RegExp(`fn ${cmd}\\s*(?:<[^>]*>)?\\(([^)]*)\\)`))?.[1]
      expect(declared, `${cmd} isn’t in the app`).toBeDefined()
      // (what Tauri hands in by itself, the app and its state, isn't sent)
      const wants = (declared ?? '').replace(/<[^<>]*>/g, '').split(',').map((a) => a.split(':').map((s) => s.trim())).filter(([, type]) => type && !/^(tauri::)?(AppHandle|State|Window|WebviewWindow|Webview)\b/.test(type)).map(([name]) => name)
      expect(wants.sort(), cmd).toEqual(Object.keys(args).sort())
      expect(rust, `${cmd} isn’t registered`).toMatch(new RegExp(`generate_handler!\\[[\\s\\S]*?\\b${cmd}\\b[\\s\\S]*?\\]`))
    }
  })
})
