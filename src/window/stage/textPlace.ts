/* Where somebody is in a text, taken along when the Shelf's small box becomes a page and back (Mission 12, item 26):
   the cursor, and what of a long text is in view. The two aren't equally wide, so it's no number of pixels. */
import type { Place } from '../../engine/shelfNote'

/** A longer text isn't laid out once more to know where its cursor is: then it counts as in view */
const LAID_OUT = 200_000

/** How far down the line with this letter ends (px): of a copy that ends there, laid out for a moment */
function endOfLine(area: HTMLTextAreaElement, at: number): number {
  const copy = area.cloneNode() as HTMLTextAreaElement
  copy.value = area.value.slice(0, at)
  const { paddingTop, paddingBottom } = getComputedStyle(area)
  copy.style.cssText = `position: absolute; visibility: hidden; flex: none; width: ${area.clientWidth}px; height: 0; min-height: 0; transition: none`
  area.after(copy)
  const high = copy.scrollHeight - parseFloat(paddingBottom)
  copy.remove()
  return Math.max(high, parseFloat(paddingTop))
}

/** Is the line with the cursor wholly in view? If not, where the text would have to stand */
function outOfView(area: HTMLTextAreaElement): number | null {
  if (area.scrollHeight <= area.clientHeight || area.value.length > LAID_OUT) return null
  const { lineHeight, paddingTop } = getComputedStyle(area)
  const end = endOfLine(area, area.selectionEnd)
  const line = parseFloat(lineHeight)
  // (a line's air: where more follows, the box's edge fades)
  const [above, below] = [end - line - area.scrollTop, area.scrollTop + area.clientHeight - end]
  if (above >= -1 && below >= parseFloat(paddingTop) / 2) return null
  return end - area.clientHeight / 2
}

export function placeOf(area: HTMLTextAreaElement | null): Place | null {
  if (!area) return null
  return { from: area.selectionStart, to: area.selectionEnd, top: area.scrollTop / area.scrollHeight, seen: outOfView(area) === null }
}

/** The keyboard is in it, at the same place */
export function goTo(area: HTMLTextAreaElement, { from, to, top, seen }: Place) {
  area.setSelectionRange(from, to)
  area.focus({ preventScroll: true })
  area.scrollTop = top * area.scrollHeight
  const wanted = seen ? outOfView(area) : null
  if (wanted !== null) area.scrollTop = wanted
}
