/* Mission 09 §1.3: the tip card goes above or below its target, whichever
   fits, and never off-screen, however small the window. */
import { describe, expect, it } from 'vitest'
import { CARD_W, placeCard } from './place'

const view = { width: 552, height: 780 }
const card = { width: CARD_W, height: 130 }

describe('placing the tip card', () => {
  it('goes below a target near the top, its right edge inside the window (ref 04)', () => {
    // The + key at the top right
    const at = placeCard({ top: 56, left: 474, width: 62, height: 78 }, card, view)
    expect(at.side).toBe('below')
    expect(at.top).toBe(56 + 78 + 12)
    expect(at.left).toBe(552 - 16 - CARD_W)
  })
  it('goes above a target near the bottom', () => {
    const at = placeCard({ top: 640, left: 40, width: 200, height: 60 }, card, view)
    expect(at.side).toBe('above')
    expect(at.top).toBe(640 - 12 - 130)
  })
  it('is centred on a target in the middle', () => {
    const at = placeCard({ top: 300, left: 176, width: 200, height: 40 }, card, view)
    expect(at.left + CARD_W / 2).toBe(176 + 100)
  })
  it('stays inside the smallest window when neither side fits', () => {
    const small = { width: 420, height: 560 }
    // The drop area fills most of the window
    const at = placeCard({ top: 150, left: 30, width: 360, height: 300 }, { width: CARD_W, height: 150 }, small)
    expect(at.top).toBeGreaterThanOrEqual(16)
    expect(at.top + 150).toBeLessThanOrEqual(560 - 16)
    expect(at.left).toBeGreaterThanOrEqual(16)
    expect(at.left + at.width).toBeLessThanOrEqual(420 - 16)
  })
  it('narrows when the window is narrower than the card and its margins', () => {
    const at = placeCard({ top: 40, left: 10, width: 40, height: 40 }, card, { width: 300, height: 560 })
    expect(at.width).toBe(300 - 32)
    expect(at.left).toBe(16)
  })
})
