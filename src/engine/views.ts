import { linkLabel } from './format'
import { names } from './words'
import type { DeviceId } from './ids'
import type { Peer, Session, World } from './types'

/* What the window shows, derived from the world */
export type ViewKind =
  | 'idle'
  | 'searching'
  | 'nearby'
  | 'pairing'
  | 'connecting'
  | 'offline'
  | 'disconnected'
  | 'incompatible'
  | 'settings'
  /** Settings' pages: version and updates; Connect by IP and the addresses */
  | 'about'
  | 'advanced'
  | 'connect'
  | 'doctor'
  | 'clipboard'
  /** The Shelf: things you keep (Mission 05 §3.2) */
  | 'shelf'
  /** Help: every explanation in one place (Mission 05 §6) */
  | 'help'
  | 'add'
  /** What happened (Details, open) */
  | 'details'
  /** Every delivered transfer, newest first (Mission 07 §4.4.2) */
  | 'history'
  /** "Is this your computer?" for a paired one not answered yet (the owner's round) */
  | 'owner'
  /** One transfer: its own screen, as with one device */
  | 'session'
  /** Several transfers: one row each */
  | 'sessions'
  /** Before the core's first answer: nothing yet */
  | 'starting'

/** Under way: offered, moving or paused */
const underWay = (s: Session) => s.phase === 'transfer' || s.phase === 'paused' || s.phase === 'offer'

/** Transfers this window shows (refused or declined ones are only news to the
    sender). Mission 08 §4.1, only what's moving: while anything is under way,
    only those; what finished is in History and Recent. */
export function shownSessions(w: World): Session[] {
  const all = w.sessions.filter((s) => s.direction === 'out' || (s.phase !== 'blocked' && s.phase !== 'declined'))
  const going = all.filter(underWay)
  return going.length ? going : all
}

/** A device's one transfer slot is taken (one at a time per device) */
export function busyWith(w: World, id: DeviceId): boolean {
  return w.sessions.some((s) => s.peer === id && (s.phase === 'transfer' || s.phase === 'paused' || s.phase === 'offer'))
}

/** The ticked devices: where the next files go now, which are busy with a
    transfer, and which aren't connected */
export function targets(w: World): { to: Peer[]; busy: Peer[]; away: Peer[] } {
  const chosen = w.peers.filter((p) => p.paired && w.target.includes(p.id))
  const connected = chosen.filter((p) => p.status === 'connected')
  return {
    to: connected.filter((p) => !busyWith(w, p.id)),
    busy: connected.filter((p) => busyWith(w, p.id)),
    away: chosen.filter((p) => p.status !== 'connected'),
  }
}

/** The send list's title: "Ready to send" only when something can go now;
    else what the ticked computer is busy with (Mission 05 §1.5) */
export function sendListTitle(w: World): string {
  const { to, busy } = targets(w)
  if (to.length || !busy.length) return 'Ready to send'
  if (busy.length > 1) return `Busy with ${names(busy.map((p) => p.name))}.`
  const p = busy[0]
  const x = w.sessions.find((s) => s.peer === p.id && (s.phase === 'transfer' || s.phase === 'paused' || s.phase === 'offer'))
  if (x?.phase === 'paused') return `Busy: a paused transfer with ${p.name}.`
  return x?.direction === 'in' ? `Busy receiving from ${p.name}.` : `Busy sending to ${p.name}.`
}

/** Every computer this one can see or knows, for the nearby list (Mission
    05 §1.8): never one picked for the person. Paired ones are marked (just
    paired: the next can follow); nearby ones first, by name. */
export function nearbyRows(w: World): { peer: Peer; paired: boolean }[] {
  return w.peers
    .filter((p) => !p.paired || p.status === 'connected')
    .map((peer) => ({ peer, paired: peer.paired }))
    .sort((a, b) => Number(a.paired) - Number(b.paired) || a.peer.name.localeCompare(b.peer.name))
}

/** The paired computer "Is this your computer?" is asked about now, if any */
export function askYours(w: World): Peer | undefined {
  return w.peers.find((p) => p.paired && p.status !== 'revoked' && p.yours === undefined && !w.ownerSkipped.includes(p.id))
}

export function viewFor(w: World): ViewKind {
  if (!w.ready) return 'starting'
  if (w.panel) return w.panel
  if (w.pairing) return 'pairing'
  const sessions = shownSessions(w)
  // Files added while transfers run: the send list shows (an offer waiting
  // for an answer comes first)
  const answer = sessions.some((s) => s.phase === 'offer' && s.direction === 'in')
  if (w.queue.length > 0 && !answer) return 'idle'
  if (sessions.length === 1) return 'session'
  if (sessions.length > 1) return 'sessions'
  const paired = w.peers.filter((p) => p.paired)
  // The owner's round: "Is this your computer?" for each paired one not
  // answered yet (a pairing from before is asked once after the update);
  // left without an answer, it's asked again next time Ithmo opens
  if (askYours(w)) return 'owner'
  if (paired.length === 0) {
    const focus = w.focus
    if (focus?.status === 'incompatible') return 'incompatible'
    return focus ? 'nearby' : 'searching'
  }
  // Several devices: the drop zone, with each device's status beside it
  if (paired.length > 1 || paired[0].status === 'connected') return 'idle'
  switch (paired[0].status) {
    case 'connecting':
      return 'connecting'
    // Mission 09 §4: asleep or off is the Send screen with "Waiting for
    // your computers" (one computer as for several)
    case 'unreachable':
      return 'idle'
    case 'disconnected':
      return 'disconnected'
    case 'incompatible':
      return 'incompatible'
    case 'revoked':
      return 'nearby'
    default:
      return 'idle'
  }
}

/** Is the person looking at a screen that looks for computers? Only then may
    the core ask every address on the network, one by one (Mission 11 §2.3) */
export function looksForComputers(w: World): boolean {
  return ['searching', 'nearby', 'add'].includes(viewFor(w))
}

export type GlowMode = 'off' | 'sending' | 'receiving' | 'working'

/** Sending while anything leaves; receiving while anything arrives. Nothing
    moving (stalled, paused): no travelling light */
export function glowFor(w: World): GlowMode {
  const moving = w.sessions.filter((s) => s.phase === 'transfer' && s.linkNote !== 'stalled')
  if (moving.some((s) => s.direction === 'out')) return 'sending'
  if (moving.some((s) => s.direction === 'in')) return 'receiving'
  return 'off'
}

/** Changes once per delivery: drives the arrival flash */
export function arrivalFor(w: World): string | null {
  const done = w.sessions.filter((s) => s.direction === 'in' && s.phase === 'done')
  return done.at(-1)?.id ?? null
}

/** The transfer list's heading, counting what's on screen:
    "2 moving · 1 paused · 1 done", "2 waiting for you" */
export function listTitle(sessions: Session[]): string {
  const count = (f: (s: Session) => boolean) => sessions.filter(f).length
  // Several moving the same way: one combined heading (Mission 08 §4.1)
  if (sessions.length > 1 && sessions.every((s) => s.phase === 'transfer')) {
    if (sessions.every((s) => s.direction === 'out')) return `Sending to ${sessions.length} computers`
    if (sessions.every((s) => s.direction === 'in')) return `Receiving from ${sessions.length} computers`
  }
  const parts: [number, string][] = [
    [count((s) => s.phase === 'transfer'), 'moving'],
    [count((s) => s.phase === 'paused'), 'paused'],
    [count((s) => s.phase === 'offer' && s.direction === 'in'), 'waiting for you'],
    [count((s) => s.phase === 'offer' && s.direction === 'out'), 'waiting to be accepted'],
    [count((s) => s.phase === 'done'), 'done'],
    [count((s) => s.phase === 'declined' || s.phase === 'blocked'), 'declined'],
    [count((s) => s.phase === 'failed'), 'stopped'],
  ]
  return (
    parts
      .filter(([n]) => n > 0)
      .map(([n, what]) => `${n} ${what}`)
      .join(' · ') || 'Transfers'
  )
}

/** The drop zone's one line (beta.2): where dropped files go, and over what
    ("To Desk PC · over Wi-Fi", "To Desk PC and MacBook Air", "To 4 computers") */
export function dropLine(to: Pick<Peer, 'name' | 'link'>[]): string {
  if (!to.length) return ''
  const who = to.length > 3 ? `${to.length} computers` : names(to.map((p) => p.name))
  const links = new Set(to.map((p) => p.link))
  const [only] = [...links]
  const over = links.size === 1 && only && only !== 'other' ? ` · over ${linkLabel[only]}` : ''
  return `To ${who}${over}`
}

