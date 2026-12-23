/* Things that happen, for the preview (Mission 11 §1.4). The mock core (mockCore.ts) shows states;
   what the owner saw go wrong lies between two of them: a drop and a return, one transfer ending
   and the next beginning, a second computer joining. The frame test (scripts/frames.mjs) makes
   them happen through `window.__mock`, and so can anyone in the preview's console.

   Each is the real core's own order of snapshots (crates/portal-core: transfer/shown.rs,
   node/xfer.rs, resume.rs, next.rs), only quicker: the core waits two seconds before it says
   Reconnecting and a minute before Still looking; here a state stays as long as a whole change of
   screens takes. Dev only: nothing but mockCore.ts loads this file. */
import { emit } from '@tauri-apps/api/event'
import type { CorePeer, CoreReach, CoreSnapshot, CoreTransfer } from '../core/bridge'

/** Each its own kind of id, whatever the core's types make of them: they look alike */
type PeerId = CorePeer['id']
type TransferId = CoreTransfer['id']

/** What the mock core lends: its state now, a way to change it, and a transfer of its own making */
export interface MockEnds {
  snap(): CoreSnapshot
  push(next: CoreSnapshot): void
  transfer(over: Partial<CoreTransfer>): CoreTransfer
}

/** Why the other computer isn't there, as the transfer shows it */
export type Gone = 'reconnecting' | 'looking' | 'asleep' | 'offline'

export interface MockHandle {
  /** The connection of the transfer under way goes, and this is how far it gets */
  drop(as?: Gone): Promise<void>
  /** …and is there again: the transfer goes on */
  back(): Promise<void>
  /** Its link closes and a new one is up within two seconds: the core says nothing about it */
  blip(): Promise<void>
  /** The transfer under way (with that computer) ends well; what waits for that computer starts */
  finish(peerId?: PeerId): Promise<void>
  /** A transfer with another connected computer starts beside it */
  join(peerId?: PeerId): Promise<void>
  /** From now on every computer takes what it's offered by itself, as one of your own does */
  accepts(): void
  /** Changes the transfer under way ("it began a moment ago": `set({ bytes: 0 })`) */
  set(over: Partial<CoreTransfer>): void
  /** The transfer under way is a long one: it doesn't end by itself while you look, and neither do
      the ones that start after it (`&long=1` from the start) */
  long(): void
  /** The core says the same again. It does so all the time; nothing on screen may care */
  renew(): void
  /** Only its computer is ticked, as after a send to one (a new preview ticks them all) */
  tickOnly(): void
  /** Files are dropped on the window */
  dropFiles(names: string[]): void
  /** Something is copied in an app that keeps it private: the "Not shared" note */
  copyPrivate(app?: string): void
  /** Every computer of yours has the clipboard's question to ask ("Share your clipboard with …?") */
  asks(): void
}

/** A state stays this long before the next one (ms): a change of screens, 0.4 s, and a bit */
const STAY = 600
/** Another computer's answer, when nobody has to press anything (ms) */
const ANSWER = 60
/** The core looks once a second for what can start next: this long, on average. (The Sending screen
    is still filling its bar then: "Sent" comes 0.7 s after the end) */
const LOOKS = 500

const active = (t: CoreTransfer) => ['preparing', 'offered', 'running', 'paused'].includes(t.phase)

export function mockHandle(core: MockEnds, wait = (ms: number) => new Promise<void>((done) => window.setTimeout(done, ms))): MockHandle {
  const change = (f: (snap: CoreSnapshot) => Partial<CoreSnapshot>) => core.push({ ...core.snap(), ...f(core.snap()) })
  const patch = <T extends { id: string }>(list: T[], id: T['id'], over: Partial<T>) => list.map((x) => (x.id === id ? { ...x, ...over } : x))
  const setTransfer = (id: TransferId, over: Partial<CoreTransfer>) => change((s) => ({ transfers: patch(s.transfers, id, over) }))
  const underWay = (peerId?: PeerId) => {
    const t = core.snap().transfers.find((t) => (t.phase === 'running' || t.phase === 'paused') && (!peerId || t.peerId === peerId))
    if (!t) throw new Error('There’s no transfer under way.')
    return t
  }
  /** Not connected: how looking for it is going */
  const lost = (over: Partial<CoreReach> = {}): Partial<CorePeer> => ({
    online: false,
    link: null,
    reach: { state: 'connecting', sinceMs: Date.now(), attempts: 1, lastFailure: null, nextTryMs: null, step: 'trying_known', ...over },
  })
  const there: Partial<CorePeer> = { online: true, link: 'wifi', reach: null }
  /** Its link is gone: the transfer is held (a person's own pause stays what it is) */
  const held = (t: CoreTransfer, shown: CoreTransfer['shown']): Partial<CoreTransfer> => ({
    phase: 'paused',
    stalled: false,
    resuming: false,
    pausedSinceMs: t.pausedSinceMs ?? Date.now(),
    shown: t.pausedBy ? t.shown : shown,
  })
  /** What this computer's own network took with it, until it's back */
  let network: { addresses: CoreSnapshot['me']['addresses']; peers: PeerId[] } | null = null
  let made = 0
  const offer = (peerId: PeerId, peerName: string) => core.transfer({ id: `0000000000d${String(++made).padStart(5, '0')}` as TransferId, peerId, peerName, phase: 'offered' })
  /** How far a transfer is when it starts to move: nothing sent yet, or, with `long()`, just begun with a long one */
  let begins: Partial<CoreTransfer> = {}
  const starts = (id: TransferId) => setTransfer(id, { phase: 'running', ...begins })

  return {
    async drop(as = 'reconnecting') {
      const t = underWay()
      if (as === 'asleep') {
        // Its last word was goodbye: nothing to wait for
        change((s) => ({ transfers: patch(s.transfers, t.id, held(t, 'asleep')), peers: patch(s.peers, t.peerId, lost()) }))
        return
      }
      if (as === 'offline') {
        // This computer's network went, and every link with it; it says so after two seconds
        network = { addresses: core.snap().me.addresses, peers: core.snap().peers.filter((p) => p.online).map((p) => p.id) }
        change((s) => ({
          me: { ...s.me, addresses: [] },
          peers: s.peers.map((p) => (p.online ? { ...p, ...lost() } : p)),
          transfers: patch(s.transfers, t.id, held(t, t.shown)),
        }))
        await wait(STAY)
        setTransfer(t.id, held(t, 'offline'))
        return
      }
      // Two seconds without a word: the link is still there, and quiet
      if (!t.pausedBy) {
        setTransfer(t.id, { stalled: true, shown: 'reconnecting' })
        await wait(STAY)
      }
      change((s) => ({ transfers: patch(s.transfers, t.id, held(t, 'reconnecting')), peers: patch(s.peers, t.peerId, lost()) }))
      if (as !== 'looking') return
      await wait(STAY)
      const address = core.snap().peers.find((p) => p.id === t.peerId)?.addr?.replace(/:\d+$/, '')
      const minute = lost({ state: 'unreachable', sinceMs: Date.now() - 60_000, attempts: 30, lastFailure: `No answer from ${address}`, step: 'looking' })
      change((s) => ({ transfers: patch(s.transfers, t.id, held(t, 'looking')), peers: patch(s.peers, t.peerId, minute) }))
    },

    async back() {
      const t = underWay()
      const again = network?.peers ?? [t.peerId]
      const addresses = network?.addresses
      network = null
      // The receiver looks at what it has before it goes on
      const checks = t.direction === 'in' && !t.pausedBy
      change((s) => ({
        me: addresses ? { ...s.me, addresses } : s.me,
        peers: s.peers.map((p) => (again.includes(p.id) ? { ...p, ...there } : p)),
        transfers: patch(s.transfers, t.id, { resuming: checks }),
      }))
      if (t.pausedBy) return
      await wait(checks ? STAY : ANSWER)
      // Moving again; it says so once bytes have been coming for half a second
      setTransfer(t.id, { phase: 'running', stalled: false, resuming: false, pausedSinceMs: null })
      await wait(STAY)
      setTransfer(t.id, { shown: 'moving' })
    },

    async blip() {
      const t = underWay()
      change((s) => ({ transfers: patch(s.transfers, t.id, held(t, t.shown)), peers: patch(s.peers, t.peerId, lost()) }))
      await wait(STAY)
      change((s) => ({ peers: patch(s.peers, t.peerId, there) }))
      if (t.pausedBy) return
      await wait(ANSWER)
      setTransfer(t.id, { phase: 'running', stalled: false, resuming: false, pausedSinceMs: null })
    },

    async finish(peerId) {
      const t = underWay(peerId)
      setTransfer(t.id, {
        phase: 'done',
        shown: null,
        stalled: false,
        bytes: t.totalBytes,
        elapsedMs: Math.round((t.totalBytes / 64_000_000) * 1000),
        result: { savedTo: null, reveal: null, files: t.fileCount, bytes: t.totalBytes, renamed: 0, skipped: 0, longPaths: 0, keptBytes: 0, skippedItems: [], renamedItems: [], notes: [], firstArrival: false },
      })
      if (!core.snap().next.some((n) => n.peerId === t.peerId)) return
      await wait(LOOKS)
      // (the mock's own queue may have started it meanwhile)
      const next = core.snap().next.find((n) => n.peerId === t.peerId)
      if (next) {
        // A new transfer takes the finished one's place in the core's list
        change((s) => ({
          next: s.next.filter((n) => n.id !== next.id),
          transfers: [...s.transfers.filter((x) => x.peerId !== t.peerId || active(x)), offer(next.peerId, next.peerName)],
        }))
      }
      await wait(ANSWER)
      const offered = core.snap().transfers.find((x) => x.peerId === t.peerId && x.phase === 'offered')
      if (offered) starts(offered.id)
    },

    async join(peerId) {
      const { peers, transfers } = core.snap()
      const p = peers.find((p) => (peerId ? p.id === peerId : p.paired && p.online && !transfers.some((t) => t.peerId === p.id && active(t))))
      if (!p) throw new Error('There’s no other connected computer (&devices=3).')
      const t = offer(p.id, p.name)
      change((s) => ({ transfers: [...s.transfers.filter((x) => x.peerId !== p.id || active(x)), t] }))
      await wait(ANSWER)
      starts(t.id)
    },

    accepts() {
      const asked = new Set<TransferId>()
      window.setInterval(() => {
        for (const t of core.snap().transfers) {
          if (t.direction !== 'out' || t.phase !== 'offered' || asked.has(t.id)) continue
          asked.add(t.id)
          void wait(ANSWER).then(() => core.snap().transfers.some((x) => x.id === t.id && x.phase === 'offered') && starts(t.id))
        }
      }, 20)
    },

    set: (over) => setTransfer(underWay().id, over),

    long() {
      const t = underWay()
      const totalBytes = 64e9
      // (1 %: the number has one digit from its first moment, and for as long as a case takes)
      begins = { bytes: totalBytes / 100, totalBytes }
      setTransfer(t.id, { bytes: Math.round((t.bytes / t.totalBytes) * totalBytes), totalBytes })
    },

    renew: () => change(() => ({})),

    tickOnly: () => change((s) => ({ me: { ...s.me, sendTo: [underWay().peerId] } })),

    dropFiles(names) {
      const paths = names.map((n) => `/Users/sam/Desktop/${n}`)
      void emit('tauri://drag-drop', { paths, position: { x: 200, y: 300 } })
    },

    copyPrivate: (app = 'Passwords') => change((s) => ({ clipNotice: { id: (s.clipNotice?.id ?? 0) + 1, kind: 'private', count: 0, atMs: Date.now(), app } })),

    asks: () => change((s) => ({ peers: s.peers.map((p) => (p.paired && p.clip ? { ...p, clip: { ...p.clip, ask: true } } : p)) })),
  }
}

declare global {
  interface Window {
    /** The preview only: makes things happen (src/dev/mockHandle.ts) */
    __mock?: MockHandle
  }
}

export function installMockHandle(core: MockEnds) {
  window.__mock = mockHandle(core)
  if (new URLSearchParams(window.location.search).get('long') === '1') window.__mock.long()
}
