/* Mission 10 §4: an ⓘ next to the speed. The owner's aim: "for our safety… the speed is
   affected by your router, or by how much traffic is on your system, not our app… even
   though there might be a chance, and in that case then report a bug." */
import { describe, expect, it } from 'vitest'
import { SPEED_ASKS, SPEED_REPORT, SPEED_TITLE, notePlace, speedNote } from './speedNote'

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
    // (the question is words, and what's pressed has no question mark: Mission 12, item 41)
    expect([SPEED_ASKS, SPEED_REPORT]).toEqual(['Seems far too slow?', 'Report it'])
  })
  it('never says “device”', () => {
    expect(speedNote('wifi')).not.toMatch(/device/i)
  })
})

// The ⓘ stands where its line of numbers ends, so it can be anywhere across the card. Before a
// speed was known the note stuck out at the left, and nobody could read it
describe('where the note goes', () => {
  const card = { left: 28, top: 212, width: 512, height: 524 }
  const note = { width: 280, height: 145 }
  const info = (left: number, top: number) => ({ left, top, width: 22, height: 22 })
  it('under the ⓘ, ending just past it', () => {
    expect(notePlace(card, info(400, 410), note)).toEqual({ x: 400 + 22 + 10 - 280 - 28, y: 410 + 22 + 8 - 212 })
  })
  it('never out of the card, at either side', () => {
    expect(notePlace(card, info(242, 410), note).x).toBe(12)
    expect(notePlace(card, info(40, 410), note).x).toBe(12)
    expect(notePlace(card, info(515, 410), note).x).toBe(512 - 280 - 12)
  })
  it('over the ⓘ where there’s no room under it', () => {
    expect(notePlace(card, info(400, 640), note).y).toBe(640 - 8 - 145 - 212)
  })
  it('and where there’s none over it either, as low as it can be', () => {
    const short = { left: 24, top: 205, width: 388, height: 180 }
    expect(notePlace(short, info(372, 264), note).y).toBe(180 - 145 - 12)
  })
})
