import { describe, expect, it } from 'vitest'
import { BROWSER_NOTE, PRIVATE_RULE, SYNC_RULE, syncStatus, syncTone } from './clipboard'
import type { Peer } from './types'

const peer = (name: string, mine: boolean, status: Peer['status'] = 'connected'): Peer =>
  ({ id: name, name, os: 'Windows', short: 'PC', self: 'this PC', kind: 'pc', paired: true, status, incoming: 'ask', clip: { mine, ask: false, to: 'clipboard' } }) as Peer

/* Mission 08 §2.6 replaced the two-sided consent: each computer has one
   switch per paired computer, "Send my copies to <device>", and nothing
   waits for the other side. */
describe('clipboard sync wording', () => {
  it('says where this computer’s copies go, plainly', () => {
    expect(syncStatus([peer('MacBook Air', true)], false)).toBe('Sending your copies to MacBook Air')
    expect(syncStatus([peer('MacBook Air', false)], false)).toBe('Not sending your copies anywhere')
  })
  it('with three or more computers, says how many of them get copies', () => {
    expect(syncStatus([peer('MacBook Air', true), peer('Andrey’s PC', false)], false)).toBe('Sending your copies to 1 of 2 computers')
    expect(syncStatus([peer('MacBook Air', true), peer('Andrey’s PC', true)], false)).toBe('Sending your copies to MacBook Air and Andrey’s PC')
  })
  it('a pause says until when', () => {
    expect(syncStatus([peer('MacBook Air', true)], true)).toBe('Paused until Ithmo restarts')
    expect(syncStatus([peer('MacBook Air', true)], true, new Date(2026, 11, 5, 15, 30).getTime())).toBe('Paused until 15:30')
  })
  it('colours the dot for meaning: on, paused, off', () => {
    expect(syncTone([peer('MacBook Air', true)], false)).toBe('on')
    expect(syncTone([peer('MacBook Air', true, 'unreachable')], false)).toBe('away')
    expect(syncTone([peer('MacBook Air', true)], true)).toBe('waiting')
    expect(syncTone([peer('MacBook Air', false)], false)).toBe('off')
  })
  it('the rule says each computer decides only what it sends', () => {
    expect(SYNC_RULE).toMatch(/only what it sends/)
    expect(SYNC_RULE).not.toMatch(/both/i)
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
