/* Where a floating note stands in the window at this moment (freeSpot.ts decides, from what's measured here):
   looked at before it's first drawn, and again whenever what's under it changes. */
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react'
import type { RefObject } from 'react'
import { freeSpot } from './freeSpot'
import type { Box, Under } from './freeSpot'

/** Everything that can be pressed or typed in */
const KEYS = 'button, a[href], input, textarea, select, [role="checkbox"], [role="switch"], [role="tab"]'
/** What a note may lie over: a list, and what opens it; the drop area; and a page it can be scrolled away from */
const SOFT = 'li, [data-list-toggle], [data-drop], [data-note-room]'
/** Never: a screen's main keys, what somebody types in, and the keys of a page that's open over it (that page's
    own list, too: it has nothing else) */
const MAIN = '[data-main-keys] *, [data-variant="ink"], input:not([type="checkbox"], [type="radio"]), [role="dialog"] :not(textarea)'
/** Small cards and menus open over the screen */
const POPOVERS = '[role="menu"], [data-popover]'
/** Sheets over the whole window (Sheet.tsx, ReportSheet.tsx) */
const SHEET = '[data-sheet]'
/** The note's lower edge is this far over the window's foot: on the card's own lower edge */
const OVER_FOOT = 6

const boxOf = (el: Element): Box => {
  const { left, top, right, bottom } = el.getBoundingClientRect()
  return { left, top, right, bottom }
}
const common = (a: Box, b: Box): Box => ({ left: Math.max(a.left, b.left), top: Math.max(a.top, b.top), right: Math.min(a.right, b.right), bottom: Math.min(a.bottom, b.bottom) })
const empty = (b: Box) => b.right - b.left < 1 || b.bottom - b.top < 1

/** The stage's card, and the screen in it that's there or coming: the last one. (The welcome has no card: it's
    the whole window) */
const screen = () => {
  const card = document.querySelector<HTMLElement>('[data-stage-card]') ?? document.querySelector('main')
  return { card, view: [...(card?.querySelectorAll<HTMLElement>(':scope > [data-stage-view]') ?? [])].at(-1) ?? card }
}

/** What the note could lie over, where it will be: a screen that's still coming is a few pixels lower */
function thingsUnder(view: HTMLElement, card: HTMLElement): Under[] {
  const rise = new DOMMatrixReadOnly(getComputedStyle(view).transform).m42
  const things: Under[] = []
  for (const key of view.querySelectorAll<HTMLElement>(KEYS)) {
    if (key.closest(SOFT) && !key.closest('[role="dialog"]')) continue
    // Only the part that's in view counts: what's scrolled away is under nothing
    let box = common(boxOf(key), boxOf(card))
    for (let up = key.parentElement; up && up !== view; up = up.parentElement) if (/auto|scroll/.test(getComputedStyle(up).overflowY)) box = common(box, boxOf(up))
    if (empty(box) || getComputedStyle(key).visibility === 'hidden') continue
    things.push({ box: { ...box, top: box.top - rise, bottom: box.bottom - rise }, weight: key.matches(MAIN) ? 'main' : 'key' })
  }
  return things
}

/** A page that scrolls gets that much more to scroll while the note lies over its end, so that everything on it
    can be brought out from under. What didn't scroll before shows no scroll bar for it: on Windows that would
    push the page aside. */
function makeRoom(view: HTMLElement | null, note: Box | null) {
  for (const page of view?.querySelectorAll<HTMLElement>('[data-note-room]') ?? []) {
    const had = parseFloat(page.style.getPropertyValue('--note-room')) || 0
    const last = page.lastElementChild
    const under = note && last && boxOf(last).bottom > note.top && boxOf(page).bottom > note.top
    const room = under ? Math.ceil(boxOf(page).bottom - note.top) : 0
    if (room === had) continue
    page.style.setProperty('--note-room', `${room}px`)
    page.toggleAttribute('data-only-room', room > 0 && page.scrollHeight - room <= page.clientHeight + 1)
  }
}

export interface Spot {
  /** Changes when it has to stand elsewhere: it goes, and comes again there */
  seat: number
  /** A menu or a small card is open where it stands, or a sheet lies over the window: not now */
  hidden: boolean
  /** To be called with the note's element before it's first drawn: puts it in its place */
  settle: (note: HTMLElement) => void
}

/** `host`: the note's frame in the window; `on`: what's showing (null: nothing) and `where`: the screen's name */
export function useFreeSpot(host: RefObject<HTMLElement | null>, on: number | null, where: string): Spot {
  const [seat, setSeat] = useState(0)
  const [hidden, setHidden] = useState(false)
  const note = useRef<HTMLElement | null>(null)
  /** Its size, also while it's away: that's how it's known when there's room for it again */
  const size = useRef<{ width: number; height: number } | null>(null)
  const at = useRef(0)
  /** (when its own words change it grows upwards: what it covers then is looked at again) */
  const watch = useRef<ResizeObserver | null>(null)

  /** The lower edge of its place now, and what it would cover there */
  const look = useCallback(() => {
    if (note.current?.isConnected) size.current = { width: note.current.offsetWidth, height: note.current.offsetHeight }
    const { card, view } = screen()
    const frame = host.current && boxOf(host.current)
    if (!card || !view || !frame || !size.current) return null
    const foot = document.querySelector('[data-foot]')
    const area = { left: frame.left, right: frame.right, top: boxOf(card).top, bottom: Math.min(boxOf(card).bottom, foot ? boxOf(foot).top - OVER_FOOT : Infinity) }
    const { width, height } = size.current
    const bottom = freeSpot(size.current, area, thingsUnder(view, card))
    const left = (area.left + area.right - width) / 2
    return { bottom, view, box: { left, right: left + width, top: bottom - height, bottom } }
  }, [host])

  const put = useCallback((bottom: number) => {
    at.current = bottom
    host.current?.style.setProperty('--at', `${Math.round(window.innerHeight - bottom)}px`)
  }, [host])

  const settle = useCallback((el: HTMLElement) => {
    note.current = el
    watch.current?.disconnect()
    watch.current?.observe(el)
    const spot = look()
    if (!spot) return
    put(spot.bottom)
    makeRoom(spot.view, spot.box)
  }, [look, put])

  /** `along`: the window has changed its size, and everything in it goes along, the note too. Otherwise it never
      moves: it goes, and comes again in its new place */
  const again = useCallback((along: boolean) => {
    if (document.querySelector(SHEET) || document.getElementById('root')?.hasAttribute('inert')) return setHidden(true)
    const spot = look()
    if (!spot) return setHidden(false)
    const covered = [...document.querySelectorAll(POPOVERS)].map(boxOf).some((b) => !empty(b) && !empty(common(b, spot.box)))
    setHidden(covered)
    if (covered) return
    if (along) put(spot.bottom)
    else if (Math.abs(spot.bottom - at.current) > 2) setSeat((n) => n + 1)
    makeRoom(spot.view, spot.box)
  }, [look, put])

  // Another screen: at once, before it's drawn
  useLayoutEffect(() => {
    if (on !== null) again(false)
  }, [on, where, again])

  // Anything else that comes, goes or changes its size under it
  useEffect(() => {
    if (on === null) return
    let timer = 0
    const soon = () => {
      timer ||= window.setTimeout(() => {
        timer = 0
        again(false)
      }, 80)
    }
    const along = () => again(true)
    watch.current = new ResizeObserver(soon)
    if (note.current) watch.current.observe(note.current)
    const mo = new MutationObserver(soon)
    mo.observe(document.body, { childList: true, subtree: true, attributes: true, attributeFilter: ['inert', 'hidden'] })
    window.addEventListener('resize', along)
    return () => {
      window.clearTimeout(timer)
      mo.disconnect()
      watch.current?.disconnect()
      window.removeEventListener('resize', along)
      makeRoom(screen().view, null)
    }
  }, [on, again])

  return { seat, hidden, settle }
}
