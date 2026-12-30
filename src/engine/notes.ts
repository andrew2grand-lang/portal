/* What failed or needs a decision, and good news, shows in a note over the card (Mission 11 §7.2), one at a time.
   What follows what is decided here; the words are noteWords.ts's (and the core's own), the drawing is
   window/WindowNote.tsx's. */
import type { Note, NoteKey, Session, World } from './types'
import { shownSessions, viewFor } from './views'

/** The core's words when Send anyway or Put on Shelf was meant for a copy that isn't there any more */
export const COPIED_SINCE = 'Something else has been copied since.'
/** …and when what's there can't go on the Shelf, however often it's asked */
const NEVER_ON_SHELF = /^(Only text goes on the Shelf|Too long for the Shelf)/

/** What came of a press shows at once, and what was there waits behind it: a key that seems to do nothing is
    pressed again and again. News (`news`) waits its turn. One about the same thing takes the older one's place, and
    anything takes the place of good news ('said'): told late it's no news, and it holds nothing up */
export function putNote(all: Note[], note: Note, news = false): Note[] {
  const list = note.kind === 'said' ? all : closeKind(all, 'said')
  if (!news) return [note, ...list.filter((n) => n.kind !== note.kind)]
  return list.some((n) => n.kind === note.kind) ? list.map((n) => (n.kind === note.kind ? note : n)) : [...list, note]
}

export const closeNote = (list: Note[], id: number): Note[] => list.filter((n) => n.id !== id)
/** What it was about is done again, or went well: there's nothing left to say about it */
export const closeKind = (list: Note[], kind: string): Note[] => (list.some((n) => n.kind === kind) ? list.filter((n) => n.kind !== kind) : list)
/** One of its keys is pressed: none can be pressed again until the answer is there */
export const busyNote = (list: Note[], id: number): Note[] => list.map((n) => (n.id === id ? { ...n, busy: true } : n))

/** Is this key about the one copy the note is about, not about whatever is on the clipboard now? */
function aboutThatCopy({ does }: NoteKey): boolean {
  if (does.type === 'core') return ['send_anyway', 'put_on_shelf', 'send_as_file'].includes(does.does)
  return does.type === 'sendPrivate' || (does.type === 'clipToShelf' && does.count !== null)
}

/** A key of the note was refused, and this is why: it's said in the note's own line. A key that can't work any
    more goes; with none left the note is only news, and goes by itself. */
export function answerNote(list: Note[], note: Note, pressed: number, why: string): Note[] {
  const keys = note.keys.filter((k, i) => !(why === COPIED_SINCE && aboutThatCopy(k)) && !(i === pressed && NEVER_ON_SHELF.test(why)))
  const said = { ...note, line: why, keys, busy: false }
  if (list.some((n) => n.id === note.id)) return list.map((n) => (n.id === note.id ? said : n))
  // Closed before the answer was there: it comes again, unless there's newer news about the same
  return list.some((n) => n.kind === note.kind) ? list : [...list, said]
}

const offered = (s: Session) => s.phase === 'offer' && s.direction === 'in'
const asksToPair = (p: World['pairing']) => !!p && !p.mine && p.step === 'asked'

/** Does the screen say it already? Then it isn't said twice: an offer, a request to pair, how a transfer ended */
export function onScreen(note: Pick<Note, 'kind'>, w: World): boolean {
  const view = viewFor(w)
  const shows = (is: (s: Session) => boolean) => (view === 'session' || view === 'sessions') && shownSessions(w).some(is)
  switch (note.kind) {
    case 'wants_to_send':
      return shows(offered)
    case 'wants_to_pair':
      return view === 'pairing' && asksToPair(w.pairing)
    case 'stopped':
      // (it comes a moment before the window hears how the transfer is now: then this screen says it next. A no and
      // "doesn't accept files" stand there too, and what a transfer waits for)
      return shows((s) => s.phase !== 'done')
    case 'arrived':
      return shows((s) => s.phase === 'done' && s.direction === 'in')
    case 'sent':
      // (its bar may still have a moment to fill: then this screen says it next)
      return shows((s) => s.direction === 'out')
    case 'pairing_locked':
      // Its own line stands over the stage (PairingLocked), but not in Settings
      return w.settings.pairingLocked && !['settings', 'about', 'advanced'].includes(w.panel ?? '')
    default:
      return false
  }
}

/** The one that shows: the first that the screen doesn't say already */
export const noteShown = (list: Note[], w: World): Note | undefined => list.find((n) => !onScreen(n, w))
/** How many wait behind it */
export const waiting = (list: Note[], w: World): number => Math.max(0, list.filter((n) => !onScreen(n, w)).length - 1)

/** What the core has waiting for an answer here */
export interface Asking {
  /** Somebody wants to send something */
  wants_to_send: boolean
  /** …or to pair */
  wants_to_pair: boolean
  /** Pairing is locked (until it's allowed again) */
  pairing_locked: boolean
  /** A transfer can't go on by itself: what was said about it is over once it does */
  transfer: boolean
  /** A send that's complete is still there to be looked at */
  sent: boolean
  /** One that ended before its time is, or one that can't go on without an answer */
  stopped: boolean
}

/** A question can be answered elsewhere: on its own screen, in the small accept window, on the other computer;
    and what stood in the way can be gone.
    Once the core has it no more its note goes. (Not before it has been seen there: the note can be quicker
    than the news it's about.) */
export function askedStill(list: Note[], there: Asking): Note[] {
  const news = list.flatMap((n) => {
    if (!(n.kind in there) || there[n.kind as keyof Asking] === !!n.asked) return [n]
    return n.asked ? [] : [{ ...n, asked: true }]
  })
  return news.length === list.length && news.every((n, i) => n === list[i]) ? list : news
}
