/* "Report a problem" (Mission 11 §11.2): what's in the text box when the sheet opens, where
   Ithmo knows it already, and what happens with the finished report. */
import { describe, expect, it } from 'vitest'
import { composing } from './composing'
import { fileName, keeps, opensWith, slowWords, stoppedWords } from './report'
import type { Kept } from './report'

describe('what Ithmo already knows', () => {
  it('a slow transfer: which way, how fast and over what', () => {
    expect(slowWords({ direction: 'out', name: 'Desk PC', rate: 12e6, link: 'wifi' })).toBe('Sending to Desk PC was slow: 12 MB/s over Wi-Fi.')
    expect(slowWords({ direction: 'in', name: 'Desk PC', rate: 1.5e6, link: 'ethernet' })).toBe('Receiving from Desk PC was slow: 1.5 MB/s over Ethernet.')
  })
  it('before a speed is known, no number is made up', () => {
    expect(slowWords({ direction: 'out', name: 'Desk PC', rate: 0, link: 'wifi' })).toBe('Sending to Desk PC was slow, over Wi-Fi.')
  })
  it('a transfer that stopped: the same reason as on the screen', () => {
    const failure = 'Desk PC ran out of space. Your files are still on this Mac.'
    expect(stoppedWords({ direction: 'out', name: 'Desk PC', failure })).toBe('Sending to Desk PC stopped. Desk PC ran out of space. Your files are still on this Mac.')
    expect(stoppedWords({ direction: 'in', name: 'Desk PC' })).toBe('Receiving from Desk PC stopped.')
  })
})

describe('the saved report', () => {
  it('is called by its name, wherever it is', () => {
    expect(fileName('/Users/sam/Downloads/Ithmo report 22 Dec.txt')).toBe('Ithmo report 22 Dec.txt')
    expect(fileName('C:\\Users\\sam\\Downloads\\Ithmo report 22 Dec (2).txt')).toBe('Ithmo report 22 Dec (2).txt')
  })
})

// Nothing somebody typed is lost by Esc, ×, Cancel or a transfer that takes the screen
describe('what was typed and not saved', () => {
  const slow = 'Sending to Desk PC was slow: 12 MB/s over Wi-Fi.'
  /** Opened, changed to these words, and closed without a report */
  const closed = (about: string, words: string, kept: Kept | null = null) => keeps(words, opensWith(about, kept), kept)

  it('is there the next time, after what Ithmo filled in then', () => {
    const kept = closed(slow, `${slow} Since today.`)
    expect(opensWith('', kept)).toEqual({ about: slow, words: `${slow} Since today.`, hide: slow })
    // …and still is after another look at it
    expect(closed('', `${slow} Since today.`, kept)).toBe(kept)
  })
  it('Ithmo’s own words alone are nothing typed: the next, other problem doesn’t open with them', () => {
    expect(closed(slow, slow)).toBeNull()
    expect(closed(slow, `${slow} `)).toBeNull()
    expect(opensWith('', closed(slow, slow))).toEqual({ about: '', words: '', hide: '' })
  })
  it('what Ithmo knows now comes before it, instead of what it knew then', () => {
    const kept = closed(slow, `${slow}\nSince today.`)
    const stopped = 'Sending to Desk PC stopped.'
    expect(opensWith(stopped, kept)).toEqual({ about: stopped, words: `${stopped}\nSince today.`, hide: `${stopped}\n${slow}` })
    expect(opensWith(stopped, closed('', 'It’s stuck.'))).toEqual({ about: stopped, words: `${stopped} It’s stuck.`, hide: stopped })
  })
  it('with Ithmo’s sentence changed, all of it is kept as it is, and the names in it are still known as Ithmo’s', () => {
    const kept = closed(slow, `Again. ${slow}`)
    expect(kept).toEqual({ about: '', typed: `Again. ${slow}`, hide: slow })
    // …also after the next look at it, and with something new in front
    expect(opensWith('', kept)).toEqual({ about: '', words: `Again. ${slow}`, hide: slow })
    const stopped = 'Receiving from Studio Mac stopped.'
    expect(opensWith(stopped, kept).hide).toBe(`${stopped}\n${slow}`)
    expect(closed(stopped, `Look: ${stopped} Again. ${slow}`, kept)?.hide).toBe(`${stopped}\n${slow}`)
  })
  it('taken out again, nothing is left of it', () => {
    const kept = closed(slow, `${slow} Since today.`)
    expect(closed('', slow, kept)).toBeNull()
    expect(closed('', '', kept)).toBeNull()
  })
})

describe('a key that belongs to the input method', () => {
  it('is known by its old code too: the Mac’s engine says it isn’t composing any more on the Esc that ended it', () => {
    expect(composing({ isComposing: true, keyCode: 27 })).toBe(true)
    expect(composing({ isComposing: false, keyCode: 229 })).toBe(true)
    expect(composing({ isComposing: false, keyCode: 27 })).toBe(false)
  })
})
