import { linkLabel } from './format'
import { transferState } from './transferState'
import type { TransferState } from './transferState'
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
  /** Settings' pages: version and updates; Type its address and the addresses */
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

/** Under way: offered, moving or held up */
export const underWay = (s: Session) => s.phase === 'transfer' || s.phase === 'paused' || s.phase === 'offer'

/** Somebody here has to answer it */
const asksHere = (s: Session) => s.phase === 'offer' && s.direction === 'in'
/** A delivery that's done, and not put away yet */
const arrived = (s: Session) => s.phase === 'done' && s.direction === 'in'

/** Who asks at the moment whether they may send something */
export const askedNow = (w: World) => w.sessions.filter(asksHere).map((s) => s.id)

/** Transfers this window shows (refused or declined ones are only news to the
    sender). Mission 08 §4.1, only what's moving: while anything is under way,
    only those; what finished is in History and Recent. One that's offered from
    here meanwhile comes in once it really starts, or once somebody there has
    to answer: the screen changes once, not twice (Mission 11 §3.1). */
export function shownSessions(w: World): Session[] {
  const all = w.sessions.filter((s) => s.direction === 'out' || (s.phase !== 'blocked' && s.phase !== 'declined'))
  const going = all.filter(underWay)
  // Received came over something, a page or a transfer that goes on: it's there until it's put away, or until somebody
  // asks something meanwhile
  const done = w.back && askedNow(w).every((id) => w.asked?.includes(id)) ? all.filter(arrived) : []
  if (done.length) return done
  if (!going.length) return all
  const begun = going.filter((s) => !(s.late && s.phase === 'offer' && s.direction === 'out' && !s.unanswered))
  return begun.length ? begun : going
}

/** The transfer with this device that's under way, if any (one at a time per device) */
export function busyWith(w: World, id: DeviceId): Session | undefined {
  return w.sessions.find((s) => s.peer === id && underWay(s))
}

/** Something is on its way out, whatever holds it up: files added now go with
    it, without another list and another Send (Mission 11 §3.2) */
export function sending(w: World): boolean {
  return w.sessions.some((s) => s.direction === 'out' && underWay(s))
}

/** Something can go to it this moment. (One that was away shows as there once it has stayed for five
    seconds; whoever presses something for it doesn't wait for that: Mission 12 §21) */
export const canGet = (p: Pick<Peer, 'status' | 'arriving'>) => p.status === 'connected' || !!p.arriving
/** …and what's on the screen says so only then. A Mac with its lid shut is awake for a moment every few minutes:
    nothing to look at changes for that, or it flickers. Until then a key is grey, and can be pressed. */
const showsAsThere = (p: Pick<Peer, 'status'>) => p.status === 'connected'

/** The ticked devices: where the next files go now, which are busy with a
    transfer (connected this moment or not: it goes on by itself, and they go
    with it or after it), and which aren't connected. For what a press does; what's drawn: `shownTargets` */
export function targets(w: World, can: (p: Peer) => boolean = canGet): { to: Peer[]; busy: Peer[]; away: Peer[] } {
  const chosen = w.peers.filter((p) => p.paired && w.target.includes(p.id))
  const free = chosen.filter((p) => !busyWith(w, p.id))
  return {
    to: free.filter(can),
    busy: chosen.filter((p) => busyWith(w, p.id)),
    away: free.filter((p) => !can(p)),
  }
}

/** Who Send clipboard goes to: every ticked computer that's connected, busy or not. A copy doesn't wait for
    a transfer, it goes in between (Mission 12, item 18) */
export function clipTargets(w: World, can: (p: Peer) => boolean = canGet): { to: Peer[]; away: Peer[] } {
  const chosen = w.peers.filter((p) => p.paired && w.target.includes(p.id))
  return { to: chosen.filter(can), away: chosen.filter((p) => !can(p)) }
}
/** The same, as the screen says it */
export const shownTargets = (w: World) => targets(w, showsAsThere)
export const shownClipTargets = (w: World) => clipTargets(w, showsAsThere)

/** The send list's title: "Ready to send" only when something can go now;
    else what the ticked computer is busy with (Mission 05 §1.5) */
export function sendListTitle(w: World): string {
  const { to, busy } = shownTargets(w)
  if (to.length || !busy.length) return 'Ready to send'
  if (busy.length > 1) return `Busy with ${names(busy.map((p) => p.name))}.`
  const p = busy[0]
  const x = busyWith(w, p.id)
  if (x && transferState(x, p.name, w.me.self).group === 'paused') return `Busy: a paused transfer with ${p.name}.`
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

/** The page the window shows, for the log: "settings", "session: in transfer, out offer". No names */
export function screenName(w: World): string {
  const view = viewFor(w)
  if (view !== 'session' && view !== 'sessions') return view
  return `${view}: ${shownSessions(w).slice(0, 4).map((s) => `${s.direction} ${s.phase}`).join(', ')}`
}

/** Deliveries that are done and not put away yet, on screen or not */
export const receivedIds = (w: World) => w.sessions.filter(arrived).map((s) => s.id)

/** …and a page is over them (Mission 12, item 10): Received is to be shown, whatever else is under way. Not in the
    middle of a pairing */
export const receivedWaits = (w: World): boolean => !!w.panel && !w.pairing && receivedIds(w).length > 0


/** Is one of them on the screen now? */
export const showsReceived = (w: World): boolean => ['session', 'sessions'].includes(viewFor(w)) && shownSessions(w).some(arrived)

export function viewFor(w: World): ViewKind {
  if (!w.ready) return 'starting'
  if (w.panel) return w.panel
  if (w.pairing) return 'pairing'
  const sessions = shownSessions(w)
  // Files collected for a send: their list shows, also while something arrives
  // (an offer waiting for an answer comes first). Never in place of a send
  // that's under way: that one stays on screen until it ends (Mission 11 §3.1), nor of
  // Received that came over a page
  if (w.queue.length > 0 && !sessions.some(asksHere) && !sending(w) && !(w.back && sessions.length)) return 'idle'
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
    // Mission 09 §4: nobody there is the Send screen with "Waiting for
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

/** What the stage shows, by name: another name is another screen. A transfer
    under way is known by who it's with and which way it goes, so it stays the
    one screen it began as through every pause and drop, and so do several to
    one computer, one after the other (Mission 11 §3.1). */
export function stageKey(w: World): string {
  const view = viewFor(w)
  if (view !== 'session') return view
  const [s] = shownSessions(w)
  if (!s) return view
  return underWay(s) && !asksHere(s) ? `way-${s.direction}-${s.peer}` : `session-${s.id}-${s.phase}-${s.direction}`
}

/** Is the person looking at a screen that looks for computers? Only then may
    the core ask every address on the network, one by one (Mission 11 §2.3) */
export function looksForComputers(w: World): boolean {
  return ['searching', 'nearby', 'add'].includes(viewFor(w))
}

export type GlowMode = 'off' | 'sending' | 'receiving' | 'working'

/** Sending while anything leaves; receiving while anything arrives. Nothing
    moving (held up, paused): no travelling light */
export function glowFor(w: World): GlowMode {
  const moving = w.sessions.filter((s) => underWay(s) && !asksHere(s) && transferState(s, '', '').light)
  if (moving.some((s) => s.direction === 'out')) return 'sending'
  if (moving.some((s) => s.direction === 'in')) return 'receiving'
  return 'off'
}

/** Changes once per delivery: drives the arrival flash */
export function arrivalFor(w: World): string | null {
  const done = w.sessions.filter((s) => s.direction === 'in' && s.phase === 'done')
  return done.at(-1)?.id ?? null
}

type Count = TransferState['group'] | 'done' | 'declined' | 'stopped'
/** In this order */
const COUNTS: Count[] = ['moving', 'reconnecting', 'waiting', 'paused', 'waiting for you', 'waiting to be accepted', 'done', 'declined', 'stopped']

function countedAs(s: Session): Count {
  if (asksHere(s)) return 'waiting for you'
  if (underWay(s)) return transferState(s, '', '').group
  return s.phase === 'done' ? 'done' : s.phase === 'failed' ? 'stopped' : 'declined'
}

/** The transfer list's heading, counting what's on screen, in the words of the
    one table: "2 moving · 1 paused", "2 waiting for you" */
export function listTitle(sessions: Session[]): string {
  const all = sessions.map(countedAs)
  // Several moving the same way: one combined heading (Mission 08 §4.1)
  if (sessions.length > 1 && all.every((c) => c === 'moving')) {
    if (sessions.every((s) => s.direction === 'out')) return `Sending to ${sessions.length} computers`
    if (sessions.every((s) => s.direction === 'in')) return `Receiving from ${sessions.length} computers`
  }
  return (
    COUNTS.map((c) => [all.filter((x) => x === c).length, c] as const)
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

