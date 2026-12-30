import { describe, expect, it } from 'vitest'
import { FINISHING, glideFor, newNumbers, share } from './numbers'

const MB = 1_000_000
const n = (bytes: number, total: number) => ({ bytes: bytes * MB, total: total * MB })

describe('how a transfer’s numbers get to where they are', () => {
  it('forward: never a jump, and all of it takes about two seconds at least (Mission 08 §4.2)', () => {
    expect(glideFor(n(100, 633), n(104, 633), false)).toEqual({ bytes: 0.35, total: 0 })
    expect(glideFor(n(0, 633), n(633, 633), false)).toEqual({ bytes: 2, total: 0 })
  })
  it('back, after a pause: at once', () => {
    expect(glideFor(n(300, 633), n(280, 633), false).bytes).toBe(0)
  })
  // (the core says the same ten times a second while it finishes. Each time the glide began anew, and with few frames
  // the bar never got to its end: the walk on GitHub's Linux waited for "Finishing…" in vain)
  it('news that says the same again doesn’t start the glide anew', () => {
    expect(glideFor({ ...n(580, 633), to: 633 * MB }, n(633, 633), false).bytes).toBeNull()
    expect(glideFor({ ...n(580, 633), to: 600 * MB }, n(633, 633), false).bytes).toBe(0.35)
    // …but less motion wanted, or a pause that takes some back, is at once whatever was under way
    expect(glideFor({ ...n(580, 633), to: 633 * MB }, n(633, 633), true).bytes).toBe(0)
    expect(glideFor({ ...n(300, 633), to: 320 * MB }, n(280, 633), false).bytes).toBe(0)
  })
  // Mission 11 §3.2: "the bar and the percentage glide to their new place in 0.6 s"
  it('files were added, or taken back: the whole goes to its new size in 0.6 s', () => {
    expect(glideFor(n(331, 633), n(331, 1200), false)).toEqual({ bytes: 0, total: 0.6 })
    expect(glideFor(n(331, 1200), n(331, 633), false)).toEqual({ bytes: 0, total: 0.6 })
  })
  it('the first time it’s seen, or with less motion wanted: at once', () => {
    expect(glideFor(n(0, 0), n(280, 633), false)).toEqual({ bytes: 0, total: 0 })
    expect(glideFor(n(331, 633), n(400, 1200), true)).toEqual({ bytes: 0, total: 0 })
  })
})

describe('the time left, in words', () => {
  // (the Mac's pictures: "Finishing…" beside a bar at 75 %. The core is done; what's drawn is still on its way)
  it('“Finishing…” waits until the bar is at its end; until then the words before it stay', () => {
    const live = newNumbers()
    live.total.set(100 * MB)
    live.bytes.set(75 * MB)
    live.says('A few seconds left')
    live.says(FINISHING)
    expect(live.eta.get()).toBe('A few seconds left')
    live.bytes.set(99.9 * MB)
    expect(live.eta.get()).toBe('A few seconds left')
    live.bytes.set(100 * MB)
    expect(live.eta.get()).toBe(FINISHING)
  })
  it('newer words take its place, and it doesn’t come back', () => {
    const live = newNumbers()
    live.total.set(100 * MB)
    live.bytes.set(75 * MB)
    live.says(FINISHING)
    live.says('About 1 min left')
    live.bytes.set(100 * MB)
    expect(live.eta.get()).toBe('About 1 min left')
  })
  it('at once with the bar at its end, and where there is nothing to count', () => {
    const [full, empty] = [newNumbers(), newNumbers()]
    full.total.set(100 * MB)
    full.bytes.set(100 * MB)
    full.says(FINISHING)
    empty.says(FINISHING)
    expect([full.eta.get(), empty.eta.get()]).toEqual([FINISHING, FINISHING])
  })
})

describe('the share that’s there', () => {
  it('follows both: what came and how much there is', () => {
    const live = newNumbers()
    live.total.set(633 * MB)
    live.bytes.set(331 * MB)
    expect(live.progress.get()).toBeCloseTo(0.523, 3)
    live.total.set(1200 * MB)
    expect(live.progress.get()).toBeCloseTo(0.276, 3)
  })
  it('is nothing of nothing, and never more than all of it', () => {
    expect(share(0, 0)).toBe(0)
    expect(share(5, 4)).toBe(1)
  })
})
