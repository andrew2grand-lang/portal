import { describe, expect, it } from 'vitest'
import type { CorePhase } from './bridge'
import { MOMENT_MS, moment, moments, startClock, told } from './moment'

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
  it('holds a near-instant transfer for the moment, while its bar glides', () => {
    const timeline: [number, CorePhase][] = [
      [0, 'offered'],
      [1000, 'running'],
      [1040, 'done'],
    ]
    expect(run(timeline, 1040)).toMatchObject({ phase: 'running', until: 1000 + MOMENT_MS })
    expect(run(timeline, 1000 + MOMENT_MS - 1)).toMatchObject({ phase: 'running' })
    expect(run(timeline, 1000 + MOMENT_MS)).toMatchObject({ phase: 'done', until: null })
  })

  it('plays the moment even when the core went straight from offered to done', () => {
    const timeline: [number, CorePhase][] = [
      [0, 'offered'],
      [500, 'done'],
    ]
    expect(run(timeline, 500)).toMatchObject({ phase: 'running', until: 500 + MOMENT_MS })
    expect(run(timeline, 500 + MOMENT_MS)).toMatchObject({ phase: 'done' })
  })

  // Mission 12, item 39: "it says it's arrived before the 2-second minimum time for the loading screen"
  it('once somebody has been told that it’s there, no bar any more: a window opened then shows Received at once', () => {
    const running = moments([{ id: 'x', phase: 'running' }], {}, 1000)
    const now = [{ id: 'x', phase: 'running' as const }]
    const heard = told(running, ['x'], now, 1005)
    expect(moments([{ id: 'x', phase: 'running' }], heard, 1010).x).toMatchObject({ phase: 'running' })
    // (the word of it comes before the core's own "done", or after it)
    expect(moments([{ id: 'x', phase: 'done' }], heard, 1040).x).toMatchObject({ phase: 'done', until: null })
    const held = moments([{ id: 'x', phase: 'done' }], running, 1040)
    expect(held.x).toMatchObject({ phase: 'running' })
    expect(told(held, ['x'], [{ id: 'x', phase: 'done' }], 1050).x).toMatchObject({ phase: 'done', until: null })
    // …and nothing changes for any other
    expect(moments([{ id: 'x', phase: 'done' }], told(running, ['y'], now, 1005), 1040).x).toMatchObject({ phase: 'running' })
  })
  // Found by the walk through the real app: 3 KB are there before the window has heard that something comes
  it('also of one this window hasn’t heard of yet, whatever it hears of it next', () => {
    const early = told({}, ['y'], [{ id: 'z', phase: 'running' }], 5)
    expect(moments([{ id: 'y', phase: 'done' }, { id: 'z', phase: 'running' }], early, 9).y).toMatchObject({ phase: 'done', until: null })
    const begun = moments([{ id: 'y', phase: 'running' }], early, 9)
    expect(moments([{ id: 'y', phase: 'done' }], begun, 12).y).toMatchObject({ phase: 'done', until: null })
  })

  // (review: a send to three computers is three bars, and only one of them was over)
  it('every one of a send to several computers', () => {
    const all = ['a', 'b', 'c'].map((id) => ({ id, phase: 'done' as const }))
    const heard = told({}, ['a', 'b', 'c'], all, 5)
    expect(Object.values(moments(all, heard, 9)).map((s) => s.phase)).toEqual(['done', 'done', 'done'])
  })
  it('shows it from the start', () => {
    expect(run([[0, 'running']], 0)).toMatchObject({ phase: 'running', until: null })
  })

  it('one that was over when the window opened is over', () => {
    expect(run([[0, 'done']], 0)).toMatchObject({ phase: 'done', until: null })
  })

  it('lasts about 2 seconds at least', () => {
    expect(MOMENT_MS).toBeGreaterThanOrEqual(1800)
    const timeline: [number, CorePhase][] = [
      [0, 'running'],
      [600, 'done'],
    ]
    expect(run(timeline, 600)).toMatchObject({ phase: 'running', until: MOMENT_MS })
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

// Mission 11 §3.1: a second computer's transfer changes the screen once, when it really starts
describe('which one came later', () => {
  const t = (id: string, phase: CorePhase) => ({ id, phase })
  const late = (m: Record<string, { clock: { late: boolean } }>) => Object.keys(m).filter((id) => m[id].clock.late)
  it('is one that’s first seen while another is on screen, and it stays that', () => {
    let m = moments([t('a', 'running')], {}, 0)
    m = moments([t('a', 'running'), t('b', 'offered')], m, 10)
    expect(late(m)).toEqual(['b'])
    m = moments([t('a', 'done'), t('b', 'running')], m, 5000)
    expect(late(m)).toEqual(['b'])
  })
  it('two that begin together are both there from the start', () => {
    let m = moments([t('a', 'offered'), t('b', 'offered')], {}, 0)
    m = moments([t('a', 'running'), t('b', 'offered')], m, 10)
    expect(late(m)).toEqual([])
  })
  it('one that’s done but still filling its bar is on screen too; one that’s over isn’t', () => {
    let m = moments([t('a', 'running')], {}, 0)
    m = moments([t('a', 'done')], m, 200)
    expect(late(moments([t('a', 'done'), t('b', 'offered')], m, 300))).toEqual(['b'])
    m = moments([t('a', 'done')], m, 3000)
    expect(late(moments([t('a', 'done'), t('b', 'offered')], m, 3100))).toEqual([])
  })
})
