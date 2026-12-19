/* Mission 10 §6: Help, nicer and easier to read. Seven topics, each a short list of
   questions that open to a two- or three-line answer; short sentences, no walls of
   text; the same in light and dark. It never says what is no longer true. */
import { describe, expect, it } from 'vitest'
import { HELP_TOPIC_IDS, helpTopics, searchHelp } from './help'

const all = (side: 'mac' | 'win') => helpTopics(side)
const everyAnswer = (side: 'mac' | 'win') => all(side).flatMap((t) => t.questions.flatMap((q) => q.a))

describe('the seven topics', () => {
  it('are these, in this order (Report a problem is where the speed note sends people)', () => {
    expect(HELP_TOPIC_IDS).toEqual(['Getting started', 'Sending files', 'Clipboard', 'Shelf', 'Connection and speed', 'Privacy', 'Report a problem'])
    expect(all('mac').map((t) => t.title)).toEqual(HELP_TOPIC_IDS)
    expect(all('win').map((t) => t.title)).toEqual(HELP_TOPIC_IDS)
  })
  it('each has a few questions, each with an answer', () => {
    for (const t of all('mac')) {
      expect(t.questions.length, t.title).toBeGreaterThanOrEqual(2)
      expect(t.questions.length, t.title).toBeLessThanOrEqual(7)
      for (const q of t.questions) {
        expect(q.q.endsWith('?') || q.q.length < 60, q.q).toBe(true)
        expect(q.a.length, q.q).toBeGreaterThan(0)
      }
    }
  })
})

describe('short and plain', () => {
  it('no paragraph is a wall: at most 3 sentences and 260 characters', () => {
    for (const side of ['mac', 'win'] as const) {
      for (const p of everyAnswer(side)) {
        expect(p.length, p).toBeLessThanOrEqual(260)
        expect((p.match(/[.!?](\s|$)/g) ?? []).length, p).toBeLessThanOrEqual(3)
      }
    }
  })
  it('never says what is no longer true', () => {
    for (const side of ['mac', 'win'] as const) {
      const text = everyAnswer(side).join('\n')
      expect(text).not.toMatch(/\btour\b/i)
      expect(text).not.toMatch(/\bundo\b/i) // the Shelf's Undo row is gone (Mission 10 §5)
      expect(text).not.toMatch(/test builds/i) // hidden while every release is a beta (§8)
      expect(text).not.toMatch(/\bdevices?\b/) // "computer" (the Settings tab is named Devices)
    }
  })
  it('says the right thing for each system', () => {
    const mac = everyAnswer('mac').join('\n')
    const win = everyAnswer('win').join('\n')
    expect(mac).toMatch(/Finder/)
    expect(mac).toMatch(/⌘V/)
    expect(win).toMatch(/File Explorer/)
    expect(win).toMatch(/Show more options/)
    expect(win).toMatch(/Ctrl\+V/)
    expect(win).not.toMatch(/Finder/)
  })
  it('the Shelf says its × is a double press', () => {
    const shelf = all('mac').find((t) => t.title === 'Shelf')!
    expect(shelf.questions.flatMap((q) => q.a).join(' ')).toMatch(/turns red and says Remove/)
  })
})

describe('where the things the owner asked for live', () => {
  it('Show tips again is in Getting started, and the report keys in Report a problem', () => {
    const find = (title: string, action: string) => all('mac').find((t) => t.title === title)!.questions.some((q) => q.action === action)
    expect(find('Getting started', 'showTips')).toBe(true)
    expect(find('Report a problem', 'report')).toBe(true)
  })
  it('the speed question is under Connection and speed and says to report a slow one', () => {
    const slow = all('mac').find((t) => t.title === 'Connection and speed')!.questions.find((q) => /slow/i.test(q.q))!
    expect(slow.a.join(' ')).toMatch(/router/)
    expect(slow.a.join(' ')).toMatch(/report/i)
  })
})

describe('searching', () => {
  it('no words, everything; words, the questions that hold all of them, with their topic', () => {
    expect(searchHelp(all('mac'), '').map((t) => t.title)).toEqual(HELP_TOPIC_IDS)
    const hits = searchHelp(all('mac'), 'router slow')
    expect(hits.map((t) => t.title)).toEqual(['Connection and speed'])
    expect(hits[0].questions.every((q) => /router/i.test(`${q.q} ${q.a.join(' ')}`) && /slow/i.test(`${q.q} ${q.a.join(' ')}`))).toBe(true)
    expect(searchHelp(all('mac'), 'zzzz nothing')).toEqual([])
  })
})
