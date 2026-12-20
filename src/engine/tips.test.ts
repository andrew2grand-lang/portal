/* Mission 10 §2: no tour. One small tip the first time each screen opens, never
   while something else is going on, at most one per visit, each shown once
   (stored per computer), and "Show tips again" starts them over. */
import { beforeEach, describe, expect, it } from 'vitest'
import { keysUnderNote, loadSeen, markSeen, nextTip, resetTips, setTipStore, tipScreen, tipText } from './tips'
import type { Peer, World } from './types'

const peer = (name: string, status: Peer['status'] = 'connected'): Peer =>
  ({ id: name, name, os: 'Windows', short: 'PC', self: 'this PC', kind: 'pc', paired: true, status, incoming: 'ask' }) as Peer

/** A quiet window: Send showing, one computer paired, nothing happening */
const quiet = (over: Partial<World> = {}): World =>
  ({ ready: true, firstRun: 'done', panel: null, peers: [peer('Desk PC')], focus: peer('Desk PC'), sessions: [], queue: [], pairing: undefined, connect: { busy: false }, ...over }) as unknown as World

// a fresh store each time (the window's own is localStorage; plain Node has none)
beforeEach(() => {
  const mem = new Map<string, string>()
  setTipStore({ getItem: (k) => mem.get(k) ?? null, setItem: (k, v) => void mem.set(k, v), removeItem: (k) => void mem.delete(k) })
})

describe('which screen is open', () => {
  it('Send, Clipboard and Shelf; nothing else has a tip', () => {
    expect(tipScreen(quiet(), 'idle')).toBe('send')
    // Send showing something else (a transfer, searching…) has no tip
    expect(tipScreen(quiet(), 'session')).toBeNull()
    expect(tipScreen(quiet(), 'connecting')).toBeNull()
    expect(tipScreen(quiet({ panel: 'clipboard' }), 'idle')).toBe('clipboard')
    expect(tipScreen(quiet({ panel: 'shelf' }), 'idle')).toBe('shelf')
    for (const panel of ['settings', 'help', 'history', 'details', 'add', 'about', 'advanced', 'doctor', 'connect'] as const) {
      expect(tipScreen(quiet({ panel }), 'idle'), panel).toBeNull()
    }
  })
})

describe('not over the Send key', () => {
  // the Ready to send screen is the Send screen with files picked: its main key sits at the
  // foot, exactly where the pop-up floats, and "you can also drop files…" is no news to
  // someone who just picked some (the fresh-eyes review, Mission 10 §13.7)
  it('files picked: no Send tip', () => {
    const picked = quiet({ queue: [{ path: '/a/b.jpg', name: 'b.jpg' }] as unknown as World['queue'] })
    expect(tipScreen(picked, 'idle')).toBeNull()
    expect(nextTip(picked, 'idle', 'mac', [])).toBeNull()
    // …and it is still there for the empty Send screen, so it isn't lost: the next visit shows it
    expect(nextTip(quiet(), 'idle', 'mac', [])?.id).toBe('send')
  })
  it('files picked do not hide the Clipboard or Shelf tip', () => {
    const picked = quiet({ panel: 'clipboard', queue: [{ path: '/a/b.jpg', name: 'b.jpg' }] as unknown as World['queue'] })
    expect(tipScreen(picked, 'idle')).toBe('clipboard')
  })
})

describe('not over the main keys', () => {
  // the pop-up floats 52 px above the window's foot and is at most about 100 px tall; in the
  // smallest window (420 × 560) the Add files key sits right there (the fresh-eyes review)
  it('a key row inside that band stops the tip; one above or in the foot does not', () => {
    expect(keysUnderNote([{ top: 418, bottom: 458 }], 560)).toBe(true)
    expect(keysUnderNote([{ top: 495, bottom: 540 }], 560)).toBe(true) // just reaching into it
    expect(keysUnderNote([{ top: 300, bottom: 340 }], 560)).toBe(false)
    expect(keysUnderNote([{ top: 515, bottom: 555 }], 560)).toBe(false) // below the pop-up
    expect(keysUnderNote([], 560)).toBe(false)
  })
  it('the normal window has room: the keys are above the band', () => {
    expect(keysUnderNote([{ top: 505, bottom: 560 }], 780)).toBe(false)
  })
})

describe('the words (the owner’s, Mission 10 §2)', () => {
  it('Send says how to send from outside the window, on each system', () => {
    expect(tipText('send', 'mac', quiet())).toBe('You can also drop files on the Ithmo icon in the menu bar.')
    expect(tipText('send', 'win', quiet())).toMatch(/^You can also right-click a file and choose Send with Ithmo/)
    expect(tipText('send', 'win', quiet())).toMatch(/Show more options/)
  })
  it('Clipboard names the computer, or says "your other computer"', () => {
    expect(tipText('clipboard', 'mac', quiet())).toBe('Copy something here and paste it on Desk PC.')
    const two = quiet({ peers: [peer('Desk PC'), peer('Studio iMac')], focus: undefined })
    expect(tipText('clipboard', 'mac', two)).toBe('Copy something here and paste it on your other computer.')
  })
  it('Shelf explains keeping and the lock', () => {
    expect(tipText('shelf', 'win', quiet())).toBe('Keep things you’ll want on all your computers. The lock makes an item private.')
  })
  it('never says "device" or "tour"', () => {
    for (const s of ['send', 'clipboard', 'shelf'] as const) for (const side of ['mac', 'win'] as const) expect(tipText(s, side, quiet())).not.toMatch(/device|tour/i)
  })
})

describe('when a tip may show', () => {
  it('the first time a screen opens, with its text', () => {
    expect(nextTip(quiet(), 'idle', 'mac', [])).toEqual({ id: 'send', text: 'You can also drop files on the Ithmo icon in the menu bar.' })
  })
  it('each tip shows once', () => {
    expect(nextTip(quiet(), 'idle', 'mac', ['send'])).toBeNull()
    expect(nextTip(quiet({ panel: 'clipboard' }), 'idle', 'mac', ['send'])?.id).toBe('clipboard')
  })
  it('never while a transfer, a sheet, a pairing or the welcome is on screen', () => {
    const busy = { direction: 'out', phase: 'transfer' }
    expect(nextTip(quiet({ sessions: [busy] as never }), 'idle', 'mac', [])).toBeNull()
    expect(nextTip(quiet({ pairing: { step: 'code' } as never }), 'idle', 'mac', [])).toBeNull()
    expect(nextTip(quiet({ firstRun: 'welcome' }), 'idle', 'mac', [])).toBeNull()
    expect(nextTip(quiet({ ready: false }), 'idle', 'mac', [])).toBeNull()
  })
  it('not before a computer is paired (every tip is about using another computer)', () => {
    expect(nextTip(quiet({ peers: [], focus: undefined }), 'idle', 'mac', [])).toBeNull()
  })
})

describe('what has been seen, per computer', () => {
  it('is remembered, once, and read back', () => {
    expect(loadSeen()).toEqual([])
    markSeen('send')
    markSeen('send')
    markSeen('shelf')
    expect(loadSeen()).toEqual(['send', 'shelf'])
  })
  it('Show tips again starts them over', () => {
    markSeen('clipboard')
    resetTips()
    expect(loadSeen()).toEqual([])
  })
  it('an unreadable store is no tips seen, never an error', () => {
    const raw = (v: string | null) => setTipStore({ getItem: () => v, setItem: () => {}, removeItem: () => {} })
    raw('{not json')
    expect(loadSeen()).toEqual([])
    raw(JSON.stringify(['send', 'bogus', 7]))
    expect(loadSeen()).toEqual(['send'])
    // a store that throws (private mode, quota) is the same
    setTipStore({ getItem: () => { throw new Error('denied') }, setItem: () => { throw new Error('denied') }, removeItem: () => { throw new Error('denied') } })
    expect(loadSeen()).toEqual([])
    expect(() => markSeen('send')).not.toThrow()
    expect(() => resetTips()).not.toThrow()
  })
})
