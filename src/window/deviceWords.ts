import type { Peer, World } from '../engine/types'

/** The dot's colour: connected green, trying hollow, trouble orange, else grey */
export type Presence = 'on' | 'active' | 'trying' | 'warn' | 'off'
export function presenceOf(status: Peer['status'] | 'searching'): Presence {
  if (status === 'connected') return 'on'
  if (status === 'connecting') return 'trying'
  // Mission 08 §4.8: away is grey; an update needed is amber (waiting on a person)
  if (status === 'incompatible') return 'warn'
  return 'off'
}

/** A paired computer's state, in a word or two: one honest word, the same
    wherever it shows (the owner's Send review: the header said "Older
    version" while the chip said "Away" for the same computer). Connected,
    Away, Needs update; Connecting… and Disconnected while they're true. */
export function statusWord(peer: Pick<Peer, 'status' | 'outdated'>): string {
  switch (peer.status) {
    case 'connected':
      return 'Connected'
    case 'connecting':
      return 'Connecting…'
    case 'unreachable':
      return 'Away'
    case 'disconnected':
      return 'Disconnected'
    case 'incompatible':
      // The other one is newer: it's this computer that needs the update
      return peer.outdated === 'self' ? 'Newer version' : 'Needs update'
    case 'nearby':
      return 'Not paired'
    case 'revoked':
      return 'Removed this computer'
  }
}

/** What a computer is doing with this one right now, in a word or two:
    "Sending", "Receiving", "Paused", "Wants to send" */
export function activity(w: World, id: string): string | undefined {
  const x = w.sessions.find((s) => s.peer === id && (s.phase === 'transfer' || s.phase === 'paused' || s.phase === 'offer'))
  if (!x) return undefined
  if (x.phase === 'paused') return x.resuming ? 'Resuming…' : 'Paused'
  if (x.phase === 'offer') return x.direction === 'in' ? 'Wants to send' : 'Asked to accept'
  if (x.linkNote === 'stalled') return 'Reconnecting…'
  return x.direction === 'out' ? 'Sending' : 'Receiving'
}

/** Its one line in the device panel: what it's doing, else its state, with
    the dot's colour. One colour per state (Review 07): paused is orange
    whoever paused it, on its way back is hollow. */
export function peerState(w: World, peer: Peer): { word: string; presence: Presence } {
  // Paired a moment ago: "Just paired" while the question is asked (board 1)
  if (w.pairing?.step === 'paired' && w.pairing.peer === peer.id && peer.status === 'connected') return { word: 'Just paired', presence: 'on' }
  const doing = activity(w, peer.id)
  if (!doing) return { word: statusWord(peer), presence: presenceOf(peer.status) }
  const presence: Presence =
    doing === 'Reconnecting…' || doing === 'Resuming…'
      ? 'trying'
      : doing === 'Paused' || doing === 'Wants to send' || doing === 'Asked to accept'
        ? 'warn'
        : 'active'
  return { word: doing, presence }
}
