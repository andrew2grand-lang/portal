/* Mission 10 §1.3: one state for each computer drives every place it is shown
   (tile, Clipboard line, the Send screen's line, the Waiting card, Settings), and
   two places never use different words for it. The owner met "Asleep or off" on
   a tile, "Connecting…" in the middle of the window and "Not connected" on the
   Clipboard screen for the same moment. */
import { describe, expect, it } from 'vitest'
import { clipStatus } from './clipboard'
import { helpTopics } from './help'
import { nothingWhy } from '../window/stage/Idle'
import { peerState, statusWord } from '../window/deviceWords'
import { waitingLine } from '../window/deviceWords'
import type { Away, Peer, Session, World } from './types'

const peer = (status: Peer['status'], why?: Away): Peer =>
  ({ id: 'a', name: 'Desk PC', os: 'Windows', short: 'PC', self: 'this PC', kind: 'pc', paired: true, status, why, incoming: 'ask', clip: { mine: true, ask: false, to: 'clipboard' } }) as Peer
const world = (p: Peer) => ({ peers: [p], sessions: [], pairing: undefined }) as unknown as World

/** Everything the window says about this computer's connection, in one list */
function saysAbout(status: Peer['status'], why?: Away): string[] {
  const p = peer(status, why)
  return [
    statusWord(p),
    peerState(world(p), p).word,
    clipStatus([p], false).words,
    nothingWhy([p]),
    ...(status === 'unreachable' ? [waitingLine([p])] : []),
  ]
}

// Mission 11 §2.8: while something is under way with it, its tile speaks of that, in the table's words
describe('a computer something is under way with', () => {
  const says = (over: Partial<Session>, status: Peer['status'] = 'unreachable', why?: Away) => {
    const p = peer(status, why)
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
    expect(says({ shown: 'asleep' }).word).toBe('Asleep')
    expect(says({ shown: 'looking' }).word).toBe('Not found')
  })
  it('what’s over says nothing any more', () => {
    expect(says({ phase: 'done', shown: undefined }).word).toBe('Not found')
  })
  it('says the same as without a transfer, for each reason it isn’t there', () => {
    for (const [shown, why] of [['asleep', 'asleep'], ['closed', 'closed'], ['other_network', 'other_network'], ['looking', 'not_found']] as const) {
      expect(says({ shown }).word, why).toBe(statusWord(peer('unreachable', why)))
    }
  })
})

describe('one computer, one word, everywhere', () => {
  // Mission 12 §12: each time the right word in every place, and "asleep" and "closed there" only where it said so
  it.each([
    ['asleep', 'Asleep', /asleep/i],
    ['closed', 'Ithmo is closed there', /Ithmo is closed/],
    ['other_network', 'On another network', /on another network/i],
    ['not_found', 'Not found', /not found|wasn’t found/i],
  ] as const)('%s: the same everywhere', (why, word, said) => {
    const [short, tile, clip, advice, card] = saysAbout('unreachable', why)
    expect([short, tile]).toEqual([word, word])
    expect(clip).toMatch(said)
    expect(card).toMatch(said)
    // (the reason's own words there, too: it said "Open Ithmo on Desk PC" whatever the reason was)
    expect(advice).toBe(card)
    for (const line of [short, tile, clip, card]) expect(line, line).not.toMatch(/connecting|not connected/i)
    if (why !== 'asleep') expect([short, tile, clip].join(), why).not.toMatch(/asleep/i)
    if (why !== 'closed') expect([short, tile, clip, card].join(), why).not.toMatch(/closed/i)
    // …and Help explains it under the same word
    for (const side of ['mac', 'win'] as const) expect(JSON.stringify(helpTopics(side))).toContain(`“${word}”`)
  })
  it('connecting is never also "not found" or "not connected"', () => {
    for (const line of saysAbout('connecting')) {
      expect(line, line).not.toMatch(/asleep|not found|not connected/i)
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
