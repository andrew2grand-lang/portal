/* Mission 10 §2, Mission 11 §8.1: no tour. One small tip the first time each screen opens, never
   while something else is going on, at most one per visit, each shown once
   (stored per computer), and "Show tips again" starts them over. */
import { beforeEach, describe, expect, it } from 'vitest'
import { TIP_MS, didIt, loadSeen, markSeen, nextTip, resetTips, setTipStore, skipTips, tipScreen, tipWords, tipsMay } from './tips'
import type { Peer, World } from './types'

const peer = (name: string, status: Peer['status'] = 'connected'): Peer =>
  ({ id: name, name, os: 'Windows', short: 'PC', self: 'this PC', kind: 'pc', paired: true, status, incoming: 'ask' }) as Peer

/** A quiet window: Send showing, one computer paired, nothing happening */
const quiet = (over: Partial<World> = {}): World =>
  ({ ready: true, firstRun: 'done', panel: null, peers: [peer('Desk PC')], focus: peer('Desk PC'), sessions: [], queue: [], notes: [], pairing: undefined, connect: { busy: false }, ...over }) as unknown as World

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

describe('the words (the owner’s, Mission 11 §8.1)', () => {
  it('Send says how to send from outside the window, on each system', () => {
    expect(tipWords('send', 'mac', quiet())).toEqual({ title: 'Drop files on the menu bar', text: 'The Ithmo icon at the top of your screen takes files too, even with this window closed.' })
    expect(tipWords('send', 'win', quiet())).toEqual({ title: 'Right-click to send', text: 'Right-click any file and choose Send with Ithmo. On Windows 11 it’s under Show more options.' })
  })
  it('Clipboard names the computer, or says “your other computer”, and has a key that opens the choice', () => {
    expect(tipWords('clipboard', 'mac', quiet())).toEqual({ title: 'Copy here, paste there', text: 'Copy something now, then paste it on Desk PC.', key: 'Choose computers' })
    const two = quiet({ peers: [peer('Desk PC'), peer('Studio iMac')], focus: undefined })
    expect(tipWords('clipboard', 'mac', two).text).toBe('Copy something now, then paste it on your other computer.')
  })
  it('Shelf explains keeping and the lock', () => {
    expect(tipWords('shelf', 'win', quiet())).toEqual({ title: 'Keep things for later', text: 'What you put here shows on all your computers. The lock keeps an item private.' })
  })
  it('never says “device” or “tour”, and no title is just “Tip”', () => {
    for (const s of ['send', 'clipboard', 'shelf'] as const)
      for (const side of ['mac', 'win'] as const) {
        const { title, text } = tipWords(s, side, quiet())
        expect(`${title} ${text}`).not.toMatch(/device|tour|^tip/i)
      }
  })
})

describe('it goes when somebody does what it says', () => {
  const mine = { id: 'a', fromId: 'me', at: 500 }
  const w = (over: Partial<World>) => quiet({ me: { id: 'me' }, shelf: [], ...over } as Partial<World>)
  const clip = (...items: object[]) => w({ clipboard: { items } } as unknown as Partial<World>)
  it('Clipboard: something is copied here, not what comes from another computer', () => {
    const before = didIt('clipboard', clip(mine))
    expect(didIt('clipboard', clip({ id: 'b', fromId: 'me', at: 900 }, mine))).toBeGreaterThan(before)
    expect(didIt('clipboard', clip({ id: 'b', fromId: 'desk', at: 900 }, mine))).toBe(before)
    expect(didIt('clipboard', w({}))).toBe(0)
  })
  it('Shelf: something is put there from here; taking one off is something else', () => {
    const shelf = (...items: object[]) => w({ shelf: items } as unknown as Partial<World>)
    const before = didIt('shelf', shelf({ mine: true, at: 500 }))
    expect(didIt('shelf', shelf({ mine: true, at: 900 }, { mine: true, at: 500 }))).toBeGreaterThan(before)
    expect(didIt('shelf', shelf({ mine: false, at: 900 }, { mine: true, at: 500 }))).toBe(before)
    expect(didIt('shelf', shelf())).toBeLessThan(before)
  })
  // (Send: files picked, or a send that starts, are another screen; see above)
})

describe('when a tip may show', () => {
  it('the first time a screen opens, with its text', () => {
    expect(nextTip(quiet(), 'idle', 'mac', [])).toMatchObject({ id: 'send', title: 'Drop files on the menu bar' })
  })
  it('each tip shows once', () => {
    expect(nextTip(quiet(), 'idle', 'mac', ['send'])).toBeNull()
    expect(nextTip(quiet({ panel: 'clipboard' }), 'idle', 'mac', ['send'])?.id).toBe('clipboard')
  })
  it('never while a transfer, a pairing or the welcome is on screen', () => {
    for (const phase of ['offer', 'transfer', 'paused'])
      for (const panel of [null, 'clipboard', 'shelf'] as const)
        expect(nextTip(quiet({ panel, sessions: [{ direction: 'out', phase }] as never }), 'idle', 'mac', []), `${phase}, ${panel}`).toBeNull()
    expect(nextTip(quiet({ pairing: { step: 'code' } as never }), 'idle', 'mac', [])).toBeNull()
    expect(nextTip(quiet({ firstRun: 'welcome' }), 'idle', 'mac', [])).toBeNull()
    expect(nextTip(quiet({ ready: false }), 'idle', 'mac', [])).toBeNull()
  })
  // Mission 12, item 40: "Sort of like it was waiting for me to do that." (press Done)
  it('a delivery that’s over holds none back on Clipboard and Shelf; one beside it that’s under way does', () => {
    for (const phase of ['done', 'failed', 'declined'])
      for (const panel of ['clipboard', 'shelf'] as const) {
        const over = { direction: 'in', phase }
        expect(nextTip(quiet({ panel, sessions: [over] as never }), 'session', 'mac', [])?.id, `${phase}, ${panel}`).toBe(panel)
        expect(nextTip(quiet({ panel, sessions: [over, { direction: 'in', phase: 'transfer' }] as never }), 'session', 'mac', []), `${phase}, ${panel}`).toBeNull()
      }
    // (Send itself shows how it ended until Done: its own tip comes after that)
    expect(nextTip(quiet({ sessions: [{ direction: 'in', phase: 'done' }] as never }), 'session', 'mac', [])).toBeNull()
  })
  it('not while something else says something: a warning, a question', () => {
    expect(tipsMay(quiet())).toBe(true)
    expect(tipsMay(quiet({ notes: [{ id: 1, kind: 'clipboard' }] as never }))).toBe(false)
    expect(nextTip(quiet({ notes: [{ id: 1, kind: 'clipboard' }] as never }), 'idle', 'mac', [])).toBeNull()
  })
  it('it stays ten seconds', () => {
    expect(TIP_MS).toBe(10_000)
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
  // Mission 12, item 34: the welcome's Skip
  it('Skip counts all three as seen, and Show tips again brings them back', () => {
    skipTips()
    const all = () => (['send', 'clipboard', 'shelf'] as const).map((screen) => nextTip(quiet({ panel: screen === 'send' ? null : screen }), 'idle', 'mac', loadSeen())?.id ?? null)
    expect(all()).toEqual([null, null, null])
    resetTips()
    expect(all()).toEqual(['send', 'clipboard', 'shelf'])
  })
  // Mission 12, item 7: an update shows no tip that somebody has seen. This is what beta.4 and beta.5 wrote, where they wrote it
  it('what an older version counted as seen stays seen', () => {
    const older = new Map([['ithmo.tips.seen', '["send","clipboard","shelf"]']])
    setTipStore({ getItem: (k) => older.get(k) ?? null, setItem: (k, v) => void older.set(k, v), removeItem: (k) => void older.delete(k) })
    for (const panel of [null, 'clipboard', 'shelf'] as const) expect(nextTip(quiet({ panel }), 'idle', 'mac', loadSeen())).toBeNull()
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
