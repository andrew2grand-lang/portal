// The largest empty rectangle in the card (Mission 11 §1.7): the overlap check looked for things
// that touch or are cut off, never for a hole, and the tall window's empty half got through.
import { describe, expect, it } from 'vitest'
// @ts-expect-error: a plain .mjs script without types
import { inTheMiddle, largestHole } from './hole.mjs'

const card = { x: 0, y: 0, w: 500, h: 800 }

describe('the largest empty rectangle', () => {
  it('an empty card is one hole', () => {
    expect(largestHole([], card)).toEqual({ x: 0, y: 0, w: 500, h: 800, share: 1 })
  })
  it('a title and keys at the top, nothing under them', () => {
    const hole = largestHole([{ x: 20, y: 20, w: 460, h: 60 }, { x: 20, y: 100, w: 200, h: 40 }, { x: 240, y: 100, w: 240, h: 40 }], card)
    expect(hole).toMatchObject({ x: 0, y: 140, w: 500, h: 660 })
    expect(hole.share).toBeCloseTo(0.825)
  })
  it('the same in the middle: the room above and below is two smaller ones', () => {
    const hole = largestHole([{ x: 20, y: 250, w: 460, h: 300 }], card)
    expect(hole.share).toBeCloseTo(250 / 800)
  })
  it('a column in a wide card leaves a strip on each side', () => {
    const hole = largestHole([{ x: 580, y: 0, w: 720, h: 900 }], { x: 0, y: 0, w: 1880, h: 900 })
    expect(hole).toMatchObject({ x: 0, y: 0, w: 580, h: 900 })
    expect(hole.share).toBeCloseTo(580 / 1880)
  })
  it('what lies outside the card, or partly, counts only for its part inside', () => {
    expect(largestHole([{ x: -50, y: 900, w: 600, h: 100 }], card).share).toBe(1)
    expect(largestHole([{ x: -50, y: 700, w: 600, h: 300 }], card)).toMatchObject({ y: 0, h: 700 })
  })
  it('things that overlap, or touch, are no trouble', () => {
    const rows = Array.from({ length: 10 }, (_, i) => ({ x: 0, y: i * 80, w: 500, h: i % 2 ? 80 : 90 }))
    expect(largestHole(rows, card).share).toBe(0)
  })
  it('the card may stand anywhere in the window', () => {
    const at = { x: 14, y: 120, w: 500, h: 800 }
    expect(largestHole([{ x: 14, y: 120, w: 500, h: 400 }], at)).toMatchObject({ x: 14, y: 520, w: 500, h: 400 })
  })
  it('is quick with a full screen: it runs at every size of every state', () => {
    const things = Array.from({ length: 1000 }, (_, i) => ({ x: (i * 37) % 480, y: (i * 53) % 780, w: 12, h: 9 }))
    const t0 = performance.now()
    largestHole(things, card)
    expect(performance.now() - t0).toBeLessThan(500)
  })
})

describe('what stands in the middle (§9: “the picture and its words sit in the middle of the free space”)', () => {
  const card = { x: 20, y: 200, w: 528, h: 800 }
  const middle = (ink: { x: number; y: number; w: number; h: number }[], area = card) => inTheMiddle(ink, area, largestHole(ink, area)) as boolean
  const picture = { x: 180, y: 480, w: 200, h: 230 }
  const keys = { x: 44, y: 930, w: 480, h: 54 }

  it('as much room above as below: nothing is missing there', () => {
    expect(middle([picture])).toBe(true)
  })
  it('in the middle of what the keys leave free', () => {
    expect(middle([{ ...picture, y: 450 }, keys])).toBe(true)
  })
  it('at the top, and the rest empty down to the keys: a hole', () => {
    expect(middle([{ ...picture, y: 224 }, keys])).toBe(false)
  })
  it('as much room on the left as on the right', () => {
    const wide = { x: 20, y: 200, w: 760, h: 300 }
    expect(middle([{ x: 300, y: 210, w: 200, h: 280 }], wide)).toBe(true)
    expect(middle([{ x: 44, y: 210, w: 200, h: 280 }], wide)).toBe(false)
  })
  it('two empty areas that aren’t each other’s other side don’t make a middle', () => {
    // top left and bottom right are full, the other two corners are empty
    expect(middle([{ x: 20, y: 200, w: 264, h: 400 }, { x: 284, y: 600, w: 264, h: 400 }])).toBe(false)
  })
})
