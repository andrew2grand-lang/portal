import { describe, expect, it } from 'vitest'
import { recentRows } from './recentRows'

describe('how many rows of Recent a window has room for', () => {
  it('two at the size Ithmo opens at and in anything shorter', () => {
    for (const height of [0, 300, 520, 560, 700]) expect(recentRows(height)).toBe(2)
  })
  it('more in a tall one, five at most', () => {
    expect([720, 780, 830, 2000].map(recentRows)).toEqual([3, 4, 5, 5])
  })
  it('never fewer when there is more room', () => {
    const rows = Array.from({ length: 200 }, (_, i) => recentRows(i * 10))
    expect(rows).toEqual([...rows].sort((a, b) => a - b))
  })
})
