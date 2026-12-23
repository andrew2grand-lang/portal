/* The small menu is always wholly in the window, whatever opened it (Mission 11 §5.1) */
import { describe, expect, it } from 'vitest'
import { menuPlace } from './menuPlace'

const menu = { w: 196, h: 88 }
const box = (left: number, top: number, w: number, h: number) => ({ left, right: left + w, top, bottom: top + h })

describe('menuPlace', () => {
  it('under the key at the top, its right edge in line', () => {
    expect(menuPlace(box(430, 240, 84, 44), menu, { w: 552, h: 780 }, 'end')).toEqual({ left: 318, top: 290 })
  })
  it('in the middle of the tile, and above it where there’s no room under it', () => {
    expect(menuPlace(box(60, 300, 124, 96), menu, { w: 552, h: 780 }, 'middle')).toEqual({ left: 24, top: 402 })
    expect(menuPlace(box(60, 420, 124, 96), menu, { w: 420, h: 560 }, 'middle')).toEqual({ left: 24, top: 326 })
  })
  it('never outside, wherever its opener is', () => {
    for (const view of [{ w: 420, h: 560 }, { w: 1920, h: 1040 }])
      for (let x = -40; x < view.w; x += 37)
        for (let y = -40; y < view.h; y += 41)
          for (const align of ['end', 'middle'] as const) {
            const { left, top } = menuPlace(box(x, y, 124, 96), menu, view, align)
            expect(left).toBeGreaterThanOrEqual(8)
            expect(top).toBeGreaterThanOrEqual(8)
            expect(left + menu.w).toBeLessThanOrEqual(view.w - 8)
          }
  })
})
