/* First-time tips (Mission 10 §2, Mission 11 §8.1), which replace the tour. One at
   the bottom of the window the first time each of Send, Clipboard and Shelf
   opens, with a computer paired and nothing else going on. Each shows once,
   remembered on this computer; the welcome's Skip counts them all as seen, and Help → "Show tips
   again" starts them over.
   Pure logic here; how it looks is `window/Tip`, where it stands `window/useFreeSpot`. */
import { APP_NAME } from '../platform'
import type { Side, World } from './types'
import { underWay } from './views'
import type { ViewKind } from './views'

export type TipScreen = 'send' | 'clipboard' | 'shelf'
const SCREENS: TipScreen[] = ['send', 'clipboard', 'shelf']

/** How long a tip stays if nobody acts (ms); longer while the pointer is on it */
export const TIP_MS = 10_000

export interface Tip {
  id: TipScreen
  /** What it's about */
  title: string
  text: string
  /** A key, when there's something to open */
  key?: string
}

/** Which screen with a tip is open, if any */
export function tipScreen(w: Pick<World, 'panel' | 'queue'>, view: ViewKind): TipScreen | null {
  if (w.panel === 'clipboard' || w.panel === 'shelf') return w.panel
  // With files picked this is "Ready to send": "drop files…" is no news to somebody who just picked some
  return !w.panel && view === 'idle' && w.queue.length === 0 ? 'send' : null
}

/** What the tip says, in the owner's words */
export function tipWords(screen: TipScreen, side: Side, w: World): Omit<Tip, 'id'> {
  switch (screen) {
    case 'send':
      return side === 'mac'
        ? { title: 'Drop files on the menu bar', text: `The ${APP_NAME} icon at the top of your screen takes files too, even with this window closed.` }
        : { title: 'Right-click to send', text: `Right-click any file and choose Send with ${APP_NAME}. On Windows 11 it’s under Show more options.` }
    case 'clipboard': {
      const paired = w.peers.filter((p) => p.paired)
      const to = paired.length === 1 ? paired[0].name : (w.focus?.name ?? 'your other computer')
      return { title: 'Copy here, paste there', text: `Copy something now, then paste it on ${to}.`, key: 'Choose computers' }
    }
    case 'shelf':
      return { title: 'Keep things for later', text: 'What you put here shows on all your computers. The lock keeps an item private.' }
  }
}

/** Is it quiet enough for a tip: nothing sent or received at the moment, no pairing, no welcome, and no note.
    What's over holds none back: how a delivery ended may stay on Send until Done (Mission 12, item 40) */
export function tipsMay(w: World): boolean {
  return w.ready && w.firstRun !== 'welcome' && !w.pairing && !w.sessions.some(underWay) && w.notes.length === 0
}

/** The tip to show now, or null: first time on that screen, a computer paired, and nothing else going on */
export function nextTip(w: World, view: ViewKind, side: Side, seen: readonly string[]): Tip | null {
  const screen = tipScreen(w, view)
  if (!screen || seen.includes(screen) || !tipsMay(w)) return null
  if (!w.peers.some((p) => p.paired)) return null
  return { id: screen, ...tipWords(screen, side, w) }
}

/** When somebody last did here what the tip says (0: never): a tip that's up goes when it's done.
    (Send's is another screen as soon as files are picked) */
export function didIt(screen: TipScreen, w: World): number {
  const at =
    screen === 'clipboard'
      ? (w.clipboard?.items ?? []).filter((c) => c.fromId === w.me.id).map((c) => c.at)
      : screen === 'shelf'
        ? w.shelf.filter((i) => i.mine).map((i) => i.at)
        : []
  return Math.max(0, ...at)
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

export const markSeen = (id: TipScreen) => remember([id])
/** "Skip, I'll explore myself" on the welcome: no tips, until somebody asks for them in Help (Mission 12, item 34) */
export const skipTips = () => remember(SCREENS)

function remember(ids: TipScreen[]) {
  const seen = loadSeen()
  const next = [...seen, ...ids.filter((id) => !seen.includes(id))]
  if (next.length === seen.length) return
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
