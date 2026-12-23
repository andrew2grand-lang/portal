// The preview's handle (Mission 11 §1.4): what happens to a transfer, in the order the real core says
// it (crates/portal-core: transfer/shown.rs, node/xfer.rs, resume.rs, next.rs). The frame test is only
// worth something if these are the core's own steps.
import { describe, expect, it } from 'vitest'
import type { CorePeer, CoreSnapshot, CoreTransfer } from '../core/bridge'
import { mockHandle } from './mockHandle'

const peer = (id: string, over: Partial<CorePeer> = {}) => ({ id: id as CorePeer['id'], name: `Computer ${id}`, paired: true, online: true, link: 'wifi', reach: null, addr: '192.168.1.31:47920', ...over }) as CorePeer
const transfer = (over: Partial<CoreTransfer> = {}) =>
  ({ id: 't1', direction: 'out', peerId: 'b', peerName: 'Computer b', phase: 'running', bytes: 40, totalBytes: 100, fileCount: 3, stalled: false, resuming: false, shown: 'moving', pausedBy: null, pausedSinceMs: null, result: null, ...over }) as CoreTransfer

/** The handle on a made-up core: every snapshot it pushes, and no waiting */
function setUp(start: Partial<CoreSnapshot> = {}) {
  let snap = { me: { addresses: [{ label: 'Wi-Fi', address: '192.168.1.24' }] }, peers: [peer('b'), peer('c')], transfers: [transfer()], next: [], clipNotice: null, ...start } as unknown as CoreSnapshot
  const seen: CoreSnapshot[] = []
  const push = (next: CoreSnapshot) => {
    snap = next
    seen.push(next)
  }
  const handle = mockHandle({ snap: () => snap, push, transfer: (over) => transfer({ bytes: 0, ...over }) }, async () => {})
  /** "paused reconnecting · connecting": the transfer's phase and what it shows, then how its computer is */
  const said = (id = 't1') =>
    seen.map((s) => {
      const t = s.transfers.find((x) => x.id === id)
      const p = s.peers.find((x) => x.id === (t?.peerId ?? 'b'))
      return `${t ? [t.phase, t.shown, t.stalled && 'quiet', t.resuming && 'checking'].filter(Boolean).join(' ') : 'none'} · ${p?.online ? 'online' : p?.reach?.state}`
    })
  return { handle, seen, said, snap: () => snap }
}

describe('the connection goes', () => {
  it('two quiet seconds, then its link closes and the transfer is held', async () => {
    const { handle, said, snap } = setUp()
    await handle.drop()
    expect(said()).toEqual(['running reconnecting quiet · online', 'paused reconnecting · connecting'])
    // the core never says a link that's gone is quiet, and says since when it's held
    expect(snap().transfers[0].stalled).toBe(false)
    expect(snap().transfers[0].pausedSinceMs).toBeTypeOf('number')
  })
  it('a minute later it says it’s still looking', async () => {
    const { handle, said } = setUp()
    await handle.drop('looking')
    expect(said()).toEqual(['running reconnecting quiet · online', 'paused reconnecting · connecting', 'paused looking · unreachable'])
  })
  it('it said goodbye: asleep at once', async () => {
    const { handle, said } = setUp()
    await handle.drop('asleep')
    expect(said()).toEqual(['paused asleep · connecting'])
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
    const { handle, seen, said, snap } = setUp()
    await handle.drop()
    seen.length = 0
    await handle.back()
    expect(said()).toEqual(['paused reconnecting · online', 'running reconnecting · online', 'running moving · online'])
    expect(snap().transfers[0]).toMatchObject({ pausedSinceMs: null, resuming: false, stalled: false })
  })
  it('receiving: it checks what it has first', async () => {
    const { handle, seen, said } = setUp({ transfers: [transfer({ direction: 'in' })] })
    await handle.drop('looking')
    seen.length = 0
    await handle.back()
    expect(said()).toEqual(['paused looking checking · online', 'running looking · online', 'running moving · online'])
  })
  it('the network is back: every computer that was there is again', async () => {
    const { handle, snap } = setUp({ peers: [peer('b'), peer('c'), peer('d', { online: false })] })
    await handle.drop('offline')
    await handle.back()
    expect(snap().peers.map((p) => p.online)).toEqual([true, true, false])
    expect(snap().me.addresses).toHaveLength(1)
  })
  it('a person’s pause stays one', async () => {
    const { handle, said } = setUp({ transfers: [transfer({ phase: 'paused', shown: 'paused_here', pausedBy: 'here' })] })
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

describe('one ends, the next begins', () => {
  const next = [{ id: 7, peerId: 'b', peerName: 'Computer b', names: ['notes.txt'], folders: 0, waitingForPaused: false }] as CoreSnapshot['next']
  it('done; then what waited for that computer is offered, and it takes it by itself', async () => {
    const { handle, seen, snap } = setUp({ next })
    await handle.finish()
    expect(seen.map((s) => [s.transfers.map((t) => t.phase).join('+'), s.next.length].join(' '))).toEqual(['done 1', 'offered 0', 'running 0'])
    expect(snap().transfers[0].id).not.toBe('t1')
  })
  it('nothing waits: it’s done, and that’s all', async () => {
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
