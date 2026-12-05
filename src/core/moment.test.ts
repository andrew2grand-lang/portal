import { describe, expect, it } from 'vitest'
import type { CorePhase } from './bridge'
import { BAR_AFTER_MS, MOMENT_MS, moment, startClock } from './moment'

/** Feeds the core's phases at given times and returns what the window shows */
function run(timeline: [number, CorePhase][], at: number) {
  let clock = startClock()
  let shown = moment(null, clock, 0)
  for (const [t, phase] of timeline) {
    if (t > at) break
    shown = moment({ id: 'x', phase }, shown.clock, t)
    clock = shown.clock
  }
  return moment({ id: 'x', phase: timeline.filter(([t]) => t <= at).at(-1)![1] }, clock, at)
}

describe('the arrival moment (Mission 08 §4.2)', () => {
  it('holds a near-instant transfer for the moment, with its bar gliding', () => {
    const timeline: [number, CorePhase][] = [
      [0, 'offered'],
      [1000, 'running'],
      [1040, 'done'],
    ]
    expect(run(timeline, 1040)).toMatchObject({ phase: 'running', bar: true, until: 1000 + MOMENT_MS })
    expect(run(timeline, 1000 + MOMENT_MS - 1)).toMatchObject({ phase: 'running', bar: true })
    expect(run(timeline, 1000 + MOMENT_MS)).toMatchObject({ phase: 'done', until: null })
  })

  it('plays the moment even when the core went straight from offered to done', () => {
    const timeline: [number, CorePhase][] = [
      [0, 'offered'],
      [500, 'done'],
    ]
    expect(run(timeline, 500)).toMatchObject({ phase: 'running', bar: true, until: 500 + MOMENT_MS })
    expect(run(timeline, 500 + MOMENT_MS)).toMatchObject({ phase: 'done' })
  })

  it('shows the bar from the start', () => {
    expect(BAR_AFTER_MS).toBe(0)
    expect(run([[0, 'running']], 0)).toMatchObject({ phase: 'running', bar: true, until: null })
  })

  it('lasts about 2 seconds at least', () => {
    expect(MOMENT_MS).toBeGreaterThanOrEqual(1800)
    const timeline: [number, CorePhase][] = [
      [0, 'running'],
      [600, 'done'],
    ]
    expect(run(timeline, 600)).toMatchObject({ phase: 'running', bar: true, until: MOMENT_MS })
    expect(run(timeline, MOMENT_MS)).toMatchObject({ phase: 'done' })
  })

  it('a long transfer lands as soon as it’s done', () => {
    const timeline: [number, CorePhase][] = [
      [0, 'running'],
      [5000, 'done'],
    ]
    expect(run(timeline, 5000)).toMatchObject({ phase: 'done', until: null })
  })
})
