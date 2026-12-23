import { useLayoutEffect } from 'react'
import type { RefObject } from 'react'

/** `data-more` on something that scrolls while there is more below: a longer
    fade there, and a line over the keys (Stage.module.css), so that what's cut
    off reads as "scroll". `deps`: what changes what's in it */
export function useMore(ref: RefObject<HTMLElement | null>, deps: unknown[] = []) {
  useLayoutEffect(() => {
    const el = ref.current
    if (!el) return
    const run = () => el.toggleAttribute('data-more', el.scrollTop + el.clientHeight < el.scrollHeight - 2)
    run()
    const ro = new ResizeObserver(run)
    ro.observe(el)
    for (const k of el.children) ro.observe(k)
    el.addEventListener('scroll', run, { passive: true })
    return () => {
      ro.disconnect()
      el.removeEventListener('scroll', run)
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, deps)
}
