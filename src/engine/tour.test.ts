/* Mission 09 §3: the tour moves on when the person does the thing, and says
   honest things (no promise of speed). */
import { describe, expect, it } from 'vitest'
import { tourCard, tourProgress } from './tour'
import type { TourState, World } from './types'

/** `yours: 'ask'`: "Is this your computer?" not answered yet */
type Bits = { paired?: boolean; yours?: boolean | 'ask'; pairing?: boolean; sending?: boolean; panel?: World['panel'] }
const world = ({ paired = false, yours = true, pairing = false, sending = false, panel = null }: Bits) => {
  const peer = { id: 'p', name: 'Desk PC', paired: true, status: 'connected', yours: yours === 'ask' ? undefined : yours }
  return {
    peers: paired ? [peer] : [],
    focus: paired ? peer : undefined,
    pairing: pairing ? { step: 'code' } : null,
    ownerSkipped: [],
    sessions: sending ? [{ id: 't', direction: 'out', phase: 'transfer' }] : [],
    panel,
  } as unknown as World
}

const at = (step: TourState['step'], aside = false): TourState => ({ step, aside })

describe('the tour moves on by itself', () => {
  it('step 1 waits while nothing is paired, and while the pairing finishes', () => {
    expect(tourProgress(world({}), at(1, true))).toBeNull()
    expect(tourProgress(world({ paired: true, pairing: true }), at(1, true))).toBeNull()
    // "Is this your computer?" still waiting for its answer
    expect(tourProgress(world({ paired: true, yours: 'ask' }), at(1, true))).toBeNull()
  })
  // A request from the other computer while step 1 is up: the tour steps
  // aside so it can be answered (a fresh install on both, review finding)
  it('steps aside on step 1 while a pairing is under way', () => {
    expect(tourProgress(world({ pairing: true }), at(1))).toEqual(at(1, true))
    expect(tourProgress(world({ pairing: true }), at(1, true))).toBeNull()
  })
  it('goes to step 2 once paired and answered, on either computer', () => {
    expect(tourProgress(world({ paired: true }), at(1, true))).toEqual(at(2))
    expect(tourProgress(world({ paired: true }), at(1))).toEqual(at(2))
  })
  it('goes to step 3 when a send starts, and to step 4 when Clipboard opens', () => {
    expect(tourProgress(world({ paired: true }), at(2))).toBeNull()
    expect(tourProgress(world({ paired: true, sending: true }), at(2))).toEqual(at(3))
    expect(tourProgress(world({ paired: true, panel: 'clipboard' }), at(3))).toEqual(at(4))
  })
})

describe('what the cards say', () => {
  const w = world({ paired: true })
  it('says each step in a short title and one or two lines', () => {
    // "click", not the board's "tap": three fresh-eyes reviewers stumbled on it (a desktop)
    expect(tourCard(1, w, 'mac')).toEqual({ title: 'Pair your other computer', text: 'Open Ithmo on it too, then click here.' })
    expect(tourCard(2, w, 'mac').title).toBe('Send your first file')
    expect(tourCard(2, w, 'mac').text).toBe('Drag files onto this space, or click it to choose them. You’ll see them travel across to Desk PC.')
    expect(tourCard(3, w, 'mac')).toEqual({
      title: 'Copy here, paste there',
      text: 'Your clipboard can follow you to Desk PC. Open Clipboard to turn it on.',
      key: 'Show me',
    })
  })
  it('never promises speed', () => {
    for (const step of [1, 2, 3, 4] as const) expect(JSON.stringify(tourCard(step, w, 'mac'))).not.toMatch(/second|fast|instant/i)
  })
  it('sends the clipboard by hand to someone else’s computer', () => {
    expect(tourCard(3, world({ paired: true, yours: false }), 'mac')).toEqual({
      title: 'Send what you copied',
      text: 'Open Clipboard and press Send clipboard to pass it to Desk PC.',
      key: 'Show me',
    })
  })
  it('points up to the menu bar on a Mac, down to the tray on Windows', () => {
    expect(tourCard(4, w, 'mac')).toEqual({
      title: 'Ithmo lives up here',
      text: 'Drop files on this icon to send them, or click it to open Ithmo. That’s it, you’re set.',
      key: 'Done',
    })
    // Windows' tray icon doesn't take dropped files: only the click is promised
    expect(tourCard(4, w, 'win')).toEqual({
      title: 'Ithmo lives down here',
      text: 'Click this icon to open Ithmo. It may be under the ^ arrow. That’s it, you’re set.',
      key: 'Done',
    })
  })
})
