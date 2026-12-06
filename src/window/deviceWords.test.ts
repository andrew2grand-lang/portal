import { describe, expect, it } from 'vitest'
import { statusWord } from './deviceWords'

// The owner's Send review: one honest word per computer, the same in the
// device panel, the big header and Settings → Devices (the header said
// "Older version" while the chip said "Away" for the same computer)
describe('statusWord', () => {
  it('says Connected, Away, Needs update', () => {
    expect(statusWord({ status: 'connected' })).toBe('Connected')
    expect(statusWord({ status: 'unreachable' })).toBe('Away')
    expect(statusWord({ status: 'incompatible', outdated: 'peer' })).toBe('Needs update')
  })

  it('never calls the newer computer the one that needs updating', () => {
    expect(statusWord({ status: 'incompatible', outdated: 'self' })).toBe('Newer version')
  })

  it('says what is true while it lasts', () => {
    expect(statusWord({ status: 'connecting' })).toBe('Connecting…')
    expect(statusWord({ status: 'disconnected' })).toBe('Disconnected')
  })
})
