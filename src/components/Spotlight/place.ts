/* Where the tour's tip card goes (Mission 09 §1.3): below its target if it
   fits, else above, else the side with more room; centred on the target and
   kept inside the window; narrower when the window is. */

export const CARD_W = 300
export const GAP = 12
export const MARGIN = 16

export interface Rect {
  top: number
  left: number
  width: number
  height: number
}

export function placeCard(
  target: Rect,
  card: { width: number; height: number },
  view: { width: number; height: number },
): { top: number; left: number; width: number; side: 'above' | 'below' } {
  const width = Math.min(card.width, view.width - 2 * MARGIN)
  const below = target.top + target.height + GAP
  const above = target.top - GAP - card.height
  const roomBelow = view.height - MARGIN - below
  const roomAbove = target.top - GAP - MARGIN
  const side =
    roomBelow >= card.height ? 'below' : roomAbove >= card.height ? 'above' : roomBelow >= roomAbove ? 'below' : 'above'
  const wanted = side === 'below' ? below : above
  const top = clamp(wanted, MARGIN, view.height - MARGIN - card.height)
  const left = clamp(target.left + target.width / 2 - width / 2, MARGIN, view.width - MARGIN - width)
  return { top, left, width, side }
}

function clamp(v: number, lo: number, hi: number) {
  return Math.max(lo, Math.min(v, Math.max(lo, hi)))
}
