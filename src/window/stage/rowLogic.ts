/* Which rows of a long list are drawn, and where it stands (Rows.tsx). */

/** A row's height, if the token can't be read (tests): tokens.css `--item-row` */
export const ROW = 52
/** Rows drawn beyond what's in view, on each side */
const BEYOND = 2

/** The rows to draw: from `first` up to (not with) `end` */
export function rowsInView(count: number, top: number, height: number, row = ROW): { first: number; end: number } {
  const first = Math.max(0, Math.min(count, Math.floor(Math.max(0, top) / row)) - BEYOND)
  return { first, end: Math.min(count, Math.ceil((Math.max(0, top) + height) / row) + BEYOND) }
}

/** Where the list stands so that this row is the second one in view: what's just done above it, what's next below */
export function topFor(index: number, count: number, height: number, row = ROW): number {
  return Math.max(0, Math.min((index - 1) * row, count * row - height))
}
