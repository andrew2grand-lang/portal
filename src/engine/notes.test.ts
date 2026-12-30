/* Mission 11 §7.2: what failed or needs a decision shows in a note, one at a time. What follows what,
   what a refusal does to a note, and which notes the screen makes needless. */
import { describe, expect, it } from 'vitest'
import { COPIED_SINCE, answerNote, askedStill, closeKind, closeNote, noteShown, putNote, waiting } from './notes'
import type { Note, NoteDoes, Session, World } from './types'

const note = (id: number, kind: string, over: Partial<Note> = {}): Note => ({ id, kind, icon: 'warn', title: { words: `note ${id}` }, line: 'What to do.', keys: [], failed: true, ...over })
const key = (label: string, does: NoteDoes) => ({ label, does })
const PUT = key('Put on Shelf', { type: 'clipToShelf', count: 41 })
const ANYWAY = key('Send anyway', { type: 'sendPrivate', count: 41 })
const ids = (list: Note[]) => list.map((n) => n.id)

const world = (over: Partial<World> = {}): World =>
  ({ ready: true, firstRun: 'done', panel: null, peers: [{ id: 'b', name: 'Desk PC', paired: true, status: 'connected', yours: true }], sessions: [], queue: [], ownerSkipped: [], pairing: null, notes: [], settings: { pairingLocked: false }, ...over }) as unknown as World
const offer = { id: 't1', peer: 'b', direction: 'in', phase: 'offer' } as unknown as Session
const stopped = { id: 't2', peer: 'b', direction: 'out', phase: 'failed' } as unknown as Session
const sent = { id: 't4', peer: 'b', direction: 'out', phase: 'done' } as unknown as Session
const arrived = { id: 't3', peer: 'b', direction: 'in', phase: 'done' } as unknown as Session

describe('one at a time', () => {
  it('what came of a press shows at once: what was there waits behind it', () => {
    const list = putNote([note(1, 'log', { keys: [PUT] }), note(2, 'shelf')], note(3, 'clipboard'))
    expect(ids(list)).toEqual([3, 1, 2])
    expect(ids(putNote(list, note(4, 'shelf')))).toEqual([4, 3, 1])
  })
  it('news of another kind waits behind what’s there', () => {
    const list = putNote(putNote([], note(1, 'clipboard')), note(2, 'arrived'), true)
    expect(ids(list)).toEqual([1, 2])
    expect(noteShown(list, world())?.id).toBe(1)
    expect(waiting(list, world())).toBe(1)
    expect(noteShown(closeNote(list, 1), world())?.id).toBe(2)
  })
  it('newer news of the same kind takes the older one’s place, showing or waiting', () => {
    const list = [note(1, 'clipboard'), note(2, 'setting'), note(3, 'send')]
    expect(ids(putNote(list, note(4, 'clipboard'), true))).toEqual([4, 2, 3])
    expect(ids(putNote(list, note(4, 'setting'), true))).toEqual([1, 4, 3])
  })
  // (Mission 12, item 33: good news is a note too now)
  it('good news holds nothing up and never comes late: anything else takes its place', () => {
    const question = note(1, 'clipboard', { keys: [PUT] })
    const copied = putNote([question], note(2, 'said'))
    expect(ids(copied)).toEqual([2, 1])
    expect(ids(putNote(copied, note(3, 'shelf')))).toEqual([3, 1])
    expect(ids(putNote([note(2, 'said')], note(3, 'wants_to_pair'), true))).toEqual([3])
    expect(ids(putNote(copied, note(4, 'said')))).toEqual([4, 1])
    // …and what came by itself waits behind a question, never in front of it
    expect(ids(putNote([question], note(5, 'said'), true))).toEqual([1, 5])
  })
  it('what it was about is done again: it goes', () => {
    expect(ids(closeKind([note(1, 'clipboard'), note(2, 'setting')], 'clipboard'))).toEqual([2])
  })
})

describe('a key that’s refused', () => {
  const list = [note(1, 'clipboard', { title: { words: 'Not sent: it’s marked private' }, keys: [PUT, ANYWAY], busy: true })]
  it('says why in the note, under the same title, and can be pressed again', () => {
    const [n] = answerNote(list, list[0], 1, 'Desk PC isn’t connected right now.')
    expect(n.title.words).toBe('Not sent: it’s marked private')
    expect(n.line).toBe('Desk PC isn’t connected right now.')
    expect(n.keys).toEqual([PUT, ANYWAY])
    expect(n.busy).toBe(false)
  })
  it('something else was copied since: every key about that copy goes', () => {
    const [n] = answerNote(list, list[0], 1, COPIED_SINCE)
    expect(n.line).toBe(COPIED_SINCE)
    expect(n.keys).toEqual([])
  })
  it('…but not one about whatever is there now', () => {
    const now = key('Put on Shelf', { type: 'clipToShelf', count: null })
    expect(answerNote([note(1, 'clipboard', { keys: [now, ANYWAY] })], note(1, 'clipboard', { keys: [now, ANYWAY] }), 1, COPIED_SINCE)[0].keys).toEqual([now])
  })
  it('one that can never work with this goes, the other stays', () => {
    for (const why of ['Only text goes on the Shelf.', 'Too long for the Shelf (64 KB at most).'])
      expect(answerNote(list, list[0], 0, why)[0].keys, why).toEqual([ANYWAY])
    // …and one that can, once there's room, stays
    expect(answerNote(list, list[0], 0, 'The Shelf holds 200 items. Remove one first.')[0].keys).toEqual([PUT, ANYWAY])
  })
  it('it was closed before the answer came: it’s there again, with why', () => {
    expect(answerNote([], list[0], 1, COPIED_SINCE).map((n) => n.line)).toEqual([COPIED_SINCE])
  })
})

describe('what the screen says already', () => {
  const says = (kind: string, w: Partial<World>) => noteShown([note(1, kind)], world(w)) === undefined
  it('an offer on the screen needs no note; behind Settings it does', () => {
    expect(says('wants_to_send', { sessions: [offer] })).toBe(true)
    expect(says('wants_to_send', { sessions: [offer], panel: 'settings' })).toBe(false)
  })
  it('the same with somebody who wants to pair, a transfer that stopped, and what arrived', () => {
    const pairing = { peer: 'b', mine: false, step: 'asked' } as unknown as World['pairing']
    expect(says('wants_to_pair', { pairing })).toBe(true)
    expect(says('wants_to_pair', { pairing, panel: 'shelf' })).toBe(false)
    expect(says('stopped', { sessions: [stopped] })).toBe(true)
    expect(says('stopped', { sessions: [stopped], panel: 'clipboard' })).toBe(false)
    expect(says('arrived', { sessions: [arrived] })).toBe(true)
    expect(says('arrived', { sessions: [arrived], panel: 'history' })).toBe(false)
  })
  // The review of the whole: that a send had failed was said nowhere while somebody was in Settings
  it('how a transfer ended: its own screen, whatever it was; on every other page it’s a note', () => {
    for (const phase of ['failed', 'declined', 'blocked', 'paused', 'transfer'] as const) {
      const sessions = [{ ...stopped, phase } as Session]
      expect(says('stopped', { sessions }), phase).toBe(true)
      for (const panel of ['settings', 'clipboard', 'shelf', 'history'] as const) expect(says('stopped', { sessions, panel }), `${phase}, ${panel}`).toBe(false)
    }
    expect(says('stopped', { sessions: [arrived] })).toBe(false)
  })
  it('…and it goes with that transfer: sent again, or put away', () => {
    const none = { wants_to_send: false, wants_to_pair: false, pairing_locked: false, transfer: false, sent: false, stopped: false }
    const seen = askedStill(askedStill([note(1, 'stopped')], none), { ...none, stopped: true })
    expect(ids(seen)).toEqual([1])
    expect(ids(askedStill(seen, none))).toEqual([])
  })
  it('that a send is complete: its screen says it, and while its bar still fills it’s about to; no other page does', () => {
    for (const phase of ['done', 'transferring']) expect(says('sent', { sessions: [{ ...sent, phase } as Session] }), phase).toBe(true)
    for (const panel of ['settings', 'clipboard', 'shelf', 'history'] as const) expect(says('sent', { sessions: [sent], panel }), panel).toBe(false)
    expect(says('sent', { sessions: [arrived] })).toBe(false)
  })
  it('the note about it goes with the send', () => {
    const seen = askedStill([note(1, 'sent')], { wants_to_send: false, wants_to_pair: false, pairing_locked: false, transfer: false, sent: true, stopped: false })
    expect(ids(seen)).toEqual([1])
    expect(ids(askedStill(seen, { wants_to_send: false, wants_to_pair: false, pairing_locked: false, transfer: false, sent: false, stopped: false }))).toEqual([])
  })
  it('“Pairing is locked” stands above the stage, but not in Settings', () => {
    const settings = { pairingLocked: true } as World['settings']
    expect(says('pairing_locked', { settings })).toBe(true)
    expect(says('pairing_locked', { settings, panel: 'settings' })).toBe(false)
  })
  it('one that needs no showing doesn’t hold up the next', () => {
    const list = [note(1, 'wants_to_send'), note(2, 'setting')]
    expect(noteShown(list, world({ sessions: [offer] }))?.id).toBe(2)
    expect(waiting(list, world({ sessions: [offer] }))).toBe(0)
  })
  it('anything else shows, whatever is on the screen', () => {
    for (const kind of ['not_shared', 'clipboard', 'send', 'setting', 'shelf_full']) expect(says(kind, { sessions: [offer] }), kind).toBe(false)
  })
})

describe('a question that was answered elsewhere', () => {
  const none = { wants_to_send: false, wants_to_pair: false, pairing_locked: false, transfer: false, sent: false, stopped: false }
  it('goes once the core doesn’t have it any more, not before it has said so', () => {
    const list = [note(1, 'wants_to_send'), note(2, 'setting')]
    // The note can be quicker than the news it's about
    const early = askedStill(list, none)
    expect(ids(early)).toEqual([1, 2])
    const seen = askedStill(early, { ...none, wants_to_send: true })
    expect(seen[0].asked).toBe(true)
    expect(ids(askedStill(seen, none))).toEqual([2])
  })
  it('the same with pairing; an offer that’s there says nothing about it', () => {
    const seen = askedStill([note(1, 'wants_to_pair')], { ...none, wants_to_pair: true })
    expect(ids(askedStill(seen, { ...none, wants_to_pair: true }))).toEqual([1])
    expect(ids(askedStill(seen, { ...none, wants_to_send: true }))).toEqual([])
  })
  // The walk through the real app, 23 Dec
  it('“Pairing is locked” goes when it’s allowed again, not up when the line over the stage goes', () => {
    const seen = askedStill([note(1, 'pairing_locked')], { ...none, pairing_locked: true })
    expect(ids(seen)).toEqual([1])
    expect(ids(askedStill(seen, none))).toEqual([])
  })
  it('“The transfer can’t go on yet” goes when it goes on; what else is said about a transfer stays', () => {
    const seen = askedStill([note(1, 'transfer')], { ...none, transfer: true })
    expect(ids(askedStill(seen, none))).toEqual([])
    expect(ids(askedStill([note(2, 'transfer')], none))).toEqual([2])
  })
  // The walk again, 24 Dec: "Send again" while the file is still gone. The core has nothing new to say then
  it('one that comes while what it’s about is there already goes with it, too', () => {
    const put = askedStill(putNote([], note(1, 'transfer')), { ...none, transfer: true })
    expect(ids(put)).toEqual([1])
    expect(ids(askedStill(put, none))).toEqual([])
  })
  it('leaves the list as it is when nothing changes (no needless drawing)', () => {
    const list = [note(1, 'setting')]
    expect(askedStill(list, { ...none, wants_to_send: true })).toBe(list)
  })
})
