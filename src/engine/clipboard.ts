/* What the window says about the shared clipboard (Mission 03 §4, Mission
   04 §3–4, Mission 08 §2.6), as pure functions. Each computer sends its
   copies to the computers it chose; nothing waits for the other side. */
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

/** Automatic sync's rule, said once (Mission 08 §2.6: pairing is the trust) */
export const SYNC_RULE = 'Each computer decides only what it sends. A paired computer that sends you its copies needs nothing from you.'

/** The Clipboard place's one status line (Mission 08 §4.7): where this
    computer's copies go, or until when it's paused. With three or more
    computers it says how many get them, so a missing pair shows at a glance. */
export function syncStatus(paired: Peer[], paused: boolean, until?: number): string {
  const on = paired.filter((p) => p.clip?.mine)
  if (paused) {
    const t = until ? new Date(until) : undefined
    return t ? `Paused until ${String(t.getHours()).padStart(2, '0')}:${String(t.getMinutes()).padStart(2, '0')}` : 'Paused until Ithmo restarts'
  }
  if (!on.length) return 'Not sending your copies anywhere'
  if (paired.length > 1 && on.length < paired.length) return `Sending your copies to ${on.length} of ${paired.length} computers`
  return `Sending your copies to ${listNames(on.map((p) => p.name))}`
}

/** The status dot's colour (Mission 08 §4.8): green when copies go now, amber
    while paused, grey when the computers they'd go to are away or none */
export function syncTone(paired: Peer[], paused: boolean): 'on' | 'waiting' | 'away' | 'off' {
  const on = paired.filter((p) => p.clip?.mine)
  if (!on.length) return 'off'
  if (paused) return 'waiting'
  return on.some((p) => p.status === 'connected') ? 'on' : 'away'
}

/** One computer's row: how it is right now, beside its switch */
export function peerWord(p: Peer): string {
  switch (p.status) {
    case 'connected':
      return 'Connected'
    case 'connecting':
      return 'Connecting…'
    case 'disconnected':
      return 'Disconnected'
    default:
      return 'Not connected'
  }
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

function listNames(list: string[]): string {
  if (list.length <= 1) return list[0] ?? ''
  return `${list.slice(0, -1).join(', ')} and ${list[list.length - 1]}`
}
