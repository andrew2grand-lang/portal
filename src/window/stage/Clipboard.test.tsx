/* Clipboard's page as the window would first draw it: Send clipboard, which never goes away (Mission 12,
   item 18), and Recent, whose rows know whether they're on the Shelf (item 28). What a press on a row does
   is scripts/clip-recent.mjs's; where things stand, overlap.mjs's. */
import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, it, vi } from 'vitest'
import { PortalContext } from '../../engine/context'
import { clipId, deviceId, shelfId } from '../../engine/ids'
import type { ClipItem, Peer, Session, World } from '../../engine/types'

vi.mock('@tauri-apps/api/core', () => ({ invoke: () => Promise.resolve(null) }))
const { ClipboardView } = await import('./Clipboard')
const { WindowContext } = await import('../WindowContext')

const [PC, STUDIO] = ['b', 'c'].map((x) => deviceId(x.repeat(32)))
const peer = (id: Peer['id'], name: string, status: Peer['status']) => ({ id, name, os: 'windows', status, paired: true, yours: true, clip: { mine: true, ask: false } }) as unknown as Peer
const sends = (id: Peer['id'], direction: 'in' | 'out') => ({ id: '1', peer: id, direction, phase: 'transfer' }) as unknown as Session
const clip = (n: number, over: Partial<ClipItem> = {}): ClipItem => ({ id: clipId(n), from: 'Desk PC', fromId: PC, at: Date.now(), kind: 'text', summary: 'text, 12 bytes', preview: '“Meeting moved”', copyable: true, pasted: true, private: false, ...over })

function draw(world: { peers?: Peer[]; sessions?: Session[]; items?: ClipItem[] }) {
  const { peers = [], sessions = [], items = [] } = world
  const portal = {
    world: { me: { id: 'a', self: 'this Mac' }, peers, sessions, target: peers.map((p) => p.id), clipboard: { items, sync: true }, dev: { reducedMotion: false } } as unknown as World,
    dispatch: () => {},
    live: () => ({}) as never,
  }
  const html = renderToStaticMarkup(
    <PortalContext value={portal}>
      <WindowContext value="mac">
        <ClipboardView />
      </WindowContext>
    </PortalContext>,
  )
  const text = html.replace(/<svg.*?<\/svg>/gs, '').replace(/<[^>]+>/g, '\n').replace(/&#x27;/g, "'").replace(/\n+/g, '\n')
  const keys = [...html.matchAll(/<button\b([^>]*)>(.*?)<\/button>/gs)].map(([, attrs, inside]) => ({
    name: /aria-label="([^"]*)"/.exec(attrs)?.[1] ?? inside.replace(/<svg.*?<\/svg>/gs, '').replace(/<[^>]+>/g, '').trim(),
    off: /\bdisabled\b/.test(attrs),
    pressed: /aria-pressed="(\w+)"/.exec(attrs)?.[1],
    expanded: /aria-expanded="(\w+)"/.exec(attrs)?.[1],
    why: /aria-describedby="([^"]*)"/.exec(attrs)?.[1],
  }))
  const send = keys.find((k) => k.name === 'Send clipboard')
  return { html, text, keys, send, why: send?.why ? new RegExp(`id="${send.why}"[^>]*>([^<]*)<`).exec(html)?.[1].replace(/&#x27;/g, "'") : undefined }
}

describe('Send clipboard is never gone (Mission 12, item 18)', () => {
  it('during a send and during a delivery it’s there, and can be pressed: the clipboard doesn’t wait for a transfer', () => {
    for (const direction of ['out', 'in'] as const) {
      const { send } = draw({ peers: [peer(PC, 'Desk PC', 'connected')], sessions: [sends(PC, direction)] })
      expect(send, direction).toMatchObject({ off: false })
    }
  })
  it('with nowhere to go it’s grey, and says why', () => {
    const away = draw({ peers: [peer(PC, 'Desk PC', 'unreachable')] })
    expect(away.send).toMatchObject({ off: true })
    expect(away.why).toBe('Desk PC wasn’t found.')
    // As the tile says it (item 12)
    for (const [why, says] of [['asleep', 'Desk PC is asleep.'], ['closed', 'Ithmo is closed on Desk PC.'], ['other_network', 'Desk PC is on another network.']] as const)
      expect(draw({ peers: [{ ...peer(PC, 'Desk PC', 'unreachable'), why }] }).why, why).toBe(says)
    const both = draw({ peers: [peer(PC, 'Desk PC', 'unreachable'), peer(STUDIO, 'Studio iMac', 'unreachable')] })
    expect(both.why).toBe('None of the ticked computers is connected right now.')
    const nobody = draw({ peers: [] })
    expect(nobody.send).toMatchObject({ off: true })
    expect(nobody.why).toBe('Pair with your other computer first.')
  })
  it('a computer that’s just come back can be pressed for before its tile says so (item 21)', () => {
    const { send, why } = draw({ peers: [{ ...peer(PC, 'Desk PC', 'unreachable'), arriving: true }] })
    expect(send).toMatchObject({ off: false })
    // (…and until that says so, nothing else does: `arriving.test.tsx`)
    expect(why).toBe('Desk PC wasn’t found.')
  })
  it('says what to do with copied files, which never go by themselves (item 19)', () => {
    expect(draw({ peers: [peer(PC, 'Desk PC', 'connected')] }).text).toContain('Copied files go with Send clipboard.')
    expect(draw({ peers: [peer(PC, 'Desk PC', 'unreachable')] }).text).not.toContain('Copied files')
  })
  it('one of two is there: it goes to that one', () => {
    const { send } = draw({ peers: [peer(PC, 'Desk PC', 'connected'), peer(STUDIO, 'Studio iMac', 'unreachable')], sessions: [sends(PC, 'out')] })
    expect(send).toMatchObject({ off: false })
  })
})

describe('Recent (Mission 12, item 28)', () => {
  const recent = (items: ClipItem[]) => draw({ peers: [peer(PC, 'Desk PC', 'connected')], items })
  it('a row is a key that opens it, closed at first; Copy and the bookmark are keys of their own', () => {
    const { keys } = recent([clip(1)])
    expect(keys.find((k) => k.name === 'Open this item')).toMatchObject({ expanded: 'false' })
    expect(keys.map((k) => k.name)).toEqual(expect.arrayContaining(['Keep on Shelf', 'Copy']))
  })
  it('the bookmark is filled once it’s on the Shelf, and says so', () => {
    const { keys, html } = recent([clip(1, { shelfId: shelfId('d'.repeat(32)) }), clip(2)])
    expect(keys.filter((k) => /Shelf/.test(k.name)).map((k) => [k.name, k.pressed])).toEqual([
      ['On the Shelf', 'true'],
      ['Keep on Shelf', 'false'],
    ])
    expect(html.match(/data-kept=""/g)).toHaveLength(1)
  })
  it('a picture opens too, and has no bookmark: the Shelf keeps text', () => {
    const { keys } = recent([clip(1, { kind: 'image', preview: 'An image, 1280 × 853' })])
    expect(keys.find((k) => k.name === 'Open this item')).toMatchObject({ expanded: 'false' })
    expect(keys.some((k) => /Shelf/.test(k.name))).toBe(false)
  })
  it('one that isn’t kept any more has nothing to open or copy', () => {
    const { keys } = recent([clip(1, { copyable: false })])
    expect(keys.some((k) => /^Open this|^Copy$/.test(k.name))).toBe(false)
  })
})
