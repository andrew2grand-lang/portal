import { describe, expect, it } from 'vitest'
import { transferId } from './ids'
import type { Panel, Peer, Session, World } from './types'
import { askedNow, looksForComputers, receivedIds, receivedWaits, showsReceived, shownSessions, viewFor } from './views'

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

/* Mission 12, item 10: a delivery that's done shows, whatever page is open. Before, an open page always won. That it
   waits for somebody who types, and that Done leads back to the page as it was: scripts/received.mjs */
describe('a delivery that’s done, with a page open', () => {
  const PAGES: Panel[] = ['settings', 'about', 'advanced', 'clipboard', 'shelf', 'help', 'details', 'history', 'doctor', 'connect', 'add']
  const one = (id: string, over: Partial<Session> = {}) => ({ id: transferId(id.padStart(16, '0')), peer: 'a', direction: 'in', phase: 'done', items: [], ...over }) as unknown as Session
  const at = (panel: Panel | null, sessions: Session[], more: Partial<World> = {}) => world({ peers: [peer('connected', true)], panel, sessions, ...more })
  it.each(PAGES)('%s: Received is to be shown', (panel) => {
    expect(viewFor(at(panel, [one('1')]))).toBe(panel)
    expect(receivedWaits(at(panel, [one('1')]))).toBe(true)
  })
  // (the review of Mission 12: with another one under way it was shown nowhere, and nothing said so)
  it.each(PAGES)('%s, while another transfer goes on: it comes all the same, and only it, until it’s put away', (panel) => {
    const [done, going] = [one('1'), one('2', { phase: 'transfer', direction: 'out' })]
    expect(receivedWaits(at(panel, [done, going]))).toBe(true)
    const over = at(null, [done, going], { back: panel })
    expect([viewFor(over), shownSessions(over)]).toEqual(['session', [done]])
    // …but for somebody who asks something meanwhile: that first. (Who asked before that waits where it was: behind the
    // page. The second look: it kept what had arrived from being shown at all)
    const asks = one('3', { phase: 'offer' })
    expect(shownSessions(at(null, [done, going, asks], { back: panel }))).toContain(asks)
    expect(shownSessions(at(null, [done, going, asks], { back: panel, asked: [asks.id] }))).toEqual([done])
    expect([askedNow(at(panel, [done, going, asks])), askedNow(at(panel, [done, going]))]).toEqual([[asks.id], []])
    // On the Send page the other one keeps the screen
    expect([viewFor(at(null, [done, going])), showsReceived(at(null, [done, going]))]).toEqual(['session', false])
    expect(shownSessions(at(null, [done, going]))).toEqual([going])
    // (a note says it there, and its Show brings Received up)
    expect(showsReceived(at(null, [done, going], { back: 'send' }))).toBe(true)
  })
  it('it’s known as long as it’s there, on screen or not: what was there before is never news', () => {
    const done = one('1')
    for (const w of [at(null, [done]), at('settings', [done]), at('settings', [done, one('2', { phase: 'transfer', direction: 'out' })])]) expect(receivedIds(w)).toEqual([done.id])
  })
  it('not over a pairing; nor what was sent, or failed', () => {
    expect(receivedWaits(at('settings', [one('1')], { pairing: {} as World['pairing'] }))).toBe(false)
    expect(receivedWaits(at('settings', [one('1', { direction: 'out' })]))).toBe(false)
    expect(receivedWaits(at('settings', [one('1', { phase: 'failed' })]))).toBe(false)
    expect(receivedWaits(at(null, [one('1')])), 'no page is open: it shows by itself').toBe(false)
  })
  it('it shows, with the page behind it, also when files wait on the send list', () => {
    const queue = [{ path: '/a', name: 'a', kind: 'file' }] as World['queue']
    expect(viewFor(at(null, [one('1')], { back: 'settings', queue }))).toBe('session')
    // (on the Send page itself the list stays, as before)
    expect(viewFor(at(null, [one('1')], { queue }))).toBe('idle')
    expect([showsReceived(at(null, [one('1')], { queue })), showsReceived(at(null, [one('1')], { queue, back: 'send' }))]).toEqual([false, true])
    expect(viewFor(at(null, [], { back: 'settings', queue }))).toBe('idle')
  })
})
