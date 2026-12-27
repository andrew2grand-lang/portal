/* Mission 10 §1.3: one state for each computer drives every place it is shown
   (tile, Clipboard line, the Send screen's line, the Waiting card, Settings), and
   two places never use different words for it. The owner met "Asleep or off" on
   a tile, "Connecting…" in the middle of the window and "Not connected" on the
   Clipboard screen for the same moment. */
import { describe, expect, it } from 'vitest'
import { clipStatus } from './clipboard'
import { nothingWhy } from '../window/stage/Idle'
import { peerState, statusWord } from '../window/deviceWords'
import { waitingLine } from '../window/deviceWords'
import type { Peer, Session, World } from './types'

const peer = (status: Peer['status']): Peer =>
  ({ id: 'a', name: 'Desk PC', os: 'Windows', short: 'PC', self: 'this PC', kind: 'pc', paired: true, status, incoming: 'ask', clip: { mine: true, ask: false, to: 'clipboard' } }) as Peer
const world = (p: Peer) => ({ peers: [p], sessions: [], pairing: undefined }) as unknown as World

/** Everything the window says about this computer's connection, in one list */
function saysAbout(status: Peer['status']): string[] {
  const p = peer(status)
  return [
    statusWord(p),
    peerState(world(p), p).word,
    clipStatus([p], false).words,
    nothingWhy([p]),
    ...(status === 'unreachable' ? [waitingLine([p.name])] : []),
  ]
}

// Mission 11 §2.8: while something is under way with it, its tile speaks of that, in the table's words
describe('a computer something is under way with', () => {
  const says = (over: Partial<Session>, status: Peer['status'] = 'unreachable') => {
    const p = peer(status)
    const session = { peer: p.id, direction: 'out', phase: 'paused', payload: { items: [], totalBytes: 0 }, ...over } as unknown as Session
    return peerState({ ...world(p), me: { self: 'this Mac' }, sessions: [session] } as unknown as World, p)
  }
  it('says how that goes, not that it’s asleep or connecting', () => {
    expect(says({ shown: 'reconnecting' })).toEqual({ word: 'Reconnecting', presence: 'warn' })
    expect(says({ shown: 'reconnecting' }, 'connecting').word).toBe('Reconnecting')
    expect(says({ shown: 'paused_there' }, 'connected')).toEqual({ word: 'Paused', presence: 'warn' })
    expect(says({ phase: 'transfer', shown: 'moving' }, 'connected')).toEqual({ word: 'Sending', presence: 'active' })
    expect(says({ phase: 'offer', direction: 'in' }, 'connected')).toEqual({ word: 'Wants to send', presence: 'warn' })
  })
  it('is asleep only where it said so itself', () => {
    expect(says({ shown: 'asleep' }).word).toBe('Asleep or off')
    expect(says({ shown: 'looking' }).word).toBe('Reconnecting')
  })
  it('what’s over says nothing any more', () => {
    expect(says({ phase: 'done', shown: undefined }).word).toBe('Asleep or off')
  })
})

describe('one computer, one word, everywhere', () => {
  it('asleep or off is never also "connecting" or "not connected"', () => {
    for (const line of saysAbout('unreachable')) {
      expect(line, line).not.toMatch(/connecting|not connected/i)
    }
    // and each place says it
    const [word, tile, clip, why] = saysAbout('unreachable')
    expect(word).toBe('Asleep or off')
    expect(tile).toBe('Asleep or off')
    expect(clip).toMatch(/asleep or off/i)
    expect(why).toMatch(/Open Ithmo on Desk PC/)
  })
  it('connecting is never also "asleep or off" or "not connected"', () => {
    for (const line of saysAbout('connecting')) {
      expect(line, line).not.toMatch(/asleep|not connected/i)
    }
    const [word, tile, clip, why] = saysAbout('connecting')
    expect(word).toBe('Connecting…')
    expect(tile).toBe('Connecting…')
    expect(clip).toMatch(/connecting/i)
    expect(why).toMatch(/connecting/i)
  })
  it('the other states keep one vocabulary too', () => {
    expect(saysAbout('disconnected').slice(0, 3).every((l) => /disconnected/i.test(l))).toBe(true)
  })
})
