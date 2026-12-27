/* Ready to send as a grid (Mission 11 §5): what stands on it, drawn as the page would first draw it. The
   keyboard, the ring and what happens while it scrolls are ready-grid.mjs's, in three engines. */
import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, it, vi } from 'vitest'
import { PortalContext } from '../../engine/context'
import type { QueuedItem, World } from '../../engine/types'

vi.mock('@tauri-apps/api/core', () => ({ invoke: () => Promise.resolve(null) }))
const { ReadyGrid } = await import('./ReadyGrid')
const { WindowContext } = await import('../WindowContext')

const photos = (n: number): QueuedItem[] => Array.from({ length: n }, (_, i) => ({ path: `/p/IMG_${i}.jpg`, name: `IMG_${i}.jpg`, kind: 'file', bytes: 1_000_000 }))

function draw(queue: QueuedItem[], status = 'connected', arriving = false) {
  const world = {
    me: { self: 'this Mac' }, queue, target: ['b'], sessions: [], next: [], previews: {}, notes: [], dev: { reducedMotion: false }, dragOver: false, settings: {},
    peers: [{ id: 'b', name: 'Desk PC', os: 'Windows', short: 'PC', self: 'this PC', kind: 'pc', paired: true, status, arriving, link: 'wifi', reach: status === 'connected' ? undefined : { state: 'asleep' } }],
  } as unknown as World
  const html = renderToStaticMarkup(
    <PortalContext value={{ world, dispatch: () => {}, live: () => undefined } as never}>
      <WindowContext value="mac">
        <ReadyGrid />
      </WindowContext>
    </PortalContext>,
  )
  return { html, tiles: [...html.matchAll(/data-index="(\d+)"/g)].map((m) => Number(m[1])), text: html.replace(/<svg.*?<\/svg>/gs, '').replace(/<[^>]+>/g, '\n').replace(/\n+/g, '\n') }
}

describe('Ready to send', () => {
  it('has a key with a word to add more, and a tile for it after the last item', () => {
    const { html, text } = draw(photos(4))
    expect(text).toContain('4 items')
    expect(html).toMatch(/<button[^>]*aria-label="Add more"[^>]*aria-haspopup="menu"/)
    expect(text).toMatch(/\nAdd\n/)
    expect(text).toMatch(/Add more\n.*Clear/s)
    expect(html.indexOf('data-cell="4"')).toBeGreaterThan(html.indexOf('data-cell="3"'))
  })
  it('draws only what’s in view, however many there are, and is as long as all of them', () => {
    const { tiles, html, text } = draw(photos(5000))
    expect(text).toContain('5000 items')
    expect(tiles[0]).toBe(0)
    expect(tiles.length).toBeLessThanOrEqual(18)
    // 5,001 cells in rows of three, 134 px apart, without the last one’s gap
    expect(html).toContain(`height:${1667 * 134 - 14}px`)
    expect(html).toContain('aria-setsize="5000"')
  })
  it('Send can be pressed for a computer that’s just come back, before its tile says so (Mission 12, item 21)', () => {
    const send = (html: string) => /<button(?=[^>]*data-variant="ink")([^>]*)>/.exec(html)?.[1] ?? 'none'
    expect(send(draw(photos(1), 'unreachable').html)).toMatch(/\bdisabled\b/)
    expect(send(draw(photos(1), 'unreachable', true).html)).not.toMatch(/\bdisabled\b|none/)
  })
  it('one tile is in the tab order, and none is marked before a key is used', () => {
    const { html } = draw(photos(6))
    expect([...html.matchAll(/tabindex="0"[^>]*data-index="(\d)"/g)].map((m) => m[1])).toEqual(['0'])
    expect(html).not.toContain('data-current')
  })
})
