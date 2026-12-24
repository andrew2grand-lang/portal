import { describe, expect, it } from 'vitest'
import type { World } from './types'
import { screenName } from './views'

const world = (w: Partial<World>) => ({ ready: true, sessions: [], queue: [], peers: [], ownerSkipped: [], ...w }) as unknown as World
const session = (over: object) => ({ id: 's', direction: 'in', phase: 'transfer', peerName: 'Desk PC', items: [{ name: 'secret.pdf' }], ...over })

describe('the page that stands in the log (Mission 11 §12.7)', () => {
  it('is the page, and for a transfer which way and how far', () => {
    expect(screenName(world({ panel: 'settings' }))).toBe('settings')
    expect(screenName(world({ sessions: [session({})] as never }))).toBe('session: in transfer')
  })

  it('never says who, or which files', () => {
    const name = screenName(world({ sessions: [session({}), session({ id: 't', phase: 'done' })] as never }))
    expect(name).not.toMatch(/Desk|secret/)
  })
})
