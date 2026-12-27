// The preview's handle (Mission 11 §1.4): what happens to a transfer, in the order the real core says
// it (crates/portal-core: transfer/shown.rs, node/xfer.rs, resume.rs, next.rs). The frame test is only
// worth something if these are the core's own steps.
import { describe, expect, it } from 'vitest'
import type { CorePeer, CoreSnapshot, CoreTransfer } from '../core/bridge'
import { mockHandle } from './mockHandle'

const peer = (id: string, over: Partial<CorePeer> = {}) => ({ id: id as CorePeer['id'], name: `Computer ${id}`, paired: true, online: true, link: 'wifi', reach: null, addr: '192.168.1.31:47920', ...over }) as CorePeer
const transfer = (over: Partial<CoreTransfer> = {}) =>
  ({ id: 't1', direction: 'out', peerId: 'b', peerName: 'Computer b', phase: 'running', bytes: 40, totalBytes: 100, items: [], fileCount: 3, shown: 'moving', unanswered: false, result: null, ...over }) as unknown as CoreTransfer

/** The handle on a made-up core: every snapshot it pushes, and no waiting */
function setUp(start: Partial<CoreSnapshot> = {}) {
  let snap = { me: { addresses: [{ label: 'Wi-Fi', address: '192.168.1.24' }] }, peers: [peer('b'), peer('c')], transfers: [transfer()], next: [], ...start } as unknown as CoreSnapshot
  const seen: CoreSnapshot[] = []
  const push = (next: CoreSnapshot) => {
    snap = next
    seen.push(next)
  }
  const holds = (name: string) => ({ name, folder: false, bytes: 10, files: 1 })
  const handle = mockHandle({ snap: () => snap, push, holds, transfer: (over) => transfer({ bytes: 0, ...over }), note: () => {}, copied: () => 1, refuse: () => {} }, async () => {})
  /** "paused reconnecting · connecting": the transfer's phase and what it shows, then how its computer is */
  const said = (id = 't1') =>
    seen.map((s) => {
      const t = s.transfers.find((x) => x.id === id)
      const p = s.peers.find((x) => x.id === (t?.peerId ?? 'b'))
      return `${t ? [t.phase, t.shown].filter(Boolean).join(' ') : 'none'} · ${p?.online ? 'online' : p?.reach?.state}`
    })
  return { handle, seen, said, snap: () => snap }
}

describe('the connection goes', () => {
  it('two quiet seconds, then its link closes and the transfer is held', async () => {
    const { handle, said } = setUp()
    await handle.drop()
    expect(said()).toEqual(['running reconnecting · online', 'paused reconnecting · connecting'])
  })
  it('ten seconds later it’s at rest', async () => {
    const { handle, said } = setUp()
    await handle.drop('looking')
    expect(said()).toEqual(['running reconnecting · online', 'paused reconnecting · connecting', 'paused looking · unreachable'])
  })
  it.each(['asleep', 'closed'] as const)('it said goodbye: %s at once', async (as) => {
    const { handle, said } = setUp()
    await handle.drop(as)
    expect(said()).toEqual([`paused ${as} · connecting`])
  })
  it('this computer has no network: every computer is gone, and so are its own addresses', async () => {
    const { handle, said, snap } = setUp()
    await handle.drop('offline')
    // its links close at once; the words come after two seconds
    expect(said()).toEqual(['paused moving · connecting', 'paused offline · connecting'])
    expect(snap().peers.every((p) => !p.online)).toBe(true)
    expect(snap().me.addresses).toEqual([])
  })
  it('a new link within two seconds: nothing is said at all', async () => {
    const { handle, said } = setUp()
    await handle.blip()
    expect(said()).toEqual(['paused moving · connecting', 'paused moving · online', 'running moving · online'])
  })
})

describe('…and is back', () => {
  it('sending: it goes on, and says so once bytes have come for half a second', async () => {
    const { handle, seen, said } = setUp()
    await handle.drop()
    seen.length = 0
    await handle.back()
    expect(said()).toEqual(['paused reconnecting · online', 'running reconnecting · online', 'running moving · online'])
  })
  it('receiving: the same', async () => {
    const { handle, seen, said } = setUp({ transfers: [transfer({ direction: 'in' })] })
    await handle.drop('looking')
    seen.length = 0
    await handle.back()
    expect(said()).toEqual(['paused looking · online', 'running looking · online', 'running moving · online'])
  })
  it('the network is back: every computer that was there is again', async () => {
    const { handle, snap } = setUp({ peers: [peer('b'), peer('c'), peer('d', { online: false })] })
    await handle.drop('offline')
    await handle.back()
    expect(snap().peers.map((p) => p.online)).toEqual([true, true, false])
    expect(snap().me.addresses).toHaveLength(1)
  })
  it('a person’s pause stays one', async () => {
    const { handle, said } = setUp({ transfers: [transfer({ phase: 'paused', shown: 'paused_here' })] })
    await handle.drop()
    await handle.back()
    expect(new Set(said().map((s) => s.split(' · ')[0]))).toEqual(new Set(['paused paused_here']))
  })
})

describe('how a case begins', () => {
  it('a long transfer, so far along as before: it doesn’t end while somebody looks', () => {
    const { handle, snap } = setUp()
    handle.long()
    const { bytes, totalBytes } = snap().transfers[0]
    expect(bytes / totalBytes).toBeCloseTo(0.4)
    // the mock moves 64 MB a second
    expect((totalBytes - bytes) / 64e6).toBeGreaterThan(300)
  })
  it('…and so are the ones that start after it, which have only just begun: their number doesn’t get another digit while it’s looked at', async () => {
    const { handle, snap } = setUp()
    handle.long()
    await handle.join()
    expect(snap().transfers.map((t) => [t.peerId, t.phase, Math.floor((t.bytes / t.totalBytes) * 100)])).toEqual([['b', 'running', 40], ['c', 'running', 1]])
    expect(snap().transfers[1].totalBytes).toBe(snap().transfers[0].totalBytes)
  })
  it('the core can say the same again: news, with nothing new in it', () => {
    const { handle, seen, snap } = setUp()
    const before = snap()
    handle.renew()
    expect(seen).toHaveLength(1)
    expect(snap()).toEqual(before)
    expect(snap()).not.toBe(before)
  })
  it('only the computer of the transfer under way is ticked', () => {
    const { handle, snap } = setUp()
    handle.tickOnly()
    expect(snap().me.sendTo).toEqual(['b'])
  })
})

// Mission 11 §3.2 (node/join.rs)
describe('what was added to a send', () => {
  const next = [{ id: 7, peerId: 'b', peerName: 'Computer b', names: ['notes.txt'], folders: 0, waitingForPaused: false }] as unknown as CoreSnapshot['next']
  const adds = { totalBytes: 110, fileCount: 4, added: { items: 1, files: 1, bytes: 10, asks: false } }
  it('joins it: the same transfer goes on, with more in it', async () => {
    const { handle, seen, snap } = setUp({ next, transfers: [transfer(adds)] })
    await handle.joins()
    expect(seen).toHaveLength(1)
    expect(snap().next).toEqual([])
    expect(snap().transfers[0]).toMatchObject({ id: 't1', phase: 'running', added: null, bytes: 100, totalBytes: 110, items: [{ name: 'notes.txt' }] })
  })
  it('or follows it: nothing says done in between, and the next one knows what went before', async () => {
    const { handle, seen, snap } = setUp({ next, transfers: [transfer(adds)] })
    await handle.follows()
    expect(seen.map((s) => s.transfers.map((t) => `${t.phase} ${t.bytes}`).join('+'))).toEqual(['running 100', 'offered 0', 'running 0'])
    expect(snap().transfers[0]).toMatchObject({ direction: 'out', totalBytes: 10, earlier: { items: 0, files: 3, bytes: 100 } })
    expect(snap().transfers[0].id).not.toBe('t1')
  })
  it('the receiving side, which is only told how much more there is, goes through the same', async () => {
    const { handle, snap } = setUp({ transfers: [transfer({ ...adds, direction: 'in' })] })
    await handle.follows()
    expect(snap().transfers[0]).toMatchObject({ direction: 'in', phase: 'running', earlier: { bytes: 100 } })
  })
  it('there’s nothing to join when nothing was added', async () => {
    await expect(setUp().handle.joins()).rejects.toThrow('Nothing was added')
  })
})

describe('one ends, a second computer joins', () => {
  it('it’s done, and that’s all', async () => {
    const { handle, seen, snap } = setUp()
    await handle.finish()
    expect(seen).toHaveLength(1)
    expect(snap().transfers[0]).toMatchObject({ phase: 'done', shown: null, bytes: 100, result: { files: 3, bytes: 100 } })
  })
  it('a second computer joins, and leaves again', async () => {
    const { handle, seen, snap } = setUp()
    await handle.join()
    expect(seen.map((s) => s.transfers.map((t) => `${t.peerId} ${t.phase}`).join(', '))).toEqual(['b running, c offered', 'b running, c running'])
    await handle.finish('c' as CorePeer['id'])
    expect(snap().transfers.map((t) => `${t.peerId} ${t.phase}`)).toEqual(['b running', 'c done'])
  })
  it('every computer of yours has the clipboard’s question to ask; one that isn’t paired has none', () => {
    const clip = { mine: false, ask: false, to: 'clipboard' as const }
    const { handle, snap } = setUp({ peers: [peer('b', { clip }), peer('c', { clip }), peer('d', { clip: null, paired: false })] })
    handle.asks()
    expect(snap().peers.map((p) => p.clip?.ask)).toEqual([true, true, undefined])
  })
  it('says what’s missing instead of doing nothing', async () => {
    const { handle } = setUp({ transfers: [] })
    await expect(handle.drop()).rejects.toThrow('no transfer')
    await expect(handle.finish()).rejects.toThrow('no transfer')
  })
})
