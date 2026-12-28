/* A Mac with its lid shut is awake for a moment every few minutes, and connected underneath (Mission 12, item 21:
   "it flickered from the connected state and the disconnected state three times"). Nothing to look at changes for
   that, on any screen that sends; whoever presses something for a computer that's back doesn't wait for its tile. */
import { readFileSync } from 'node:fs'
import { renderToStaticMarkup } from 'react-dom/server'
import type { ReactElement } from 'react'
import { describe, expect, it, vi } from 'vitest'
import { PortalContext } from '../engine/context'
import type { Peer, QueuedItem, World } from '../engine/types'
import { sendListTitle, targets } from '../engine/views'

vi.mock('@tauri-apps/api/core', () => ({ invoke: () => Promise.resolve(null) }))
const { DevicePicker } = await import('./PortalWindow')
const { WindowContext } = await import('./WindowContext')
const { ClipboardView } = await import('./stage/Clipboard')
const { IdleView } = await import('./stage/Idle')

const [PC, STUDIO] = ['b', 'c'].map((x) => x.repeat(32))
const FILE: QueuedItem = { path: '/p/film.mov', name: 'film.mov', kind: 'file', bytes: 1_000_000 }

/** Two computers, both ticked: the PC is asleep, or back for a moment; the other one has another version */
function world(arriving: boolean, queue: QueuedItem[] = [], one = false): World {
  const peers = [
    { id: PC, name: 'Desk PC', os: 'windows', status: 'unreachable', why: 'asleep', arriving },
    { id: STUDIO, name: 'Studio iMac', os: 'macos', status: 'incompatible', outdated: 'peer' },
  ].map((p) => ({ ...p, paired: true, yours: true, clip: { mine: true, ask: false } }))
  return {
    me: { id: 'a', self: 'this Mac' }, peers: one ? peers.slice(0, 1) : peers, target: [PC, STUDIO], queue, sessions: [], next: [], recent: [], previews: {}, notes: [], settings: {},
    clipboard: { items: [], sync: true }, dev: { reducedMotion: false }, dragOver: false, mode: 'files',
  } as unknown as World
}
const draw = (w: World, screen: ReactElement) =>
  renderToStaticMarkup(
    <PortalContext value={{ world: w, dispatch: () => {}, live: () => undefined } as never}>
      <WindowContext value="mac">{screen}</WindowContext>
    </PortalContext>,
  )
/** What can be seen of it: whether a key can be pressed is left out, and that it's drawn grey is one thing, however it's said */
const seen = (html: string) => html.replace(/ (disabled|data-grey|aria-disabled)="[^"]*"/g, '').replace(/<(button|div)\b/g, '<$1')
const grey = (html: string) => [...html.matchAll(/<button\b([^>]*)>/g)].map(([, a]) => / (disabled|data-grey|data-off)="/.test(a))
const off = (html: string) => [...html.matchAll(/<button\b([^>]*)>/g)].filter(([, a]) => / (disabled|aria-disabled)="/.test(a)).length

describe('a computer that’s awake for a moment', () => {
  const screens: [string, (arriving: boolean) => string][] = [
    ['the tiles', (a) => draw(world(a), <DevicePicker paired={world(a).peers} />)],
    ['Send', (a) => draw(world(a), <IdleView />)],
    ['Ready to send', (a) => draw(world(a, [FILE]), <IdleView />)],
    ['Ready to send, one computer', (a) => draw(world(a, [FILE], true), <IdleView />)],
    ['Clipboard', (a) => draw(world(a), <ClipboardView />)],
  ]
  it.each(screens)('%s: nothing to look at changes, and there’s something to press', (_, draws) => {
    const [away, back] = [draws(false), draws(true)]
    expect(seen(back)).toBe(seen(away))
    expect(grey(back)).toEqual(grey(away))
    expect(off(back)).toBeLessThan(off(away))
  })
  it('a press goes to it; the title waits with the tile', () => {
    expect(targets(world(true)).to.map((p: Peer) => p.name)).toEqual(['Desk PC'])
    expect(targets(world(false)).to).toEqual([])
    expect(sendListTitle(world(true, [FILE]))).toBe(sendListTitle(world(false, [FILE])))
  })
  it('grey is grey: whatever a key that’s off is drawn with, a grey one is, too', () => {
    for (const [file, key] of [['src/components/Key/Key.module.css', '.key'], ['src/window/stage/Stage.module.css', '.drop']]) {
      const rules = readFileSync(file, 'utf8').replace(/\/\*.*?\*\//gs, '').split('}').map((r) => r.split('{').slice(0, -1).pop() ?? '')
      const of = rules.map((r) => r.split(',').map((x) => x.trim())).filter((r) => r.some((x) => x.startsWith(key) && x.includes(':disabled') && !x.includes(':not(')))
      // (the pointer over it is its own: it can be pressed)
      const without = of.filter((r) => !r.some((x) => x.includes('[data-grey]'))).flat()
      expect(without, file).toEqual([`${key}:disabled`])
    }
  })
})
