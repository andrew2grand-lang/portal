/* Where a note or a tip may stand (Mission 11 §7.2, §8.1): as low as it can, never over a main key, and
   over another key only where there's no room without. */
import { describe, expect, it } from 'vitest'
import { GAP, INSET, freeSpot, tipSpot } from './freeSpot'
import type { Under } from './freeSpot'

const area = { left: 20, top: 204, right: 532, bottom: 728 }
const size = { width: 430, height: 129 }
const box = (top: number, bottom: number, left = 20, right = 532) => ({ left, top, right, bottom })
const main = (top: number, bottom: number): Under => ({ box: box(top, bottom), weight: 'main' })
const key = (top: number, bottom: number, left = 440, right = 520): Under => ({ box: box(top, bottom, left, right), weight: 'key' })
const spot = (things: Under[], over: Partial<typeof area> = {}, height = size.height) => freeSpot({ ...size, height }, { ...area, ...over }, things)

describe('where a note stands', () => {
  it('at the foot of the card, when nothing is there', () => {
    expect(spot([])).toBe(728)
  })
  it('over the screen’s main keys, with a gap, when they’re at the foot', () => {
    expect(spot([main(653, 708)])).toBe(653 - GAP)
  })
  it('under them, when there’s room: Send with its Recent', () => {
    expect(spot([main(505, 560), key(572, 594)])).toBe(728)
  })
  it('over another key too, where it can: a screen with keys at two heights', () => {
    // 98 px between them: not enough
    expect(spot([main(653, 708), key(549, 572)])).toBe(549 - GAP)
  })
  it('in between, if it fits there', () => {
    expect(spot([main(653, 708), key(403, 425)])).toBe(653 - GAP)
    expect(spot([main(653, 708), key(480, 508)])).toBe(653 - GAP)
  })
  it('only keys it would really cover count: one beside it is no matter', () => {
    expect(spot([{ box: box(700, 720, 0, 40), weight: 'key' }])).toBe(728)
  })
  it('no room without covering something: never a main key, and as little as it can of the others', () => {
    // Received with its question, in the smallest window: the choice's cards are all there is over the keys
    const small = { top: 195, bottom: 508 }
    const at = spot([main(437, 492), key(301, 375, 30, 390), key(246, 270, 120, 300)], small, 146)
    expect(at).toBe(437 - GAP)
    expect(at).toBeLessThanOrEqual(437)
  })
  it('of two that cover something, the one that covers less', () => {
    // The question's three cards, the name over them, the picture over that: the name is the least of it
    const things = [main(653, 708), key(475, 597, 40, 510), key(379, 402, 200, 350), key(229, 323, 190, 360)]
    expect(spot(things)).toBe(475 - GAP)
  })
  // (the second look at Mission 12: "3 items arrived" lay on Pause and × of a send that was under way)
  it('not over the keys in a list’s rows, where there’s room beside them; where there’s none, as low as ever: the list can be scrolled', () => {
    const row = (top: number): Under => ({ box: box(top, top + 40, 430, 520), weight: 'row' })
    expect(spot([main(653, 708), row(300)])).toBe(653 - GAP)
    expect(spot([main(653, 708), row(560)])).toBe(560 - GAP)
    expect(spot([main(653, 708), row(300), row(400), row(500), row(600)])).toBe(653 - GAP)
    // …and never for the price of another key
    expect(spot([main(653, 708), row(600), key(480, 520)], { top: 440 })).toBe(653 - GAP)
  })
  it('never out of the area at the top, however tall it is', () => {
    expect(spot([main(300, 700)], {}, 129)).toBe(728) // there's no place at all: the foot, as ever
    expect(spot([main(400, 700)], {}, 129)).toBe(400 - GAP)
  })
})

/** Send, as measured in the preview: the drop area, its words, and the keys under it */
describe('where the tip on Send stands (§8.1, ref 13)', () => {
  const at = (drop: [number, number], words: [number, number], things: Under[], over: Partial<typeof area> = {}, height = 86) =>
    tipSpot({ width: 446, height }, box(...drop), box(...words, 180, 330), { ...area, ...over }, things)
  it('in the lower part of the drop area, under its words', () => {
    expect(at([300, 640], [500, 519], [main(653, 708)])).toEqual({ bottom: 640 - INSET, inDrop: true })
  })
  it('no room there, but Recent under the keys: over Recent', () => {
    expect(at([300, 487], [425, 444], [main(505, 560), key(572, 594)])).toEqual({ bottom: 728, inDrop: false })
  })
  it('no room anywhere, in the smallest window: over the drop area all the same, and never over a key', () => {
    const small = { top: 195, bottom: 508 }
    expect(at([260, 425], [360, 379], [main(437, 492)], small)).toEqual({ bottom: 425 - INSET, inDrop: true })
  })
  it('a drop area lower than the tip is tall: it stands over it, still clear of the keys', () => {
    const small = { top: 195, bottom: 508 }
    const { bottom } = at([330, 425], [390, 409], [main(437, 492)], small, 120)
    expect(bottom).toBe(425 - INSET)
    expect(bottom - 120).toBeGreaterThanOrEqual(small.top)
  })
})
