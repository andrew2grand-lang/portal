/* The link between the hero's two windows.

   Each iframe runs its own mock core (src/dev/mockCore.ts), unchanged. The
   mock knows one computer: what it sends stays "offered" and nothing ever
   arrives. This file sits between the window and its mock, on the same
   seam the real app uses (window.__TAURI_INTERNALS__.invoke), and joins
   the two over a BroadcastChannel:

   - a transfer this window offers is accepted (the other computer's
     "Always accept", the default since Mission 07) and its progress, pauses
     and end are told to the other window;
   - the other window shows the same transfer arriving: a transfer added to
     its mock's snapshots, moved by those messages;
   - Pause, Resume and Cancel pressed on the arriving side reach the sender;
   - Send clipboard puts an item in the other window's clipboard list;
   - Automatic sync switched on in one window asks the other, and agreeing
     there turns it on in both.

   It only adds to what the mock says; the mock itself is never changed. */
import type { CoreClip, CoreEvent, CoreLogLine, CoreProgress, CoreSnapshot, CoreTransfer } from '../../../src/core/bridge'

type Os = 'mac' | 'win'
type Invoke = (cmd: string, args?: Record<string, unknown>, options?: unknown) => Promise<unknown>

type Msg =
  | { t: 'start'; transfer: CoreTransfer }
  | { t: 'progress'; id: string; p: Omit<CoreProgress, 'id'> }
  | { t: 'phase'; id: string; phase: CoreTransfer['phase']; elapsedMs: number | null }
  | { t: 'ask'; id: string; action: 'cancel' | 'pause' | 'resume' }
  | { t: 'clip'; summary: string; preview: string }
  | { t: 'clipSync'; on: boolean }

const EVENT = 'portal:event'
/** The arriving copy of a transfer: its own id, so the two never mix */
const mirrorId = (id: string) => `m${id.slice(1)}`
const senderId = (id: string) => `0${id.slice(1)}`

/** Tell the page around the iframe what's happening (its hint line) */
function tellPage(os: Os, event: string) {
  if (window.parent !== window) window.parent.postMessage({ type: 'ithmo-hero', os, event }, location.origin)
}

export function linkCores(os: Os, room: string) {
  const internals = (window as unknown as { __TAURI_INTERNALS__: { invoke: Invoke } }).__TAURI_INTERNALS__
  const mock = internals.invoke
  const channel = new BroadcastChannel(`ithmo-hero-${room}`)
  const say = (m: Msg) => channel.postMessage(m)

  /** The mock's latest snapshot, as the mock said it */
  let last: CoreSnapshot | null = null
  /** Transfers this window sends: the phase last told to the other window */
  const sending = new Map<string, CoreTransfer['phase']>()
  /** Changes the other computer made to a transfer sent from here */
  const theirs = new Map<string, Partial<CoreTransfer>>()
  /** Transfers arriving from the other window */
  const arriving = new Map<string, CoreTransfer>()
  /** Whether the other computer has Automatic sync on with this one
      (null: it hasn't said, so the mock's own answer stands) */
  let theyWant: boolean | null = null
  /** Clipboard items from the other window, newest first */
  let clips: CoreClip[] = []
  let clipId = 1000

  const peer = () => last?.peers.find((p) => p.paired) ?? last?.peers[0]
  const here = os === 'mac' ? 'this Mac' : 'this PC'

  /** What the window sees: the mock's snapshot, plus what the link adds */
  const merged = (s: CoreSnapshot): CoreSnapshot => {
    const main = s.peers.find((p) => p.paired)
    const want = theyWant
    const peers =
      want === null || !main
        ? s.peers
        : s.peers.map((p) => (p.id === main.id && p.clip ? { ...p, clip: { ...p.clip, theirs: want, asks: want && !p.clip.mine } } : p))
    return {
      ...s,
      me: theyWant === null ? s.me : { ...s.me, clipboardSync: peers.some((p) => p.clip?.mine && p.clip.theirs) },
      peers,
      transfers: [...s.transfers.map((t) => (theirs.has(t.id) ? { ...t, ...theirs.get(t.id) } : t)), ...arriving.values()],
      clips: [...clips, ...s.clips],
    }
  }

  const emit = (payload: CoreEvent) => mock('plugin:event|emit', { event: EVENT, payload })
  const refresh = () => last && emit({ type: 'snapshot', ...merged(last) })
  const log = (tag: string, text: string, detail: string | null = null, tone: CoreLogLine['tone'] = null) =>
    emit({ type: 'log', atMs: Date.now(), tag, text, detail, tone })

  /** Watch the mock's transfers: tell the other window about this one's */
  function watch(s: CoreSnapshot) {
    for (const t of s.transfers) {
      if (t.direction !== 'out') continue
      const was = sending.get(t.id)
      // Offered (new, or Send again): the other computer always accepts
      // from this one, a moment later
      if (t.phase === 'offered' && was !== 'offered') {
        sending.set(t.id, t.phase)
        window.setTimeout(() => {
          const now = last?.transfers.find((x) => x.id === t.id)
          if (now?.phase === 'offered') void mock('portal_accept', { transferId: t.id })
        }, 650)
        continue
      }
      if (was === undefined || was === t.phase) continue
      sending.set(t.id, t.phase)
      if (t.phase === 'running' && was === 'offered') {
        say({ t: 'start', transfer: t })
        tellPage(os, 'sending')
        void log('accept', `${t.peerName} accepted; sending`, 'Always accept there')
      } else {
        say({ t: 'phase', id: t.id, phase: t.phase, elapsedMs: t.elapsedMs })
        if (t.phase === 'done') {
          tellPage(os, 'done')
          void log('sent', `Sent ${t.fileCount} files to ${t.peerName}`, 'every file checked there ✓')
        }
      }
    }
  }

  function arrive(m: Msg) {
    const who = peer()
    if (m.t === 'start') {
      const t = m.transfer
      const id = mirrorId(t.id)
      arriving.set(id, {
        ...t,
        id,
        direction: 'in',
        phase: 'running',
        peerId: who?.id ?? t.peerId,
        peerName: who?.name ?? t.peerName,
        autoAccepted: true,
        saveTo: last?.me.receiveDir ?? null,
        bytes: 0,
      })
      void log('offer', `${who?.name ?? 'Your other computer'} sends ${t.items.length} items`, 'accepted: Always accept')
      refresh()
      return
    }
    if (m.t === 'progress') {
      const id = mirrorId(m.id)
      const t = arriving.get(id)
      if (!t) return
      arriving.set(id, { ...t, bytes: m.p.bytes })
      void emit({ type: 'progress', id, ...m.p })
      return
    }
    if (m.t === 'phase') {
      const id = mirrorId(m.id)
      const t = arriving.get(id)
      if (!t) return
      const dir = last?.me.receiveDir ?? ''
      const sep = os === 'mac' ? '/' : '\\'
      if (m.phase === 'done') {
        arriving.set(id, {
          ...t,
          phase: 'done',
          bytes: t.totalBytes,
          elapsedMs: m.elapsedMs,
          result: {
            savedTo: dir,
            reveal: `${dir}${sep}${t.items[0]?.name ?? ''}`,
            files: t.fileCount,
            bytes: t.totalBytes,
            renamed: 0,
            skipped: 0,
            longPaths: 0,
            keptBytes: 0,
            skippedItems: [],
            renamedItems: [],
            notes: [],
            firstArrival: false,
          },
        })
        void log('verify', 'Every file checked ✓', `BLAKE3, ${t.fileCount} files`)
        tellPage(os, 'landed')
      } else if (m.phase === 'cancelled') {
        if (t.phase === 'cancelled') return
        arriving.set(id, { ...t, phase: 'cancelled', failure: `${t.peerName} cancelled it. What had arrived was removed.` })
      } else if (m.phase === 'paused') {
        if (t.phase === 'paused') return
        arriving.set(id, { ...t, phase: 'paused', pausedBy: 'there', pausedSinceMs: Date.now() })
      } else if (m.phase === 'running') {
        if (t.phase === 'running') return
        arriving.set(id, { ...t, phase: 'running', pausedBy: null, pausedSinceMs: null })
      } else return
      refresh()
      return
    }
    if (m.t === 'ask') {
      // The arriving side pressed something: this side's mock does it
      if (m.action === 'pause') {
        theirs.set(m.id, { pausedBy: 'there' })
        void mock('portal_pause', { transferId: m.id })
      } else if (m.action === 'resume') {
        theirs.delete(m.id)
        void mock('portal_resume', { transferId: m.id })
      } else {
        const name = peer()?.name ?? 'The other computer'
        theirs.set(m.id, { failure: `${name} cancelled it. Your files are still on ${here}; nothing was kept on ${name}.` })
        void mock('portal_cancel', { transferId: m.id })
      }
      return
    }
    if (m.t === 'clipSync') {
      theyWant = m.on
      refresh()
      return
    }
    if (m.t === 'clip') {
      clips = [
        { id: ++clipId, from: who?.name ?? 'Your other computer', fromId: who?.id ?? null, atMs: Date.now(), kind: 'text', summary: m.summary, preview: m.preview, copyable: true, pasted: true },
        ...clips,
      ].slice(0, 20)
      refresh()
    }
  }

  channel.onmessage = (e: MessageEvent<Msg>) => arrive(e.data)

  internals.invoke = async (cmd, args = {}, options) => {
    // What the mock tells the window
    if (cmd === 'plugin:event|emit' && args.event === EVENT) {
      const payload = args.payload as CoreEvent
      if (payload.type === 'snapshot') {
        const { type: _type, ...snap } = payload
        last = snap
        watch(snap)
        return mock(cmd, { ...args, payload: { type: 'snapshot', ...merged(snap) } }, options)
      }
      if (payload.type === 'progress' && sending.has(payload.id)) {
        const { id, type: _type, ...p } = payload
        say({ t: 'progress', id, p })
      }
      return mock(cmd, args, options)
    }
    if (cmd === 'portal_snapshot') {
      const snap = (await mock(cmd, args, options)) as CoreSnapshot
      last = snap
      return merged(snap)
    }

    // What the window asks about a transfer that's arriving from the other one
    const tid = typeof args.transferId === 'string' ? args.transferId : ''
    const t = arriving.get(tid)
    if (t) {
      switch (cmd) {
        case 'portal_dismiss':
        case 'portal_decline':
          arriving.delete(tid)
          break
        case 'portal_cancel':
          arriving.set(tid, { ...t, phase: 'cancelled', failure: `You cancelled it. What had arrived from ${t.peerName} was removed.` })
          say({ t: 'ask', id: senderId(tid), action: 'cancel' })
          break
        case 'portal_pause':
          arriving.set(tid, { ...t, phase: 'paused', pausedBy: 'here', pausedSinceMs: Date.now() })
          say({ t: 'ask', id: senderId(tid), action: 'pause' })
          break
        case 'portal_resume':
        case 'portal_continue':
          arriving.set(tid, { ...t, phase: 'running', pausedBy: null, pausedSinceMs: null })
          say({ t: 'ask', id: senderId(tid), action: 'resume' })
          break
        default:
          return null
      }
      refresh()
      return null
    }

    const result = await mock(cmd, args, options)
    if (cmd === 'portal_send_clipboard') {
      say({ t: 'clip', summary: 'text, 1.2 KB', preview: '“Meeting notes, Thursday: budg…”' })
      tellPage(os, 'clipboard')
    }
    if (cmd === 'portal_set_clip_sync') {
      say({ t: 'clipSync', on: !!args.on })
      if (args.on && theyWant) tellPage(os, 'clipsync')
      refresh()
    }
    if (cmd === 'portal_clip_sync_off') say({ t: 'clipSync', on: false })
    if (cmd === 'portal_send_text') say({ t: 'clip', summary: `text, ${String(args.text ?? '').length} bytes`, preview: `“${String(args.text ?? '').slice(0, 30)}”` })
    return result
  }
}
