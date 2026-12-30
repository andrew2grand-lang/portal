/* Mission 11 §6: what's typed for the Shelf is never lost by accident, and a
   text that's too long is said before the core refuses it. The ways to leave are
   pressed in scripts/shelf-note.mjs; here is what they may and may not do to
   what was typed. */
import { readFileSync } from 'node:fs'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { shelfId } from './ids'
import {
  MAX_TEXT,
  TOO_LONG,
  beginKeeping,
  bringBack,
  changeSaved,
  draftOf,
  edits,
  endKeeping,
  enoughToMeasure,
  fileMade,
  fileSent,
  fileStands,
  forgetChanges,
  forgetRead,
  forgetWriting,
  isChanged,
  isUnsaved,
  isWriting,
  itemIsNow,
  itemsAre,
  keepDrafts,
  leaveChange,
  noteKept,
  openChange,
  pageOf,
  pasted,
  pickUp,
  putDown,
  shapeOf,
  subscribeWriting,
  tellWriting,
  tooLong,
  undoChange,
  wouldBeLost,
  writeChange,
  writeNote,
  writing,
} from './shelfNote'

const A = shelfId('a'.repeat(32))
const B = shelfId('b'.repeat(32))

beforeEach(forgetWriting)

const NOTHING = { note: '', changes: [] }
/** Items on the Shelf that aren't private */
const on = (...ids: (typeof A)[]) => ids.map((id) => ({ id, private: false }))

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
  it('says so; what to do instead is a key (the owner, 24 Dec)', () => {
    expect(TOO_LONG).toBe('That’s too long for the Shelf.')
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

// (Mission 12, item 27, in place of Mission 11 §6 and §13, where every text was: one that isn't private is on this
// computer while it's typed, so an end takes only a private one with it)
describe('the app is told that something would be lost, so that nothing ends over it without asking', () => {
  it('no at the start, then yes or no each time it turns, and never what: only a private one would be', () => {
    const said: unknown[][] = []
    const stop = tellWriting((...words) => said.push(words))
    writeNote({ text: 'h' })
    writeNote({ text: 'hunter2' })
    expect(said).toEqual([[false]])
    writeNote({ private: true })
    noteKept({ text: 'hunter2', private: true })
    openChange(A, { text: 'one', private: true, stamp: 1 })
    writeChange({ text: 'two' })
    leaveChange()
    stop()
    writeNote({ text: 'more', private: true })
    expect(said).toEqual([[false], [true], [false], [true], [false]])
  })
})

describe('too long for the Shelf, and sent as a file', () => {
  const NAME = 'Note 2026-12-24 07.15.00.txt'
  const LONG = 'a'.repeat(65_537)
  const sent = (what: 'note' | typeof A = 'note') => {
    fileMade(NAME, LONG, what)
    fileSent()
  }
  it('stays where it was typed until the file has arrived, and goes then', () => {
    writeNote({ text: LONG })
    sent()
    expect(writing().asFile).toMatchObject({ name: NAME, going: true })
    for (const phase of ['preparing', 'offered', 'running', 'paused', 'running']) {
      fileStands([phase])
      expect(writing().asFile?.going, phase).toBe(true)
      expect(writing().note.text).toBe(LONG)
      expect(isWriting(), 'quitting now would still lose it').toBe(true)
    }
    fileStands(['done'])
    expect(writing().note.text).toBe('')
    expect(writing().asFile).toBeNull()
    expect(isWriting()).toBe(false)
  })
  it('turned down, stopped or taken back: it’s still there, and can be sent again', () => {
    for (const over of ['declined', 'failed', 'cancelled', 'blocked']) {
      writeNote({ text: LONG })
      sent()
      fileStands(['offered'])
      fileStands([over])
      expect(writing().asFile?.going, over).toBe(false)
      expect(writing().note.text, over).toBe(LONG)
      // …and that card is put away
      fileStands([])
      expect(writing().asFile, over).toBeNull()
      expect(writing().note.text, over).toBe(LONG)
    }
  })
  it('no news of it isn’t the end of it', () => {
    writeNote({ text: LONG })
    sent()
    fileStands([])
    expect(writing().asFile?.going).toBe(true)
    // (it waits for its turn, then it goes)
    fileStands(['next'])
    expect(writing().asFile?.going).toBe(true)
  })
  it('it didn’t go, and goes only after “Try again” on the note about it', () => {
    writeNote({ text: LONG })
    fileMade(NAME, LONG, 'note')
    fileStands([])
    expect(writing().asFile?.going).toBe(false)
    fileStands(['offered'])
    expect(writing().asFile?.going).toBe(true)
  })
  it('to several computers: once it’s on one of them', () => {
    writeNote({ text: LONG })
    sent()
    fileStands(['running', 'declined'])
    expect(writing().note.text).toBe(LONG)
    fileStands(['done', 'declined'])
    expect(writing().note.text).toBe('')
  })
  it('what was typed on in the meantime stays', () => {
    writeNote({ text: LONG })
    sent()
    writeNote({ text: `${LONG} and more` })
    fileStands(['done'])
    expect(writing().note.text).toBe(' and more')
  })
  it('a kept item’s change stays as it is: the item still says what it said', () => {
    openChange(A, { text: 'one', private: false, stamp: 1 })
    writeChange({ text: LONG })
    writeNote({ text: 'something else' })
    sent(A)
    fileStands(['done'])
    expect(writing().change?.text).toBe(LONG)
    expect(writing().note.text).toBe('something else')
  })
})

describe('while the core is keeping it', () => {
  it('nobody can keep it twice: the small box and the page share that too', () => {
    writeNote({ text: 'one' })
    expect(beginKeeping()).toBe(true)
    expect(writing().keeping).toEqual(['note'])
    expect(beginKeeping()).toBe(false)
    // a kept item's change is another matter
    expect(beginKeeping(A)).toBe(true)
    expect(beginKeeping(A)).toBe(false)
    expect(beginKeeping(B)).toBe(true)
  })
  it('its lock stays: closed a moment later it would say “private” about one that isn’t', () => {
    writeNote({ text: 'hunter2' })
    beginKeeping()
    writeNote({ private: true })
    expect(writing().note).toEqual({ text: 'hunter2', private: false })
    writeNote({ text: 'hunter2 and more' })
    expect(writing().note.text).toBe('hunter2 and more')
    endKeeping()
    writeNote({ private: true })
    expect(writing().note.private).toBe(true)
  })
  it('every answer ends it, yes or no', () => {
    beginKeeping()
    beginKeeping(A)
    endKeeping()
    expect(writing().keeping).toEqual([A])
    endKeeping(A)
    expect(writing().keeping).toEqual([])
    expect(beginKeeping()).toBe(true)
  })
})

describe('what isn’t private is on this computer while it’s typed (Mission 12, item 27)', () => {
  const was = { text: 'Flat 3, 18 Example Road', private: false, stamp: 1 }
  const stops: (() => void)[] = []
  afterEach(() => stops.splice(0).forEach((stop) => stop()))
  /** A core that has it written when it's told to say so */
  const slow = () => {
    const [said, answers]: [unknown[], ((ok: boolean) => void)[]] = [[], []]
    return {
      said,
      keep: (draft: unknown) => (said.push(draft), new Promise<boolean>((done) => answers.push(done))),
      answer: async (ok = true) => {
        answers.shift()?.(ok)
        await new Promise((done) => setTimeout(done))
      },
    }
  }
  it('the note with its line breaks, and an item’s new text with the version it was changed from', () => {
    writeNote({ text: 'one\n\ntwo' })
    openChange(A, was)
    expect(draftOf(writing())).toEqual({ note: 'one\n\ntwo', changes: [] })
    writeChange({ text: 'Flat 4' })
    expect(draftOf(writing())).toEqual({ note: 'one\n\ntwo', changes: [{ id: A, text: 'Flat 4', was }] })
  })
  it('nothing of a private one: not the note, not a change under a lock, nor one to an item that was private', () => {
    writeNote({ text: 'hunter2', private: true })
    for (const [kept, lock] of [[was, true], [{ ...was, private: true }, true], [{ ...was, private: true }, false]] as const) {
      openChange(A, kept)
      writeChange({ text: 'hunter3', private: lock })
      expect(draftOf(writing())).toEqual(NOTHING)
    }
  })
  it('the core hears of every letter, one after the other, and the last is never left out', async () => {
    const { said, keep, answer } = slow()
    stops.push(keepDrafts(keep, NOTHING))
    for (const text of ['M', 'Mi', 'Mil', 'Milk']) writeNote({ text })
    expect(said).toEqual([{ note: 'M', changes: [] }])
    await answer()
    expect(said.slice(1)).toEqual([{ note: 'Milk', changes: [] }])
    await answer()
    expect(said).toHaveLength(2)
  })
  it('something is pasted: nothing is handed over before it’s known whether that’s a private copy; one is locked', async () => {
    const { said, keep, answer } = slow()
    stops.push(keepDrafts(keep, NOTHING))
    for (const [text, secret] of [['Milk', false], ['Milk hunter2', true]] as const) {
      let tell: (secret: boolean) => void = () => {}
      const before = said.length
      pasted(new Promise((r) => (tell = r)), text.split(' ').at(-1)!)
      writeNote({ text })
      expect(said).toHaveLength(before)
      tell(secret)
      await vi.waitFor(() => expect(said).toHaveLength(before + 1))
      await answer()
    }
    expect(said).toEqual([{ note: 'Milk', changes: [] }, NOTHING])
    expect(writing().note).toEqual({ text: 'Milk hunter2', private: true })
  })
  it('…into an item’s page as well; what’s gone again by then locks nothing, and no answer is none', async () => {
    openChange(A, was)
    const yes = Promise.resolve(true)
    pasted(yes, 'hunter2', A)
    writeChange({ text: 'Flat hunter2' })
    await yes
    await vi.waitFor(() => expect(writing().change?.private).toBe(true))
    pasted(yes, 'hunter2')
    pasted(Promise.reject(new Error('stopped')), 'Milk')
    writeNote({ text: 'Milk' })
    await new Promise((r) => setTimeout(r))
    expect(writing().note).toEqual({ text: 'Milk', private: false })
    expect(draftOf(writing()).note).toBe('Milk')
  })
  it.each([
    ['kept', () => noteKept({ text: 'Milk', private: false })],
    ['emptied by hand', () => writeNote({ text: '' })],
    ['locked', () => writeNote({ private: true })],
  ])('%s: the core hears that there’s nothing any more', async (_, act) => {
    const { said, keep, answer } = slow()
    stops.push(keepDrafts(keep, NOTHING))
    writeNote({ text: 'Milk' })
    await answer()
    act()
    expect(said.at(-1)).toEqual(NOTHING)
  })
  it('couldn’t it be written, it would be lost, and is asked about like a private one, until it could', async () => {
    vi.useFakeTimers()
    const answers = [true, false, false, true]
    const keep = vi.fn(() => Promise.resolve(answers.shift() ?? true))
    stops.push(keepDrafts(keep, NOTHING), () => vi.useRealTimers())
    writeNote({ text: 'Milk' })
    await vi.advanceTimersByTimeAsync(0)
    expect(wouldBeLost()).toBe(false)
    // (it's written a moment after it was handed over: so there's one more look)
    await vi.advanceTimersByTimeAsync(1000)
    expect([keep.mock.calls.length, wouldBeLost()]).toEqual([2, true])
    await vi.advanceTimersByTimeAsync(5000)
    expect([keep.mock.calls.length, wouldBeLost()]).toEqual([3, true])
    await vi.advanceTimersByTimeAsync(5000)
    expect([keep.mock.calls.length, wouldBeLost()]).toEqual([4, false])
    // …and then it's left alone
    await vi.advanceTimersByTimeAsync(60_000)
    expect(keep).toHaveBeenCalledTimes(4)
  })
  it('after a start it’s back in its place, and nobody writes it down again', () => {
    const draft = { note: 'one\n\ntwo', changes: [{ id: A, text: 'Flat 4', was }] }
    const { said, keep } = slow()
    bringBack(draft)
    stops.push(keepDrafts(keep, draft))
    expect(writing().note).toEqual({ text: 'one\n\ntwo', private: false })
    // (an item's page doesn't open by itself: its row says that it isn't saved yet)
    expect([writing().change, isUnsaved(A)]).toEqual([null, true])
    expect(said).toEqual([])
    pickUp(A)
    expect(writing().change).toEqual({ id: A, text: 'Flat 4', private: false, was })
    expect(isChanged(writing().change)).toBe(true)
  })
  it('what somebody typed before it was back stays, under it', () => {
    const { said, keep } = slow()
    writeNote({ text: 'quick' })
    bringBack({ note: 'one', changes: [] })
    stops.push(keepDrafts(keep, { note: 'one', changes: [] }))
    expect(writing().note).toEqual({ text: 'one\nquick', private: false })
    expect(said).toEqual([{ note: 'one\nquick', changes: [] }])
  })
})

describe('a private one is in memory only', () => {
  afterEach(() => vi.unstubAllGlobals())
  it('nothing is written anywhere', () => {
    const told = vi.fn(() => Promise.resolve(true))
    const stop = keepDrafts(told)
    const setItem = vi.fn()
    vi.stubGlobal('localStorage', { getItem: () => null, setItem, removeItem: vi.fn() })
    vi.stubGlobal('sessionStorage', { getItem: () => null, setItem, removeItem: vi.fn() })
    const said = (['log', 'info', 'warn', 'error', 'debug'] as const).map((k) => vi.spyOn(console, k).mockImplementation(() => {}))
    writeNote({ private: true })
    writeNote({ text: 'hunter2' })
    openChange(A, { text: 'hunter3', private: true, stamp: 1 })
    writeChange({ text: 'hunter4' })
    stop()
    expect(told).not.toHaveBeenCalled()
    expect(setItem).not.toHaveBeenCalled()
    for (const spy of said) {
      expect(spy).not.toHaveBeenCalled()
      spy.mockRestore()
    }
  })
})

describe('a kept item that’s being changed', () => {
  const was = { text: 'Flat 3, 18 Example Road', private: false, stamp: 1 }
  it('begins as it’s kept: nothing has changed', () => {
    openChange(A, was)
    expect(writing().change).toEqual({ id: A, text: was.text, private: false, was })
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
    openChange(A, { text: 'one\r\ntwo\rthree', private: false, stamp: 1 })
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
    expect(writing()).toMatchObject({ note: { text: 'half a sentence', private: true }, change: null, keeping: [], asFile: null })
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
    expect(writing().change).toEqual({ id: A, text: 'Flat 4, second floor', private: false, was: { ...sent, stamp: 1 } })
  })
  it('an answer about one that’s been left does nothing to the next', () => {
    openChange(A, was)
    leaveChange()
    openChange(B, { text: 'something else', private: false, stamp: 1 })
    writeChange({ text: 'something else, changed' })
    changeSaved({ text: 'Flat 4', private: false }, A)
    expect(writing().change?.text).toBe('something else, changed')
    expect(isChanged(writing().change)).toBe(true)
  })
  it('what was only read is forgotten when the Shelf goes; a change isn’t', () => {
    openChange(A, was)
    forgetRead()
    expect(writing().change).toBeNull()
    openChange(A, was)
    writeChange({ text: 'Flat 4' })
    forgetRead()
    expect(writing().change?.text).toBe('Flat 4')
  })
  it('there’s something that isn’t kept yet: a note with words in it, or a change', () => {
    expect(isWriting()).toBe(false)
    writeNote({ text: ' \n ', private: true })
    expect(isWriting()).toBe(false)
    writeNote({ text: 'a' })
    expect(isWriting()).toBe(true)
    writeNote({ text: '' })
    openChange(A, was)
    expect(isWriting()).toBe(false)
    writeChange({ private: true })
    expect(isWriting()).toBe(true)
  })
  it('nothing open: nothing to change', () => {
    writeChange({ text: 'into the void' })
    expect(writing().change).toBeNull()
  })
})

// Mission 12, item 26, in place of "Leave without saving?" (Mission 11 §6)
describe('a page that’s made small keeps what isn’t saved', () => {
  const was = { text: 'Flat 3, 18 Example Road', private: false, stamp: 1 }
  const other = { text: 'Wi-Fi: Home-5G', private: false, stamp: 1 }
  const place = { from: 3, to: 3, top: 0, seen: true }
  it('several at once, each with its own text and place, until its page opens again', () => {
    openChange(A, was)
    writeChange({ text: 'Flat 4' })
    putDown(place)
    openChange(B, other)
    writeChange({ text: 'Wi-Fi: Home-6G' })
    putDown()
    expect([writing().change, isUnsaved(A), isUnsaved(B)]).toEqual([null, true, true])
    expect(draftOf(writing()).changes.map((c) => [c.id, c.text])).toEqual([[A, 'Flat 4'], [B, 'Wi-Fi: Home-6G']])
    expect(pickUp(A)).toEqual(place)
    expect(writing().change).toEqual({ id: A, text: 'Flat 4', private: false, was })
    expect([isUnsaved(A), isUnsaved(B)]).toEqual([true, true])
    expect(pickUp(shelfId('c'.repeat(32)))).toBeNull()
    expect(writing().change?.id).toBe(A)
  })
  it('one that was only read is let go of: it may have changed by the next time', () => {
    openChange(A, was)
    putDown(place)
    expect([writing().change, isUnsaved(A)]).toEqual([null, false])
  })
  it('Undo changes: what’s kept is on the page again, and nothing is left to save', () => {
    openChange(A, was)
    writeChange({ text: 'Flat 4', private: true })
    undoChange()
    expect(writing().change).toEqual({ id: A, text: was.text, private: false, was })
    putDown()
    expect(isUnsaved(A)).toBe(false)
  })
  it('saved a moment after its page was made small: it’s over, except for what was typed on', () => {
    openChange(A, was)
    writeChange({ text: 'Flat 4' })
    const sent = { text: 'Flat 4', private: false }
    putDown()
    changeSaved(sent, A)
    expect(isUnsaved(A)).toBe(false)
    openChange(A, was)
    writeChange({ text: 'Flat 4, second floor' })
    putDown()
    changeSaved(sent, A)
    expect(isUnsaved(A)).toBe(true)
    pickUp(A)
    expect(writing().change).toMatchObject({ text: 'Flat 4, second floor', was: { ...sent, stamp: 1 } })
  })
  it('removed here: the change goes with it. Clear Shelf: all of them', () => {
    for (const ids of [[A], null]) {
      itemsAre(on(A))
      openChange(A, was)
      writeChange({ text: 'Flat 4' })
      putDown()
      forgetChanges(ids)
      itemsAre(on())
      expect([isUnsaved(A), writing().note.text]).toEqual([false, ''])
    }
  })
  it('removed on another computer: what was typed goes into the box, under what’s there', () => {
    itemsAre(on(A, B))
    writeNote({ text: 'Milk' })
    openChange(A, was)
    writeChange({ text: 'Flat 4' })
    putDown()
    itemsAre(on(B))
    expect([isUnsaved(A), writing().note]).toEqual([false, { text: 'Milk\n\nFlat 4', private: false }])
    // …and with its page open, once that’s made small (until then the page says so, and has the key that keeps it)
    openChange(B, { ...other, private: true })
    writeChange({ text: 'hunter2' })
    itemsAre(on())
    expect(writing().change?.text).toBe('hunter2')
    putDown()
    expect(writing().note).toEqual({ text: 'Milk\n\nFlat 4\n\nhunter2', private: true })
    expect(draftOf(writing())).toEqual({ note: '', changes: [] })
  })
  it('…one whose lock alone was turned has nothing to keep', () => {
    itemsAre(on(A))
    openChange(A, was)
    writeChange({ private: true })
    putDown()
    itemsAre(on())
    expect([isUnsaved(A), writing().note.text]).toEqual([false, ''])
  })
  // (the review of Mission 12: both texts stayed in the draft's file, Quit didn't ask, and the page showed it readable)
  it('locked on another computer: what waits is private at once, isn’t written down, and an end asks', () => {
    itemsAre(on(A, B))
    openChange(A, was)
    writeChange({ text: 'Flat 4' })
    putDown()
    expect([draftOf(writing()).changes.length, wouldBeLost()]).toEqual([1, false])
    itemsAre([{ id: A, private: true }, ...on(B)])
    expect([draftOf(writing()), wouldBeLost()]).toEqual([NOTHING, true])
    pickUp(A)
    expect(writing().change).toMatchObject({ text: 'Flat 4', private: true, was: { private: true } })
    // …and brought back after a start, whichever is there first
    for (const first of [true, false]) {
      forgetWriting()
      const [items, back] = [() => itemsAre([{ id: A, private: true }]), () => bringBack({ note: '', changes: [{ id: A, text: 'Flat 4', was }] })]
      for (const act of first ? [items, back] : [back, items]) act()
      expect(draftOf(writing())).toEqual(NOTHING)
    }
  })
  it('…with its page open: what was typed is under the lock at once; one that’s only read goes back to its dots', () => {
    itemsAre(on(A))
    openChange(A, was)
    writeChange({ text: 'Flat 4' })
    itemsAre([{ id: A, private: true }])
    expect([writing().change?.private, draftOf(writing())]).toEqual([true, NOTHING])
    forgetWriting()
    itemsAre(on(A))
    openChange(A, was)
    itemsAre([{ id: A, private: true }])
    expect(writing().change).toBeNull()
    // (one that was private when it was opened stays readable for whoever revealed it)
    openChange(A, { ...was, private: true })
    itemsAre([{ id: A, private: true }])
    expect(writing().change?.text).toBe(was.text)
  })
  it('back after a start, and its item is gone: in the box, whichever is there first', () => {
    const draft = { note: 'Milk', changes: [{ id: A, text: 'Flat 4', was }] }
    bringBack(draft)
    // (nobody knows yet what’s on the Shelf)
    expect(isUnsaved(A)).toBe(true)
    itemsAre(on(B))
    expect(writing().note.text).toBe('Milk\n\nFlat 4')
    forgetWriting()
    itemsAre(on(B))
    bringBack(draft)
    expect(writing().note.text).toBe('Milk\n\nFlat 4')
  })
  it('a private one would be lost, small or not', () => {
    openChange(A, { ...was, private: true })
    writeChange({ text: 'hunter3' })
    putDown()
    expect(wouldBeLost()).toBe(true)
    forgetChanges([A])
    expect(wouldBeLost()).toBe(false)
  })
})

describe('what’s on the page', () => {
  const item = { id: A, name: '', private: true, from: 'x', fromName: 'Desk PC', mine: false, at: 0, stamp: 1 }
  const was = { text: 'hunter2', private: true, stamp: 1 }
  const note = { text: 'hunter2', private: true }
  const calm = { stale: false, apart: false }
  it('a new note: the draft, as the small box has it', () => {
    writeNote({ text: 'half a sentence' })
    expect(pageOf(undefined, writing(), [item])).toEqual({ note: { text: 'half a sentence', private: false }, changed: false, ...calm })
  })
  it('a kept one that nobody has read yet has no text here', () => {
    expect(pageOf(A, writing(), [item])).toEqual({ id: A, item, note: null, changed: false, ...calm })
  })
  it('…nor has another one the text of the last', () => {
    openChange(B, was)
    expect(pageOf(A, writing(), [item]).note).toBeNull()
  })
  it('read, and changed', () => {
    openChange(A, was)
    expect(pageOf(A, writing(), [item])).toMatchObject({ note, changed: false })
    writeChange({ private: false })
    expect(pageOf(A, writing(), [item])).toMatchObject({ note: { text: 'hunter2', private: false }, changed: true })
  })
  it('one that has gone meanwhile keeps its text here', () => {
    openChange(A, was)
    expect(pageOf(A, writing(), [])).toEqual({ id: A, item: undefined, note, changed: false, ...calm })
  })
})

describe('an item that’s changed on another computer while its page is open', () => {
  const item = { id: A, name: '', private: false, from: 'x', fromName: 'Desk PC', mine: false, at: 0, stamp: 2 }
  const open = (over: Partial<{ text: string; private: boolean }> = {}) => openChange(A, { text: 'one', private: false, stamp: 1, ...over })
  const page = (over: Partial<typeof item> = {}) => pageOf(A, writing(), [{ ...item, ...over }])

  it('has to be read again, once', () => {
    open()
    expect(page({ stamp: 1 }).stale).toBe(false)
    expect(page().stale).toBe(true)
    itemIsNow(A, { text: 'one', private: false, stamp: 2 })
    expect(page().stale).toBe(false)
    // …but not what nobody has revealed
    leaveChange()
    expect(page({ private: true }).stale).toBe(false)
  })
  it('nobody typed here: the page says what it says now', () => {
    open()
    itemIsNow(A, { text: 'two\r\nlines', private: false, stamp: 2 })
    expect(page()).toMatchObject({ note: { text: 'two\nlines', private: false }, changed: false, apart: false })
  })
  it('…a private one goes back to its dots: its new text isn’t here until somebody asks', () => {
    open({ private: true })
    itemIsNow(A, { text: 'two', private: true, stamp: 2 })
    expect(page({ private: true }).note).toBeNull()
    // locked there, the same text
    open()
    itemIsNow(A, { text: 'one', private: true, stamp: 2 })
    expect(page({ private: true }).note).toBeNull()
  })
  it('…but one that was read, and is the same, stays', () => {
    open({ private: true })
    itemIsNow(A, { text: 'one', private: true, stamp: 2 })
    expect(page({ private: true })).toMatchObject({ note: { text: 'one', private: true }, changed: false, stale: false })
  })
  it('something typed here stays, and the page knows that there are two', () => {
    open()
    writeChange({ text: 'one, mine' })
    itemIsNow(A, { text: 'one, theirs', private: false, stamp: 2 })
    expect(page()).toMatchObject({ note: { text: 'one, mine' }, changed: true, apart: true, stale: false })
    // The core is told which version this was made from
    expect(edits(writing().change!)).toEqual({ text: 'one, mine', private: null, seen: { text: 'one', private: false, stamp: 1 } })
    // Taken back, there's only theirs: read again
    writeChange({ text: 'one' })
    expect(page()).toMatchObject({ apart: false, stale: true })
    itemIsNow(A, { text: 'one, theirs', private: false, stamp: 2 })
    expect(page()).toMatchObject({ note: { text: 'one, theirs' }, changed: false, stale: false })
  })
  it('…there’s only one again when both say the same', () => {
    open()
    writeChange({ text: 'two' })
    itemIsNow(A, { text: 'two', private: false, stamp: 2 })
    expect(page()).toMatchObject({ changed: false, apart: false })
    writeChange({ text: 'three' })
    itemIsNow(A, { text: 'four', private: false, stamp: 3 })
    expect(page({ stamp: 3 }).apart).toBe(true)
    itemIsNow(A, { text: 'two', private: false, stamp: 4 })
    expect(page({ stamp: 4 })).toMatchObject({ note: { text: 'three' }, changed: true, apart: false })
  })
  it('a lock put on there is on here too, and what was typed under one stays under one', () => {
    open()
    writeChange({ text: 'mine' })
    itemIsNow(A, { text: 'one', private: true, stamp: 2 })
    expect(writing().change).toMatchObject({ text: 'mine', private: true, was: { private: true, stamp: 2 } })
    open({ private: true })
    writeChange({ text: 'mine' })
    itemIsNow(A, { text: 'one', private: false, stamp: 2 })
    expect(writing().change).toMatchObject({ text: 'mine', private: true, was: { private: false } })
  })
  it('a lock turned here waits to be saved, on the new text too', () => {
    open()
    writeChange({ private: true })
    itemIsNow(A, { text: 'two', private: false, stamp: 2 })
    expect(edits(writing().change!)).toEqual({ text: null, private: true, seen: { text: 'two', private: false, stamp: 2 } })
  })
  it('kept beside the other one it’s over, except for what was typed on meanwhile', () => {
    open()
    writeChange({ text: 'mine' })
    changeSaved({ text: 'mine', private: false }, A, 'beside')
    expect(writing().change).toBeNull()
    open()
    writeChange({ text: 'mine, and more' })
    changeSaved({ text: 'mine', private: false }, A, 'beside')
    expect(writing().change).toMatchObject({ text: 'mine, and more', was: { text: 'one', stamp: 1 } })
  })
  it('news about another item changes nothing', () => {
    open()
    itemIsNow(B, { text: 'two', private: false, stamp: 2 })
    expect(writing().change?.text).toBe('one')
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
