/* What the note in the window draws (Mission 11 §7.2). What its keys do is scripts/window-note.mjs's, how it
   comes and goes frames.mjs's, where it stands freeSpot.test.ts's and overlap.mjs's. */
import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, it, vi } from 'vitest'
import { newNumbers } from '../core/numbers'
import { PortalContext } from '../engine/context'
import { privateNote } from '../engine/noteWords'
import type { Note, World } from '../engine/types'

vi.mock('@tauri-apps/api/core', () => ({ invoke: () => Promise.resolve(null) }))
const { WindowNote } = await import('./WindowNote')

const note = (id: number, over: Partial<Note> = {}): Note => ({ id, kind: `kind-${id}`, icon: 'warn', title: { words: `Title ${id}` }, line: `Line ${id}.`, keys: [], failed: true, ...over })
function draw(notes: Note[], over: Partial<World> = {}) {
  const world = { ready: true, panel: null, me: { self: 'this Mac' }, peers: [], sessions: [], queue: [], ownerSkipped: [], pairing: null, settings: { pairingLocked: false }, dev: { reducedMotion: false }, notes, ...over } as unknown as World
  const html = renderToStaticMarkup(
    <PortalContext value={{ world, dispatch: () => {}, live: newNumbers }}>
      <WindowNote />
    </PortalContext>,
  )
  const plain = (x: string) => x.replace(/<svg.*?<\/svg>/gs, '').replace(/<[^>]+>/g, '').trim()
  const keys = [...html.matchAll(/<button\b([^>]*)>(.*?)<\/button>/gs)].map(([, attrs, inside]) => /aria-label="([^"]*)"/.exec(attrs)?.[1] ?? plain(inside))
  return { html, keys, text: plain(html) }
}

describe('the note in the window', () => {
  it('has its title, its line, its keys and a ×', () => {
    const { text, keys } = draw([{ ...privateNote('Tor Browser', 41), id: 1 }])
    expect(text).toContain('Not sent: it’s marked private')
    expect(text).toContain('“Tor Browser” asks other apps not to share what you copy there. Password managers do the same.')
    expect(keys).toEqual(['Put on Shelf', 'Send anyway', 'Dismiss'])
  })
  it('one at a time; the others wait, and are counted', () => {
    const { text } = draw([note(1), note(2), note(3)])
    expect(text).toContain('Title 1')
    expect(text).not.toContain('Title 2')
    expect(text).toContain('2 more')
    expect(draw([note(1)]).text).not.toContain('more')
  })
  it('what went wrong is said at once to a screen reader, news when there’s a moment', () => {
    expect(draw([note(1)]).html).toContain('role="alert"')
    const news = draw([note(1, { failed: false })]).html
    expect(news).not.toContain('role="alert"')
    expect(news).toContain('role="status"')
  })
  it('without room for a name and what it did, the name gives way', () => {
    const { html, text } = draw([note(1, { title: { name: 'Anna’s laptop', words: 'wants to send' } })])
    expect(text).toContain('Anna’s laptop wants to send')
    expect(html).toMatch(/data-ellipsis="">[^<]*An/)
  })
  it('a title that says it all has no empty line under it', () => {
    expect(draw([note(1, { line: '' })]).html).not.toContain('data-note-line')
  })
  it('nothing to say, or the screen says it: nothing', () => {
    expect(draw([]).text).toBe('')
    const offer = { sessions: [{ id: 't', peer: 'b', direction: 'in', phase: 'offer' }] } as unknown as Partial<World>
    expect(draw([note(1, { kind: 'wants_to_send' })], offer).text).toBe('')
  })
})
