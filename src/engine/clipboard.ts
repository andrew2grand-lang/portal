/* What the window says about the shared clipboard (Mission 03 §4, Mission
   04 §3–4, Mission 08 §2.6, the owner's round), as pure functions. Each
   computer shares its clipboard with the computers it chose; nothing waits
   for the other side. */
import { APP_NAME } from '../platform'
import { statusSentences } from '../window/deviceWords'
import type { ClipNotice, Peer } from './types'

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
    const t = until ? new Date(until) : undefined
    return { tone: 'waiting', words: t ? `Paused until ${String(t.getHours()).padStart(2, '0')}:${String(t.getMinutes()).padStart(2, '0')}` : `Paused until ${APP_NAME} restarts` }
  }
  const sharing = paired.filter((p) => p.clip?.mine)
  if (!sharing.length) return { tone: 'off', words: 'Not sharing your clipboard' }
  const now = sharing.filter((p) => p.status === 'connected')
  // Mission 10 §1.3: when none of them is connected, the words are the ones the
  // computer's own tile shows ("Desk PC is asleep or off"), never a word of its own
  if (!now.length) return { tone: 'off', words: statusSentences(sharing) }
  return { tone: 'on', words: `Sharing with ${now.length > 1 ? `${now.length} computers` : now[0].name}` }
}



/** A copy that wasn't synced, in one sentence (Mission 05 §3.1) */
export function noticeWords(kind: ClipNotice['kind']): { text: string } {
  switch (kind) {
    case 'tooBig':
      return { text: 'Too big for the clipboard.' }
    case 'unreadable':
      return { text: 'Couldn’t read that copy. Try Send clipboard.' }
  }
}
