/* Where something that floats over the window may stand: a note (Mission 11 §7.2), a tip (§8.1). Over the lower part
   of the card, in the middle, at every size, never in the row of the window's foot (Mission 12, item 33), and never
   over a key: over the drop area, or over the end of a list. Nothing moves to make room for it. */

export interface Box {
  left: number
  top: number
  right: number
  bottom: number
}

/** What lies under it. A `main` key is never covered; another `key` only where there's no room without; and the keys in
    a list's `row` only where there's no free place at all: that list can be scrolled out from under it */
export interface Under {
  box: Box
  weight: 'main' | 'key' | 'row'
}

/** Between it and a key (px) */
export const GAP = 8
/** Between a tip and the drop area's edge, when it stands in it (ref 13) */
export const INSET = 10
/** Covering any of a main key is worse than covering all of everything else */
const NEVER = 1e9

const apart = (a: number, b: number, c: number, d: number) => Math.max(0, Math.min(b, d) - Math.max(a, c))

/** The lower edge of its best place in `area`, where it stands in the middle. Its places are the foot of the
    area, and right over each key in it: one of these is the lowest there is, so no others are looked at. */
export function freeSpot({ width, height }: { width: number; height: number }, area: Box, all: Under[]): number {
  const left = (area.left + area.right - width) / 2
  const covers = (bottom: number, things: Under[]) =>
    things.reduce((sum, { box, weight }) => {
      const over = apart(left, left + width, box.left, box.right) * apart(bottom - height, bottom, box.top, box.bottom)
      return sum + (over && weight === 'main' ? NEVER + over : over)
    }, 0)
  const there = [area.bottom, ...all.map((t) => t.box.top - GAP)].filter((bottom) => bottom <= area.bottom && bottom - height >= area.top)
  const free = there.filter((bottom) => !covers(bottom, all))
  if (free.length) return Math.max(...free)
  const keys = all.filter((t) => t.weight !== 'row')
  const places = there
    .map((bottom) => ({ bottom, cost: covers(bottom, keys) }))
    .sort((a, b) => a.cost - b.cost || b.bottom - a.bottom)
  const [best] = places
  return best && best.cost < NEVER ? best.bottom : area.bottom
}

/** The tip on Send (§8.1): in the lower part of the drop area, under its words; without room there over Recent, if
    it's there and free; and in a small window over the drop area all the same. Never over a key. */
export function tipSpot(size: { width: number; height: number }, drop: Box, words: Box, area: Box, things: Under[]): { bottom: number; inDrop: boolean } {
  const inside = { bottom: drop.bottom - INSET, inDrop: true }
  if (inside.bottom - size.height >= words.bottom + GAP) return inside
  const bottom = freeSpot(size, area, things)
  const overDrop = apart(bottom - size.height, bottom, drop.top, drop.bottom) > 0
  return overDrop ? inside : { bottom, inDrop: false }
}
