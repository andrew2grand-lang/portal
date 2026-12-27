/* What a transfer under way shows (Mission 11 §2.8): one table for its own
   screen, the list of several, the computer's tile, the edge light and (in
   `src-tauri/src/tray.rs`, held to the same words by
   `src-tauri/tests/fixtures/states.json`) the menu. The core decides which
   state it is (`transfer/shown.rs`), steadily; nothing in the window works
   one out by itself. The word "Paused" is only ever about a person who
   pressed Pause. */
import { shortName } from '../components/FileName/splitName'
import { APP_NAME } from '../platform'
import { askWords } from './asks'
import { cloudName } from './clouds'
import { plural } from './format'
import type { FromCloud, Link, Session } from './types'

/** The core's word for how a transfer goes */
export type Shown = 'moving' | 'waiting' | 'reconnecting' | 'looking' | 'asleep' | 'offline' | 'paused_here' | 'paused_there' | 'paused_both' | 'asks'

/** The dot's colour on a computer's tile: connected green, busy blue, trying
    hollow, trouble or a person's turn orange, else grey */
export type Presence = 'on' | 'active' | 'trying' | 'warn' | 'off'

export interface TransferState {
  title: string
  /** The line under it, and its dot; none: what's going */
  line?: string
  dot?: 'orange' | 'grey'
  /** Beside the percentage: the orb, or the pause mark in its place */
  orb: 'moving' | 'slow' | 'still' | 'paused'
  /** The bar at 55 % strength: nobody is there to take anything */
  dim: boolean
  /** After "1.2 of 3.2 GB": the speed and the time left, or these words (none: '') */
  numbers: 'live' | string
  /** The ink key beside Cancel */
  key?: 'pause' | 'resume' | 'continue'
  /** On the computer's tile */
  tile: { word: string; presence: Presence }
  /** In the list of several: its title, and what stands after the percentage */
  row: { title: string; numbers: 'live' | string }
  /** What the list's heading counts it as: "2 moving · 1 paused" */
  group: 'moving' | 'reconnecting' | 'waiting' | 'paused' | 'waiting for you' | 'waiting to be accepted'
  /** Something really moves: the edge light travels */
  light: boolean
}

type Facts = Pick<Session, 'direction' | 'phase' | 'shown' | 'asks' | 'waitingThere' | 'cloud' | 'fromCloud' | 'unanswered' | 'linkAtEnd'>

const KEPT = 'What’s done is kept for 24 hours, then deleted.'
/** The network, as the person knows it */
const over = (link: Link | undefined, wifi: string, wired: string) => (link === undefined || link === 'wifi' ? wifi : wired)

/** What has to come from the cloud before anything goes, while it comes (Mission 12 §36) */
export const cloudFirst = (t: Pick<Session, 'fromCloud'>): FromCloud | undefined => (t.fromCloud && !t.fromCloud.over && !t.fromCloud.added ? t.fromCloud : undefined)

/** …in words: nothing of the send moves yet. (With files that were added: the rest of it does.) */
function cloudWords(c: FromCloud, out: boolean, name: string, self: string): Partial<TransferState> {
  const from = cloudName[c.place]
  if (c.added) return { line: `The added files come from ${from} first.`, numbers: out ? `${c.files} of ${plural(c.of, 'file')}` : '', light: false }
  const still = { numbers: '', key: undefined, light: false }
  if (!out) return { ...still, line: `It’s getting the files from ${from} first. They come by themselves.`, row: { title: `Receiving from ${name}`, numbers: `from ${from} first` } }
  return {
    ...still,
    title: `Downloading from ${from}`,
    line: `First onto ${self}, then to ${name} by itself.`,
    tile: { word: 'Downloading', presence: 'active' },
    row: { title: `Downloading for ${name}`, numbers: `from ${from} first` },
  }
}

/** `name`: the other computer; `self`: "this Mac" or "this PC". Only for a
    transfer that's offered from here, moving or held up. */
export function transferState(t: Facts, name: string, self: string): TransferState {
  const out = t.direction === 'out'
  const way = out ? `Sending to ${name}` : `Receiving from ${name}`
  const doing = out ? 'Sending' : 'Receiving'
  const plain: TransferState = {
    title: way,
    orb: 'moving',
    dim: false,
    numbers: 'live',
    key: 'pause',
    tile: { word: doing, presence: 'active' },
    row: { title: way, numbers: 'live' },
    group: 'moving',
    light: true,
  }
  const moving = t.fromCloud && !t.fromCloud.over ? { ...plain, ...cloudWords(t.fromCloud, out, name, self) } : plain
  // Asked, and nobody has answered for a second: a person has to
  if (t.phase === 'offer') {
    if (!t.unanswered) return { ...moving, numbers: '', key: undefined, light: false }
    return {
      ...moving,
      line: `Waiting for ${name} to accept`,
      dot: 'orange',
      orb: 'slow',
      numbers: '',
      key: undefined,
      tile: { word: 'Asked to accept', presence: 'warn' },
      row: { title: `Waiting for ${name} to accept`, numbers: '' },
      group: 'waiting to be accepted',
      light: false,
    }
  }
  /** Nobody hears us, or we hear nobody */
  const away = { ...moving, line: undefined, dim: true, light: false }
  const paused = { ...moving, orb: 'paused', numbers: 'Paused', tile: { word: 'Paused', presence: 'warn' }, group: 'paused', light: false } as const
  switch (t.shown) {
    case 'moving':
    case undefined:
      return moving
    case 'waiting':
      return {
        ...moving,
        // (for a file that's only in the cloud: the other computer has nothing to do with that)
        line: t.cloud ? `Downloading “${shortName(t.cloud)}” from the cloud first.` : t.waitingThere ? `Waiting for ${name}: somebody has to look at it there.` : `Waiting for ${name}…`,
        dot: 'orange',
        orb: 'slow',
        numbers: '',
        row: { title: way, numbers: t.cloud ? 'from the cloud first' : `waiting for ${name}` },
        light: false,
      }
    case 'reconnecting':
    case 'looking': {
      const first = t.shown === 'reconnecting'
      return {
        ...away,
        line: first ? 'Connection lost. Reconnecting…' : `Still looking for ${name}. Is it awake and on the same ${over(t.linkAtEnd, 'Wi-Fi', 'network')}?`,
        dot: 'orange',
        orb: 'slow',
        numbers: 'continues by itself',
        tile: { word: 'Reconnecting', presence: 'warn' },
        row: { title: way, numbers: first ? 'reconnecting' : 'still looking' },
        group: 'reconnecting',
      }
    }
    case 'asleep':
      return {
        ...away,
        line: `${name} is asleep, or ${APP_NAME} is closed there. It carries on when it’s back.`,
        dot: 'grey',
        orb: 'still',
        numbers: '',
        tile: { word: 'Asleep or off', presence: 'off' },
        row: { title: way, numbers: 'asleep or off' },
        group: 'waiting',
      }
    case 'offline': {
      const here = self.charAt(0).toUpperCase() + self.slice(1)
      return {
        ...away,
        line: `${here} is offline. It carries on when the ${over(t.linkAtEnd, 'Wi-Fi', 'network')} is back.`,
        dot: 'grey',
        orb: 'still',
        numbers: '',
        tile: { word: 'Offline', presence: 'off' },
        row: { title: way, numbers: `${self} is offline` },
        group: 'waiting',
      }
    }
    case 'paused_here':
      return { ...paused, title: 'Paused', line: `${way}. ${KEPT}`, key: 'resume', row: { title: `${way}: paused`, numbers: 'paused by you' } }
    case 'paused_there':
      return { ...paused, title: `Paused by ${name}`, line: `Only ${name} can resume it. ${KEPT}`, key: undefined, row: { title: `${way}: paused`, numbers: `paused by ${name}` } }
    case 'paused_both':
      return { ...paused, title: `Paused here and on ${name}`, line: `It goes on once both resume. ${KEPT}`, key: 'resume', row: { title: `${way}: paused`, numbers: `paused by you and ${name}` } }
    case 'asks': {
      const { line, next } = askWords(t.asks ?? { why: 'twice' }, self)
      return {
        ...away,
        line: next ? `${line} ${next}` : line,
        dot: 'orange',
        orb: 'still',
        numbers: '',
        key: 'continue',
        tile: { word: 'Waiting for you', presence: 'warn' },
        row: { title: `${way}: waiting for you`, numbers: '' },
        group: 'waiting for you',
      }
    }
  }
}
