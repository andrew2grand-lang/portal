import { describe, expect, it } from 'vitest'
import { BROWSER_NOTE, PRIVATE_RULE, clipStatus } from './clipboard'
import type { Peer } from './types'

const peer = (name: string, mine: boolean, status: Peer['status'] = 'connected'): Peer =>
  ({ id: name, name, os: 'Windows', short: 'PC', self: 'this PC', kind: 'pc', paired: true, status, incoming: 'ask', clip: { mine, ask: false, to: 'clipboard' } }) as Peer

/* The owner's round (board 2): Clipboard's one status line says who the
   clipboard goes to by itself right now, with Change beside it. */
describe('clipboard status line', () => {
  it('names the computer it goes to, or how many', () => {
    expect(clipStatus([peer('MacBook Air', true)], false)).toEqual({ tone: 'on', words: 'Sharing with MacBook Air' })
    expect(clipStatus([peer('MacBook Air', true), peer('Office PC', true)], false)).toEqual({ tone: 'on', words: 'Sharing with 2 computers' })
    // Only the connected ones count
    expect(clipStatus([peer('MacBook Air', true), peer('Office PC', true, 'unreachable')], false).words).toBe('Sharing with MacBook Air')
  })
  it('says when none of them is connected, and when nothing is shared', () => {
    // Mission 10 §1.3: the same words as the computer's tile, never a word of its own
    expect(clipStatus([peer('MacBook Air', true, 'unreachable')], false)).toEqual({ tone: 'off', words: 'MacBook Air is asleep or off' })
    expect(clipStatus([peer('MacBook Air', true, 'connecting')], false)).toEqual({ tone: 'off', words: 'Connecting to MacBook Air…' })
    expect(clipStatus([peer('MacBook Air', true, 'disconnected')], false)).toEqual({ tone: 'off', words: 'MacBook Air is disconnected' })
    expect(clipStatus([peer('MacBook Air', true, 'unreachable'), peer('Office PC', true, 'unreachable')], false).words).toBe('MacBook Air and Office PC are asleep or off')
    expect(clipStatus([peer('MacBook Air', true, 'unreachable'), peer('Office PC', true, 'connecting')], false).words).toBe('Connecting to Office PC…')
    expect(clipStatus([peer('MacBook Air', false)], false)).toEqual({ tone: 'off', words: 'Not sharing your clipboard' })
  })
  it('a pause says until when', () => {
    expect(clipStatus([peer('MacBook Air', true)], true)).toEqual({ tone: 'waiting', words: 'Paused until Ithmo restarts' })
    expect(clipStatus([peer('MacBook Air', true)], true, new Date(2026, 11, 5, 15, 30).getTime()).words).toBe('Paused until 15:30')
  })
  it('never says “copies”', () => {
    for (const [ps, paused] of [[[peer('A', true)], false], [[peer('A', false)], false], [[peer('A', true, 'unreachable')], false]] as const) {
      expect(clipStatus([...ps], paused).words).not.toMatch(/copies/)
    }
  })
  it('says which browsers mark private windows, as measured (Review 04)', () => {
    expect(BROWSER_NOTE).toMatch(/private window of Edge, Chrome or Firefox/)
    expect(BROWSER_NOTE).toMatch(/may not/)
  })
  it('names what is never sent without guessing', () => {
    expect(PRIVATE_RULE).toMatch(/marks as private/)
    expect(PRIVATE_RULE).not.toMatch(/detect/i)
  })
})
