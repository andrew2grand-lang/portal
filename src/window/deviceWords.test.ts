import { describe, expect, it } from 'vitest'
import { statusWord, versionAdvice } from './deviceWords'

// The owner's Send review: one honest word per computer, the same in the
// device panel, the big header and Settings → Devices (the header said
// "Older version" while the chip said "Away" for the same computer)
describe('statusWord', () => {
  it('says Connected, Away, Needs update', () => {
    expect(statusWord({ status: 'connected' })).toBe('Connected')
    expect(statusWord({ status: 'unreachable' })).toBe('Away')
    expect(statusWord({ status: 'incompatible', outdated: 'peer' })).toBe('Needs update')
  })

  // The owner's bug: the Air (beta.1) said "My MacBook Neo: older version"
  // about the newer computer. "Needs update" only on the side whose partner
  // is behind; the side behind says to update itself.
  it('never calls the newer computer the one that needs updating', () => {
    expect(statusWord({ status: 'incompatible', outdated: 'self' })).toBe('Update this computer')
    expect(statusWord({ status: 'incompatible', outdated: 'peer' })).toBe('Needs update')
  })

  it('says on each side which computer to update, in the owner’s words', () => {
    expect(versionAdvice(['My MacBook Neo'], 'self')).toBe('My MacBook Neo has a newer Ithmo. Update this computer to connect.')
    expect(versionAdvice(['MacBook Air'], 'peer')).toBe('MacBook Air needs updating. Open Ithmo there and update it.')
    expect(versionAdvice(['MacBook Air', 'Desk PC'], 'peer')).toBe('MacBook Air and Desk PC need updating. Open Ithmo there and update them.')
    expect(versionAdvice(['MacBook Air', 'Desk PC'], 'self')).toBe('MacBook Air and Desk PC have a newer Ithmo. Update this computer to connect.')
  })

  it('says what is true while it lasts', () => {
    expect(statusWord({ status: 'connecting' })).toBe('Connecting…')
    expect(statusWord({ status: 'disconnected' })).toBe('Disconnected')
  })
})
