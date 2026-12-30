/* What follows what in the pop-up (Mission 11 §7.1), and how wide it is. How it looks while it
   moves is popup.mjs's, in a browser. */
import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import type { CoreMessage, CoreNewsKind } from '../core/bridge'
import type { PopupShow } from '../core/popup'
import { EMPTY, layout, onePress, sizesFrom, spoken, step, urgent, fitLine } from './popupLogic'
import type { Happens, Stage } from './popupLogic'

const message = (kind: CoreNewsKind, over: Partial<CoreMessage> = {}): CoreMessage => ({
  kind,
  icon: 'lock',
  title: { words: 'Not shared' },
  line: '“Tor Browser” marks copies as private',
  keys: [{ does: 'send_anyway', label: 'Send anyway', main: false }],
  close: true,
  stays: 5000,
  ...over,
})
const show = (id: number, kind: CoreNewsKind = 'not_shared', over: Partial<CoreMessage> = {}): PopupShow => ({ type: 'show', id, message: message(kind, over) })
const open = (id: number, on = true): Happens => ({ type: 'open', id, on })
const leave = (id: number): Happens => ({ type: 'leave', id })
const out: Happens = { type: 'out' }

/** One thing after the other: where that ends, and everything it said was gone */
function after(...what: Happens[]): { stage: Stage; gone: number[] } {
  let stage = EMPTY
  const gone: number[] = []
  for (const w of what) {
    const next = step(stage, w)
    stage = next.stage
    gone.push(...next.gone)
  }
  return { stage, gone }
}

describe('what follows what', () => {
  it('nothing, then one that’s small, opens, and is small again', () => {
    expect(EMPTY.on).toBeNull()
    expect(after(show(1)).stage.on).toMatchObject({ id: 1, open: false })
    expect(after(show(1), open(1)).stage.on?.open).toBe(true)
    expect(after(show(1), open(1), open(1, false)).stage.on?.open).toBe(false)
  })

  it('goes when it’s told to, and says so once it’s out of sight, not before', () => {
    const going = after(show(1), open(1), leave(1))
    expect(going.stage).toMatchObject({ on: { id: 1, open: false }, leaving: true })
    expect(going.gone).toEqual([])
    const gone = after(show(1), open(1), leave(1), out)
    expect(gone.stage.on).toBeNull()
    expect(gone.gone).toEqual([1])
  })

  it('is gone once, however often it’s told to go', () => {
    expect(after(show(1), leave(1), leave(1), out).gone).toEqual([1])
  })

  it('newer news of the same kind takes its place where it stands: small stays small, open stays open', () => {
    const small = after(show(1), show(2, 'not_shared', { line: '“KeePassXC” marks copies as private' }))
    expect(small.stage).toMatchObject({ on: { id: 2, open: false, message: { line: '“KeePassXC” marks copies as private' } }, leaving: false, next: null })
    expect(after(show(1), open(1), show(2)).stage.on).toMatchObject({ id: 2, open: true })
    // It's the same turn: nothing goes and nothing comes
    expect(small.stage.on?.turn).toBe(after(show(1)).stage.on?.turn)
    // The first one wasn't told to go, the app knows that it's replaced
    expect(small.gone).toEqual([])
  })

  it('news of another kind waits until the one there has gone down', () => {
    const both = after(show(1), open(1), show(2, 'arrived'))
    expect(both.stage).toMatchObject({ on: { id: 1, open: false }, leaving: true, next: { id: 2 } })
    const next = after(show(1), show(2, 'arrived'), out)
    expect(next.stage).toMatchObject({ on: { id: 2, open: false }, leaving: false, next: null })
    expect(next.stage.on?.turn).not.toBe(after(show(1)).stage.on?.turn)
    // Nobody told it to go, so nobody waits to hear that it has
    expect(next.gone).toEqual([])
  })

  it('news that comes while one goes waits too, also of the same kind: that one is on its way out', () => {
    const waits = after(show(1), leave(1), show(2))
    expect(waits.stage).toMatchObject({ on: { id: 1 }, leaving: true, next: { id: 2 } })
    const came = after(show(1), leave(1), show(2), out)
    expect(came.stage.on?.id).toBe(2)
    expect(came.gone).toEqual([1])
  })

  it('of several that come meanwhile only the newest shows', () => {
    const { stage, gone } = after(show(1), leave(1), show(2, 'arrived'), show(3, 'stopped'), out)
    expect(stage).toMatchObject({ on: { id: 3 }, next: null })
    expect(gone).toEqual([1])
  })

  it('one that’s taken back before it came never shows, and is gone at once', () => {
    const { stage, gone } = after(show(1), show(2, 'wants_to_send'), leave(2), out)
    expect(stage.on).toBeNull()
    expect(gone).toEqual([2])
  })

  it('opens a waiting one when it’s there', () => {
    expect(after(show(1), show(2, 'arrived'), open(2), out).stage.on).toMatchObject({ id: 2, open: true })
  })

  it('what’s said about another one than what’s there changes nothing', () => {
    const at = after(show(1), show(2))
    expect(step(at.stage, open(1)).stage).toBe(at.stage)
    expect(step(at.stage, out).stage).toBe(at.stage)
    // …but who tells one to go always hears that it has
    expect(step(at.stage, leave(1))).toEqual({ stage: at.stage, gone: [1] })
  })

  it('doesn’t open any more once it goes', () => {
    expect(after(show(1), leave(1), open(1)).stage.on?.open).toBe(false)
  })

  it('the same one said twice (as an answer and as an event) is one', () => {
    const once = after(show(1), open(1)).stage
    expect(step(once, show(1)).stage).toBe(once)
    expect(after(show(1), show(2, 'arrived'), open(2), show(2, 'arrived')).stage.next).toMatchObject({ id: 2, open: true })
  })
})

describe('one press is one press', () => {
  it('said by the app and heard by the page itself: the second within 0.3 s doesn’t count', () => {
    const counts = onePress()
    expect(counts(1, 1000)).toBe(true)
    expect(counts(1, 1004)).toBe(false)
    expect(counts(1, 1299)).toBe(false)
    expect(counts(1, 1300)).toBe(true)
  })
  it('on another message it’s another press', () => {
    const counts = onePress()
    expect(counts(1, 1000)).toBe(true)
    expect(counts(2, 1010)).toBe(true)
  })
})

/* ---- How wide ---------------------------------------------------------------------------------- */

const css = readFileSync('src/styles/tokens.css', 'utf8').replace(/\/\*[\s\S]*?\*\//g, '')
const token = (name: string) => css.match(new RegExp(`--${name}:\\s*([^;]+);`))?.[1] ?? ''
const sizes = sizesFrom(token)
/** The same sums as in ref 11's page */
const inRef = (title: number, line: number, keys: number) => ({
  small: 31 + title + 15,
  open: 44 + Math.max(title * 1.06, line) + (keys ? 18 + keys + 10 : 18),
})

describe('how wide it is', () => {
  it('every size it needs is in tokens.css', () => {
    expect(Object.entries(sizes).filter(([, v]) => !Number.isFinite(v))).toEqual([])
  })

  it('as wide as its words, small and open, as in the reference; whole and even, so its middle is one place', () => {
    for (const [title, line, keys] of [[64.3, 211.2, 134], [88.7, 63.1, 0], [169.4, 82.5, 146.2], [101, 171.9, 128.6]] as const) {
      const { small, open } = layout({ title, line, keys }, sizes)
      const ref = inRef(title, line, keys)
      expect(small - ref.small).toBeGreaterThanOrEqual(0)
      expect(small - ref.small).toBeLessThan(2)
      expect(open - ref.open).toBeGreaterThanOrEqual(0)
      expect(open - ref.open).toBeLessThan(2)
      expect([small % 2, open % 2]).toEqual([0, 0])
    }
  })

  it('never wider than allowed: the words give way, the keys never do', () => {
    const { small, open, title, line, keysX } = layout({ title: 900, line: 1400, keys: 170 }, sizes)
    expect(small).toBeLessThanOrEqual(230)
    expect(open).toBeLessThanOrEqual(460)
    // The room there is for the words: 460 less what's before them, and the keys with their air
    expect(line).toBe(460 - 44 - 18 - 170 - 10)
    expect(title[1] * 1.06).toBeCloseTo(line, 5)
    expect(title[0]).toBe(230 - 31 - 15)
    expect(keysX).toBe(460 - 10 - 170)
  })

  describe('a name that’s too long', () => {
    /** 30 letters of 7 px in front, "_2027.pdf arrived" at the end */
    const name = { letters: Array.from({ length: 30 }, (_, i) => (i + 1) * 7), dots: 11, rest: 105 }
    const natural = { title: 30 * 7 + 105, line: 80, keys: 116, name }

    it('loses whole letters in its middle, and the shape is as wide as what’s left', () => {
      const { small, open, name: cut } = layout(natural, sizes)
      // Small: 184 px for the title, so 184 - 105 - 11 = 68 for its first letters: nine of them
      expect(cut?.head[0]).toBe(63)
      expect(small - (31 + 63 + 11 + 105 + 15)).toBeGreaterThanOrEqual(0)
      expect(small - (31 + 63 + 11 + 105 + 15)).toBeLessThan(2)
      // Open there's room for 460 - 44 - 18 - 116 - 10 = 272 px at 1.06: 140.6 for them, twenty
      expect(cut?.head[1]).toBe(140)
      expect(cut?.dots).toEqual([11, 11])
      expect(open - (44 + (140 + 11 + 105) * 1.06 + 18 + 116 + 10)).toBeLessThan(2)
    })

    it('is whole again where there’s room for it', () => {
      const { name: cut, title } = layout({ ...natural, title: 21 * 7 + 105, name: { ...name, letters: name.letters.slice(0, 21) } }, sizes)
      expect(cut?.head).toEqual([63, 147])
      expect(cut?.dots).toEqual([11, 0])
      expect(title[1]).toBe(21 * 7 + 105 + 1)
    })

    it('isn’t taken apart at all when it fits both ways', () => {
      expect(layout({ ...natural, title: 70 + 105, name: { ...name, letters: name.letters.slice(0, 10) } }, sizes).name).toBeUndefined()
    })

    it('keeps its end and the words even where nothing else fits', () => {
      const { name: cut, small } = layout({ ...natural, name: { ...name, rest: 230 } }, sizes)
      expect(cut?.head[0]).toBe(0)
      expect(small).toBeLessThanOrEqual(230)
    })
  })

  // The Mac's sheet of 30 December: "DESKTOP-4F7K2Q_Marketing_Department_…", and nothing of what had happened
  describe('a line with a long name in it', () => {
    const PC = 'DESKTOP-4F7K2Q_Marketing_Department_Second_Floor_Meeting_Room-3'
    const width = (words: string) => [...words].length * 7
    const fit = (line: string, names: string[], letters: number) => fitLine(line, names, width, letters * 7)
    it('the name gives way in its middle, what happened stays', () => {
      expect(fit(`${PC} isn’t connected right now`, [PC], 40)).toBe('DESKTOP-4…om-3 isn’t connected right now')
      expect(fit(`It was paused for too long, so ${PC} removed it`, [PC], 60)).toMatch(/^It was paused for too long, so DESKTOP-4.*…om-3 removed it$/)
      const MAC = 'Marketing Department Second Floor Laptop'
      expect(fit(`${MAC} isn’t connected right now`, [MAC], 40)).toMatch(/^Marketing.*…ptop isn’t connected right now$/)
      // (no gap beside the dots)
      expect(fit(`${MAC} Pro isn’t connected right now`, [`${MAC} Pro`], 40)).toMatch(/^Marketing\S*( \S+)*…Pro isn’t connected right now$/)
    })
    it('what stands in quotes is a name, too, and a file keeps its type', () => {
      expect(fit('“Microsoft Remote Desktop Connection Manager” marks copies as private', [], 44)).toMatch(/^“Microsoft.*…ager” marks copies as private$/)
      expect(fit('8 didn’t come: The_Big_Kitchen_Renovation_Final_Quote_2027.pdf and 7 more', ['The_Big_Kitchen_Renovation_Final_Quote_2027.pdf'], 46)).toMatch(/^8 didn’t come: The_Big_.*…2027\.pdf and 7 more$/)
    })
    it('of two names the longer one first; with room for it nothing is touched', () => {
      const line = `To Marketing-Department-Laptop-03 and ${PC}`
      const got = fit(line, ['Marketing-Department-Laptop-03', PC], 56)
      expect(width(got)).toBeLessThanOrEqual(56 * 7)
      expect(got).toMatch(/^To Marketing.* and DESKTOP.*…om-3$/)
      expect(fit('To Desk PC', ['Desk PC'], 40)).toBe('To Desk PC')
    })
    it('where that isn’t enough the second half goes: what’s left is a sentence, and true', () => {
      expect(fit(`It was paused for too long, so ${PC} removed what had arrived`, [PC], 50)).toBe('It was paused for too long')
      expect(fit('“The_Big_Kitchen_Final_Quote_2027.pdf” arrived damaged and was discarded', [], 45)).toMatch(/^“The_Big_.*2027\.pdf” arrived damaged$/)
    })
    it('where even that is too much both ends of the name still stand, and the line is cut as before', () => {
      expect(fit(`${PC} isn’t connected right now`, [PC], 12)).toBe('DESK…om-3 isn’t connected right now')
      expect(fit('A sentence that has no name in it at all', [], 10)).toBe('A sentence that has no name in it at all')
    })
  })

  it('without keys the words have all of it', () => {
    expect(layout({ title: 60, line: 1400, keys: 0 }, sizes).line).toBe(460 - 44 - 18)
  })

  it('words with room for them aren’t cut, not even for a fraction of a pixel', () => {
    const { title, line } = layout({ title: 100.37, line: 50.2, keys: 60 }, sizes)
    expect([...title, line]).toEqual([101.37, 101.37, 51.2])
  })
})

describe('when there’s room for the line and the keys (0: small, 1: open)', () => {
  const at = (natural: { title: number; line: number; keys: number }, p: number) => {
    const l = layout(natural, sizes)
    const shift = 13 * p
    return { ...l, edge: l.small + (l.open - l.small) * p, line: 31 + shift + Math.min(natural.line, l.line), keys: l.keysX - 13 * (1 - p) + natural.keys }
  }
  it.each([
    [{ title: 64, line: 211, keys: 134 }],
    [{ title: 185, line: 82, keys: 146 }],
    [{ title: 88, line: 63, keys: 0 }],
    [{ title: 88, line: 150, keys: 0 }],
    [{ title: 40, line: 1400, keys: 170 }],
    [{ title: 900, line: 20, keys: 60 }],
  ])('%o: the shape has passed them when they begin to show', (natural) => {
    const { lineFrom, keysFrom } = layout(natural, sizes)
    for (const from of [lineFrom, keysFrom]) {
      expect(from).toBeGreaterThanOrEqual(0)
      expect(from).toBeLessThan(1)
    }
    const line = at(natural, lineFrom)
    expect(line.line).toBeLessThanOrEqual(line.edge)
    if (natural.keys) {
      const keys = at(natural, keysFrom)
      expect(keys.keys).toBeLessThanOrEqual(keys.edge)
    }
  })
})

describe('what a screen reader hears', () => {
  it('all of it, once, and that it can be done in the window too', () => {
    expect(spoken(message('not_shared'))).toBe('Not shared. “Tor Browser” marks copies as private. Send anyway: you can do that in Ithmo’s window too.')
    const two: CoreMessage = message('arrived', {
      title: { words: '3 photos arrived' },
      line: 'From Desk PC · in Downloads',
      keys: [{ does: 'copy', label: 'Copy', main: false }, { does: 'show', label: 'Show', main: true }],
    })
    expect(spoken(two)).toBe('3 photos arrived. From Desk PC, in Downloads. Copy or Show: you can do that in Ithmo’s window too.')
  })
  it('a name and its words are one title; a question keeps its mark; without keys there’s nothing to do', () => {
    expect(spoken(message('arrived', { title: { name: 'plan.pdf', words: 'arrived' }, line: 'Keep them together in one folder?', keys: [] }))).toBe('plan.pdf arrived. Keep them together in one folder?')
  })
  it('at once only for the two questions', () => {
    const kinds: CoreNewsKind[] = ['not_shared', 'clipboard_sent', 'clipboard_not_sent', 'arrived', 'wants_to_send', 'wants_to_pair', 'stopped', 'not_synced', 'shelf_full', 'pairing_locked', 'not_done']
    expect(kinds.filter(urgent)).toEqual(['wants_to_send', 'wants_to_pair'])
  })
})
