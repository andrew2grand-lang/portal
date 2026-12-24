/* A long list of items that costs nothing (Mission 11 §3.3): only the rows in
   view exist in the page, two more on each side, so 5,000 of them open as fast
   as five. Rows are known by their place in the list: two photos called
   IMG_0001.JPG from two folders are two rows. */
import { useCallback, useLayoutEffect, useRef, useState } from 'react'
import type { ReactNode } from 'react'
import { flushSync } from 'react-dom'
import { useReducedMotionPref } from '../../engine/context'
import type { FileItem } from '../../engine/types'
import { ROW, rowsInView, topFor } from './rowLogic'
import t from './Transfer.module.css'

export function Rows({
  items,
  label,
  follow,
  children,
}: {
  items: FileItem[]
  label: string
  /** Keeps this row in view, until the person scrolls */
  follow?: number
  children: (item: FileItem, index: number) => ReactNode
}) {
  const box = useRef<HTMLDivElement>(null)
  const reduced = useReducedMotionPref()
  const [view, setView] = useState({ top: 0, height: 0, row: ROW })
  /** The person has scrolled: the list stays where they put it */
  const theirs = useRef(false)
  const look = useCallback(() => {
    const el = box.current
    if (!el) return
    el.toggleAttribute('data-more', el.scrollTop + el.clientHeight < el.scrollHeight - 2)
    setView((v) => (v.top === el.scrollTop && v.height === el.clientHeight ? v : { ...v, top: el.scrollTop, height: el.clientHeight }))
  }, [])
  useLayoutEffect(() => {
    const el = box.current
    if (!el) return
    const row = parseFloat(getComputedStyle(el).getPropertyValue('--item-row')) || ROW
    setView((v) => ({ ...v, row }))
    look()
    const ro = new ResizeObserver(look)
    ro.observe(el)
    return () => ro.disconnect()
  }, [look])
  // The item in flight stays in view. It moves on by one row at a time, or by many: only the short way glides.
  // After a jump the rows of the new place are drawn in the same step: the news of a scroll comes a frame later,
  // and with small files flying by that was a blank list ten times a second (seen in WebKit, three rows in view)
  const first = useRef(true)
  useLayoutEffect(() => {
    const el = box.current
    if (!el || follow === undefined || theirs.current || !view.height) return
    const top = topFor(follow, items.length, view.height, view.row)
    const near = Math.abs(top - el.scrollTop) <= 2 * view.row
    const glides = near && !reduced && !first.current
    if (Math.abs(top - el.scrollTop) > 1) el.scrollTo({ top, behavior: glides ? 'smooth' : 'auto' })
    if (!glides) look()
    first.current = false
  }, [follow, items.length, view.height, view.row, reduced, look])
  const { first: from, end } = rowsInView(items.length, view.top, view.height, view.row)
  const scrolled = () => {
    theirs.current = true
  }
  return (
    <div
      ref={box}
      className={t.rows}
      tabIndex={0}
      role="group"
      aria-label={label}
      onScroll={() => flushSync(look)}
      onWheel={scrolled}
      onTouchMove={scrolled}
      onPointerDown={(e) => e.target === e.currentTarget && scrolled()}
      onKeyDown={(e) => ['ArrowUp', 'ArrowDown', 'PageUp', 'PageDown', 'Home', 'End', ' '].includes(e.key) && scrolled()}
    >
      <ul className={t.list} style={{ height: items.length * view.row }}>
        {items.slice(from, end).map((item, i) => (
          <li key={from + i} className={t.row} style={{ transform: `translateY(${(from + i) * view.row}px)` }} aria-setsize={items.length} aria-posinset={from + i + 1}>
            {children(item, from + i)}
          </li>
        ))}
      </ul>
    </div>
  )
}
