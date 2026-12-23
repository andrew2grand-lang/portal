// What the frame test calls wrong (Mission 11 §1.4), on made-up recordings: one thing on screen at
// a time, always in one place. The recordings of the real window are frames.mjs's.
import { describe, expect, it } from 'vitest'
// @ts-expect-error: a plain .mjs script without types
import { judge, longestGap } from './frame-judge.mjs'

type Seen = [ms: number, x: number, width: number, opacity: number]
interface Made {
  kind: string
  name: string
  seen: Seen[]
  say?: string
  groups?: string[]
}

/** `ms` long, a frame every 10 ms (or at `times`); each thing by when it changed. Judged from the first frame to the last */
function film(made: Made[], { ms = 1000, times, ...step }: { ms?: number; times?: number[]; [key: string]: unknown } = {}): { what: string; text: string }[] {
  const at = times ?? Array.from({ length: ms / 10 + 1 }, (_, i) => i * 10)
  const things = made.map((m, id) => ({
    id,
    kind: m.kind,
    name: m.name,
    say: m.say ?? `${m.kind} “${m.name}”`,
    groups: m.groups ?? [],
    track: m.seen.map(([t, x, w, o]) => [at.findIndex((v) => v >= t), x, 100, w, 40, o]),
  }))
  return judge({ times: at, things }, { say: 'something', from: 0, to: at.length - 1, ...step })
}
const screen = (name: string, seen: Seen[]): Made => ({ kind: 'screen', name, seen })
const note = (name: string, seen: Seen[]): Made => ({ kind: 'note', name, seen })
const part = (name: string, seen: Seen[], more: Partial<Made> = {}): Made => ({ kind: 'part', name, seen, ...more })
const kinds = (problems: { what: string }[]) => problems.map((p) => p.what)

describe('one at a time', () => {
  it('a cross-fade is fine: both are there for a moment', () => {
    expect(
      film([
        screen('send', [[0, 0, 500, 1], [120, 0, 500, 0]]),
        screen('shelf', [[10, 0, 500, 0], [50, 0, 500, 0.5], [400, 0, 500, 1]]),
      ]),
    ).toEqual([])
  })
  it('two screens for longer than a cross-fade', () => {
    const wrong = film([screen('send', [[0, 0, 500, 1], [450, 0, 500, 0]]), screen('shelf', [[50, 0, 500, 0.5]])])
    expect(kinds(wrong)).toEqual(['two at once'])
    expect(wrong[0].text).toMatch(/send.*shelf.*390 ms/)
  })
  it('two notes, two notices, or two messages, for longer than a cross-fade', () => {
    expect(kinds(film([note('tip-send', [[0, 86, 380, 1], [330, 86, 380, 0]]), note('tip-shelf', [[20, 86, 380, 0.3]])]))).toEqual(['two at once'])
    const notice = (name: string, seen: Seen[]): Made => ({ kind: 'notice', name, seen })
    expect(kinds(film([notice('ask-b', [[0, 86, 380, 1], [330, 86, 380, 0]]), notice('ask-c', [[20, 86, 380, 0.3]])]))).toEqual(['two at once'])
    const message = (name: string, seen: Seen[]): Made => ({ kind: 'message', name, seen })
    expect(kinds(film([message('Copied.', [[0, 180, 300, 1], [330, 180, 300, 0]]), message('Kept.', [[20, 180, 300, 0.3]])]))).toEqual(['two at once'])
  })
  it('a few per cent of a screen isn’t one: nobody sees it', () => {
    expect(film([screen('send', [[0, 0, 500, 1], [100, 0, 500, 0.04]]), screen('shelf', [[50, 0, 500, 1]])])).toEqual([])
  })
  it('a slow computer’s long frame counts as a short one: the animation is judged, not the computer', () => {
    const both = [screen('send', [[0, 0, 500, 1], [900, 0, 500, 0]]), screen('shelf', [[10, 0, 500, 0.6]])]
    expect(film(both, { times: [0, 10, 600, 900, 910] })).toEqual([])
  })
  it('a screen and a note may be there together', () => {
    expect(film([screen('send', [[0, 0, 500, 1]]), note('tip-send', [[100, 86, 380, 1]])])).toEqual([])
  })
})

describe('always in one place', () => {
  it('a new note that slides in and stretches, measured against where it comes to rest', () => {
    const wrong = film([note('tip-shelf', [[100, 276, 262, 0.2], [430, 86, 380, 1]])])
    expect(kinds(wrong)).toEqual(['note moved'])
    expect(wrong[0].text).toMatch(/tip-shelf.*x 276.*262 wide.*x 86.*380 wide/)
  })
  it('an old one pushed aside while it goes', () => {
    expect(kinds(film([note('tip-send', [[0, 86, 380, 1], [100, 14, 262, 0.8], [400, 14, 262, 0]])]))).toEqual(['note moved'])
  })
  it('something that’s there before and after, and ends up elsewhere', () => {
    const wrong = film([part('Desk PC', [[0, 40, 160, 1], [200, 210, 160, 1]], { say: 'the tile “Desk PC”' })])
    expect(kinds(wrong)).toEqual(['part moved'])
    expect(wrong[0].text).toMatch(/the tile “Desk PC”.*x 40.*x 210/)
  })
  it('something that jumps and comes back', () => {
    expect(kinds(film([part('title', [[0, 40, 400, 1], [200, 60, 400, 1], [260, 40, 400, 1]])]))).toEqual(['part moved'])
  })
  it('a change of width alone', () => {
    expect(kinds(film([part('title', [[0, 40, 400, 1], [200, 40, 385, 1]])]))).toEqual(['part moved'])
  })
  it('up and down is no slide, and neither is less than a pixel', () => {
    const risen = judge(
      { times: [0, 10, 20], things: [{ id: 0, kind: 'part', name: 'p', say: 'p', groups: [], track: [[0, 40, 110, 300, 20, 0.4], [1, 40.6, 100, 300, 20, 1]] }] },
      { say: 'x', from: 0, to: 2 },
    )
    expect(risen).toEqual([])
  })
  it('a note or a notice may rise a little as it comes, and no more: one that comes in below the old one jumps when that’s gone', () => {
    const comes = (from: number, kind = 'notice') =>
      judge(
        { times: [0, 10, 20], things: [{ id: 0, kind, name: 'ask-b', say: 'the notice “ask-b”', groups: [], track: [[0, 40, from, 300, 60, 0.4], [1, 40, 100, 300, 60, 1]] }] },
        { say: 'x', from: 0, to: 2 },
      )
    expect(comes(110)).toEqual([])
    expect(comes(170)).toMatchObject([{ what: 'notice moved', text: expect.stringMatching(/ask-b.*70 px lower/) }])
    // what stands under it is pushed down by it, and that's right
    expect(comes(170, 'part')).toEqual([])
  })
  it('a note stands on its lower edge: with more to say it grows upwards, and that’s no move; from there it doesn’t', () => {
    const grows = (y: number, h: number, kind = 'note') =>
      judge(
        { times: [0, 10, 20], things: [{ id: 0, kind, name: 'clipboard', say: 'the note “clipboard”', groups: [], track: [[0, 61, 599, 430, 129, 1], [1, 61, y, 430, h, 1]] }] },
        { say: 'x', from: 0, to: 2 },
      )
    expect(grows(564, 164)).toEqual([])
    expect(grows(650, 78)).toEqual([])
    // (where it was is 40 px lower than where it rests)
    expect(grows(559, 129)).toMatchObject([{ what: 'note moved', text: expect.stringMatching(/40 px lower/) }])
    expect(grows(599, 89)).toMatchObject([{ what: 'note moved' }])
    // (a notice stands on its upper edge, under the tabs)
    expect(grows(564, 164, 'notice')).toMatchObject([{ what: 'notice moved' }])
  })
  it('where it is while nobody can see it doesn’t matter', () => {
    expect(film([part('title', [[0, 0, 0, 0], [100, 300, 200, 0.02], [200, 40, 400, 0.5]])])).toEqual([])
  })
  it('something that only passes through is held against where it was longest', () => {
    expect(kinds(film([part('hint', [[100, 40, 200, 1], [600, 90, 200, 1], [700, 0, 0, 0]])]))).toEqual(['part moved'])
    expect(film([part('hint', [[100, 40, 200, 1], [700, 0, 0, 0]])])).toEqual([])
  })
  it('says the first and how many more: a whole screen that moves is one mistake', () => {
    const all = Array.from({ length: 6 }, (_, i) => part(`line ${i}`, [[0, 40, 400, 1], [200, 60, 400, 1]]))
    const wrong = film(all)
    expect(wrong).toHaveLength(1)
    expect(wrong[0].text).toMatch(/line 0.*5 more/)
  })
  it('what the brief lets move, only in the change that is about it', () => {
    const meter = [part('44 %', [[0, 40, 200, 1], [150, 90, 60, 1]], { groups: ['meter'] })]
    expect(film(meter, { mayMove: ['meter'] })).toEqual([])
    expect(kinds(film(meter))).toEqual(['part moved'])
  })
})

describe('straight from one screen to the next', () => {
  const [send, grid, list] = ['send', 'grid', 'list']
  it('through a third one', () => {
    const wrong = film([
      screen(send, [[0, 0, 500, 1], [100, 0, 500, 0]]),
      screen(grid, [[60, 0, 500, 1], [500, 0, 500, 0]]),
      screen(list, [[460, 0, 500, 1]]),
    ])
    expect(kinds(wrong)).toEqual(['third screen'])
    expect(wrong[0].text).toMatch(/send.*list.*grid/)
  })
  it('one that never could be seen is none', () => {
    expect(
      film([
        screen(send, [[0, 0, 500, 1], [100, 0, 500, 0]]),
        screen(grid, [[60, 0, 500, 0], [80, 0, 500, 0.03], [100, 0, 500, 0]]),
        screen(list, [[120, 0, 500, 1]]),
      ]),
    ).toEqual([])
  })
  it('one the step names as on its way is none: an instant transfer is seen for its moment, then it’s Received', () => {
    const made = [
      screen('session-1-offer-in', [[0, 0, 500, 1], [100, 0, 500, 0]]),
      screen('session-1-transfer-in', [[60, 0, 500, 1], [500, 0, 500, 0]]),
      screen('session-1-done-in', [[460, 0, 500, 1]]),
    ]
    expect(kinds(film(made))).toEqual(['third screen'])
    expect(film(made, { via: '-transfer-' })).toEqual([])
  })
  it('a quick second click: what is still leaving when it begins isn’t in between', () => {
    expect(
      film([
        screen(send, [[0, 0, 500, 0.4], [60, 0, 500, 0]]),
        screen(grid, [[0, 0, 500, 0.7], [120, 0, 500, 0]]),
        screen(list, [[60, 0, 500, 1]]),
      ]),
    ).toEqual([])
  })
  it('one that should stay: any other is wrong, the one it ends on too', () => {
    const wrong = film([screen(send, [[0, 0, 500, 1], [100, 0, 500, 0]]), screen(grid, [[60, 0, 500, 1]])], { stays: true })
    expect(kinds(wrong)).toEqual(['other screen'])
    expect(wrong[0].text).toMatch(/send.*grid/)
  })
  it('one that should stay, taken down and put up again, blinked', () => {
    const wrong = film([screen(send, [[0, 0, 500, 1], [100, 0, 500, 0]]), screen(send, [[60, 0, 500, 1]])], { stays: true })
    expect(kinds(wrong)).toEqual(['other screen'])
    expect(wrong[0].text).toMatch(/again/)
  })
})

describe('what should come, and go', () => {
  const tip = note('tip-send', [[700, 86, 380, 1]])
  it('something expected that never came', () => {
    const wrong = film([screen('send', [[0, 0, 500, 1]])], { expects: { kind: 'note', name: 'tip-send' } })
    expect(kinds(wrong)).toEqual(['missing'])
    expect(wrong[0].text).toMatch(/tip-send/)
    expect(film([tip], { expects: { kind: 'note', name: 'tip-send' } })).toEqual([])
  })
  it('something closed that’s still there', () => {
    expect(kinds(film([tip], { gone: { kind: 'note', name: 'tip-send' } }))).toEqual(['still there'])
    expect(film([note('tip-send', [[0, 86, 380, 1], [200, 86, 380, 0]])], { gone: { kind: 'note', name: 'tip-send' } })).toEqual([])
  })
  it('says in which step', () => {
    const wrong = film([], { say: 'the first tip', expects: { kind: 'note', name: 'tip-send' } })
    expect(wrong[0].text).toMatch(/^the first tip: /)
  })
})

describe('how sure a recording can be', () => {
  const times = [0, 16, 33, 400, 416, 433, 580]
  it('the longest time between two frames of what was judged', () => {
    expect(longestGap({ times, steps: [{ from: 0, to: 2 }] })).toBe(17)
    expect(longestGap({ times, steps: [{ from: 0, to: 2 }, { from: 3, to: 6 }] })).toBe(147)
    // (between two steps nothing is judged, so nothing can be missed)
    expect(longestGap({ times, steps: [{ from: 0, to: 2 }, { from: 3, to: 5 }] })).toBe(17)
  })
  it('no steps, no gap', () => {
    expect(longestGap({ times, steps: [] })).toBe(0)
  })
})
