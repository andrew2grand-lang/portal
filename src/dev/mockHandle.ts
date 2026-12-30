/* Things that happen, for the preview (Mission 11 §1.4). The mock core (mockCore.ts) shows states;
   what the owner saw go wrong lies between two of them: a drop and a return, one transfer ending
   and the next beginning, a second computer joining. The frame test (scripts/frames.mjs) makes
   them happen through `window.__mock`, and so can anyone in the preview's console.

   Each is the real core's own order of snapshots (crates/portal-core: transfer/shown.rs,
   node/xfer.rs, resume.rs, next.rs), only quicker: the core waits two seconds before it says
   Reconnecting and eight more before it's at rest; here a state stays as long as a whole change of
   screens takes. Dev only: nothing but mockCore.ts loads this file. */
import { emit } from '@tauri-apps/api/event'
import type { CoreClip, CoreEta, CoreEvent, CoreMessage, CorePeer, CoreReach, CoreSnapshot, CoreTransfer } from '../core/bridge'

/** Each its own kind of id, whatever the core's types make of them: they look alike */
type PeerId = CorePeer['id']
type TransferId = CoreTransfer['id']

/** What the mock core lends: its state now, a way to change it, and a transfer of its own making */
export interface MockEnds {
  snap(): CoreSnapshot
  push(next: CoreSnapshot): void
  transfer(over: Partial<CoreTransfer>): CoreTransfer
  /** What a file or folder of this name holds */
  holds(name: string): CoreTransfer['items'][number]
  /** One of the core's messages for the note in the window (noteSamples.ts), changed by `over` */
  note(name: string, over?: Partial<CoreMessage>): void
  /** The clipboard has changed: its new number */
  copied(): number
  /** From now on this command says no, in these words (null: not any more) */
  refuse(cmd: string, why: string | null): void
}

/** Why the other computer isn't there, as the transfer shows it */
export type Gone = 'reconnecting' | 'looking' | 'asleep' | 'closed' | 'offline'

export interface MockHandle {
  /** The connection of the transfer under way goes, and this is how far it gets */
  drop(as?: Gone): Promise<void>
  /** …and is there again: the transfer goes on */
  back(): Promise<void>
  /** Its link closes and a new one is up within two seconds: the core says nothing about it */
  blip(): Promise<void>
  /** The transfer under way (with that computer) ends well */
  finish(peerId?: PeerId): Promise<void>
  /** A send has put out everything it had: what was added to it joins it, and it goes on */
  joins(): Promise<void>
  /** …or, to a computer that can't take it so (an older version, somebody who's asked each
      time), it follows as a transfer of its own. The same on the receiving side */
  follows(): Promise<void>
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
  /** It says how far the transfer under way is, as it does many times a second: this share of it (0 to 1) */
  progress(share: number): void
  /** …and how fast it goes and how long it still takes (it stays where it is) */
  says(over: { speed: number | null; eta: CoreEta }): void
  /** Only its computer is ticked, as after a send to one (a new preview ticks them all) */
  tickOnly(): void
  /** Files are dropped on the window */
  dropFiles(names: string[]): void
  /** Something is copied in an app that keeps it private: the "Not shared" note */
  copyPrivate(app?: string): void
  /** The core has something to say, and Ithmo is in front: any message of noteSamples.ts */
  note: MockEnds['note']
  /** Something else is copied: Send anyway would mean another copy now */
  copyAgain(): void
  /** Text is copied, here or on the other computer (it's in Recent then) */
  copy(where: 'here' | 'there', text?: string): void
  /** What the core told the system's notifications ("Not synced"): the window hears it too */
  notice(title: string, body: string): void
  refuse: MockEnds['refuse']
  /** The pop-up over the desktop was pressed: the app says where in the window to go */
  openAt(place: string): void
  /** Quit is pressed beside the clock, and something typed here isn't kept: the app wants it asked */
  quits(): void
  /** Every computer of yours has the clipboard's question to ask ("Share your clipboard with …?") */
  asks(): void
  /** What the window has asked the core and the system for, the last 300 */
  calls: { cmd: string; args: unknown }[]
  /** Every answer takes this long from now on (ms) */
  slow: number
  /** `&report=slow`: the report is written now, or isn't */
  reportEnds: () => void
}

/** A state stays this long before the next one (ms): a change of screens, 0.4 s, and a bit */
const STAY = 600
/** Another computer's answer, when nobody has to press anything (ms) */
const ANSWER = 60
/** The core looks once a second for what can start next: this long, on average */
const LOOKS = 500

const active = (t: CoreTransfer) => ['preparing', 'offered', 'running', 'paused'].includes(t.phase)

export function mockHandle(core: MockEnds, wait = (ms: number) => new Promise<void>((done) => window.setTimeout(done, ms))): MockHandle {
  const change = (f: (snap: CoreSnapshot) => Partial<CoreSnapshot>) => core.push({ ...core.snap(), ...f(core.snap()) })
  const patch = <T extends { id: string }>(list: T[], id: T['id'], over: Partial<T>) => list.map((x) => (x.id === id ? { ...x, ...over } : x))
  const setTransfer = (id: TransferId, over: Partial<CoreTransfer>) => change((s) => ({ transfers: patch(s.transfers, id, over) }))
  const underWay = (peerId?: PeerId) => {
    const t = core.snap().transfers.find((t) => active(t) && (!peerId || t.peerId === peerId))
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
  /** A person has paused it: that stays what it is, whatever the connection does */
  const byAPerson = (t: CoreTransfer) => !!t.shown?.startsWith('paused')
  /** Its link is gone: the transfer is held */
  const held = (t: CoreTransfer, shown: CoreTransfer['shown']): Partial<CoreTransfer> => ({ phase: 'paused', shown: byAPerson(t) ? t.shown : shown })
  /** What this computer's own network took with it, until it's back */
  let network: { addresses: CoreSnapshot['me']['addresses']; peers: PeerId[] } | null = null
  let made = 0
  const offer = (peerId: PeerId, peerName: string, over: Partial<CoreTransfer> = {}) =>
    core.transfer({ id: `0000000000d${String(++made).padStart(5, '0')}` as TransferId, peerId, peerName, phase: 'offered', ...over })
  /** The transfer something was added to, and what that is */
  const added = () => {
    const t = core.snap().transfers.find((t) => active(t) && t.added)
    if (!t) throw new Error('Nothing was added to a send (?mock=added, or drop something on the window).')
    const names = core.snap().next.filter((n) => n.peerId === t.peerId).flatMap((n) => n.names)
    // (the receiving side is only told how much it is)
    const more = names.length ? names.map(core.holds) : [{ name: 'More site photos', folder: true, bytes: t.added!.bytes, files: t.added!.files }]
    return { t, more }
  }
  /** How far a transfer is when it starts to move: nothing sent yet, or, with `long()`, just begun with a long one */
  let begins: Partial<CoreTransfer> = {}
  const starts = (id: TransferId) => setTransfer(id, { phase: 'running', ...begins })
  const news = (bytes: number, speed: number | null, eta: CoreEta) => {
    const { id, totalBytes: total } = underWay()
    void emit('portal:event', { type: 'progress', id, bytes, total, rate: speed ?? 0, speed, eta, file: '' } satisfies CoreEvent)
  }

  return {
    async drop(as = 'reconnecting') {
      const t = underWay()
      if (as === 'asleep' || as === 'closed') {
        // Its last word was goodbye: nothing to wait for
        change((s) => ({ transfers: patch(s.transfers, t.id, held(t, as)), peers: patch(s.peers, t.peerId, lost()) }))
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
      if (!byAPerson(t)) {
        setTransfer(t.id, { shown: 'reconnecting' })
        await wait(STAY)
      }
      change((s) => ({ transfers: patch(s.transfers, t.id, held(t, 'reconnecting')), peers: patch(s.peers, t.peerId, lost()) }))
      if (as !== 'looking') return
      await wait(STAY)
      const address = core.snap().peers.find((p) => p.id === t.peerId)?.addr?.replace(/:\d+$/, '')
      const tried = lost({ state: 'unreachable', sinceMs: Date.now() - 10_000, attempts: 10, lastFailure: `No answer from ${address}`, step: 'looking' })
      change((s) => ({ transfers: patch(s.transfers, t.id, held(t, 'looking')), peers: patch(s.peers, t.peerId, tried) }))
    },

    async back() {
      const t = underWay()
      const again = network?.peers ?? [t.peerId]
      const addresses = network?.addresses
      network = null
      change((s) => ({
        me: addresses ? { ...s.me, addresses } : s.me,
        peers: s.peers.map((p) => (again.includes(p.id) ? { ...p, ...there } : p)),
      }))
      if (byAPerson(t)) return
      // The two agree on what's there already; nothing on screen says so
      await wait(ANSWER)
      // Moving again; it says so once bytes have been coming for half a second
      setTransfer(t.id, { phase: 'running' })
      await wait(STAY)
      setTransfer(t.id, { shown: 'moving' })
    },

    async blip() {
      const t = underWay()
      change((s) => ({ transfers: patch(s.transfers, t.id, held(t, t.shown)), peers: patch(s.peers, t.peerId, lost()) }))
      await wait(STAY)
      change((s) => ({ peers: patch(s.peers, t.peerId, there) }))
      if (byAPerson(t)) return
      await wait(ANSWER)
      setTransfer(t.id, { phase: 'running' })
    },

    async finish(peerId) {
      const t = underWay(peerId)
      setTransfer(t.id, {
        phase: 'done',
        shown: null,
        bytes: t.totalBytes,
        elapsedMs: Math.round((t.totalBytes / 64_000_000) * 1000),
        result: { savedTo: null, reveal: null, first: null, files: t.fileCount, bytes: t.totalBytes, renamed: 0, skipped: 0, longPaths: 0, keptBytes: 0, skippedItems: [], renamedItems: [], taken: 0, takenNames: [], notes: [] },
      })
      // What waited for it (something came from there meanwhile) starts by itself: the mock's own queue
    },

    async joins() {
      const { t, more } = added()
      change((s) => ({
        next: s.next.filter((n) => n.peerId !== t.peerId),
        transfers: patch(s.transfers, t.id, { added: null, items: [...t.items, ...more], bytes: t.totalBytes - (t.added?.bytes ?? 0) }),
      }))
    },

    async follows() {
      const { t, more } = added()
      const own = t.totalBytes - (t.added?.bytes ?? 0)
      // Done, and still shown as going on: the rest of the same send is about to begin
      setTransfer(t.id, { added: null, bytes: own })
      await wait(LOOKS)
      const next = offer(t.peerId, t.peerName, {
        direction: t.direction,
        // (taken by itself: the core says so together with the offer, there's no moment in between)
        accepting: t.direction === 'in',
        items: more,
        totalBytes: more.reduce((n, i) => n + i.bytes, 0),
        fileCount: more.reduce((n, i) => n + i.files, 0),
        earlier: { items: t.items.length, files: t.fileCount - (t.added?.files ?? 0), bytes: own },
      })
      change((s) => ({ next: s.next.filter((n) => n.peerId !== t.peerId), transfers: [...s.transfers.filter((x) => x.peerId !== t.peerId), next] }))
      await wait(ANSWER)
      setTransfer(next.id, { phase: 'running' })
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

    progress: (share) => news(Math.round(share * underWay().totalBytes), 12e6, { kind: 'minutes', n: 4 }),

    says: ({ speed, eta }) => news(underWay().bytes, speed, eta),

    tickOnly: () => change((s) => ({ me: { ...s.me, sendTo: [underWay().peerId] } })),

    dropFiles(names) {
      const paths = names.map((n) => `/Users/sam/Desktop/${n}`)
      void emit('tauri://drag-drop', { paths, position: { x: 200, y: 300 } })
    },

    copyPrivate: (app = 'Passwords') => core.note('not_shared', { line: `“${app}” marks copies as private` }),

    note: core.note,

    copyAgain: () => void core.copied(),

    copy(where, text = 'Meeting moved to 4pm, room 2B') {
      const { me, peers, clips } = core.snap()
      const from = where === 'here' ? me : peers.find((p) => p.paired)!
      const id = (Math.max(0, ...clips.map((c) => c.id)) + 1) as CoreClip['id']
      core.copied()
      change(() => ({ clips: [{ id, from: from.name, fromId: from.id, atMs: Date.now(), kind: 'text', summary: 'text, 28 bytes', preview: `“${text}”`, copyable: true, pasted: true }, ...clips].slice(0, 7) }))
    },

    notice: (title, body) => void emit('portal:event', { type: 'notice', kind: 'clipboard', title, body } satisfies CoreEvent),

    refuse: core.refuse,

    openAt: (place) => void emit('portal:open', place),

    quits: () => void emit('portal:quit'),

    asks: () => change((s) => ({ peers: s.peers.map((p) => (p.paired && p.clip ? { ...p, clip: { ...p.clip, ask: true } } : p)) })),

    calls: [],
    slow: 0,
    reportEnds: () => {},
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
}
