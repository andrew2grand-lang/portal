import { describe, expect, it } from 'vitest'
import type { FileItem, Session } from '../../engine/types'
import { ROW, rowsInView, topFor } from './rowLogic'
import { cancelQuestion, currentItem, endsOf, isMany, keepWords } from './transferLogic'

const file = (name: string, bytes: number): FileItem => ({ name, kind: 'file', bytes })
const session = (over: Partial<Session> = {}, items = 1, before?: number) =>
  ({ direction: 'out', phase: 'transfer', shown: 'moving', payload: { items: Array.from({ length: items }, (_, i) => file(`${i}`, 1)), totalBytes: items, before: before && { items: before, bytes: before } }, ...over }) as Session

describe('the item in flight', () => {
  const ends = endsOf([file('a', 10), file('b', 20), file('c', 30)])
  it('is the first one that isn’t all there', () => {
    expect([0, 9, 10, 29, 30, 59].map((b) => currentItem(ends, b))).toEqual([0, 0, 1, 1, 2, 2])
  })
  it('is none once everything is there', () => {
    expect(currentItem(ends, 60)).toBe(-1)
    expect(currentItem([], 0)).toBe(-1)
  })
  it('skips an empty one: it’s there with the one before it', () => {
    expect(currentItem(endsOf([file('a', 10), file('empty', 0), file('c', 5)]), 10)).toBe(2)
    expect(currentItem(endsOf([file('empty', 0), file('c', 5)]), 0)).toBe(1)
  })
  it('is found in a handful of steps among 5,000, 60 times a second', () => {
    const many = endsOf(Array.from({ length: 5000 }, (_, i) => file(`${i}`, 1000 + i)))
    const t0 = performance.now()
    for (let i = 0; i < 6000; i++) currentItem(many, i * 2000)
    expect(performance.now() - t0).toBeLessThan(60) // 0.01 ms each at most
  })
})

describe('the rows that are drawn', () => {
  it('are those in view, and two more on each side', () => {
    expect(rowsInView(5000, 0, 4 * ROW)).toEqual({ first: 0, end: 6 })
    expect(rowsInView(5000, 1000 * ROW, 4 * ROW)).toEqual({ first: 998, end: 1006 })
    expect(rowsInView(5000, 4996 * ROW, 4 * ROW)).toEqual({ first: 4994, end: 5000 })
  })
  it('are few of a few, and none of none', () => {
    expect(rowsInView(3, 0, 10 * ROW)).toEqual({ first: 0, end: 3 })
    expect(rowsInView(0, 0, 10 * ROW)).toEqual({ first: 0, end: 0 })
  })
  it('exist wherever it stands, also past an end (a rubber band, a list that got shorter)', () => {
    for (const top of [-80, 0, 1e6]) {
      const { first, end } = rowsInView(20, top, 200)
      expect(first).toBeGreaterThanOrEqual(0)
      expect(end).toBeLessThanOrEqual(20)
    }
  })
})

describe('the list follows the item in flight', () => {
  it('with the one that’s just done above it', () => {
    expect(topFor(100, 427, 4 * ROW)).toBe(99 * ROW)
  })
  it('never past an end', () => {
    expect(topFor(0, 427, 4 * ROW)).toBe(0)
    expect(topFor(426, 427, 4 * ROW)).toBe(423 * ROW)
    expect(topFor(1, 3, 10 * ROW)).toBe(0)
  })
})

describe('Cancel’s question', () => {
  it('says what’s kept: nothing, on the other computer', () => {
    expect(cancelQuestion(session(), 'Desk PC')).toBe('Stop sending? Nothing is kept on Desk PC.')
    expect(cancelQuestion(session({ direction: 'in' }), 'Desk PC')).toBe('Stop receiving? What arrived is removed; it stays on Desk PC.')
  })
  it('but what went before it, as transfers of their own, was delivered', () => {
    expect(cancelQuestion(session({}, 3, 5), 'Desk PC')).toBe('Stop sending? The first 5 items stay on Desk PC.')
    expect(cancelQuestion(session({}, 3, 1), 'Desk PC')).toBe('Stop sending? The first one stays on Desk PC.')
  })
  it('the key beside it says what goes on', () => {
    expect(keepWords(session())).toBe('Keep sending')
    expect(keepWords(session({ direction: 'in', shown: 'reconnecting' }))).toBe('Keep receiving')
    expect(keepWords(session({ shown: 'paused_here' }))).toBe('Keep it paused')
    expect(keepWords(session({ shown: 'asks' }))).toBe('Keep it')
  })
})

describe('one item, or a list', () => {
  it('counts what went before in the same send', () => {
    expect(isMany(session())).toBe(false)
    expect(isMany(session({}, 2))).toBe(true)
    expect(isMany(session({}, 1, 4))).toBe(true)
  })
})
