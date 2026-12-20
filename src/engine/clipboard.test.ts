import { describe, expect, it } from 'vitest'
import { BROWSER_NOTE, PRIVATE_RULE, clipStatus, privateNote, syncSwitch } from './clipboard'
import type { Peer } from './types'

const peer = (name: string, mine: boolean, status: Peer['status'] = 'connected'): Peer =>
  ({ id: name, name, os: 'Windows', short: 'PC', self: 'this PC', kind: 'pc', paired: true, status, incoming: 'ask', clip: { mine, ask: false, to: 'clipboard' } }) as Peer

/* The owner's round (board 2): Clipboard's one status line says who the
   clipboard goes to by itself right now, with Change beside it. */
describe('clipboard status line', () => {
  it('names the computer it goes to, or how many', () => {
    expect(clipStatus([peer('MacBook Air', true)], false)).toEqual({ tone: 'on', words: 'Sharing with MacBook Air' })
    expect(clipStatus([peer('MacBook Air', true), peer('Office PC', true)], false)).toEqual({ tone: 'on', words: 'Sharing with 2 computers' })
    // Only the connected ones count
    expect(clipStatus([peer('MacBook Air', true), peer('Office PC', true, 'unreachable')], false).words).toBe('Sharing with MacBook Air')
  })
  it('says when none of them is connected, and when nothing is shared', () => {
    // Mission 10 §1.3: the same words as the computer's tile, never a word of its own
    expect(clipStatus([peer('MacBook Air', true, 'unreachable')], false)).toEqual({ tone: 'off', words: 'MacBook Air is asleep or off' })
    expect(clipStatus([peer('MacBook Air', true, 'connecting')], false)).toEqual({ tone: 'off', words: 'Connecting to MacBook Air…' })
    expect(clipStatus([peer('MacBook Air', true, 'disconnected')], false)).toEqual({ tone: 'off', words: 'MacBook Air is disconnected' })
    expect(clipStatus([peer('MacBook Air', true, 'unreachable'), peer('Office PC', true, 'unreachable')], false).words).toBe('MacBook Air and Office PC are asleep or off')
    expect(clipStatus([peer('MacBook Air', true, 'unreachable'), peer('Office PC', true, 'connecting')], false).words).toBe('Connecting to Office PC…')
    // the switch is on and nothing is chosen: it says that (the switch beside it reads "Choose
    // computers"), not "not sharing", which the green switch contradicted (fresh-eyes review).
    // Short on purpose: a longer sentence runs into "Change" in the smallest window.
    expect(clipStatus([peer('MacBook Air', false)], false)).toEqual({ tone: 'off', words: 'No computer chosen yet' })
  })
  it('a pause says until when', () => {
    // the pause with no end is the switch turned off (Mission 10 §3.1)
    expect(clipStatus([peer('MacBook Air', true)], true)).toEqual({ tone: 'off', words: 'Clipboard sync is off' })
    expect(clipStatus([peer('MacBook Air', true)], true, new Date(2026, 11, 5, 15, 30).getTime()).words).toBe('Paused until 15:30')
  })
  it('never says “copies”', () => {
    for (const [ps, paused] of [[[peer('A', true)], false], [[peer('A', false)], false], [[peer('A', true, 'unreachable')], false]] as const) {
      expect(clipStatus([...ps], paused).words).not.toMatch(/copies/)
    }
  })
  it('says which browsers mark private windows, as measured (Review 04)', () => {
    expect(BROWSER_NOTE).toMatch(/private window of Edge, Chrome or Firefox/)
    expect(BROWSER_NOTE).toMatch(/may not/)
  })
  it('names what is never sent without guessing', () => {
    expect(PRIVATE_RULE).toMatch(/marks as private/)
    expect(PRIVATE_RULE).not.toMatch(/detect/i)
  })
})

/* Mission 10 §3.1: the clipboard switch on every tab. It is the master on/off and
   says who it goes to; the per-computer choices are underneath and never changed
   by it ("maybe someone wants it with just one device"). */
describe('the clipboard switch', () => {
  const mine = (name: string, on: boolean, yours = true) => ({ ...peer(name, on), yours }) as Peer
  it('is hidden while nothing is paired', () => {
    expect(syncSwitch([], false).show).toBe(false)
  })
  it('says who it goes to: one computer, several, or none chosen yet', () => {
    expect(syncSwitch([mine('Desk PC', true)], false)).toEqual({ show: true, on: true, sub: 'with Desk PC' })
    expect(syncSwitch([mine('Desk PC', true), mine('Studio iMac', true)], false)).toEqual({ show: true, on: true, sub: 'with 2 computers' })
    // on, but nothing chosen: it says so (and turning it on opens the choice)
    expect(syncSwitch([mine('Desk PC', false)], false)).toEqual({ show: true, on: true, sub: 'Choose computers' })
  })
  it('only the chosen computers count, never someone else’s', () => {
    expect(syncSwitch([mine('Desk PC', true), mine('Studio iMac', false)], false).sub).toBe('with Desk PC')
    expect(syncSwitch([mine('Katie’s Air', true, false)], false).sub).toBe('Choose computers')
  })
  it('off says Off (the pause with no end), a timed pause says Paused; both leave the choices alone', () => {
    expect(syncSwitch([mine('Desk PC', true)], true, 0)).toEqual({ show: true, on: false, sub: 'Off' })
    expect(syncSwitch([mine('Desk PC', true)], true, Date.now() + 3600_000)).toEqual({ show: true, on: false, sub: 'Paused' })
  })
  it('the Clipboard screen’s line for the pause with no end says it is off', () => {
    expect(clipStatus([mine('Desk PC', true)], true)).toEqual({ tone: 'off', words: 'Clipboard sync is off' })
    expect(clipStatus([mine('Desk PC', true)], true, Date.UTC(2026, 11, 5, 15, 30)).tone).toBe('waiting')
  })
})

/* Mission 10 §3.2: "Not shared", the pop-up when a private app's copy stayed here */
describe('the Not shared note', () => {
  it('names the app, and the computer it stays on', () => {
    expect(privateNote('Tor Browser', 'mac')).toEqual({ title: 'Not shared', text: 'You copied from Tor Browser. Ithmo keeps copies from private apps on this Mac.' })
    expect(privateNote('KeePassXC', 'win').text).toBe('You copied from KeePassXC. Ithmo keeps copies from private apps on this PC.')
  })
  it('without an app (macOS says it is unknown), says it was marked private', () => {
    expect(privateNote(undefined, 'mac').text).toBe('That copy was marked private, so Ithmo kept it on this Mac.')
    expect(privateNote(undefined, 'win').text).toBe('That copy was marked private, so Ithmo kept it on this PC.')
  })
  it('never says "copies" about the clipboard sync itself, or “device”', () => {
    expect(privateNote('X', 'mac').text).not.toMatch(/device/i)
  })
})


describe('the overlay words (the window is closed)', () => {
  it('say what, from whom and where, in a few words that fit 300 px', async () => {
    const { overlayWords } = await import('../window/Overlay')
    expect(overlayWords('Tor Browser', 'mac')).toEqual({ title: 'Not shared', line: 'From Tor Browser: kept on this Mac' })
    expect(overlayWords(null, 'win')).toEqual({ title: 'Not shared', line: 'Private copy: kept on this PC' })
    // the first import loads the whole window's modules: a busy computer needs more than the default 5 s
  }, 30_000)
})
