/* Mission 10 §4: an ⓘ next to the speed. The owner's aim: "for our safety… the speed is
   affected by your router, or by how much traffic is on your system, not our app… even
   though there might be a chance, and in that case then report a bug." */
import { describe, expect, it } from 'vitest'
import { SPEED_REPORT, SPEED_TITLE, speedNote } from './speedNote'

describe('the speed note', () => {
  it('says what the speed depends on, and that Ithmo sends as fast as the network allows', () => {
    expect(SPEED_TITLE).toBe('About this speed')
    expect(speedNote('wifi')).toBe('It depends on your Wi-Fi: the router, how far away it is and what else is using the network. Ithmo sends as fast as your network allows.')
  })
  it('on a cable it is the network, not the Wi-Fi', () => {
    expect(speedNote('ethernet')).toMatch(/^It depends on your network: the router/)
    expect(speedNote('cable')).toMatch(/^It depends on your network/)
    expect(speedNote('other')).toMatch(/^It depends on your network/)
    for (const l of ['wifi', 'ethernet', 'cable', 'other'] as const) expect(speedNote(l)).toMatch(/Ithmo sends as fast as your network allows\.$/)
  })
  it('keeps a way to report a speed that seems far too slow', () => {
    expect(SPEED_REPORT).toBe('Seems far too slow? Report it')
  })
  it('never says “device”', () => {
    expect(speedNote('wifi')).not.toMatch(/device/i)
  })
})
