/* Mission 09 §1.1: the Ithmo tile with rings, one component everywhere the
   mark appears on its own. */
import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, it } from 'vitest'
import { IthmoTile } from './IthmoTile'
import { ringSizes, TILE_PX } from './sizes'

const rings = (html: string) => html.match(/data-ring="\d"/g) ?? []

describe('the Ithmo tile', () => {
  it('has the brief’s sizes: large 96 with rings 150 / 215 / 280, medium 72, small 44', () => {
    expect(TILE_PX).toEqual({ lg: 96, md: 72, sm: 44 })
    expect(ringSizes(96, 3)).toEqual([150, 215, 280])
    expect(ringSizes(72, 3).map(Math.round)).toEqual([113, 161, 210])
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
  it('pulses only when asked', () => {
    expect(renderToStaticMarkup(<IthmoTile pulse />)).toContain('data-pulse')
    expect(renderToStaticMarkup(<IthmoTile />)).not.toContain('data-pulse')
  })
})
