/* What's being written for the Shelf (Mission 11 §6): a new note, which the small
   box and its page share, and the change to a kept item. It lives here, above the
   Shelf's own screen, because that one goes when another tab opens, and nothing
   typed may go with it. What isn't private is also on this computer while it's
   typed (Mission 12, item 27), so no end of Ithmo takes it along. A private one is
   in memory only: it's never stored, logged or sent, not even to the core, until
   somebody keeps it. */
import { useSyncExternalStore } from 'react'
import type { ShelfId } from './ids'
import type { ShelfDraft, ShelfEdited, ShelfItem, ShelfSeen } from './types'

/** What the core takes (crates/portal-core/src/shelf.rs), in bytes of UTF-8 */
export const MAX_TEXT = 64 * 1024
/** Said where it's typed, before anybody presses the key that would refuse it. (In that key's place stands Send as a
    file then, but not for a private one: it would lie on both computers for everybody to read) */
export const TOO_LONG = 'That’s too long for the Shelf.'
/** …and while it's on its way as one */
export const AS_FILE = 'It’s on its way as a file.'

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

/** A kept item that's being changed, and what it was: the version its page was opened with */
export interface Change extends Note {
  id: ShelfId
  was: ShelfSeen
  /** The version (its stamp) in which somebody else has written another text, while one was written here */
  apart?: number
  /** Where somebody was in it when its page was made small */
  place?: Place | null
}

/** Where somebody is in a text (window/stage/place.ts), so that the small box and the page show the same of it */
export interface Place {
  /** What's selected, or the cursor */
  from: number
  to: number
  /** So much of the text is above what's in view, as a part of all of it */
  top: number
  /** The cursor was in view, and is to be again */
  seen: boolean
}

export interface Writing {
  /** The new note, until it's kept or cleared */
  note: Note
  /** The change to the kept item whose page is open. It stays when somebody goes to another tab in the middle of it */
  change: Change | null
  /** Changes whose page was made small (Mission 12, item 26): their rows say that they aren't saved yet */
  small: readonly Change[]
  /** On their way to the core at the moment: the new note, or an item's change. The box and the page show the
      same note, so they share this: what one of them keeps, the other can't keep again */
  keeping: readonly Kept[]
  /** What was too long for the Shelf and was sent as a file. It stays where it was typed until the file has arrived:
      whoever is asked can say no, and then it isn't lost */
  asFile: AsFile | null
  /** What isn't private couldn't be written down (a full disk): it's in memory only, too */
  unwritten: boolean
}
interface AsFile {
  /** The file's name, by which its transfer is known */
  name: string
  text: string
  what: Kept
  /** It's on its way (or waits its turn) */
  going: boolean
  /** The core has said something about it */
  seen: boolean
}
/** Which of them: the new note, or the item that's changed */
export type Kept = ShelfId | 'note'

const EMPTY: Note = { text: '', private: false }
const FRESH: Writing = { note: EMPTY, change: null, small: [], keeping: [], asFile: null, unwritten: false }
let now = FRESH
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

/** Every change that isn't saved yet, its page open or not */
const changes = ({ change, small }: Writing): Change[] => [...small, ...(change && isChanged(change) ? [change] : [])]

/** Is there something typed that isn't kept yet? (What was only read doesn't count) */
export const isWriting = (): boolean => !!now.note.text.trim() || changes(now).length > 0

const isSecret = (change: Change): boolean => change.private || change.was.private

/** Would it be gone if Ithmo ended now? Only what's private is in memory alone. (An end asks first, then) */
export const wouldBeLost = (): boolean => (now.unwritten ? isWriting() : (now.note.private && !!now.note.text.trim()) || changes(now).some(isSecret))

/** …and what: "the private note". (Not private, and still it would be: it couldn't be written down) */
export const theNote = (): string => (now.unwritten ? 'the note' : 'the private note')

/** `say` hears whether something typed would be lost: at once, then each time that turns. Not what it is */
export function tellWriting(say: (on: boolean) => void): () => void {
  let said: boolean | null = null
  const look = () => {
    const on = wouldBeLost()
    if (on !== said) say((said = on))
  }
  look()
  return subscribeWriting(look)
}

/* ---- On this computer while it's typed ------------------------------------- */

/** What may be written down of it: nothing private, and no item that was */
export const draftOf = (w: Writing): ShelfDraft => ({
  note: w.note.private ? '' : w.note.text,
  changes: changes(w).filter((c) => !isSecret(c)).map(({ id, text, was }) => ({ id, text, was })),
})
const sameDraft = (a: ShelfDraft, b: ShelfDraft) => a.note === b.note && a.changes.length === b.changes.length && a.changes.every((c, i) => c.id === b.changes[i].id && c.text === b.changes[i].text && c.was === b.changes[i].was)

/** Ithmo has started: what was typed before is in its place again */
export function bringBack({ note, changes }: ShelfDraft) {
  // (somebody may have been quicker than the core: that goes on under it)
  const { text } = now.note
  set({
    note: note ? { ...now.note, text: text ? `${note}\n${text}` : note } : now.note,
    small: [...changes.map((c) => ({ ...c, private: false })), ...now.small],
  })
  asTheyAreThere()
}

/** How many questions about something that was pasted are open: is it a private copy? Until then nothing is handed over */
let asking = 0
/** A private copy may come from an app that nobody asks about its marks but the core. If `words` were one, the note
    they were pasted into is private, before anything of it is written down. (Add would find it out, too: too late) */
export function pasted(privateCopy: Promise<boolean>, words: string, what: Kept = 'note') {
  asking++
  void privateCopy
    .catch(() => false)
    .then((secret) => {
      asking--
      const has = (text?: string) => secret && !!text?.includes(plainLines(words))
      const lock = (c: Change) => (c.id === what && has(c.text) ? { ...c, private: true } : c)
      // (told in any case: what waited can go now)
      set({ note: what === 'note' && has(now.note.text) ? { ...now.note, private: true } : now.note, change: now.change && lock(now.change), small: now.small.map(lock) })
    })
}

/** A moment after the last letter it's asked once more whether it's really there; one that isn't is tried again (ms) */
const LOOKS = 1000
const TRIES = 5000

/** `keep` hands it over at every letter: whoever has it writes it down, and says whether that has worked so far. One
    at a time, so that an older text never comes after a newer one. `had`: what's written down already */
export function keepDrafts(keep: (draft: ShelfDraft) => Promise<boolean>, had: ShelfDraft = { note: '', changes: [] }): () => void {
  let [said, asked, stopped] = [had, false, false]
  let timer: ReturnType<typeof setTimeout> | undefined
  const hand = (draft: ShelfDraft, news: boolean) => {
    ;[said, asked] = [draft, true]
    clearTimeout(timer)
    void keep(draft)
      .catch(() => false)
      .then((ok) => {
        asked = false
        if (stopped) return
        if (now.unwritten === ok) set({ unwritten: !ok })
        if (news || !ok) timer = setTimeout(() => asked || hand(said, false), ok ? LOOKS : TRIES)
        tell()
      })
  }
  const tell = () => {
    const draft = draftOf(now)
    if (!asked && !asking && !sameDraft(draft, said)) hand(draft, true)
  }
  tell()
  const off = subscribeWriting(tell)
  return () => {
    stopped = true
    clearTimeout(timer)
    off()
  }
}

/** Keep it: false when it's on its way already. Every answer, yes or no, has to end it */
export function beginKeeping(what: Kept = 'note'): boolean {
  if (now.keeping.includes(what)) return false
  set({ keeping: [...now.keeping, what] })
  return true
}
export function endKeeping(what: Kept = 'note') {
  if (now.keeping.includes(what)) set({ keeping: now.keeping.filter((k) => k !== what) })
}

/* ---- The new note --------------------------------------------------------- */

/** The lock stays as it is while the core is keeping the note: it's kept with the lock it was sent with, and one
    that was closed a moment later would say it's private when it isn't. */
export function writeNote(patch: Partial<Note>) {
  const note = { ...now.note, ...patch, ...(now.keeping.includes('note') && { private: now.note.private }) }
  if (!same(note, now.note)) set({ note })
}

/** The core has it. What was typed on in the meantime stays. */
export function noteKept(kept: Note) {
  const { note } = now
  const rest = note.text.startsWith(kept.text) ? note.text.slice(kept.text.length) : note.text
  set({ note: rest ? { ...note, text: rest } : EMPTY })
}

/* ---- Too long: as a file -------------------------------------------------------- */

/** The file is made. Whether it goes is what the core says next */
export function fileMade(name: string, text: string, what: Kept) {
  set({ asFile: { name, text, what, going: false, seen: false } })
}
/** It was sent, and no news of it is there yet */
export function fileSent() {
  if (now.asFile && !now.asFile.seen) set({ asFile: { ...now.asFile, going: true } })
}

const OVER = ['failed', 'cancelled', 'declined', 'blocked']
/** Where the file has got to, by the phases of the transfers that have it ('next': it waits for its turn). As soon as
    it has arrived on one computer the new note goes from here, like one that's kept. (An item's change doesn't:
    the item is still what it was) */
export function fileStands(phases: readonly string[]) {
  const { asFile } = now
  if (!asFile) return
  if (phases.includes('done')) {
    set({ asFile: null })
    if (asFile.what === 'note') noteKept({ text: asFile.text, private: false })
  } else if (!phases.length) {
    // (put away, or taken back before it began)
    if (asFile.seen) set({ asFile: null })
  } else {
    const going = phases.some((p) => !OVER.includes(p))
    if (going !== asFile.going || !asFile.seen) set({ asFile: { ...asFile, going, seen: true } })
  }
}

/* ---- A kept item ------------------------------------------------------------ */

export function openChange(id: ShelfId, kept: ShelfSeen) {
  const was = { ...kept, text: plainLines(kept.text) }
  set({ change: { id, text: was.text, private: was.private, was } })
}

export function writeChange(patch: Partial<Note>) {
  const { change } = now
  if (change && !same({ ...change, ...patch }, change)) set({ change: { ...change, ...patch } })
}

export const isChanged = (change: Change | null): boolean => !!change && !same(change, change.was)
const isTyped = (change: Change) => change.text !== change.was.text

/** What the core is told: only what was changed here, and the version it was changed from */
export const edits = (change: Change): { text: string | null; private: boolean | null; seen: ShelfSeen } => ({
  text: isTyped(change) ? change.text : null,
  private: change.private !== change.was.private ? change.private : null,
  seen: change.was,
})

/** The core has it as `saved` (or beside the text of another computer). What was typed on in the meantime isn't yet.
    (Its page may have been made small before the core had answered) */
export function changeSaved(saved: Note, id = now.change?.id, said: ShelfEdited = 'saved') {
  const left = (change: Change): Change | null => {
    if (change.id !== id) return change
    if (same(change, saved)) return null
    return said === 'saved' ? { ...change, was: { ...change.was, text: saved.text, private: saved.private } } : change
  }
  set({ change: now.change && left(now.change), small: now.small.flatMap((c) => left(c) ?? []) })
}

/** What's kept is on the page again */
export function undoChange() {
  const { change } = now
  if (change) writeChange({ text: change.was.text, private: change.was.private })
}

/** What the item that's open says by now: it was changed, here or on another computer. With nothing
    typed here the page follows; a private one goes back to its dots, as its new text is nowhere in the
    window until somebody asks. Something that was typed stays, and so does every lock. */
export function itemIsNow(id: ShelfId, kept: ShelfSeen) {
  const { change } = now
  if (!change || change.id !== id) return
  const is = { ...kept, text: plainLines(kept.text) }
  const typed = isTyped(change)
  const [retyped, relocked] = [is.text !== change.was.text, is.private !== change.was.private]
  if (typed && retyped && is.text !== change.text) set({ change: { ...change, apart: is.stamp } })
  else if (!typed && is.private && (retyped || relocked)) set({ change: null })
  else set({ change: { id, text: typed ? change.text : is.text, private: relocked ? is.private || (typed && change.private) : change.private, was: is } })
}

export function leaveChange() {
  if (now.change) set({ change: null })
}

/* ---- Its page is made small ---------------------------------------------------- */

/** The page goes, and what isn't saved stays (`place`: where somebody was in it). What was only read doesn't: it may be
    private, and by the next time it may say something else */
export function putDown(place: Place | null = null) {
  const { change } = now
  if (!change) return
  const others = now.small.filter((c) => c.id !== change.id)
  set({ change: null, small: isChanged(change) ? [...others, { ...change, place }] : others })
  asTheyAreThere()
}

/** Its page opens again: with the change that waited, and where somebody was in it. Null: nothing waited */
export function pickUp(id: ShelfId): Place | null {
  const mine = now.small.find((c) => c.id === id)
  if (!mine) return null
  const { place = null, ...change } = mine
  set({ change, small: now.small.filter((c) => c !== mine) })
  return place
}

/** Changes whose rows say "Not saved yet". (Another one only when one comes or goes: not with every letter) */
const small = () => now.small
export const useSmall = () => useSyncExternalStore(subscribeWriting, small, small)

/** Its row says so */
export const isUnsaved = (id: ShelfId): boolean => now.small.some((c) => c.id === id) || (now.change?.id === id && isChanged(now.change))

/** Removed here (null: Clear Shelf), and so is what was changed in it */
export function forgetChanges(ids: readonly ShelfId[] | null) {
  const stays = (c: Change) => !!ids && !ids.includes(c.id)
  if ([...now.small, ...(now.change ? [now.change] : [])].some((c) => !stays(c))) set({ change: now.change && stays(now.change) ? now.change : null, small: now.small.filter(stays) })
}

/** What's on the Shelf, by the core's last news, and which of it is private; null: none has come yet */
let there: ReadonlyMap<ShelfId, boolean> | null = null
export function itemsAre(items: readonly Pick<ShelfItem, 'id' | 'private'>[]) {
  there = new Map(items.map((i) => [i.id, i.private]))
  asTheyAreThere()
}
function asTheyAreThere() {
  lockedAreLocked()
  goneGoToTheBox()
}

/** An item was locked on another computer: what's changed in it here is private from now on, before a word of it is
    drawn or written down again. What was only read goes back to its dots, as its text is nobody's to see any more until
    somebody asks. (Its text is read again when its page is there: `itemIsNow`) */
function lockedAreLocked() {
  const opened = (c: Change) => !c.was.private && !!there?.get(c.id)
  const { change, small } = now
  if (![...small, ...(change ? [change] : [])].some(opened)) return
  const lock = (c: Change): Change => (opened(c) ? { ...c, private: true, was: { ...c.was, private: true } } : c)
  set({ change: change && opened(change) && !isTyped(change) ? null : change && lock(change), small: small.map(lock) })
}

/** An item that was removed on another computer has no row any more to come back from: what was typed there goes into
    the box, under what's there. (With its page open the page says so) */
function goneGoToTheBox() {
  const gone = there ? now.small.filter((c) => !there!.has(c.id)) : []
  if (!gone.length) return
  const typed = gone.filter(isTyped)
  set({
    small: now.small.filter((c) => !gone.includes(c)),
    note: { text: [now.note.text, ...typed.map((c) => c.text)].filter(Boolean).join('\n\n'), private: now.note.private || typed.some(isSecret) },
  })
}

/** The Shelf leaves the screen. A change waits for it to come back; what was only read doesn't: it may be
    private, and by then it may say something else. */
export function forgetRead() {
  if (!isChanged(now.change)) leaveChange()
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
  /** The item isn't the version any more that the page knows: it has to be read again */
  stale: boolean
  /** …it was, and somebody else has written another text while one was written here */
  apart: boolean
}

/** What the page has to show */
export function pageOf(id: ShelfId | undefined, { note, change }: Writing, shelf: ShelfItem[]): PageOf {
  if (!id) return { note, changed: false, stale: false, apart: false }
  const mine = change?.id === id ? change : null
  const item = shelf.find((i) => i.id === id)
  const apart = !!mine && !!item && isTyped(mine) && mine.apart === item.stamp
  const stale = !!mine && !!item && !apart && mine.was.stamp !== item.stamp
  return { id, item, note: mine && { text: mine.text, private: mine.private }, changed: isChanged(mine), stale, apart }
}

/** For tests: as when Ithmo has just been opened */
export function forgetWriting() {
  there = null
  asking = 0
  set(FRESH)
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
