// What the pop-up's check calls wrong (Mission 11 §7.1), on made-up recordings. The recordings of
// the real page are popup.mjs's.
import { describe, expect, it } from 'vitest'
// @ts-expect-error: a plain .mjs script without types
import { judgeCalm, judgeMove, judgeRest } from './popup-judge.mjs'

interface Box { x: number; y: number; w: number; h: number; o: number }
type Frame = { ms: number; shapes: (Box & { clips: boolean })[]; pieces: (Box & { kind: string; name: string })[] }
const PLACE = { foot: 110, middle: 280, small: 112, open: 412 }

/** The pop-up this far open (0 to 1), as it should be: its words at their place from its left edge */
function frame(ms: number, at: number, { o = 1, line = at > 0.6 ? 1 : 0, keys = at > 0.97 ? 1 : 0 } = {}): Frame {
  const w = 112 + 300 * at
  const h = 32 + 22 * at
  const [x, y] = [280 - w / 2, 110 - h]
  const middle = y + h / 2
  const piece = (kind: string, name: string, left: number, top: number, width: number, height: number, o: number) => ({ kind, name, x: x + left, y: middle + top, w: width, h: height, o })
  return {
    ms,
    shapes: [{ x, y, w, h, o, clips: true }],
    pieces: [
      piece('icon', 'the icon', 11 + 6 * at, -8, 15, 15, o),
      piece('title', '“Not shared”', 32 + 13 * at, -8.5 - 8.5 * at, 66, 17, o),
      piece('line', '“Tor Browser marks…”', 32 + 13 * at, 9.5 - 8.5 * at, 207, 16, line * o),
      piece('keys', '“Send anyway”', 268 - 13 * (1 - at), -15, 105, 30, keys * o),
      piece('keys', '×', 380 - 13 * (1 - at), -15, 20, 30, keys * o),
    ],
  }
}
/** It opens (or closes) in 0.38 s, a frame every 16 ms */
const spring = (t: number) => 1 - (1 + 0.025 * t) * Math.exp(-0.025 * t)
const opens = Array.from({ length: 28 }, (_, i) => frame(i * 16, i === 27 ? 1 : spring(i * 16)))
const closes = opens.map((_, i) => frame(i * 16, i === 27 ? 0 : 1 - spring(i * 16), { line: Math.max(0, 1 - i / 6), keys: Math.max(0, 1 - i / 4) }))
const what = (problems: { what: string }[]) => problems.map((p) => p.what)
const change = (film: Frame[], at: number, how: (f: Frame) => Frame) => film.map((f, i) => (i === at ? how(f) : f))
const moved = (f: Frame, by: Partial<Box>) => {
  const to = <B extends Box>(b: B) => ({ ...b, x: b.x + (by.x ?? 0), y: b.y + (by.y ?? 0) })
  return { ...f, shapes: f.shapes.map((s) => ({ ...to(s), w: s.w + (by.w ?? 0) })), pieces: by.w ? f.pieces : f.pieces.map(to) }
}

describe('it opens and closes', () => {
  it('as it should: nothing to say', () => {
    expect(judgeMove(opens, PLACE, { goes: 'opens', ends: 'open' })).toEqual([])
    expect(judgeMove(closes, PLACE, { goes: 'closes', ends: 'small' })).toEqual([])
  })
  it('its lower edge, or its middle, moves by more than half a pixel', () => {
    const lower = judgeMove(change(opens, 6, (f) => moved(f, { y: 0.8 })), PLACE, { goes: 'opens', ends: 'open' })
    expect(what(lower)).toEqual(['lower edge'])
    expect(lower[0].text).toMatch(/0\.8 px.*96 ms/)
    expect(what(judgeMove(change(opens, 6, (f) => moved(f, { x: -0.6 })), PLACE, { goes: 'opens', ends: 'open' }))).toEqual(['middle'])
    expect(judgeMove(change(opens, 6, (f) => moved(f, { y: 0.4, x: 0.4 })), PLACE, { goes: 'opens', ends: 'open' })).toEqual([])
  })
  it('it jumps instead of growing, or grows past its size', () => {
    expect(what(judgeMove([frame(0, 0), frame(16, 0), frame(32, 1), frame(48, 1)], PLACE, { goes: 'opens', ends: 'open' }))).toContain('jump')
    expect(what(judgeMove(change(opens, 20, () => frame(320, 1.02)), PLACE, { goes: 'opens', ends: 'open' }))).toContain('too large')
  })
  it('two of its words run into each other', () => {
    const wrong = judgeMove(change(opens, 9, (f) => ({ ...f, pieces: f.pieces.map((p) => (p.name === '“Send anyway”' ? { ...p, x: p.x - 60, o: 0.3 } : p)) })), PLACE, { goes: 'opens', ends: 'open' })
    expect(what(wrong)).toContain('overlap')
    expect(wrong.find((p: { what: string }) => p.what === 'overlap')?.text).toMatch(/Tor Browser.*Send anyway/)
  })
  it('something shows before there’s room for it', () => {
    const early = opens.map((f, i) => ({ ...f, pieces: f.pieces.map((p) => (p.name === '×' && i > 4 ? { ...p, o: Math.max(p.o, 0.5) } : p)) }))
    expect(what(judgeMove(early, PLACE, { goes: 'opens', ends: 'open' }))).toEqual(['cut off'])
  })
  it('on the way back its edge may pass over the keys while they fade, but not over ones that stay', () => {
    const stay = closes.map((f, i) => ({ ...f, pieces: f.pieces.map((p) => (p.kind === 'keys' ? { ...p, o: i < 12 ? 1 : 0 } : p)) }))
    expect(what(judgeMove(stay, PLACE, { goes: 'closes', ends: 'small' }))).toEqual(['cut off'])
    // …and only where it hides what's beyond it
    const open = closes.map((f) => ({ ...f, shapes: f.shapes.map((s) => ({ ...s, clips: false })) }))
    expect(what(judgeMove(open, PLACE, { goes: 'closes', ends: 'small' }))).toEqual(['cut off'])
  })
  it('it doesn’t get where it should, or something is missing there', () => {
    expect(what(judgeMove(opens.slice(0, 10), PLACE, { goes: 'opens', ends: 'open' }))).toEqual(['the end'])
    expect(what(judgeMove(change(opens, 27, () => frame(432, 1, { keys: 0 })), PLACE, { goes: 'opens', ends: 'open' }))).toEqual(['the end'])
    expect(what(judgeMove(change(closes, 27, () => frame(432, 0, { line: 0.2 })), PLACE, { goes: 'closes', ends: 'small' }))).toEqual(['cut off', 'the end'])
  })
})

describe('it comes and goes', () => {
  const comes = Array.from({ length: 20 }, (_, i) => {
    const here = Math.min(1, i / 18)
    const f = frame(i * 16, 0, { o: here })
    const scale = 0.9 + 0.1 * here
    const lie = (b: Box) => ({ x: 280 + (b.x - 280) * scale, y: 94 + (b.y - 94) * scale + 26 * (1 - here), w: b.w * scale, h: b.h * scale })
    return { ...f, shapes: f.shapes.map((s) => ({ ...s, ...lie(s) })), pieces: f.pieces.map((p) => ({ ...p, ...lie(p) })) }
  })
  it('from below, in the middle, and stands where it should', () => {
    expect(judgeMove(comes, PLACE, { goes: 'comes', ends: 'small' })).toEqual([])
    const goes = comes.map((f, i) => ({ ...comes[comes.length - 1 - i], ms: f.ms }))
    expect(judgeMove([...goes, { ms: 400, shapes: [], pieces: [] }], PLACE, { goes: 'goes', ends: 'gone' })).toEqual([])
  })
  it('never higher than its place, and never two at once', () => {
    expect(what(judgeMove(change(comes, 10, (f) => moved(f, { y: -20 })), PLACE, { goes: 'comes', ends: 'small' }))).toEqual(['lower edge'])
    expect(what(judgeMove(change(comes, 10, (f) => ({ ...f, shapes: [...f.shapes, ...frame(160, 1).shapes] })), PLACE, { goes: 'comes', ends: 'small' }))).toEqual(['two at once'])
  })
})

describe('at rest', () => {
  it('as wide as its words', () => {
    expect(judgeRest(frame(0, 0), { ...PLACE, is: 'small', max: 230 })).toEqual([])
    expect(judgeRest(frame(0, 1), { ...PLACE, is: 'open', max: 460 })).toEqual([])
  })
  it('wider than its words, or than allowed, or not what it said', () => {
    expect(what(judgeRest(moved(frame(0, 0), { w: 12, x: -6 }), { ...PLACE, is: 'small', small: 124, max: 230 }))).toEqual(['its words'])
    expect(what(judgeRest(frame(0, 1), { ...PLACE, is: 'open', max: 400 }))).toEqual(['too wide'])
    expect(what(judgeRest(frame(0, 1), { ...PLACE, is: 'open', open: 414, max: 460 }))).toEqual(['not as said'])
  })
})

describe('with reduced motion', () => {
  it('it fades, and never moves or is a size in between', () => {
    const fades = Array.from({ length: 12 }, (_, i) => ({ ms: i * 16, shapes: [...frame(0, 0).shapes, { ...frame(0, 1).shapes[0], o: i / 11 }], pieces: [] }))
    expect(judgeCalm(fades, PLACE)).toEqual([])
    expect(what(judgeCalm([...fades, frame(200, 0.5)], PLACE))).toEqual(['moves'])
    expect(what(judgeCalm([...fades, moved(frame(200, 0), { y: 3 })], PLACE))).toEqual(['moves'])
  })
})
