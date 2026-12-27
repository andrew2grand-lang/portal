/* Mission 09 §1.1: the Ithmo tile with rings, one component everywhere the
   mark appears on its own. */
import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, it } from 'vitest'
import { IthmoTile } from './IthmoTile'
import { boxSize, ON_A_CARD, ringSizes, TILE_PX, tileSize } from './sizes'

const rings = (html: string) => html.match(/data-ring="\d"/g) ?? []

describe('the Ithmo tile', () => {
  it('has the brief’s sizes, each to the nearest even pixel: large 96 with rings 150 / 216 / 280, medium 72, small 44', () => {
    expect(TILE_PX).toEqual({ lg: 96, md: 72, sm: 44 })
    // the board's 215 is odd: 216 keeps every centre on a pixel boundary (see below)
    expect(ringSizes(96, 3)).toEqual([150, 216, 280])
    expect(ringSizes(72, 3)).toEqual([112, 162, 210])
  })
  it('keeps every size a whole, even number of pixels, whatever size a card asks for', () => {
    // even sizes share one centre: an odd ring around an even tile would sit half a pixel off
    for (const tile of [28, 40, 44, 72, 80, 96, 41, 43.5]) {
      for (const d of ringSizes(tile, 3)) {
        expect(Number.isInteger(d)).toBe(true)
        expect(d % 2).toBe(0)
      }
      expect(tileSize(tile) % 2).toBe(0)
    }
    expect(tileSize(44)).toBe(44)
    expect(tileSize(41)).toBe(42)
  })
  it('sizes the box to the outermost ring, so the cluster takes exactly its room', () => {
    expect(boxSize(44, 3)).toBe(128)
    expect(boxSize(40, 1)).toBe(62)
    expect(boxSize(44, 0)).toBe(44)
  })
  it('draws as many rings as asked: 3, 1 or 0', () => {
    expect(rings(renderToStaticMarkup(<IthmoTile rings={3} />))).toHaveLength(3)
    expect(rings(renderToStaticMarkup(<IthmoTile rings={1} />))).toHaveLength(1)
    expect(rings(renderToStaticMarkup(<IthmoTile rings={0} />))).toHaveLength(0)
  })
  it('keeps the mark inside its tile, never bare, and hides from screen readers unless labelled', () => {
    const html = renderToStaticMarkup(<IthmoTile size="sm" rings={0} />)
    expect(html).toMatch(/data-tile=""[^>]*>\s*<svg/)
    expect(html).toContain('aria-hidden="true"')
    expect(renderToStaticMarkup(<IthmoTile label="Ithmo" />)).toContain('aria-label="Ithmo"')
  })
  // Mission 12, item 1 (ref 08): beside the words on a low card there are three rings too, closer together
  it('has three rings on a low card and on a very low one: 56 / 80 / 104 round 36, 46 / 60 / 74 round 30', () => {
    expect(ON_A_CARD).toEqual({ low: { tile: 36, rings: [56, 80, 104] }, lowest: { tile: 30, rings: [46, 60, 74] } })
    for (const form of ['low', 'lowest'] as const) {
      const html = renderToStaticMarkup(<IthmoTile card={form} pulse />)
      expect(rings(html)).toHaveLength(3)
      expect([...html.matchAll(/width:(\d+)px/g)].map((m) => Number(m[1]))).toEqual(ON_A_CARD[form].rings)
      expect(html).toContain(`--tile:${ON_A_CARD[form].tile}px;--box:${ON_A_CARD[form].rings[2]}px`)
    }
  })
  it('pulses only when asked', () => {
    expect(renderToStaticMarkup(<IthmoTile pulse />)).toContain('data-pulse')
    expect(renderToStaticMarkup(<IthmoTile />)).not.toContain('data-pulse')
  })
})
