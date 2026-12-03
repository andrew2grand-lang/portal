/* Squircles: Apple's continuous corners, from the figma-squircle package
   (MIT). CSS draws a plain border-radius first (and for anyone without
   script); once the page runs, each element gets a clip-path traced at
   its real size, kept in step by one ResizeObserver. */
import { getSvgPath } from 'figma-squircle'

/** How round the corner's shoulder is (Figma's "corner smoothing"; iOS ≈ 0.6) */
export const SMOOTHING = 0.6

/** The path for a box of a known size (prerendered: no script needed) */
export function squirclePath(width: number, height: number, radius: number, smoothing = SMOOTHING): string {
  return `path('${getSvgPath({ width, height, cornerRadius: radius, cornerSmoothing: smoothing })}')`
}

const shapes = new WeakMap<Element, { r: number; s: number }>()

function trace(el: HTMLElement) {
  const shape = shapes.get(el)
  const w = el.offsetWidth
  const h = el.offsetHeight
  if (!shape || !w || !h) return
  el.style.clipPath = squirclePath(w, h, Math.min(shape.r, w / 2, h / 2), shape.s)
}

const observer = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver((entries) => entries.forEach((e) => trace(e.target as HTMLElement)))

/** A ref that gives an element squircle corners of `radius` px. Make it
    once (module level) and share it: React calls it per element. */
export function squircle(radius: number, smoothing = SMOOTHING) {
  return (el: HTMLElement | null) => {
    if (!el || !observer) return
    shapes.set(el, { r: radius, s: smoothing })
    trace(el)
    observer.observe(el)
    return () => {
      observer.unobserve(el)
      shapes.delete(el)
      el.style.clipPath = ''
    }
  }
}
