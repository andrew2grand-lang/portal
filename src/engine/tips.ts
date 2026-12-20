/* First-time tips (Mission 10 §2), which replace the tour. One small tip at
   the bottom of the window the first time each of Send, Clipboard and Shelf
   opens, with a computer paired and nothing else going on. Each shows once,
   remembered on this computer; Help → "Show tips again" starts them over.
   Pure logic here; the note itself is `components/BottomNote`. */
import { APP_NAME } from '../platform'
import type { Side, World } from './types'
import type { ViewKind } from './views'

export type TipScreen = 'send' | 'clipboard' | 'shelf'
const SCREENS: TipScreen[] = ['send', 'clipboard', 'shelf']

/** How long a tip stays if nobody acts (ms) */
export const TIP_MS = 8000

/** Which screen with a tip is open, if any */
export function tipScreen(w: Pick<World, 'panel' | 'queue'>, view: ViewKind): TipScreen | null {
  if (w.panel === 'clipboard' || w.panel === 'shelf') return w.panel
  // With files picked this is "Ready to send", whose main key sits where the pop-up floats
  return !w.panel && view === 'idle' && w.queue.length === 0 ? 'send' : null
}

/** Where the pop-up floats: this far above the window's foot (`BottomNote.module.css` says 52 px)
    and at most this tall (a Windows tip wraps to three lines) */
const NOTE_ABOVE_FOOT = 52
const NOTE_MAX_HEIGHT = 100

/** Would the pop-up sit on a row of main keys? `keys` are their vertical extents in the window;
    a tip that would cover them waits for another visit instead (Mission 10 §13.7). */
export function keysUnderNote(keys: readonly { top: number; bottom: number }[], windowHeight: number): boolean {
  const bottom = windowHeight - NOTE_ABOVE_FOOT
  const top = bottom - NOTE_MAX_HEIGHT
  return keys.some((k) => k.bottom > top && k.top < bottom)
}

/** What the tip says, in the owner's words */
export function tipText(screen: TipScreen, side: Side, w: World): string {
  switch (screen) {
    case 'send':
      return side === 'mac'
        ? `You can also drop files on the ${APP_NAME} icon in the menu bar.`
        : `You can also right-click a file and choose Send with ${APP_NAME} (under “Show more options” on Windows 11).`
    case 'clipboard': {
      const paired = w.peers.filter((p) => p.paired)
      const to = paired.length === 1 ? paired[0].name : (w.focus?.name ?? 'your other computer')
      return `Copy something here and paste it on ${paired.length > 1 && !w.focus ? 'your other computer' : to}.`
    }
    case 'shelf':
      return 'Keep things you’ll want on all your computers. The lock makes an item private.'
  }
}

/** The tip to show now, or null: first time on that screen, a computer paired,
    no transfer, pairing or welcome on screen. */
export function nextTip(w: World, view: ViewKind, side: Side, seen: readonly string[]): { id: TipScreen; text: string } | null {
  const screen = tipScreen(w, view)
  if (!screen || seen.includes(screen)) return null
  if (!w.ready || w.firstRun === 'welcome' || w.pairing || w.sessions.length > 0) return null
  if (!w.peers.some((p) => p.paired)) return null
  return { id: screen, text: tipText(screen, side, w) }
}

// ---- What has been seen, on this computer ----------------------------------

interface TipStore {
  getItem(key: string): string | null
  setItem(key: string, value: string): void
  removeItem(key: string): void
}
const KEY = 'ithmo.tips.seen'
let store: TipStore | undefined = typeof localStorage === 'undefined' ? undefined : localStorage

/** For tests, and for a window with no storage (tips then show once per run) */
export function setTipStore(s: TipStore | undefined) {
  store = s
}

let memory: string[] = []

export function loadSeen(): TipScreen[] {
  try {
    if (!store) return memory.filter((s): s is TipScreen => SCREENS.includes(s as TipScreen))
    const parsed: unknown = JSON.parse(store.getItem(KEY) ?? '[]')
    return Array.isArray(parsed) ? parsed.filter((s): s is TipScreen => SCREENS.includes(s as TipScreen)) : []
  } catch {
    return []
  }
}

export function markSeen(id: TipScreen) {
  const seen = loadSeen()
  if (seen.includes(id)) return
  const next = [...seen, id]
  memory = next
  try {
    store?.setItem(KEY, JSON.stringify(next))
  } catch {
    // no storage: the tip shows again next run, never an error
  }
}

export function resetTips() {
  memory = []
  try {
    store?.removeItem(KEY)
  } catch {
    // nothing to clear
  }
}
