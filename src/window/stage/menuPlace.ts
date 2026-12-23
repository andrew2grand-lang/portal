/* Where a small menu stands beside what opened it (AddMenu.tsx): over the window, always wholly in it. */

/** Between the menu and what opened it, and the window's edge (px) */
const GAP = 6
const MARGIN = 8

/** Beside its opener: under it if there's room, else above; its right edges in line, or in its middle */
export function menuPlace(at: { left: number; right: number; top: number; bottom: number }, size: { w: number; h: number }, view: { w: number; h: number }, align: 'end' | 'middle') {
  const below = at.bottom + GAP + size.h <= view.h - MARGIN
  const left = align === 'end' ? at.right - size.w : (at.left + at.right - size.w) / 2
  return {
    left: Math.round(Math.max(MARGIN, Math.min(left, view.w - MARGIN - size.w))),
    top: Math.round(below ? at.bottom + GAP : Math.max(MARGIN, at.top - GAP - size.h)),
  }
}
