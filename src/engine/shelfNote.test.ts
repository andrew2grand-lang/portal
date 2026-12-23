/* Mission 11 §6: what's typed for the Shelf is never lost by accident, and a
   text that's too long is said before the core refuses it. The ways to leave are
   pressed in scripts/shelf-note.mjs; here is what they may and may not do to
   what was typed. */
import { readFileSync } from 'node:fs'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { shelfId } from './ids'
import {
  MAX_TEXT,
  changeSaved,
  enoughToMeasure,
  forgetWriting,
  isChanged,
  leaveChange,
  noteKept,
  openChange,
  pageOf,
  shapeOf,
  subscribeWriting,
  tooLong,
  writeChange,
  writeNote,
  writing,
} from './shelfNote'

const A = shelfId('a'.repeat(32))
const B = shelfId('b'.repeat(32))

beforeEach(forgetWriting)

describe('64 KB, as the core counts them', () => {
  it('is the core’s own limit', () => {
    const [, n, k] = /pub const MAX_TEXT: usize = (\d+) \* (\d+);/.exec(readFileSync('crates/portal-core/src/shelf.rs', 'utf8')) ?? []
    expect(MAX_TEXT).toBe(Number(n) * Number(k))
  })
  it('counts bytes, not letters', () => {
    expect(tooLong('a'.repeat(65_536))).toBe(false)
    expect(tooLong('a'.repeat(65_537))).toBe(true)
    // three bytes each: 65,535 and 65,538
    expect(tooLong('語'.repeat(21_845))).toBe(false)
    expect(tooLong('語'.repeat(21_846))).toBe(true)
    // two halves in JavaScript, four bytes
    expect(tooLong('🌊'.repeat(16_384))).toBe(false)
    expect(tooLong('🌊'.repeat(16_384) + 'a')).toBe(true)
  })
  it('an ordinary note isn’t counted letter by letter each time one is typed', () => {
    const encode = vi.spyOn(TextEncoder.prototype, 'encode')
    tooLong('a note')
    tooLong('a'.repeat(200_000))
    expect(encode).not.toHaveBeenCalled()
    encode.mockRestore()
  })
})

describe('a new note is a draft until it’s kept or cleared', () => {
  it('holds the text and the lock', () => {
    writeNote({ text: 'Bring the thick coats' })
    writeNote({ private: true })
    expect(writing().note).toEqual({ text: 'Bring the thick coats', private: true })
  })
  it('is empty again once the core has it', () => {
    writeNote({ text: 'Bring the thick coats', private: true })
    noteKept({ text: 'Bring the thick coats', private: true })
    expect(writing().note).toEqual({ text: '', private: false })
  })
  it('what was typed on while the core was asked stays', () => {
    writeNote({ text: 'one' })
    const sent = writing().note
    writeNote({ text: 'one, two' })
    noteKept(sent)
    expect(writing().note.text).toBe(', two')
  })
  it('…and if it was changed in another way meanwhile, all of it does', () => {
    writeNote({ text: 'one', private: true })
    const sent = writing().note
    writeNote({ text: 'On second thoughts' })
    noteKept(sent)
    expect(writing().note).toEqual({ text: 'On second thoughts', private: true })
  })
  it('says so to whoever shows it, and only when something changed', () => {
    const heard = vi.fn()
    const stop = subscribeWriting(heard)
    writeNote({ text: 'a' })
    writeNote({ text: 'a' })
    expect(heard).toHaveBeenCalledTimes(1)
    stop()
    writeNote({ text: 'ab' })
    expect(heard).toHaveBeenCalledTimes(1)
  })
})

describe('it’s in memory only: it may be private', () => {
  afterEach(() => vi.unstubAllGlobals())
  it('nothing is written anywhere', () => {
    const setItem = vi.fn()
    vi.stubGlobal('localStorage', { getItem: () => null, setItem, removeItem: vi.fn() })
    vi.stubGlobal('sessionStorage', { getItem: () => null, setItem, removeItem: vi.fn() })
    const said = (['log', 'info', 'warn', 'error', 'debug'] as const).map((k) => vi.spyOn(console, k).mockImplementation(() => {}))
    writeNote({ text: 'hunter2', private: true })
    openChange(A, { text: 'hunter3', private: true })
    writeChange({ text: 'hunter4' })
    expect(setItem).not.toHaveBeenCalled()
    for (const spy of said) {
      expect(spy).not.toHaveBeenCalled()
      spy.mockRestore()
    }
  })
})

describe('a kept item that’s being changed', () => {
  const was = { text: 'Flat 3, 18 Example Road', private: false }
  it('begins as it’s kept: nothing has changed', () => {
    openChange(A, was)
    expect(writing().change).toEqual({ id: A, ...was, was })
    expect(isChanged(writing().change)).toBe(false)
  })
  it('the text or the lock is a change; put back, it’s none', () => {
    openChange(A, was)
    writeChange({ text: 'Flat 4' })
    expect(isChanged(writing().change)).toBe(true)
    writeChange({ text: was.text })
    expect(isChanged(writing().change)).toBe(false)
    writeChange({ private: true })
    expect(isChanged(writing().change)).toBe(true)
  })
  it('one with Windows’ line ends too: a text field gives back plain ones', () => {
    openChange(A, { text: 'one\r\ntwo\rthree', private: false })
    expect(writing().change?.text).toBe('one\ntwo\nthree')
    writeChange({ text: 'one\ntwo\nthree!' })
    expect(isChanged(writing().change)).toBe(true)
    writeChange({ text: 'one\ntwo\nthree' })
    expect(isChanged(writing().change)).toBe(false)
  })
  it('leaves a new note’s draft alone, whatever happens to it', () => {
    writeNote({ text: 'half a sentence', private: true })
    openChange(A, was)
    writeChange({ text: 'Flat 4', private: false })
    leaveChange()
    expect(writing()).toEqual({ note: { text: 'half a sentence', private: true }, change: null })
  })
  it('once saved it’s over', () => {
    openChange(A, was)
    writeChange({ text: 'Flat 4' })
    changeSaved({ text: 'Flat 4', private: false })
    expect(writing().change).toBeNull()
  })
  it('…but not what was typed on while the core was asked', () => {
    openChange(A, was)
    writeChange({ text: 'Flat 4' })
    const sent = { text: 'Flat 4', private: false }
    writeChange({ text: 'Flat 4, second floor' })
    changeSaved(sent)
    expect(writing().change).toEqual({ id: A, text: 'Flat 4, second floor', private: false, was: sent })
  })
  it('an answer about one that’s been left does nothing to the next', () => {
    openChange(A, was)
    leaveChange()
    openChange(B, { text: 'something else', private: false })
    writeChange({ text: 'something else, changed' })
    changeSaved({ text: 'Flat 4', private: false }, A)
    expect(writing().change?.text).toBe('something else, changed')
    expect(isChanged(writing().change)).toBe(true)
  })
  it('nothing open: nothing to change', () => {
    writeChange({ text: 'into the void' })
    expect(writing().change).toBeNull()
  })
})

describe('what’s on the page', () => {
  const item = { id: A, name: '', private: true, from: 'x', fromName: 'Desk PC', mine: false, at: 0 }
  const was = { text: 'hunter2', private: true }
  it('a new note: the draft, as the small box has it', () => {
    writeNote({ text: 'half a sentence' })
    expect(pageOf(undefined, writing(), [item])).toEqual({ note: { text: 'half a sentence', private: false }, changed: false })
  })
  it('a kept one that nobody has read yet has no text here', () => {
    expect(pageOf(A, writing(), [item])).toEqual({ id: A, item, note: null, changed: false })
  })
  it('…nor has another one the text of the last', () => {
    openChange(B, was)
    expect(pageOf(A, writing(), [item]).note).toBeNull()
  })
  it('read, and changed', () => {
    openChange(A, was)
    expect(pageOf(A, writing(), [item])).toMatchObject({ note: was, changed: false })
    writeChange({ private: false })
    expect(pageOf(A, writing(), [item])).toMatchObject({ note: { text: 'hunter2', private: false }, changed: true })
  })
  it('one that has gone meanwhile keeps its text here', () => {
    openChange(A, was)
    expect(pageOf(A, writing(), [])).toEqual({ id: A, item: undefined, note: was, changed: false })
  })
})

describe('how high the box is', () => {
  const line = 21
  const six = 6
  it('one line, as long as the text fits beside the keys', () => {
    expect(shapeOf(21, () => 21, line, six)).toEqual({ tall: false, lines: 1, scrolls: false })
  })
  it('more than that beside the keys: the whole width, the keys under it', () => {
    expect(shapeOf(42, () => 42, line, six)).toEqual({ tall: true, lines: 2, scrolls: false })
    expect(shapeOf(147, () => 126, line, six)).toEqual({ tall: true, lines: 6, scrolls: false })
  })
  it('a text that’s two lines beside the keys and one above them doesn’t go back and forth', () => {
    expect(shapeOf(42, () => 21, line, six)).toEqual({ tall: true, lines: 1, scrolls: false })
  })
  it('six lines, then it scrolls', () => {
    expect(shapeOf(700, () => 147, line, six)).toEqual({ tall: true, lines: 6, scrolls: true })
    expect(shapeOf(9000, () => 8400, line, six)).toEqual({ tall: true, lines: 6, scrolls: true })
  })
  it('fewer where the window has less room', () => {
    expect(shapeOf(700, () => 84, line, 4)).toEqual({ tall: true, lines: 4, scrolls: false })
    expect(shapeOf(700, () => 105, line, 4)).toEqual({ tall: true, lines: 4, scrolls: true })
  })
  it('a browser’s part of a pixel is no line of its own', () => {
    expect(shapeOf(22, () => 22, line, six)).toEqual({ tall: false, lines: 1, scrolls: false })
    expect(shapeOf(43, () => 41.6, line, six)).toEqual({ tall: true, lines: 2, scrolls: false })
  })
  it('it asks how high the text is above the keys only when that matters', () => {
    const whole = vi.fn(() => 21)
    shapeOf(21, whole, line, six)
    expect(whole).not.toHaveBeenCalled()
  })
  it('a text no box could show whole isn’t measured at all', () => {
    // the narrowest letters, about 3 px wide, in a line more than it shows
    expect(enoughToMeasure(440, six)).toBeGreaterThan((440 / 3) * 7)
    expect(enoughToMeasure(440, six)).toBeLessThan(5_000)
  })
})
