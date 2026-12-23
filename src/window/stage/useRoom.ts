import { useLayoutEffect } from 'react'
import type { RefObject } from 'react'

const itself = (el: HTMLElement) => el
/** For a line that must not be cut: none of its names is shortened (FileName), and it watches itself */
export const inFull = (line: HTMLElement) => [...line.querySelectorAll('[data-ellipsis]')].every((x) => x.scrollWidth <= x.clientWidth)
export const only = (el: HTMLElement) => [el]

/** Keeps `data-room` on an element (or on what `on` says) at the first of
    `steps` with which `fits` says yes, the last one if none does: a picture as
    large as there's room for, a key with its long label or its short one.
    Worked out before anything is painted, and again when one of `watch` changes
    size; written on the element itself, so a window that's being dragged never
    shows it a frame late. What a step looks like is the stylesheet's. */
export function useRoom<T extends HTMLElement>(
  ref: RefObject<T | null>,
  steps: readonly string[],
  fits: (el: T) => boolean,
  watch: (el: T) => Iterable<Element>,
  on: (el: T) => HTMLElement = itself,
) {
  // (the callbacks only read the page: new ones each time change nothing)
  useLayoutEffect(() => {
    const el = ref.current
    if (!el) return
    const run = () => {
      for (const step of steps) {
        on(el).dataset.room = step
        if (fits(el)) return
      }
    }
    const ro = new ResizeObserver(run)
    for (const w of watch(el)) ro.observe(w)
    run()
    return () => ro.disconnect()
  })
}
