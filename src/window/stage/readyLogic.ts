/* Ready to send as a grid (Mission 10 §10, ref 05 column C): the logic, apart
   from the screen so it can be tested. How many tiles fit across, the
   header's words, the one-row cut ("+3 more"), the arrow keys, where focus
   goes after a removal, and what a tile shows when it has no picture.
   Sizes come from tokens.css (the tile, the least cell width): nothing here
   hard-codes a look. */
import { formatBytes, plural } from '../../engine/format'
import { isImageName, officeKind } from '../../engine/fileKinds'
import type { QueuedItem } from '../../engine/types'
import { cloudName } from '../../engine/clouds'
import { names } from '../../engine/words'
import { rowsInView } from './rowLogic'

/** The least width a column needs, when the token can't be read (tests):
    3 across in the default window, 2 in the smallest. tokens.css `--ready-cell-min` */
export const CELL_MIN_FALLBACK = 144
export const MIN_COLUMNS = 2

/** Tiles across for a grid `width` px wide: as many cells as fit, never fewer than 2 */
export function columnsFor(width: number, cellMin = CELL_MIN_FALLBACK): number {
  if (!Number.isFinite(width) || width <= 0 || cellMin <= 0) return MIN_COLUMNS
  return Math.max(MIN_COLUMNS, Math.floor(width / cellMin))
}

/** Tiles across in a wide window (§9), where `most` fit: no more than it takes to see them all at once,
    and never fewer than fit in the `column` everything else stands in */
export function columnsWanted(count: number, most: number, rows: number, column: number): number {
  return Math.max(column, Math.min(most, Math.ceil(count / Math.max(1, rows))))
}

/** Which tiles exist in the page (Mission 11 §5.4): those in the rows in view,
    and two more rows on each side, so 5,000 items cost as much as 50. `top` and
    `height`: what's in view of the grid; `pitch`: from one row to the next */
export function tilesInView(count: number, cols: number, top: number, height: number, pitch: number): { first: number; end: number } {
  const { first, end } = rowsInView(Math.ceil(count / cols), top, height, pitch)
  return { first: first * cols, end: Math.min(count, end * cols) }
}

/** Where a tile's cell stands, and how wide it is. Whole pixels, and an even
    width, so that the tile in its middle is sharp whatever the window's width */
export function placeOf(index: number, cols: number, width: number, pitch: number): { x: number; y: number; w: number } {
  const column = width / cols
  const w = 2 * Math.floor(column / 2)
  return { x: Math.floor((index % cols) * column + (column - w) / 2), y: Math.floor(index / cols) * pitch, w }
}

/** Where the list has to stand so that this tile's row is wholly in view: as it
    is, or as little further as will do. `above`: the space over the first row;
    `fade`: what's faded at the foot */
export function scrollFor(index: number, cols: number, at: { top: number; height: number; pitch: number; cell: number; above: number; fade: number }): number {
  const row = Math.floor(index / cols) * at.pitch
  if (row < at.top) return row
  return Math.max(at.top, at.above + row + at.cell + at.fade - at.height)
}

/** The header: "6 items" */
export function itemsTitle(count: number): string {
  return count > 0 ? plural(count, 'item') : 'Nothing to send'
}

/** "3 computers" past two, else their names */
function where(list: string[]): string {
  return list.length > 2 ? `${list.length} computers` : names(list)
}

export interface ReadyState {
  /** Any computer paired at all */
  paired: boolean
  /** A folder is still being counted: there is no size yet */
  counting: boolean
  bytes: number
  /** Chosen and connected, and free: where Send goes now */
  to: string[]
  /** Chosen and connected, in a transfer: they get these next */
  busy: string[]
  /** Chosen, not connected */
  away: string[]
  /** Every paired computer looks asleep or off */
  asleep: boolean
  /** Items that can be sent (the rest are shortcuts, unreadable files…); unknown: all */
  usable?: number
}

/** The line under the header: the size, then where it goes ("112 MB, ready
    for Desk PC and Studio iMac", "…ready for 3 computers"). One line, short. */
export function readySub(s: ReadyState): string {
  if (s.counting) return 'Counting what’s in it'
  if (s.usable === 0) return 'None of these can be sent'
  const size = formatBytes(s.bytes)
  if (!s.paired) return `${size}, pair a computer to send these`
  if (s.asleep) return `${size}, waiting for a computer`
  if (s.to.length) return `${size}, ready for ${where(s.to)}`
  if (s.busy.length) return `${size}, next for ${where(s.busy)}`
  if (s.away.length) return `${size}, waiting for ${where(s.away)}`
  return `${size}, choose a computer to send to`
}

/** What will happen with these, in a line each, under "ready to send" (Mission 12): files that are only in the
    cloud are downloaded first (§36). `self`: "this Mac" or "this PC" */
export function readyNotes(items: Pick<QueuedItem, 'kind' | 'count' | 'unusable' | 'cloud'>[], self: string): string[] {
  const usable = items.filter((i) => !i.unusable)
  const up = usable.flatMap((i) => i.cloud ?? [])
  const files = up.reduce((n, c) => n + c.files, 0)
  if (!files) return []
  const all = usable.reduce((n, i) => n + (i.kind === 'folder' ? (i.count ?? 0) : 1), 0)
  const bytes = up.reduce((n, c) => n + c.bytes, 0)
  // (two clouds at once have no name together)
  const from = cloudName[up.every((c) => c.place === up[0].place) ? up[0].place : 'other']
  const one = files === 1
  const there = files < all ? `${files} of ${all} ${one ? 'is' : 'are'} in ${from}` : one ? `It’s in ${from}` : `All ${files} are in ${from}`
  // (it's the same drive for all of them, as good as always)
  const room = up.find((c) => c.room !== null)?.room ?? null
  if (room !== null && room < bytes) return [`${there}, and there’s no room for ${one ? 'it' : 'them'} on ${self}: that takes ${formatBytes(bytes)}.`]
  return [`${there}. ${one ? 'It’ll' : 'They’ll'} be downloaded first.`]
}

/** The main key: "Send to [icon] Desk PC", "Send to 2 computers", "Send next to …",
    plain "Send" (greyed) with nobody to send to, "Pair" with nothing paired */
export function sendWords(s: Pick<ReadyState, 'paired' | 'to' | 'busy'>): {
  verb: 'Send to' | 'Send next to' | 'Send' | 'Pair'
  target: { text: string; many: boolean } | null
} {
  if (!s.paired) return { verb: 'Pair', target: null }
  const at = s.to.length ? s.to : s.busy
  if (!at.length) return { verb: 'Send', target: null }
  return {
    verb: s.to.length ? 'Send to' : 'Send next to',
    target: { text: at.length > 1 ? `${at.length} computers` : at[0], many: at.length > 1 },
  }
}

/** Nobody reachable: only the first row stays, and the rest is counted ("+3 more") */
export function rowCut(total: number, cols: number): { shown: number; more: number } {
  const shown = Math.min(total, Math.max(cols, 1))
  return { shown, more: Math.max(0, total - shown) }
}

/** A key's new place in the grid; null when the key isn't a movement. Down from
    a column with no tile under it goes to the last tile. `rows`: how many are
    wholly in view, for Page Up and Page Down */
export function moveFocus(key: string, index: number, count: number, cols: number, rows = 1): number | null {
  if (count <= 0) return null
  const last = count - 1
  const page = Math.max(1, rows) * cols
  switch (key) {
    case 'PageUp':
      return index >= page ? index - page : index % cols
    case 'PageDown': {
      if (index + page <= last) return index + page
      // the last row, in the same column if there's a tile
      const there = Math.floor(last / cols) * cols + (index % cols)
      return Math.max(index, Math.min(last, there))
    }
    case 'ArrowLeft':
      return Math.max(0, index - 1)
    case 'ArrowRight':
      return Math.min(last, index + 1)
    case 'ArrowUp':
      return index - cols >= 0 ? index - cols : index
    case 'ArrowDown':
      if (index + cols <= last) return index + cols
      return Math.floor(index / cols) < Math.floor(last / cols) ? last : index
    case 'Home':
      return 0
    case 'End':
      return last
    default:
      return null
  }
}

/** Which tile has focus once the one at `index` is gone (of `countBefore`):
    the next slides into its place; the last goes back one; -1 when none is left */
export function focusAfterRemove(index: number, countBefore: number): number {
  if (countBefore <= 1) return -1
  return index < countBefore - 1 ? index : index - 1
}

export interface TileLook {
  shows: 'folder' | 'image' | 'page'
  /** The type on it, in capitals ("XLS", "HEIC"); none for a folder or a file with no type */
  label: string | null
}

const OFFICE_LABEL = { word: 'DOC', excel: 'XLS', powerpoint: 'PPT' } as const

/** What a tile shows without a picture: a folder, an image's icon, or a page with its type */
export function tileLook(name: string, kind: 'file' | 'folder' | null): TileLook {
  if (kind === 'folder') return { shows: 'folder', label: null }
  const lower = name.toLowerCase()
  const dot = lower.lastIndexOf('.')
  const ext = dot > 0 && dot < lower.length - 1 ? lower.slice(dot + 1) : ''
  // Not counted yet: with no type in its name it is most likely a folder
  if (kind === null && !ext) return { shows: 'folder', label: null }
  const office = officeKind(lower)
  const label = office ? OFFICE_LABEL[office] : ext && ext.length <= 4 ? ext.toUpperCase() : null
  return { shows: isImageName(lower) ? 'image' : 'page', label }
}

/** A name in two parts so a long one can end in "…" and still show what kind of file it is: the
    ending is the last dot and what follows, if that is short and has no spaces (so a sentence
    with a full stop in it, a version number or a dotfile is one whole name). */
export function splitExtension(name: string): { base: string; ext: string } {
  const dot = name.lastIndexOf('.')
  const after = name.slice(dot + 1)
  if (dot <= 0 || after.length === 0 || after.length > 8 || /\s/.test(after)) return { base: name, ext: '' }
  return { base: name.slice(0, dot), ext: name.slice(dot) }
}
