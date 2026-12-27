/* The core's messages while Ithmo is in front (Mission 11 §7.2): the same words as its pop-up's, in the note
   or, when it's only good news, as the window says its own. */
import { describe, expect, it } from 'vitest'
import { noteSamples } from '../dev/noteSamples'
import { aboutKind } from '../engine/noteWords'
import { fromCore } from './messages'

const samples = noteSamples()
const note = (name: keyof typeof samples) => {
  const got = fromCore(7, samples[name])
  if (!('note' in got)) throw new Error(`${name} isn’t a note`)
  return got.note
}

describe('the core’s messages in the window', () => {
  it('keep their words, their icon and their keys; each key asks the core for what it does', () => {
    const n = note('arrived-many')
    expect(n).toMatchObject({ title: { words: '427 files arrived' }, line: 'Keep them together in one folder?', icon: 'file', core: 7 })
    expect(n.keys).toEqual([
      { label: 'Leave them', main: false, does: { type: 'core', does: 'leave_them' } },
      { label: 'One folder', main: true, does: { type: 'core', does: 'one_folder' } },
    ])
    expect(note('wants_to_send').title).toEqual({ name: 'Anna’s laptop', words: 'wants to send' })
  })
  it('good news with nothing to press is said as the window says its own', () => {
    expect(fromCore(7, samples.clipboard_sent)).toEqual({ said: { text: 'Clipboard sent to Desk PC' } })
    expect(fromCore(7, samples['clipboard_sent-files'])).toEqual({ said: { text: 'Sending 3 files to Desk PC and Studio iMac' } })
    // Mission 12, item 11: a send that's complete, while another page is open
    expect(fromCore(7, samples.sent)).toEqual({ said: { text: '3gb.bin sent to Desk PC' } })
  })
  it('a send that left some behind is a note, with the way to its screen', () => {
    expect(note('sent-part')).toMatchObject({ kind: 'sent', title: { words: '25 of 27 sent' }, line: '2 didn’t go: IMG_2042.heic and 1 more', failed: true })
    expect(note('sent-part').keys.map((k) => k.label)).toEqual(['Open'])
  })
  it('everything else is a note, whatever it is', () => {
    for (const [name, m] of Object.entries(samples)) expect('note' in fromCore(1, m), name).toBe(m.kind !== 'clipboard_sent' && name !== 'sent')
  })
  it('there’s one clipboard: what’s said about it now takes the place of what was said before, by the core or by the window', () => {
    const clipboard = aboutKind({ type: 'sendClipboard' })
    for (const name of ['not_shared', 'clipboard_not_sent', 'not_synced'] as const) expect(note(name).kind, name).toBe(clipboard)
    expect(note('shelf_full').kind).toBe(aboutKind({ type: 'shelfAdd', name: '', text: '', private: false }))
    // …and nothing else of the core's shares a kind
    const kinds = (['arrived', 'wants_to_send', 'wants_to_pair', 'stopped', 'pairing_locked', 'shelf_full', 'not_shared'] as const).map((name) => note(name).kind)
    expect(new Set(kinds).size).toBe(kinds.length)
  })
  it('only what went wrong is said at once to a screen reader', () => {
    const wrong = Object.entries(samples).filter(([name, m]) => m.kind !== 'clipboard_sent' && name !== 'sent' && note(name as keyof typeof samples).failed).map(([, m]) => m.kind)
    expect(new Set(wrong)).toEqual(new Set(['sent', 'clipboard_not_sent', 'stopped', 'not_synced', 'shelf_full', 'pairing_locked', 'not_done']))
  })
})
