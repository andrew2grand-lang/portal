/* The edge light runs clockwise, sending and receiving (Mission 06 §3.10:
   the owner didn't like receiving going anticlockwise). Two things decide
   it: which way the layer turns, and which end of the painted comet is its
   head. Turning clockwise, the head must sit at the comet's high-angle end,
   so it leads. */
import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { glowTurn } from '../../styles/motion'

const css = readFileSync(new URL('./EdgeGlow.module.css', import.meta.url), 'utf8')

/** The angle (deg) of a colour stop in a mode's comet: its last mention */
function stopAngle(mode: string, colour: string): number {
  const block = css.match(new RegExp(`\\.root\\[data-mode='${mode}'\\]\\s*{([^}]*)}`))?.[1] ?? ''
  const stops = [...block.matchAll(/(var\(--[a-z-]+\)|transparent)\)?\s+(\d+)deg/g)]
  const hits = stops.filter((m) => m[1] === colour)
  if (!hits.length) throw new Error(`no ${colour} stop in ${mode}`)
  return Number(hits.at(-1)![2])
}

describe('the edge light', () => {
  for (const mode of ['sending', 'receiving'] as const) {
    it(`turns clockwise while ${mode}`, () => {
      expect(glowTurn[mode]).toBe('1turn')
    })
  }

  it('sending: the bright head leads the comet clockwise', () => {
    expect(stopAngle('sending', 'var(--glow-head)')).toBeGreaterThan(stopAngle('sending', 'var(--glow-send)'))
  })

  it('receiving: the warm tip leads the comet clockwise, like sending', () => {
    expect(stopAngle('receiving', 'var(--glow-land-tip)')).toBeGreaterThan(stopAngle('receiving', 'var(--glow-land)'))
    // Same shape as sending: the head near the end of the turn
    expect(stopAngle('receiving', 'var(--glow-land-tip)')).toBe(stopAngle('sending', 'var(--glow-head)'))
  })
})
