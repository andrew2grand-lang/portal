/* Ready to send as a grid (Mission 10 §10, ref 05 column C): the logic, apart
   from the screen so it can be tested. How many tiles fit across, the
   header's words, the one-row cut ("+3 more"), the arrow keys, where focus
   goes after a removal, and what a tile shows when it has no picture.
   Sizes come from tokens.css (the tile, the least cell width): nothing here
   hard-codes a look. */
import { formatBytes, plural } from '../../engine/format'
import { isImageName, officeKind } from '../../engine/fileKinds'
import type { Peer, QueuedItem } from '../../engine/types'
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
    width, so that the tile in its middle is sharp whatever the window's width.
    `centred`: so many cells in all, and a last row that isn't full stands in the middle */
export function placeOf(index: number, cols: number, width: number, pitch: number, centred = 0): { x: number; y: number; w: number } {
  const column = width / cols
  const w = 2 * Math.floor(column / 2)
  return { x: Math.floor(across(index, cols, centred) * column + (column - w) / 2), y: Math.floor(index / cols) * pitch, w }
}

/** How far across its row a cell stands, in cells */
function across(index: number, cols: number, centred: number): number {
  const left = centred - Math.floor(index / cols) * cols
  return (index % cols) + (centred && left < cols ? (cols - left) / 2 : 0)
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
  /** No paired computer is there */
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

type Ready = Pick<QueuedItem, 'kind' | 'count' | 'unusable' | 'cloud'>

/** What will happen with these, under its title (Mission 12), in whole sentences, each with its full stop:
    files that are only in the cloud are downloaded first (§36), and many at once arrive together in one folder (§15). `self`: "this Mac" or
    "this PC"; `to`: the computers they'd go to */
export function readyNotes(items: Ready[], self: string, to: Pick<Peer, 'name' | 'oneFolder'>[] = []): string[] {
  const usable = items.filter((i) => !i.unusable)
  return [...fromCloudNote(usable, self), ...oneFolderNote(usable.length, to)]
}

/** So many things at once stay loose where they arrive (the core's MANY) */
const MANY = 50

/** Only of computers that have said so: an older version doesn't, and one that wants them loose doesn't either */
function oneFolderNote(things: number, to: Pick<Peer, 'name' | 'oneFolder'>[]): string[] {
  const those = to.filter((p) => p.oneFolder)
  if (things <= MANY || !those.length) return []
  return [those.length === to.length ? 'They’ll arrive together in one folder.' : `On ${names(those.map((p) => p.name))} they’ll arrive together in one folder.`]
}

function fromCloudNote(usable: Ready[], self: string): string[] {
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

/** …as they go on in the title's line: "1.12 GB to 3 computers. They'll arrive together in one folder." */
export const lineOf = (sub: string, notes: string[]): string => (notes.length ? [`${sub}.`, ...notes].join(' ') : sub)

/* ---- A wide window (Mission 12, item 6) ------------------------------------------ */

/** The title: "Ready to send" over one thing's name, else "6 items ready to send". `all`: with those that can't go */
export function wideTitle(count: number, all: number): string {
  if (!count) return itemsTitle(0)
  return all === 1 ? 'Ready to send' : `${itemsTitle(count)} ready to send`
}

/** The line under it. That they're ready is in the title: "112 MB to 3 computers" */
export function wideSub(s: ReadyState): string {
  if (s.counting || s.usable === 0 || !s.paired || s.asleep || !s.to.length) return readySub(s)
  return `${formatBytes(s.bytes)} to ${where(s.to)}`
}

/** From this wide on, in a card at least this high (px) */
export const WIDE = { width: 900, height: 480 }
/** In a row: while everything fits, and once it scrolls */
const IN_A_ROW = { fits: 5, scrolls: 6 }

export interface WideRoom {
  /** The card's inside */
  width: number
  height: number
  /** The title and its lines, and what's said over the keys */
  head: number
  notes: number
}
/** tokens.css (`--ready-wide-…`) */
export interface WideSizes {
  /** A tile with the space beside it, and with its name; from one row to the next */
  cell: number
  cellHeight: number
  pitch: number
  /** The least space over and under everything, and beside it */
  pad: number
  side: number
  headGap: number
  keysGap: number
  keys: number
}

/** How so many cells (the dashed one with them) stand: all in view, or the grid scrolls between the title and the keys */
export function wideGrid(cells: number, room: WideRoom, s: WideSizes): { cols: number; scrolls: boolean } {
  const fit = (most: number) => Math.max(1, Math.min(most, Math.floor((room.width - 2 * s.side) / s.cell)))
  const cols = Math.min(cells, fit(IN_A_ROW.fits))
  const rows = Math.ceil(cells / cols)
  const high = room.head + s.headGap + rows * s.pitch - (s.pitch - s.cellHeight) + room.notes + s.keysGap + s.keys
  return high + 2 * s.pad <= room.height ? { cols, scrolls: false } : { cols: fit(IN_A_ROW.scrolls), scrolls: true }
}

/** One thing's picture: 62 % of the card's height wide, 10 : 7. `rest`: what stands under it, with the space
    over and under everything: with more words than usual the picture gives way */
export function pictureFrame(height: number, rest: number): { w: number; h: number } {
  const w = Math.min(560, Math.max(336, 2 * Math.floor((height * 0.62) / 2)))
  const h = Math.round(w * 0.7)
  const room = height - rest
  return h <= room ? { w, h } : { w: 2 * Math.floor((Math.max(120, room) / 0.7) / 2), h: Math.max(120, room) }
}

/** It fills the frame without being made larger than it is. `density`: so many points of the screen are one px */
export const largeEnough = (picture: { w: number; h: number }, frame: { w: number; h: number }, density = 1): boolean => picture.w >= frame.w * density && picture.h >= frame.h * density

/** So much of the next row shows at least, and so much space gives way for it at most (ReadyGrid.module.css) */
export const STRIP = 18
export const GIVES = 42
/** …and so much of it is cut off at least: the line with its name, and enough of the picture itself. Whole, with only
    its name missing, it looked like the last row, above all a dark one on the dark card */
const CUT = 24 + 20
/** The grid scrolls, `view` px of it in view: how much more that has to be so that a tile of the next row is cut by the
    edge, and everybody sees that there's more. Less (below 0) where a whole row would end right there */
export function stripFor(view: number, pitch: number, cell: number): number {
  const strip = view % pitch
  const most = cell - CUT
  if (strip >= STRIP && strip <= most) return 0
  if (strip > most && strip < cell) return most - strip
  return strip < STRIP ? STRIP - strip : pitch + STRIP - strip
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
    wholly in view, for Page Up and Page Down. `centred`: so many cells in all, and
    the last row stands in the middle (`placeOf`): up and down go to what's nearest there.
    `files`: so many of the tiles are files, and End goes to the last of them; Add more, behind it, is one step on */
export function moveFocus(key: string, index: number, count: number, cols: number, rows = 1, centred = 0, files = count): number | null {
  if (count <= 0) return null
  const last = count - 1
  const page = Math.max(1, rows) * cols
  if (centred && (key === 'ArrowUp' || key === 'ArrowDown')) {
    const row = Math.floor(index / cols) + (key === 'ArrowUp' ? -1 : 1)
    if (row < 0 || row * cols > last) return index
    const at = across(index, cols, centred)
    const first = row * cols
    let near = first
    for (let i = first; i <= Math.min(last, first + cols - 1); i++) if (Math.abs(across(i, cols, centred) - at) < Math.abs(across(near, cols, centred) - at)) near = i
    return near
  }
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
      return Math.max(0, files - 1)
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
