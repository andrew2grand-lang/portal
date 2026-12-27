import { describe, expect, it } from 'vitest'
import type { Peer, World } from './types'
import { looksForComputers } from './views'

const peer = (status: Peer['status'], paired: boolean) => ({ id: 'a', name: 'Desk PC', paired, status, yours: true }) as Peer
const world = (w: Partial<World>) => ({ ready: true, sessions: [], queue: [], peers: [], ownerSkipped: [], ...w }) as unknown as World

/* Mission 11 §2.3: every address on the network is asked only while someone
   is looking at one of these screens */
describe('is someone looking for computers?', () => {
  it('yes on Looking for your computers, with and without someone found, and on Pair another computer', () => {
    expect(looksForComputers(world({}))).toBe(true)
    expect(looksForComputers(world({ peers: [peer('nearby', false)], focus: peer('nearby', false) }))).toBe(true)
    expect(looksForComputers(world({ peers: [peer('connected', true)], panel: 'add' }))).toBe(true)
  })
  it('no anywhere else, whatever the paired computer is doing', () => {
    expect(looksForComputers(world({ ready: false }))).toBe(false)
    for (const status of ['connected', 'connecting', 'unreachable', 'disconnected'] as const) {
      expect(looksForComputers(world({ peers: [peer(status, true)] })), status).toBe(false)
    }
    expect(looksForComputers(world({ panel: 'settings' }))).toBe(false)
    expect(looksForComputers(world({ panel: 'connect' })), 'the address is typed there').toBe(false)
  })
})
