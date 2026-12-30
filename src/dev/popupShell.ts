/* A made-up app around the pop-up's page (Mission 11 §7.1), for looking at it in a browser: it
   answers the page's four commands and looks at the pointer as the real one does
   (src-tauri/src/popup): a pop-up opens when somebody points at it, gets small again, and goes when
   its time is over. The checks (scripts/popup.mjs) say themselves what happens, through
   `window.__popup`. Dev only: nothing but PopupPreview.tsx loads this file. */
import { emit } from '@tauri-apps/api/event'
import { mockIPC, mockWindows } from '@tauri-apps/api/mocks'
import type { CoreMessage } from '../core/bridge'
import { POPUP_EVENT } from '../core/popup'
import type { PopupEvent, PopupShow } from '../core/popup'
import { LONG, MESSAGES } from './popupMessages'

export interface PopupHandle {
  /** What the page has said, oldest first */
  calls: { cmd: string; args: Record<string, unknown> }[]
  /** Every message it knows by its name */
  names: string[]
  /** Shows one (by its name in popupMessages.ts, or any other message); its id */
  show(what: string | CoreMessage): number
  /** The one that's there opens, gets small, or goes */
  open(on: boolean): void
  leave(): void
  /** The pointer, as the app says it: in px from the window's top left */
  point(x: number | null, y?: number): void
  press(x: number, y: number): void
}

/** The brief's own times (ms) */
const OPENS = 90
const GETS_SMALL = 400
const GUARD = 400
const RESTS = 10_000
const AFTER = 2000
/** Only here: it comes again, so that there's always one to look at */
const AGAIN = 1200

/** On a Mac the core says "this Mac" (`&os=`) */
const here = (all: Record<string, CoreMessage>) =>
  new URLSearchParams(location.search).get('os') === 'win' ? all : Object.fromEntries(Object.entries(all).map(([name, m]) => [name, { ...m, line: m.line.replace(/\bthis PC\b/, 'this Mac') }]))
/** Every message by its name, and the two lists of them (PopupPreview.tsx draws those itself) */
export const LISTS: Record<string, Record<string, CoreMessage>> = { all: here(MESSAGES), long: here(LONG) }
const known = { ...LISTS.all, ...LISTS.long }

/** By the page's address (PopupPreview.tsx says what can be in it) */
export function installPopupShell(q: URLSearchParams) {
  const msg = q.get('msg') ?? 'not_shared'
  if (LISTS[msg]) return
  const first = msg === 'none' ? '' : msg
  const opens = q.get('open') === '1'
  /** It only does what `window.__popup` says: no clock, no pointer */
  const still = q.get('still') === '1'
  const calls: PopupHandle['calls'] = []
  let ids = 0
  let now: PopupShow | null = null
  let size: { small: number; open: number } | null = null
  /** When it came up, and when it opened */
  let up = 0
  let isOpen = false
  let openedAt = 0
  let clock = 0
  let opening = 0
  let closing = 0
  let resting = 0
  const say = (what: PopupEvent) => void emit(POPUP_EVENT, what)
  const newShow = (what: string | CoreMessage): PopupShow => ({ type: 'show', id: ++ids, message: typeof what === 'string' ? known[what] : what })

  const goesIn = (ms: number | null) => {
    window.clearTimeout(clock)
    if (ms !== null && !still) clock = window.setTimeout(leave, ms)
  }
  const show: PopupHandle['show'] = (what) => {
    now = newShow(what)
    size = null
    isOpen = false
    say(now)
    return now.id
  }
  function open(on: boolean) {
    if (!now) return
    isOpen = on
    openedAt = performance.now()
    say({ type: 'open', id: now.id, on })
    // While it's open its clock stands still
    goesIn(on || now.message.stays === null ? null : AFTER)
  }
  function leave() {
    if (now) say({ type: 'leave', id: now.id })
  }

  mockWindows('popup')
  mockIPC(
    (cmd, args) => {
      const a = (args ?? {}) as Record<string, unknown>
      calls.push({ cmd, args: a })
      switch (cmd) {
        case 'popup_ready':
          return (now ??= first ? newShow(first) : null)
        case 'popup_size':
          if (!now || a.id !== now.id) return null
          size = { small: Number(a.small), open: Number(a.open) }
          if (!up) up = performance.now()
          goesIn(isOpen ? null : now.message.stays)
          if (opens) window.setTimeout(() => open(true), 600)
          return null
        case 'popup_gone':
          if (a.id !== now?.id) return null
          up = 0
          now = null
          if (!still) window.setTimeout(() => now ?? show(first), AGAIN)
          return null
        case 'popup_press':
          // No accidents: not in the first moment after it came up, nor after it opened
          if (a.id !== now?.id || still || performance.now() - up < GUARD) return null
          if (a.does === 'tap') open(true)
          else if (performance.now() - openedAt >= GUARD) leave()
          return null
      }
      return null
    },
    { shouldMockEvents: true },
  )

  if (!still)
    window.addEventListener('pointermove', (e) => {
      if (!now || !size || e.pointerType !== 'mouse') return
      const css = getComputedStyle(document.documentElement)
      const px = (name: string) => parseFloat(css.getPropertyValue(name))
      const foot = window.innerHeight - px('--popup-foot')
      const on = Math.abs(e.clientX - window.innerWidth / 2) <= (isOpen ? size.open : size.small) / 2 && e.clientY <= foot && e.clientY >= foot - px(isOpen ? '--pop-h-open' : '--pop-h')
      window.clearTimeout(resting)
      if (on) {
        window.clearTimeout(closing)
        closing = 0
        if (!isOpen) opening ||= window.setTimeout(() => open(true), OPENS)
        // Somebody went away with the pointer still on it
        else resting = window.setTimeout(() => open(false), RESTS)
      } else {
        window.clearTimeout(opening)
        opening = 0
        if (isOpen) closing ||= window.setTimeout(() => open(false), GETS_SMALL)
      }
    })

  window.__popup = {
    calls,
    names: Object.keys(known),
    show,
    open,
    leave,
    point: (x, y = 0) => say(x === null ? { type: 'point', x } : { type: 'point', x, y }),
    press: (x, y) => say({ type: 'press', x, y }),
  }
}

declare global {
  interface Window {
    __popup?: PopupHandle
  }
}
