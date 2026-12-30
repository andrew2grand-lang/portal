/* Pure mapping from the core's snapshot to the World every view renders.
   Devices are keyed by id; this computer is one of them (Mission 04 §3). */
import { deviceId, historyId } from '../engine/ids'
import type { DeviceId, HistoryId, ShelfId } from '../engine/ids'
import type { Kept } from '../engine/report'
import { genericDoctor } from '../engine/words'
import type { AddedThing, CopyAnswer, DevState, Device, DeviceStatus, FileItem, HistoryEntry, LogLine, Mode, Note, Panel, Peer, Phase, QueuedItem, ReachInfo, ReportState, Session, TransferId, UpdateInfo, World } from '../engine/types'
import type { CoreAddedThing, CoreHistoryEntry, CoreKind, CoreLogLine, CoreMe, CoreOs, CorePeer, CorePhase, CoreReach, CoreShortcut, CoreSnapshot, CoreTransfer, CoreUpdate } from './bridge'

/** UI-only state the core doesn't know about */
export interface CoreUi {
  panel: Panel | null
  /** "Report a problem", while it's open */
  report?: ReportState
  /** What was typed in one that was closed without saving */
  reportKept?: Kept | null
  /** Settings opened at one of its tabs, and when it was asked for */
  helpTopic?: string
  /** The page that Received came over */
  back?: Panel | 'send'
  asked?: readonly TransferId[]
  topicAt?: number
  connect: { busy: boolean; error?: string }
  dev: DevState
  mode: Mode
  openAtLogin: boolean
  /** The shell's answer: only a build made on GitHub's computers can register a login item (false until it says so) */
  openAtLoginAvailable: boolean
  /** The welcome was ended: it stays away until the core has stored it
      (no flash of the welcome in between) */
  welcomeDone: boolean
  dragOver: boolean
  /** What failed or needs a decision (engine/notes.ts): the first one shows */
  notes: Note[]
  /** The send list (lives here, not in the core, until Send is pressed) */
  queue: QueuedItem[]
  /** Updates, from the shell (null until it answers) */
  update: CoreUpdate | null
  /** The Send clipboard shortcut, from the shell */
  shortcut: CoreShortcut | null
  /** Devices whose pairing request was ignored here (this session) */
  ignored?: DeviceId[]
  /** The firewall "Fix it": running, or what it said */
  fix?: { busy: boolean; ok?: boolean; text?: string }
  /** Where things go, as ticked here, until the core has saved it */
  target?: DeviceId[]
  /** A private Shelf item shown for a few seconds (never saved anywhere) */
  revealed?: { id: ShelfId; text: string }
  /** "Is this your computer?" left this session */
  ownerSkipped?: DeviceId[]
  /** Send's Recent shows only deliveries after this (epoch ms; kept on this
      computer in the window's storage): nothing older than the oldest row on
      screen when one was taken off slides up into its place */
  recentAfter?: number
  /** Deliveries taken off Send's Recent, by id (kept in the window's storage;
      they stay in History) */
  recentHidden?: HistoryId[]
  /** Pictures of finished transfers' images, by path, once the core has made them */
  previews?: Record<string, string>
  /** What Copy did on a finished delivery, said on its own screen */
  copied?: CopyAnswer
  /** History's whole list, while it's open */
  history?: HistoryEntry[]
  /** "Send with Ithmo" staged files and there's a choice of where: the
      chooser opens (when) */
  chooseAt?: number
}

export function defaultUi(dev?: DevState): CoreUi {
  return {
    panel: null,
    connect: { busy: false },
    dev: dev ?? { open: false, theme: 'light', reducedMotion: false, projectTab: false },
    mode: 'files',
    openAtLogin: false,
    openAtLoginAvailable: false,
    welcomeDone: false,
    dragOver: false,
    notes: [],
    queue: [],
    update: null,
    shortcut: null,
    recentAfter: savedRecentAfter(),
    recentHidden: savedRecentHidden(),
  }
}

/** Where Send's Recent cutoff is kept (the window's own storage, this
    computer only): a home-screen choice, never sent to the core */
export const RECENT_AFTER_KEY = 'ithmo.recent.after'

function savedRecentAfter(): number {
  try {
    return Number(globalThis.localStorage?.getItem(RECENT_AFTER_KEY) ?? 0) || 0
  } catch {
    return 0
  }
}

/** Where the ids taken off Send's Recent are kept (the same storage, a JSON list) */
export const RECENT_HIDDEN_KEY = 'ithmo.recent.hidden'
/** How many are remembered: the newest. Anything older than the cutoff is gone from Recent anyway. */
const RECENT_HIDDEN_MAX = 200

function savedRecentHidden(): HistoryId[] {
  try {
    const list: unknown = JSON.parse(globalThis.localStorage?.getItem(RECENT_HIDDEN_KEY) ?? '[]')
    return Array.isArray(list) ? list.filter((id) => typeof id === 'string').map(historyId).slice(-RECENT_HIDDEN_MAX) : []
  } catch {
    return []
  }
}

/** Take one delivery off Send's Recent (it stays in History): only that one goes, the rows
    beside it stay. Nothing older than the oldest row that was showing slides up into the place
    it leaves, so the cutoff moves to just below that row (Recent shows what is later than it).
    Owner's report on 0.6.0-beta.4: one cutoff at the clicked row's time took off every older
    row too, the whole list when it was the top row (DECISIONS 578). */
export function takeOffRecent(
  ui: Pick<CoreUi, 'recentAfter' | 'recentHidden'>,
  id: HistoryId,
  oldestShownAt: number,
): { recentAfter: number; recentHidden: HistoryId[] } {
  return {
    recentAfter: Math.max(ui.recentAfter ?? 0, oldestShownAt - 1),
    recentHidden: [...(ui.recentHidden ?? []).filter((x) => x !== id), id].slice(-RECENT_HIDDEN_MAX),
  }
}

const osNames: Record<CoreOs, { os: string; short: string; self: string; kind: Device['kind'] }> = {
  macos: { os: 'macOS', short: 'Mac', self: 'this Mac', kind: 'mac' },
  windows: { os: 'Windows', short: 'PC', self: 'this PC', kind: 'pc' },
  linux: { os: 'Linux', short: 'computer', self: 'this computer', kind: 'other' },
  other: { os: 'Computer', short: 'computer', self: 'this computer', kind: 'other' },
}

export function device(id: DeviceId, name: string, os: CoreOs, kind?: CoreKind | null): Device {
  // Laptop or desktop when it said (Mission 09 §2.3); phones and tablets later
  const form = kind === 'laptop' || kind === 'desktop' ? kind : undefined
  return { id, name, ...osNames[os], ...(form && { form }) }
}

/** Before the core answers; only ever shown mid-sentence */
const placeholderMe: Device = { id: deviceId(''), name: 'This computer', os: '', short: 'computer', self: 'this computer', kind: 'other' }

/** "Connecting…" for this long after a computer is lost: the first attempts run.
    As long as a transfer says that it reconnects (Mission 12 §5), and as this
    computer looks around on another network before it says so (§12). */
const CONNECTING_FOR_MS = 10_000

function statusOf(p: CorePeer, now: number): DeviceStatus {
  if (p.incompatible) return 'incompatible'
  if (p.revoked) return 'revoked'
  if (!p.paired) return 'nearby'
  if (p.disconnected) return 'disconnected'
  if (p.online) return 'connected'
  const r = p.reach
  // Nothing from the core yet: still trying, never a guess of "isn't reachable"
  if (!r) return 'connecting'
  // Mission 10 §1.3: "Connecting…" is for a real attempt: the first few seconds
  // after the computer was lost, and while an attempt follows a sighting (the
  // core found it on the network just now). Not once it's shown as away: a shut
  // Mac is sighted every few minutes, for a moment (Mission 12 §21). Waiting out the core's 20 s grace
  // period isn't one: a computer nothing can find is "Not found" (or what it
  // said itself, Mission 12 §12), the same word on its tile, on Clipboard, on
  // the Send screen and in Settings.
  if (r.state !== 'connecting') return 'unreachable'
  if (r.step === 'trying_found' || now - r.sinceMs < CONNECTING_FOR_MS) return 'connecting'
  return 'unreachable'
}

const reachSteps: Record<CoreReach['step'], string> = {
  looking: 'Looking on this network',
  trying_known: 'Trying the address it was last seen at',
  trying_found: 'Found it on this network, connecting',
}

export function reachInfo(p: CorePeer): ReachInfo | undefined {
  const r = p.reach
  if (!r) return undefined
  return { doing: reachSteps[r.step], lastFailure: r.lastFailure ?? undefined, attempts: r.attempts }
}

function peerOf(p: CorePeer, me: CoreMe | undefined, now: number): Peer {
  const status = statusOf(p, now)
  return {
    ...device(p.id, p.name, p.os, p.kind),
    paired: p.paired,
    status,
    arriving: p.arriving,
    link: p.online && p.link ? p.link : undefined,
    reach: reachInfo(p),
    why: status === 'unreachable' ? (p.reach?.why ?? 'not_found') : undefined,
    here: status === 'unreachable' && p.reach?.why === 'offline' && me ? osNames[me.os].self : undefined,
    incoming: p.incoming,
    accepts: p.accepts ?? undefined,
    oneFolder: p.oneFolder || undefined,
    // Which computer needs the update: the core's answer (it compares the
    // app versions); else theirs newer than ours means this one
    outdated: p.incompatible ? (p.outdated ?? (p.incompatible > (me?.proto ?? 0) ? 'self' : 'peer')) : undefined,
    addr: p.addr ?? undefined,
    clip: p.clip ?? undefined,
    shelf: p.shelf ?? undefined,
    yours: p.yours ?? undefined,
  }
}

/** Paired first (connected first), then nearby; stable by name within each.
    One with a transfer under way counts as connected: when it drops out and
    is back, the tiles at the top don't trade places (Mission 11 §2.8). */
function order(busy: Set<DeviceId>) {
  const rank = (p: Peer) => (p.paired ? (p.status === 'connected' || busy.has(p.id) ? 0 : 1) : 2)
  return (a: Peer, b: Peer) => rank(a) - rank(b) || a.name.localeCompare(b.name)
}

/** The device single-device screens talk about */
export function focusOf(peers: Peer[], pairingPeer?: string): Peer | undefined {
  return (
    peers.find((p) => p.id === pairingPeer) ??
    (peers.filter((p) => p.paired).length === 1 ? peers.find((p) => p.paired) : undefined) ??
    peers.find((p) => p.paired && p.status === 'connected') ??
    peers.find((p) => p.paired) ??
    peers.find((p) => p.status === 'incompatible') ??
    peers.find((p) => p.status === 'revoked') ??
    peers[0]
  )
}

const pad = (n: number) => String(n).padStart(2, '0')
function clock(ms: number) {
  const d = new Date(ms)
  return `${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`
}

/** A run of identical lines in a row (same tag, words and tone), kept as
    one: Details shows "×12, last at 19:31" (Mission 04 §1.6) */
export interface LogRun {
  /** Its own number, for as long as it's there: the oldest go, and the others are still the same rows */
  n: number
  first: CoreLogLine
  latest: CoreLogLine
  count: number
}

const same = (a: CoreLogLine, b: CoreLogLine) => a.tag === b.tag && a.text === b.text && a.tone === b.tone

let made = 0
/** Adds a line: onto the last run when it's the same, else as a new run (the oldest go past `max`) */
export function appendLog(runs: LogRun[], line: CoreLogLine, max: number): LogRun[] {
  const last = runs.at(-1)
  if (last && same(last.first, line)) return [...runs.slice(0, -1), { ...last, latest: line, count: last.count + 1 }]
  return [...runs, { n: ++made, first: line, latest: line, count: 1 }].slice(-max)
}

export function toLogLines(runs: LogRun[]): LogLine[] {
  return runs.map((r) => ({
    id: r.n,
    time: clock(r.first.atMs),
    tag: r.first.tag,
    text: r.first.text,
    // The newest technical part (the size of the last copy, say)
    detail: r.latest.detail ?? undefined,
    tone: r.first.tone ?? undefined,
    count: r.count,
    last: r.count > 1 ? clock(r.latest.atMs).slice(0, 5) : undefined,
  }))
}

/**
 * @param now when this snapshot arrived (epoch ms), so the search clock stays stable between renders
 */
export function buildWorld(snap: CoreSnapshot | null, logs: LogRun[], ui: CoreUi, now: number): World {
  const me = snap?.me
  const busy = new Set((snap?.transfers ?? []).filter((t) => ACTIVE.includes(t.phase)).map((t) => t.peerId))
  const peers = (snap?.peers ?? []).map((p) => peerOf(p, me, now)).sort(order(busy))
  const pairing = snap?.pairing ?? null
  const paired = peers.filter((p) => p.paired)
  const saved = ui.target ?? me?.sendTo ?? []
  const target = saved.filter((id) => paired.some((p) => p.id === id))
  return {
    ready: !!snap,
    me: me ? device(me.id, me.name, me.os, me.kind) : placeholderMe,
    peers,
    target: target.length ? target : paired.map((p) => p.id),
    focus: focusOf(peers, pairing?.peerId),
    update: ui.update ? updateInfo(ui.update, me?.autoUpdate ?? true, me?.testBuilds ?? false) : undefined,
    clipboard: snap
      ? {
          sync: snap.me.clipboardSync,
          paused: snap.me.clipboardPaused ?? undefined,
          shortcut: ui.shortcut?.shortcut ?? snap.me.clipboardShortcut ?? '',
          defaultShortcut: ui.shortcut?.default ?? '',
          shortcutError: ui.shortcut?.error ?? undefined,
          items: snap.clips.map((c) => ({
            id: c.id,
            from: c.from,
            fromId: c.fromId ?? undefined,
            at: c.atMs,
            kind: c.kind,
            summary: c.summary,
            preview: c.preview,
            copyable: c.copyable,
            pasted: c.pasted,
            private: c.private ?? false,
            thumb: c.thumb ?? undefined,
            shelfId: c.shelf ?? undefined,
          })),
        }
      : undefined,
    shelf: (snap?.shelf ?? []).map((i) => ({
      id: i.id,
      name: i.name,
      preview: i.preview ?? undefined,
      private: i.private,
      from: i.fromId,
      fromName: i.fromName,
      mine: i.mine,
      at: i.atMs,
      stamp: i.stamp,
      kept: i.kept ?? false,
    })),
    // Not the ones taken off the home screen, and nothing older than the oldest row that was
    // showing when one was (no backfill)
    recent: (snap?.history ?? [])
      .filter((e) => e.atMs > (ui.recentAfter ?? 0) && !(ui.recentHidden ?? []).includes(e.id))
      .map(historyEntry),
    historyCount: snap?.historyCount ?? 0,
    history: ui.history,
    chooseAt: ui.chooseAt,
    revealed: ui.revealed,
    ownerSkipped: ui.ownerSkipped ?? [],
    previews: ui.previews ?? {},
    copied: ui.copied,
    next: (snap?.next ?? []).map((n) => ({
      id: n.id,
      peer: n.peerId,
      names: n.names,
      folders: n.folders,
      afterPaused: n.waitingForPaused,
    })),
    searchStartedAt: now - (snap?.searchMs ?? 0),
    panel: ui.panel,
    back: ui.back,
    asked: ui.asked,
    report: ui.report,
    helpTopic: ui.helpTopic,
    topicAt: ui.topicAt,
    pairing: pairing && {
      peer: pairing.peerId,
      peerAddr: pairing.peerAddr,
      mine: pairing.mine,
      step: pairing.step,
      code: pairing.code ? `${pairing.code.slice(0, 3)} ${pairing.code.slice(3)}` : '',
      triesLeft: pairing.triesLeft,
      failed: pairing.failed ?? undefined,
      expiresAt: now + (pairing.leftMs ?? 120_000),
    },
    settings: {
      deviceName: me?.name ?? '',
      shownAs: {
        form: me?.kind === 'laptop' || me?.kind === 'desktop' ? me.kind : undefined,
        choice: me?.kindChoice ?? 'auto',
        reason: me?.kindReason ?? 'guessed',
      },
      receiveDir: me?.receiveDir ?? '',
      skipJunk: me?.skipJunk ?? true,
      folderPerDevice: me?.folderPerDevice ?? false,
      receiveMode: me?.receiveMode ?? 'loose',
      receiveChosen: me?.receiveChosen ?? false,
      many: me?.many ?? 'folder',
      keepDates: me?.keepDates ?? false,
      bringForward: me?.bringForward ?? true,
      showPopups: me?.showPopups ?? true,
      sayNotShared: me?.sayNotShared ?? true,
      edgeLight: me?.edgeLight ?? true,
      receiveNote: me?.receiveNote ?? undefined,
      pairingLocked: me?.pairingLocked ?? false,
      pairingLockedBy: me?.pairingLockedBy ?? undefined,
      pairingLockedAt: me?.pairingLockedAtMs ? clock(me.pairingLockedAtMs).slice(0, 5) : undefined,
      appVersion: me?.appVersion ?? '',
      osVersion: me?.osVersion ?? '',
      openAtLogin: ui.openAtLogin,
      openAtLoginAvailable: ui.openAtLoginAvailable,
      addresses: me?.addresses ?? [],
    },
    doctor: snap?.doctor.length
      ? snap.doctor.map((c) => ({ id: c.id, status: c.status, title: c.title, fix: c.fix ?? undefined, action: c.action ?? undefined }))
      : genericDoctor,
    connect: ui.connect,
    fix: ui.fix,
    dragOver: ui.dragOver,
    queue: ui.queue,
    ignored: ui.ignored ?? [],
    mode: ui.dev.projectTab ? ui.mode : 'files',
    sessions: (snap?.transfers ?? []).map(sessionOf),
    notes: ui.notes,
    logs: toLogLines(logs),
    dev: ui.dev,
    appearance: snap?.me.appearance ?? 'system',
    // Older cores don't say: no welcome
    firstRun: ui.welcomeDone ? 'done' : (snap?.me.firstRun ?? 'done'),
  }
}

const phases: Record<CorePhase, Phase> = {
  preparing: 'offer',
  offered: 'offer',
  running: 'transfer',
  paused: 'paused',
  done: 'done',
  failed: 'failed',
  cancelled: 'failed',
  declined: 'declined',
  blocked: 'blocked',
}

const ACTIVE: CorePhase[] = ['preparing', 'offered', 'running', 'paused']

/** A transfer's items as the views render them, made once per list */
const itemLists = new WeakMap<CoreTransfer['items'], FileItem[]>()
function itemsOf(items: CoreTransfer['items']): FileItem[] {
  let list = itemLists.get(items)
  if (!list) {
    list = items.map((i) => ({ name: i.name, kind: i.folder ? 'folder' : 'file', bytes: i.bytes, count: i.folder ? i.files : undefined, off: i.off }))
    itemLists.set(items, list)
  }
  return list
}

/** …and what was added since, the same way */
const addedLists = new WeakMap<CoreAddedThing[], AddedThing[]>()
const NONE: AddedThing[] = []
function thingsOf(things?: CoreAddedThing[]): AddedThing[] {
  if (!things) return NONE
  let list = addedLists.get(things)
  if (!list) {
    list = things.map((t) => ({ id: t.id, name: t.name, kind: t.folder ? 'folder' : 'file', bytes: t.bytes, count: t.folder ? t.files : undefined, ends: t.ends }))
    addedLists.set(things, list)
  }
  return list
}

/** The core says every item again with each snapshot: a list that's still the
    same is the same list for the window too, however long it is */
export function keepItems(before: CoreSnapshot | null, now: CoreSnapshot): CoreSnapshot {
  if (!before) return now
  const same = (a: CoreTransfer['items'], b: CoreTransfer['items']) =>
    a.length === b.length && a.every((x, i) => x.name === b[i].name && x.bytes === b[i].bytes && x.files === b[i].files && x.folder === b[i].folder && !x.off === !b[i].off)
  const kept = (a?: CoreAddedThing[], b?: CoreAddedThing[]) => (a && b && same(a, b) && a.every((x, i) => x.id === b[i].id && x.ends === b[i].ends) ? a : b)
  return {
    ...now,
    transfers: now.transfers.map((t) => {
      const was = before.transfers.find((x) => x.id === t.id)
      if (!was) return t
      const added = t.added && was.added ? { ...t.added, things: kept(was.added.things, t.added.things), joined: kept(was.added.joined, t.added.joined) } : t.added
      return { ...t, items: same(was.items, t.items) ? was.items : t.items, ...(added && { added }) }
    }),
  }
}

/** What went before it in the same send counts with it: but somebody who's
    asked is asked about the new part only */
export const earlierOf = (t: CoreTransfer) => (t.phase === 'offered' && t.direction === 'in' && !t.accepting ? undefined : (t.earlier ?? undefined))

/** A core transfer in the shape the stage views render */
export function sessionOf(t: CoreTransfer): Session {
  const earlier = earlierOf(t)
  return {
    id: t.id,
    peer: t.peerId,
    direction: t.direction,
    payload: {
      items: itemsOf(t.items),
      totalBytes: t.totalBytes + (earlier?.bytes ?? 0),
      before: earlier && { items: earlier.items, bytes: earlier.bytes },
    },
    phase: t.accepting && t.phase === 'offered' ? 'transfer' : phases[t.phase],
    block: t.block === 'not_accepted' ? 'not-accepted' : undefined,
    autoAccepted: t.autoAccepted,
    shown: t.shown ?? undefined,
    unanswered: t.unanswered,
    oneFolder: t.oneFolder || undefined,
    trying: t.trying,
    added: t.added ? { items: t.added.items, asks: t.added.asks, things: thingsOf(t.added.things), joined: thingsOf(t.added.joined) } : undefined,
    takenOff: t.takenOff?.items,
    elapsed: t.elapsedMs === null ? undefined : t.elapsedMs / 1000,
    linkAtEnd: t.link ?? undefined,
    result: t.result
      ? {
          savedTo: t.result.savedTo ?? undefined,
          revealPath: t.result.reveal ?? undefined,
          cover: t.result.cover,
          firstPath: t.result.first ?? undefined,
          picture: t.result.picture ?? true,
          openPath: t.result.open ?? undefined,
          files: t.result.files,
          bytes: t.result.bytes + (earlier?.bytes ?? 0),
          renamed: t.result.renamed,
          skipped: t.result.skipped,
          longPaths: t.result.longPaths,
          keptBytes: t.result.keptBytes ?? 0,
          skippedItems: t.result.skippedItems ?? [],
          renamedItems: t.result.renamedItems ?? [],
          taken: t.result.taken,
          takenNames: t.result.takenNames,
          notes: t.result.notes,
        }
      : undefined,
    missed: t.missed ?? undefined,
    putAway: t.putAway ? { ...t.putAway, note: t.putAway.note ?? undefined, together: t.putAway.together ?? undefined } : undefined,
    failure: t.failure ?? undefined,
    asks: t.asks ?? undefined,
    cloud: t.cloud ?? undefined,
    fromCloud: t.fromCloud ?? undefined,
    waitingThere: (t.phase === 'paused' && t.shown === 'waiting') || undefined,
    cancelledBy: t.cancelledBy ?? undefined,
    percentKnown: t.percentKnown,
    cancelled: t.phase === 'cancelled',
    canSendAgain: t.canSendAgain,
    saveTo: t.saveTo ?? undefined,
  }
}

/** The shell's update state in the shape the window renders */
export function updateInfo(u: CoreUpdate, auto: boolean, testBuilds = false): UpdateInfo {
  return {
    state: u.state,
    current: u.current,
    version: u.version ?? undefined,
    notes: u.notes ?? undefined,
    percent: u.state === 'downloading' ? u.percent : undefined,
    peer: u.state === 'waiting' ? u.peer : undefined,
    message: u.state === 'failed' ? u.message : undefined,
    needs: u.state === 'needsNewer' ? u.needs : undefined,
    dismissed: u.dismissed,
    requested: u.requested,
    auto,
    testBuilds,
    checkedAt: u.checkedMs ?? undefined,
  }
}

/** A History entry as the window uses it */
export function historyEntry(e: CoreHistoryEntry): HistoryEntry {
  return {
    id: e.id,
    at: e.atMs,
    direction: e.direction,
    peer: e.peerId,
    peerName: e.peerName,
    items: e.items,
    files: e.files,
    missed: e.missed ?? 0,
    bytes: e.bytes,
    available: e.available,
    canSendAgain: e.canSendAgain,
    reveal: e.reveal ?? undefined,
  }
}
