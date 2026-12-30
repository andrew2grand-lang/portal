/* The rule of the end-to-end test (Mission 11 §1.1): a key somebody can press, and nobody has
   checked, fails the run. This is the part of it that keeps the books. */
import { describe, expect, it } from 'vitest'
import { Ledger } from './keys.mjs'

const key = (name, more = {}) => ({ place: 'Received', role: 'button', name, off: false, by: null, popup: false, ...more })
const book = () => new Ledger({ os: 'win32' })

describe('names', () => {
  it('leaves out what changes from run to run', () => {
    const l = book()
    l.calls('<computer>', ['Desk PC', 'Desk PC 2'])
    l.calls('<item>', ['a note.txt'])
    expect(l.id(key('Remove Desk PC 2'))).toBe('Received · Remove <computer>')
    expect(l.id(key('Don’t send a note.txt', { place: 'Sending to Desk PC' }))).toBe('Sending to <computer> · Don’t send <item>')
    expect(l.id(key('Clear transfer history (12)…', { place: 'Desk PC wants to send you 3 items' }))).toBe(
      '<computer> wants to send you N items · Clear transfer history (N)…',
    )
  })

  it('one or many, files or items: the same key', () => {
    const l = book()
    l.calls('<item>', ['a note.txt'])
    const ids = (...keys) => new Set(keys.map((k) => l.id(k))).size
    expect(ids(...['1 file', '3 files', '1 item'].map((what) => key('Decline', { place: `Desk PC wants to send you ${what}` })))).toBe(1)
    expect(ids(key('Clear', { place: '1 item' }), key('Clear', { place: '12 items' }))).toBe(1)
    expect(ids(key('Remove a note.txt from history'), key('Remove 3 files from history'))).toBe(1)
    expect(ids(key('Don’t send a note.txt'), key('Don’t send 2 files'))).toBe(1)
    expect(ids(key('Send to 2 computers'), key('Send to a note.txt'))).toBe(2)
    expect(ids(key('Don’t send the 1 added item'), key('Don’t send the 3 added items'))).toBe(1)
    expect(ids(key('Don’t send the 3 added items'), key('Don’t send 3 items'))).toBe(2)
    // One screen: with a paired computer in the window it finds no others
    expect(ids(key('Look again', { place: 'No computers found' }), key('Look again', { place: 'No other computers found' }))).toBe(1)
  })

  it('a key that answers in its own words for a moment is still that key', () => {
    expect(book().id(key('Copied'))).toBe('Received · Copy')
    expect(book().id(key('Copied files'))).toBe('Received · Copied files')
    expect(book().id(key('Saving…', { place: '“Edit note”' }))).toBe('“Edit note” · Save')
  })

  it('tells a switch and a key with the same words apart, and has a word for a key without any', () => {
    expect(book().id(key('Clipboard sync'))).not.toBe(book().id(key('Clipboard sync', { role: 'switch' })))
    expect(book().id(key(''))).toBe('Received · (no name)')
  })
})

describe('at the end', () => {
  it('every key seen has to be checked', () => {
    const l = book()
    l.saw([key('Done'), key('Copy')], 'Received')
    l.checked(key('Done'), 'the screen goes')
    expect(l.verdict([]).unchecked).toEqual([{ key: 'Received · Copy', where: 'Received' }])
    l.checked(key('Copy'), 'the clipboard holds the files')
    expect(l.verdict([]).unchecked).toEqual([])
    expect(l.verdict([]).keys).toEqual({ 'Received · Copy': ['the clipboard holds the files'], 'Received · Done': ['the screen goes'] })
  })

  it('a key that was pressed in vain isn’t called unpressed: the check that failed has the word', () => {
    const l = book()
    l.saw([key('Copy'), key('Done')], 'Received')
    l.tried(key('Copy'))
    l.tried(key('Done'))
    l.checked(key('Done'), 'the screen goes')
    expect(l.verdict([]).unchecked).toEqual([])
    expect(l.verdict([]).vain).toEqual(['Received · Copy'])
  })

  it('a key that was greyed out all along counts too: nobody saw it work', () => {
    const l = book()
    l.saw([key('Pair', { off: true })], 'Pairing')
    expect(l.verdict([]).unchecked).toHaveLength(1)
  })

  it('an exception covers a key, with its reason; on its own system only', () => {
    const l = book()
    l.saw([key('Open')], 'Received')
    expect(l.verdict([{ key: 'Received · Open', why: 'opens another program' }]).unchecked).toEqual([])
    expect(l.verdict([{ key: 'Received · Open', on: ['linux'], why: 'no clipboard there' }]).unchecked).toHaveLength(1)
  })

  it('an exception that isn’t needed has to go', () => {
    const l = book()
    l.saw([key('Open')], 'Received')
    l.checked(key('Open'), 'it opens')
    expect(l.verdict([{ key: 'Received · Open', why: 'x' }]).idle).toEqual([{ key: 'Received · Open', but: 'it’s pressed and checked' }])
    expect(l.verdict([{ key: 'Received · Nothing', why: 'x' }]).idle).toContainEqual({ key: 'Received · Nothing', but: 'it’s never on screen' })
    expect(l.verdict([{ key: 'Received · Nothing', rare: true, why: 'x' }]).idle).toEqual([])
  })

  it('a key with something on top of it is a fault of its own, unless it’s the pop-up, which goes', () => {
    const l = book()
    l.saw([key('Done', { by: 'the key “Copy”' }), key('Copy', { by: 'the pop-up', popup: true })], 'Received')
    expect(l.verdict([]).covered).toEqual([{ key: 'Received · Done', by: 'the key “Copy”', where: 'Received' }])
  })
})

it('a key that moved away from under the mouse and had to be pressed again is told, and fails nothing', () => {
  const l = book()
  l.saw([key('About this speed')], 'Sending')
  l.tried(key('About this speed'))
  l.slipped(key('About this speed'), '<span class="line"> “20.7 of 70.0 MB”')
  l.checked(key('About this speed'), 'a card opens')
  const { slips, unchecked, vain } = l.verdict([])
  expect(slips).toEqual([{ key: 'Received · About this speed', got: '<span class="line"> “N.N of N.N MB”' }])
  expect([...unchecked, ...vain]).toEqual([])
})

it('what looks like a key and is none is in the books too, once per screen', () => {
  const ledger = new Ledger()
  ledger.pretends(['<div class="tile"> “photo 12.jpg”'], 'Received')
  ledger.pretends(['<div class="tile"> “photo 13.jpg”'], 'Received')
  ledger.pretends([], 'Sent')
  expect(ledger.verdict([]).pretenders).toEqual([{ what: '<div class="tile"> “photo N.jpg”', where: 'Received' }])
})

describe('the menu beside the clock', () => {
  const levels = [
    ['Open Ithmo', 'Pause clipboard sync', 'Quit Ithmo'],
    ['For 1 hour', 'Until Ithmo restarts'],
  ]
  it('its lines count like the keys of the window: one that nobody picks fails the run', () => {
    const l = book()
    l.menu('Beside the clock', levels, ['Pause clipboard sync', 'For 1 hour'], 'a check')
    const { keys, unchecked } = l.verdict([])
    expect(keys).toEqual({
      'Beside the clock · Pause clipboard sync': ['its own menu opens'],
      'Beside the clock, Pause clipboard sync · For N hour': ['what the check “a check” says'],
    })
    expect(unchecked.map((k) => k.key)).toEqual(['Beside the clock · Open Ithmo', 'Beside the clock · Quit Ithmo', 'Beside the clock, Pause clipboard sync · Until Ithmo restarts'])
  })
  it('only looked at, nothing in it is picked', () => {
    const l = book()
    l.menu('Beside the clock', [levels[0]], [], 'a check')
    expect(l.verdict([]).keys).toEqual({})
    expect(l.verdict([]).unchecked).toHaveLength(3)
  })
})
