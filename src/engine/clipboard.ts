/* What the window says about the shared clipboard (Mission 03 §4, Mission
   04 §3–4, Mission 08 §2.6, the owner's round), as pure functions. Each
   computer shares its clipboard with the computers it chose; nothing waits
   for the other side. */
import { statusSentences } from '../window/deviceWords'
import { APP_NAME } from '../platform'
import type { ClipNotice, Peer, Side } from './types'

/** Where copies go and what never does, said exactly (Mission 04 §4.4) */
export const PRIVATE_RULE =
  'Goes only to your paired devices, encrypted, never through a server. Anything an app marks as private, as password managers do, is never sent.'

/** Which browsers mark what's copied in a private window, on Windows:
    Edge InPrivate and Chrome incognito as measured (decision 214), Firefox
    and Tor Browser as Mozilla documents (and as seen on a real PC). Other
    browsers may not, so the note says so rather than promise. */
export const BROWSER_NOTE =
  'On Windows, what you copy in a private window of Edge, Chrome or Firefox (Tor Browser too) is marked private, so it isn’t sent. Other browsers may not mark it: copy from them with care.'

/** Clipboard's one status line (the owner's round, board 2): who the
    clipboard goes to by itself right now. "Sharing with Desk PC" (or "2
    computers"), the computer's own state ("Desk PC is asleep or off") while
    none of them is connected, "Not
    sharing your clipboard" with every switch off, or until when it's paused. */
export function clipStatus(paired: Peer[], paused: boolean, until?: number): { tone: 'on' | 'off' | 'waiting'; words: string } {
  if (paused) {
    // The pause with no end is the switch turned off (Mission 10 §3.1)
    if (!until) return { tone: 'off', words: 'Clipboard sync is off' }
    const t = new Date(until)
    return { tone: 'waiting', words: `Paused until ${String(t.getHours()).padStart(2, '0')}:${String(t.getMinutes()).padStart(2, '0')}` }
  }
  const sharing = paired.filter((p) => p.clip?.mine)
  // The master switch is on (it isn't paused) but no computer is chosen: say that, because the
  // green switch beside this line says "Choose computers" and "Not sharing" read as a contradiction.
  // As short as the old sentence: the smallest window has room for about 26 characters before "Change".
  if (!sharing.length) return { tone: 'off', words: 'No computer chosen yet' }
  const now = sharing.filter((p) => p.status === 'connected')
  // Mission 10 §1.3: when none of them is connected, the words are the ones the
  // computer's own tile shows ("Desk PC is asleep or off"), never a word of its own
  if (!now.length) return { tone: 'off', words: statusSentences(sharing) }
  return { tone: 'on', words: `Sharing with ${now.length > 1 ? `${now.length} computers` : now[0].name}` }
}



/** A copy that wasn't synced, in one sentence (Mission 05 §3.1) */
export function noticeWords(kind: Exclude<ClipNotice['kind'], 'private'>): { text: string } {
  switch (kind) {
    case 'tooBig':
      return { text: 'Too big for the clipboard.' }
    case 'unreadable':
      return { text: 'Couldn’t read that copy. Try Send clipboard.' }
  }
}

/** The switch at the right end of Send · Clipboard · Shelf (Mission 10 §3.1): the
    master on/off, with who it goes to under its label. Off is the pause with no
    end (`pausedAt` 0) and a timed pause is "Paused"; neither changes anyone's own
    choice. On with nobody chosen says so, and turning it on opens the choice.
    Hidden while nothing is paired. */
export function syncSwitch(paired: Peer[], paused: boolean, pausedAt?: number): { show: boolean; on: boolean; sub: string } {
  if (!paired.length) return { show: false, on: false, sub: '' }
  if (paused) return { show: true, on: false, sub: pausedAt ? 'Paused' : 'Off' }
  const chosen = paired.filter((p) => p.yours === true && p.clip?.mine)
  const sub = !chosen.length ? 'Choose computers' : chosen.length === 1 ? `with ${chosen[0].name}` : `with ${chosen.length} computers`
  return { show: true, on: true, sub }
}

/** "Not shared": a copy from a private app stayed on this computer (Mission 10 §3.2).
    A small pop-up, never a system notification. The app's name when we know it;
    macOS often can't say ("app unknown"). */
export function privateNote(app: string | undefined, side: Side): { title: string; text: string } {
  const here = side === 'mac' ? 'this Mac' : 'this PC'
  return {
    title: 'Not shared',
    text: app ? `You copied from ${app}. ${APP_NAME} keeps copies from private apps on ${here}.` : `That copy was marked private, so ${APP_NAME} kept it on ${here}.`,
  }
}

