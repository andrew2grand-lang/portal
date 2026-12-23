import { useLayoutEffect, useState } from 'react'
import type { RefObject } from 'react'

/** Is there too little room in `body` for the whole meter beside everything
    else that stands there now (files added, a line that takes two rows)? Then
    it folds, as in a short window. Worked out from the parts, not from whether
    it's folded at the moment, so it can't go back and forth. `off`: it's
    folded anyway, or the list that takes all the room is open. */
export function useTight(body: RefObject<HTMLElement | null>, off: boolean): boolean {
  const [tight, setTight] = useState(false)
  useLayoutEffect(() => {
    const el = body.current
    if (!el || off) return
    const run = () => {
      const [cs, root] = [getComputedStyle(el), getComputedStyle(document.documentElement)]
      const kids = [...el.children] as HTMLElement[]
      const rest = kids.filter((k) => !('meter' in k.dataset)).reduce((n, k) => n + k.offsetHeight, 0)
      const meter = parseFloat(root.getPropertyValue('--meter-h')) * parseFloat(root.fontSize) + 6
      const needs = parseFloat(cs.paddingTop) + parseFloat(cs.paddingBottom) + rest + meter + (parseFloat(cs.rowGap) || 0) * (kids.length - 1)
      setTight(needs > el.clientHeight + 1)
    }
    const ro = new ResizeObserver(run)
    const watch = () => {
      ro.observe(el)
      for (const k of el.children) ro.observe(k)
      run()
    }
    watch()
    const mo = new MutationObserver(watch)
    mo.observe(el, { childList: true })
    return () => {
      ro.disconnect()
      mo.disconnect()
    }
  }, [body, off])
  return tight && !off
}
