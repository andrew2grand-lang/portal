/* How much room Ready to send has in a wide window (Mission 12, item 6), or null in a smaller one, where everything
   stays as it is. Measured before anything is painted, and again after every change: the title and its line, and what's
   said over the keys, take what they take. */
import { useCallback, useLayoutEffect, useState } from 'react'
import type { RefObject } from 'react'
import { WIDE } from './readyLogic'
import type { WideRoom, WideSizes } from './readyLogic'

export function useWideRoom(pane: RefObject<HTMLElement | null>, head: RefObject<HTMLElement | null>, notes: RefObject<HTMLElement | null>): { room: WideRoom; sizes: WideSizes } | null {
  const [now, setNow] = useState<{ room: WideRoom; sizes: WideSizes } | null>(null)
  const look = useCallback(() => {
    const el = pane.current
    if (!el) return
    const wide = window.innerWidth >= WIDE.width && el.clientHeight >= WIDE.height
    const cs = getComputedStyle(el)
    const px = (name: string) => parseFloat(cs.getPropertyValue(name)) || 0
    const cellHeight = px('--ready-wide-cell-h')
    const next = wide
      ? {
          room: { width: el.clientWidth, height: el.clientHeight, head: head.current?.offsetHeight ?? 0, notes: notes.current?.offsetHeight ?? 0 },
          sizes: { cell: px('--ready-wide-cell-w'), cellHeight, pitch: cellHeight + px('--ready-wide-row-gap'), pad: px('--ready-wide-pad'), side: px('--stage-pad'), headGap: px('--ready-wide-head-gap'), keysGap: px('--ready-wide-keys-gap'), keys: px('--ready-wide-keys-h') },
        }
      : null
    setNow((was) => (JSON.stringify(was) === JSON.stringify(next) ? was : next))
  }, [pane, head, notes])
  useLayoutEffect(look)
  useLayoutEffect(() => {
    const el = pane.current
    if (!el) return
    const ro = new ResizeObserver(look)
    ro.observe(el)
    // (another font, a larger size of text)
    if (head.current) ro.observe(head.current)
    return () => ro.disconnect()
  }, [look, pane, head])
  return now
}
