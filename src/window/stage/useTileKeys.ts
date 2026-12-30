/* Where the keyboard is in the grid of what's ready to send (Mission 11 §5.3). The app knows that itself:
   the ring is on its current tile, not on whatever the browser calls `:focus-visible` (WebKit says no to
   that after a click, bugs.webkit.org 260637, and there was no ring at all on a Mac).
   - The keys work at once, without a click: when the grid opens, or something is added, the first tile is
     the current one, and the first arrow key shows it. From then on they move it.
   - The dashed "Add more" is the last stop (Mission 12, item 30): Enter and Space open its menu, as a key's do.
   - Delete and Backspace only take what has the ring: nobody loses an item they can't see marked.
   - While keys are used, what the pointer happens to lie on looks like any other tile. */
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react'
import type { RefObject } from 'react'
import { focusAfterRemove, moveFocus } from './readyLogic'

/** Whoever has the focus there uses these keys itself */
const USES_KEYS = 'input, textarea, select, [contenteditable], [role="menu"], [role="menubar"], [role="radiogroup"], [role="tablist"], [role="dialog"], [aria-haspopup][aria-expanded="true"]'
const TILE = '[data-index], [data-add-tile]'

interface Place {
  /** The current tile; as many as there are items: Add more */
  at: number
  /** …and it shows */
  ring: boolean
  /** Keys were used last, not the pointer */
  keys: boolean
}

export function useTileKeys({
  count,
  cells,
  cols,
  rows,
  centred = 0,
  grid,
  bring,
  onRemove,
}: {
  count: number
  /** …and Add more, where it's there */
  cells: number
  cols: number
  /** Rows wholly in view: what Page Up and Page Down go by */
  rows: number
  /** So many cells, and the last row stands in the middle (a wide window) */
  centred?: number
  grid: RefObject<HTMLElement | null>
  /** Scrolls so that this tile is in view */
  bring: (index: number) => void
  onRemove: (index: number) => void
}) {
  const [place, setPlace] = useState<Place>({ at: 0, ring: false, keys: false })
  const at = Math.max(0, Math.min(place.at, cells - 1))
  /** Its tile gets the focus when it's drawn: a screen reader goes along */
  const focus = useRef(false)

  // Something was added: with nothing marked, the keys begin at the first tile again
  const before = useRef(count)
  useEffect(() => {
    if (count > before.current) setPlace((p) => (p.ring ? p : { ...p, at: 0 }))
    before.current = count
  }, [count])

  useLayoutEffect(() => {
    if (!focus.current) return
    focus.current = false
    grid.current?.querySelector<HTMLElement>(at < count ? `[data-index="${at}"]` : '[data-add-tile]')?.focus({ preventScroll: true })
  })

  /** An item goes; `byKey`: the next one has the ring and the focus, else only the next key begins there */
  const removed = useCallback(
    (index: number, byKey: boolean) => {
      const next = focusAfterRemove(index, count)
      focus.current = byKey && next >= 0
      setPlace((p) => ({ at: Math.max(0, next), ring: byKey && next >= 0, keys: byKey || p.keys }))
      onRemove(index)
    },
    [count, onRemove],
  )

  const now = useRef({ at, count, cells, cols, rows, centred, place, bring, removed })
  useLayoutEffect(() => {
    now.current = { at, count, cells, cols, rows, centred, place, bring, removed }
  })
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const { at, count, cells, cols, rows, centred, place, bring, removed } = now.current
      const target = e.target as HTMLElement
      if (e.defaultPrevented || e.ctrlKey || e.metaKey || e.altKey || !count || target.closest?.(USES_KEYS)) return
      if (e.key === 'Delete' || e.key === 'Backspace') {
        if (!place.ring || at >= count) return
        e.preventDefault()
        return removed(at, true)
      }
      const to = moveFocus(e.key, at, cells, cols, rows, centred, count)
      if (to === null) return
      e.preventDefault()
      const next = place.ring || !e.key.startsWith('Arrow') ? to : at
      bring(next)
      focus.current = true
      setPlace({ at: next, ring: true, keys: true })
    }
    /** Where the pointer was in the window: a page that moves under it isn't the pointer moving. (Not where on the
        screen: one WebKit says 0, 0 all the time) */
    let was = ''
    const onMove = (e: PointerEvent) => {
      const is = `${e.clientX},${e.clientY}`
      if (is !== was && was) setPlace((p) => (p.keys ? { ...p, keys: false } : p))
      was = is
    }
    const onDown = (e: PointerEvent) => {
      // (a click says where it is, too: from there the first move counts)
      was = `${e.clientX},${e.clientY}`
      if (!(e.target as HTMLElement).closest?.(TILE)) setPlace((p) => (p.ring ? { ...p, ring: false } : p))
    }
    window.addEventListener('keydown', onKey)
    window.addEventListener('pointermove', onMove, { passive: true })
    window.addEventListener('pointerdown', onDown)
    return () => {
      window.removeEventListener('keydown', onKey)
      window.removeEventListener('pointermove', onMove)
      window.removeEventListener('pointerdown', onDown)
    }
  }, [])

  /** A tile was clicked, or got the focus (Tab, a screen reader) */
  const onTile = useCallback((index: number) => setPlace((p) => (p.at === index && p.ring ? p : { ...p, at: index, ring: true })), [])
  /** The focus went to something else in the window: its ring is there now */
  const onLeave = useCallback((to: EventTarget | null) => {
    if (to && !(to as HTMLElement).closest?.(TILE)) setPlace((p) => (p.ring ? { ...p, ring: false } : p))
  }, [])
  return { at, ring: place.ring, keys: place.keys, onTile, onLeave, removed }
}
