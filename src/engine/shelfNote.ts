/* What's being written for the Shelf (Mission 11 §6): a new note, which the small
   box and its page share, and the change to a kept item. It lives here, above the
   Shelf's own screen, because that one goes when another tab opens, and nothing
   typed may go with it. In memory only: it may be private, so it's never stored,
   logged or sent, not even to the core, until somebody keeps it. */
import { useSyncExternalStore } from 'react'
import type { ShelfId } from './ids'
import type { ShelfItem } from './types'

/** What the core takes (crates/portal-core/src/shelf.rs), in bytes of UTF-8 */
export const MAX_TEXT = 64 * 1024

/** More than the Shelf takes. Letters aren't bytes ("é" is two, "語" three), so
    they're counted, but only where it's close: this is asked at every key. */
export function tooLong(text: string): boolean {
  // A letter is one byte at least, and three at most (one of four is two letters here)
  if (text.length > MAX_TEXT) return true
  if (text.length * 3 <= MAX_TEXT) return false
  return new TextEncoder().encode(text).length > MAX_TEXT
}

/** A text as a field gives it back, with every line ending in \n. Windows' clipboard has \r\n, and
    the core keeps a text as it came: the two are the same text, not a change. */
export const plainLines = (text: string): string => text.replace(/\r\n?/g, '\n')

export interface Note {
  text: string
  private: boolean
}

/** A kept item that's being changed, and what it was */
export interface Change extends Note {
  id: ShelfId
  was: Note
}

export interface Writing {
  /** The new note, until it's kept or cleared */
  note: Note
  /** Stays when somebody goes to another tab in the middle of it */
  change: Change | null
}

const EMPTY: Note = { text: '', private: false }
let now: Writing = { note: EMPTY, change: null }
const listeners = new Set<() => void>()

const same = (a: Note, b: Note) => a.text === b.text && a.private === b.private

function set(next: Partial<Writing>) {
  now = { ...now, ...next }
  for (const tell of listeners) tell()
}

export const writing = (): Writing => now

export function subscribeWriting(tell: () => void) {
  listeners.add(tell)
  return () => {
    listeners.delete(tell)
  }
}

export const useWriting = (): Writing => useSyncExternalStore(subscribeWriting, writing, writing)

/* ---- The new note --------------------------------------------------------- */

export function writeNote(patch: Partial<Note>) {
  const note = { ...now.note, ...patch }
  if (!same(note, now.note)) set({ note })
}

/** The core has it. What was typed on in the meantime stays. */
export function noteKept(kept: Note) {
  const { note } = now
  const rest = note.text.startsWith(kept.text) ? note.text.slice(kept.text.length) : note.text
  set({ note: rest ? { ...note, text: rest } : EMPTY })
}

/* ---- A kept item ------------------------------------------------------------ */

export function openChange(id: ShelfId, kept: Note) {
  const was = { ...kept, text: plainLines(kept.text) }
  set({ change: { id, text: was.text, private: was.private, was } })
}

export function writeChange(patch: Partial<Note>) {
  const { change } = now
  if (change && !same({ ...change, ...patch }, change)) set({ change: { ...change, ...patch } })
}

export const isChanged = (change: Change | null): boolean => !!change && !same(change, change.was)

/** The core has it as `saved`. What was typed on in the meantime isn't yet. */
export function changeSaved(saved: Note, id = now.change?.id) {
  const { change } = now
  if (!change || change.id !== id) return
  set({ change: same(change, saved) ? null : { ...change, was: { text: saved.text, private: saved.private } } })
}

export function leaveChange() {
  if (now.change) set({ change: null })
}

/* ---- Their page --------------------------------------------------------------- */

export interface PageOf {
  /** A kept item's; none: a new note */
  id?: ShelfId
  /** What's kept; none: it isn't on the Shelf any more */
  item?: ShelfItem
  /** The text on it; null: a private one that hasn't been revealed */
  note: Note | null
  changed: boolean
}

/** What the page has to show */
export function pageOf(id: ShelfId | undefined, { note, change }: Writing, shelf: ShelfItem[]): PageOf {
  if (!id) return { note, changed: false }
  const mine = change?.id === id ? change : null
  return { id, item: shelf.find((i) => i.id === id), note: mine && { text: mine.text, private: mine.private }, changed: isChanged(mine) }
}

/** For tests: as when Ithmo has just been opened */
export function forgetWriting() {
  set({ note: EMPTY, change: null })
}

/* ---- How high the small box is ---------------------------------------------- */

export interface Shape {
  /** The text has the whole width, and the keys stand under it */
  tall: boolean
  /** So many of its lines show */
  lines: number
  /** …and there are more */
  scrolls: boolean
}

/** From how high the text is beside the keys, and with the whole width (asked
    only if it's needed), and how many lines may show. Which of the two it gets
    depends on the first alone: a text that's two lines beside the keys and one
    above them would go back and forth otherwise. */
export function shapeOf(beside: number, whole: () => number, line: number, most: number): Shape {
  if (Math.round(beside / line) <= 1) return { tall: false, lines: 1, scrolls: false }
  const lines = Math.round(whole() / line)
  return { tall: true, lines: Math.min(lines, most), scrolls: lines > most }
}

/** A text longer than this has more lines than may show in a box this wide,
    whatever its letters: no need to lay it all out to know that */
export const enoughToMeasure = (width: number, most: number): number => Math.ceil(width / 2) * (most + 1)
