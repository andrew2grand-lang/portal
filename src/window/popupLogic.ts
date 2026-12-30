/* The pop-up's page without a page (Mission 11 §7.1): what follows what, how wide
   it is, and what a screen reader hears. How it's drawn is in Popup.tsx. */
import type { CoreMessage, CoreNewsKind } from '../core/bridge'
import type { PopupEvent, PopupPointer } from '../core/popup'
import { letters, splitName } from '../components/FileName/splitName'

/* ---- What follows what -------------------------------------------------------- */

export interface Shown {
  id: number
  message: CoreMessage
  open: boolean
}

export interface Stage {
  /** What's there, also while it comes in or goes down. `turn` counts those that came in:
      newer news of the same kind takes the older one's place and keeps its turn */
  on: (Shown & { turn: number }) | null
  leaving: boolean
  /** The app told it to go, so the app hears when it has. One that only makes room for the next wasn't told */
  told: boolean
  /** Comes once what's there has gone down. One at a time: the newest */
  next: Shown | null
  turns: number
}

export const EMPTY: Stage = { on: null, leaving: false, told: false, next: null, turns: 0 }

/** What the app says, and `out`: the page's own word that what was leaving is out of sight */
export type Happens = Exclude<PopupEvent, PopupPointer> | { type: 'out' }

/** `gone`: the ones the app is to be told about */
export function step(stage: Stage, what: Happens): { stage: Stage; gone: number[] } {
  const { on, leaving, next, turns } = stage
  const to = (change: Partial<Stage>, gone: number[] = []) => ({ stage: { ...stage, ...change }, gone })
  const nothing = { stage, gone: [] }
  const comes = (shown: Shown) => ({ on: { ...shown, turn: turns + 1 }, turns: turns + 1 })

  switch (what.type) {
    case 'show': {
      // The first one comes twice when it's both the answer to popup_ready and an event
      if (on?.id === what.id || next?.id === what.id) return nothing
      const { id, message } = what
      const shown = { id, message, open: false }
      if (!on) return to(comes(shown))
      if (leaving) return to({ next: shown })
      if (on.message.kind === message.kind) return to({ on: { ...shown, open: on.open, turn: on.turn } })
      return to({ on: { ...on, open: false }, leaving: true, next: shown })
    }
    case 'open':
      if (on?.id === what.id && !leaving && on.open !== what.on) return to({ on: { ...on, open: what.on } })
      if (next?.id === what.id && next.open !== what.on) return to({ next: { ...next, open: what.on } })
      return nothing
    case 'leave':
      if (on?.id === what.id) return stage.told ? nothing : to({ on: { ...on, open: false }, leaving: true, told: true })
      if (next?.id === what.id) return to({ next: null }, [what.id])
      // Not there any more: then it has gone
      return { stage, gone: [what.id] }
    case 'out':
      if (!on || !leaving) return nothing
      return to({ on: null, leaving: false, told: false, next: null, ...(next && comes(next)) }, stage.told ? [on.id] : [])
  }
}

/** How soon after a press another one on the same message is still that press (ms) */
const SAME_PRESS = 300

/** A press comes from the app, and where the web view heard of it too, once more as a real click: it
    counts once. Says whether this one does */
export function onePress(): (id: number, now: number) => boolean {
  let last = { id: NaN, at: 0 }
  return (id, now) => {
    if (last.id === id && now - last.at < SAME_PRESS) return false
    last = { id, at: now }
    return true
  }
}

/* ---- How wide it is ------------------------------------------------------------- */

/** The sizes that decide it, in px. They live in tokens.css (`--pop-…`): sizesFrom reads them there */
export interface Sizes {
  /** From the left edge to the words, and from them to the right edge */
  x: number
  end: number
  max: number
  /** …the same when it's open. `end` is the room to the right where there are no keys */
  xOpen: number
  endOpen: number
  maxOpen: number
  /** Open, the title is that much larger */
  grow: number
  /** Between the words and the keys, and from the keys to the right edge */
  gap: number
  keysEnd: number
}

const TOKENS: Record<keyof Sizes, string> = {
  x: 'pop-words-x',
  end: 'pop-words-end',
  max: 'pop-max',
  xOpen: 'pop-words-x-open',
  endOpen: 'pop-words-end-open',
  maxOpen: 'pop-max-open',
  grow: 'pop-words-grow',
  gap: 'pop-keys-gap',
  keysEnd: 'pop-keys-end',
}
/** `read`: a token's value by its name ("31px") */
export const sizesFrom = (read: (token: string) => string) => Object.fromEntries(Object.entries(TOKENS).map(([size, token]) => [size, parseFloat(read(token))])) as unknown as Sizes

/** How wide the words and the keys are if nothing holds them back (px). `keys` 0: there are none */
export interface Natural {
  title: number
  line: number
  keys: number
  /** The name in the title, if there is one, so that it can be cut: how far each letter of its first
      part reaches, the dots, and what always stays: its end, and the words after it */
  name?: { letters: number[]; dots: number; rest: number }
}

export interface Layout {
  /** How wide it is, small and open: whole and even, so that its middle is the same place in both */
  small: number
  open: number
  /** The most the title may take, small and open (at its small size), and the line. Where they fit
      it's a pixel more than they need: browsers round, and would cut them for a fraction of one */
  title: [number, number]
  line: number
  /** A name that's too long for one of the two: how much of its first part shows, small and open, and
      of the dots after it. Whole letters, so the dots are right behind the last one */
  name?: { head: [number, number]; dots: [number, number]; letters: number }
  /** The line as it stands there, if it isn't the message's own: with its names shortened */
  says?: string
  /** Where the keys begin when it's open */
  keysX: number
  /** How far open it is (0 to 1) when there's room for the line, and for the keys */
  lineFrom: number
  keysFrom: number
}

const even = (n: number) => 2 * Math.ceil(n / 2 - 0.001)
const most = (needs: number, room: number) => Math.min(needs + 1, room)
/** The least room to the edge at which the line and the keys begin to show */
const LINE_AIR = 8
const KEYS_AIR = 2
/** Before that the shape isn't high enough for a second line */
const HIGH_ENOUGH = 0.6

/** The title in this much room: a name gives way, in whole letters, and nothing else does */
function fit({ title, name }: Natural, room: number) {
  const cut = title > room && !!name
  if (!cut) return { cut, width: Math.min(title, room), head: name?.letters.at(-1) ?? 0, dots: 0, letters: name?.letters.length ?? 0 }
  const shows = name.letters.findLastIndex((reach) => reach + name.dots + name.rest <= room)
  const head = name.letters[shows] ?? 0
  return { cut, width: Math.min(head + name.dots + name.rest, room), head, dots: name.dots, letters: shows + 1 }
}

/** The room for the words when it's open (px): the keys are always whole */
const after = (keys: number, s: Sizes) => (keys ? s.gap + keys + s.keysEnd : s.endOpen)
export const lineRoom = (keys: number, s: Sizes) => s.maxOpen - s.xOpen - after(keys, s)

/** At the start and at the end of a shortened name at least so many letters stay */
const NAME_KEEPS = 4
/** The line in this much room: the names in it give way in their middle, the longest first, so that what happened
    always stands ("DESKTOP-4F…oom-3 isn’t connected right now"). Where that isn't enough its second half goes, and
    what's left is still a sentence: "It was paused for too long(, so DESKTOP-4F… removed what had arrived)".
    `width`: of any words, in the line's own letters */
export function fitLine(line: string, names: string[], width: (words: string) => number, room: number): string {
  if (width(line) <= room) return line
  const quoted = [...line.matchAll(/“([^”]+)”/g)].map(([, name]) => name)
  const all = [...new Set([...names, ...quoted])]
    .filter((name) => name && line.includes(name))
    .map((name) => {
      const end = splitName(name, NAME_KEEPS)[1]
      return { name, end, head: letters(name.slice(0, name.length - end.length)), shows: Infinity }
    })
    .filter((n) => n.head.length > NAME_KEEPS + 1)
  const now = () => all.reduce((said, n) => (n.shows >= n.head.length ? said : said.replace(n.name, () => `${n.head.slice(0, n.shows).join('').trimEnd()}…${n.end.trimStart()}`)), line)
  for (const n of all) n.shows = n.head.length
  for (;;) {
    const longest = all.reduce<(typeof all)[number] | undefined>((a, b) => (b.shows > NAME_KEEPS && (!a || b.shows > a.shows) ? b : a), undefined)
    if (!longest) {
      const half = Math.max(line.lastIndexOf(', '), line.lastIndexOf(' and '))
      return half > 0 ? fitLine(line.slice(0, half), names, width, room) : now()
    }
    longest.shows--
    if (width(now()) <= room) return now()
  }
}

export function layout(natural: Natural, s: Sizes): Layout {
  const { line, keys } = natural
  const roomSmall = s.max - s.x - s.end
  const inSmall = fit(natural, roomSmall)
  const small = even(s.x + inSmall.width + s.end)
  const room = lineRoom(keys, s)
  const inOpen = fit(natural, room / s.grow)
  const lineOpen = Math.min(line, room)
  const open = even(s.xOpen + Math.max(inOpen.width * s.grow, lineOpen) + after(keys, s))
  // Everything in it stands at its place from the left edge and moves on by `shift` as it opens; the
  // right edge gets there first
  const shift = s.xOpen - s.x
  const gains = open - small - shift
  const from = (least: number, p: number) => Math.min(0.99, Math.max(least, gains > 0 ? p : 0))
  return {
    small,
    open,
    title: [most(inSmall.width, roomSmall), most(inOpen.width, room / s.grow)],
    line: most(line, room),
    name: inSmall.cut || inOpen.cut ? { head: [inSmall.head, inOpen.head], dots: [inSmall.dots, inOpen.dots], letters: Math.max(inSmall.letters, inOpen.letters) } : undefined,
    keysX: open - s.keysEnd - keys,
    lineFrom: from(HIGH_ENOUGH, (s.x + lineOpen + LINE_AIR - small) / gains),
    keysFrom: from(0, 1 - (s.keysEnd - KEYS_AIR) / gains),
  }
}

/* ---- What a screen reader hears ---------------------------------------------------- */

/** Somebody waits for an answer: said at once. News waits until whatever is being read is over */
export const urgent = (kind: CoreNewsKind) => kind === 'wants_to_send' || kind === 'wants_to_pair'

export const wholeTitle = ({ title }: CoreMessage) => (title.name ? `${title.name} ${title.words}` : title.words)

/** The whole message, also what only shows when it's open, and where else its keys are: the pop-up
    never has the keyboard */
export function spoken(message: CoreMessage): string {
  const sentence = (s: string) => (/[.!?…]$/.test(s) ? s : `${s}.`)
  const keys = message.keys.map((k) => k.label).join(' or ')
  return [
    sentence(wholeTitle(message)),
    // (a dot in the middle of a line isn't read, or as "middle dot")
    message.line && sentence(message.line.replaceAll(' · ', ', ')),
    keys && `${keys}: you can do that in Ithmo’s window too.`,
  ]
    .filter(Boolean)
    .join(' ')
}
