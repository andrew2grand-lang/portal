import { useLayoutEffect } from 'react'
import type { RefObject } from 'react'

/** Keeps `data-room` on an element at the first of `steps` with which `fits`
    says yes (the last one if none does): a picture as large as there's room
    for, a key with its long label or its short one. Worked out before anything
    is painted, and again when one of `watch` changes size; written on the
    element itself, so a window that's being dragged never shows it a frame late. */
export function useRoom<T extends HTMLElement>(ref: RefObject<T | null>, steps: readonly string[], fits: (el: T) => boolean, watch: (el: T) => Iterable<Element>) {
  // (the callbacks only read the page: new ones each time change nothing)
  useLayoutEffect(() => {
    const el = ref.current
    if (!el) return
    const run = () => {
      for (const step of steps) {
        el.dataset.room = step
        if (fits(el)) return
      }
    }
    const ro = new ResizeObserver(run)
    for (const w of watch(el)) ro.observe(w)
    run()
    return () => ro.disconnect()
  })
}
