import { listTitle, nearbyRows, sendListTitle, shownSessions, targets, viewFor } from '../engine/views'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { appendLog, buildWorld, defaultUi, focusOf, RECENT_AFTER_KEY, RECENT_HIDDEN_KEY, takeOffRecent, toLogLines } from './buildWorld'
import type { CoreHistoryEntry, CoreLogLine, CorePairing, CorePeer, CoreSnapshot, CoreTransfer } from './bridge'
import { deviceId, historyId, transferId } from '../engine/ids'
import type { DeviceId, HistoryId } from '../engine/ids'

const me = {
  id: deviceId('a'.repeat(32)),
  name: 'Studio Mac',
  os: 'macos' as const,
  port: 47920,
  proto: 3,
  receiveDir: '/Users/sam/Downloads/Ithmo',
  skipJunk: true,
  autoUpdate: true,
  testBuilds: false,
  clipboardSync: false,
  clipboardPaused: null as number | null,
  sendTo: [] as DeviceId[],
  clipboardShortcut: null,
  appearance: 'system' as const,
  folderPerDevice: false, receiveMode: 'loose' as const, keepDates: false, receiveNote: null,
  pairingLocked: false,
  appVersion: '0.4.0',
  osVersion: 'macOS 15.1',
  addresses: [{ label: 'Wi-Fi', address: '192.168.1.24' }],
}

function peer(over: Partial<CorePeer> = {}): CorePeer {
  return {
    id: deviceId('b'.repeat(32)),
    name: 'Desk PC',
    os: 'windows',
    paired: false,
    online: false,
    link: 'wifi',
    addr: '192.168.1.31:47920',
    via: 'mdns',
    incoming: 'ask',
    accepts: null,
    incompatible: null,
    revoked: false,
    disconnected: false,
    reach: null,
    clip: null,
    // One person's computers, as most of these tests assume (the owner's round)
    yours: true,
    ...over,
  }
}

const reach = (state: 'connecting' | 'unreachable') => ({
  state,
  sinceMs: 999_000,
  attempts: state === 'connecting' ? 1 : 6,
  lastFailure: state === 'connecting' ? null : 'No answer from 192.168.1.31',
  nextTryMs: null,
  step: 'trying_known' as const,
})

const snap = (peers: CorePeer[], searchMs = 0): CoreSnapshot => ({ me, peers, searchMs, pairing: null, transfers: [], doctor: [], clips: [], next: [], shelf: [], clipNotice: null, history: [], historyCount: 0 })
const world = (s: CoreSnapshot) => buildWorld(s, [], defaultUi(), 1_000_000)
const status = (s: CoreSnapshot) => world(s).focus?.status

describe('one device: the screens as before', () => {
  it('searches while nothing is known', () => {
    expect(viewFor(world(snap([])))).toBe('searching')
  })
  it('offers to pair with an unpaired device it found', () => {
    expect(viewFor(world(snap([peer()])))).toBe('nearby')
  })
  it('is idle with a connected paired device', () => {
    expect(viewFor(world(snap([peer({ paired: true, online: true })])))).toBe('idle')
  })
  it('is disconnected, not offline, once Disconnect was pressed', () => {
    expect(viewFor(world(snap([peer({ paired: true, disconnected: true })])))).toBe('disconnected')
  })
  it('says connecting, never "isn’t reachable", while the core is still connecting', () => {
    expect(status(snap([peer({ paired: true, reach: reach('connecting') })]))).toBe('connecting')
    // No reach state from the core (yet): still not a guess of "isn't reachable"
    expect(status(snap([peer({ paired: true })]))).toBe('connecting')
    expect(viewFor(world(snap([peer({ paired: true })])))).toBe('connecting')
  })
  // Mission 09 §4: asleep or off is the Send screen with "Waiting for your
  // computers" (it was its own "Not answering right now" screen)
  it('is asleep or off only once the core says the paired device isn’t reachable', () => {
    expect(status(snap([peer({ paired: true, reach: reach('unreachable') })]))).toBe('unreachable')
    expect(viewFor(world(snap([peer({ paired: true, reach: reach('unreachable') })])))).toBe('idle')
    expect(viewFor(world(snap([peer({ paired: true, reach: reach('connecting') })])))).toBe('connecting')
  })
  it('names the computer that needs the update when versions can’t talk', () => {
    const older = world(snap([peer({ incompatible: 1 })]))
    expect(viewFor(older)).toBe('incompatible')
    expect(older.focus?.outdated).toBe('peer')
    expect(world(snap([peer({ incompatible: 4 })])).focus?.outdated).toBe('self')
  })
  it('takes the core’s word for which side is behind (it compares the app versions)', () => {
    // A future version on the same protocol number that turns this one away
    expect(world(snap([peer({ incompatible: 1, outdated: 'self', theirApp: '0.7.0' })])).focus?.outdated).toBe('self')
    expect(world(snap([peer({ incompatible: 9, outdated: 'peer' })])).focus?.outdated).toBe('peer')
  })
  it('says when the other side removed this device', () => {
    const w = world(snap([peer({ revoked: true })]))
    expect(viewFor(w)).toBe('nearby')
    expect(w.focus?.status).toBe('revoked')
  })
})

describe('devices are keyed by id; this computer is one of them', () => {
  it('two Macs can both be there', () => {
    const w = world(snap([peer({ os: 'macos', name: 'Air', paired: true, online: true }), peer({ id: deviceId('c'.repeat(32)), os: 'macos', name: 'iMac', paired: true })]))
    expect(w.me.name).toBe('Studio Mac')
    expect(w.peers.map((p) => [p.name, p.short])).toEqual([
      ['Air', 'Mac'],
      ['iMac', 'Mac'],
    ])
  })
  it('lists paired first (connected first), then nearby', () => {
    const w = world(
      snap([
        peer({ id: deviceId('1'.repeat(32)), name: 'Stranger' }),
        peer({ id: deviceId('2'.repeat(32)), name: 'Zed', paired: true }),
        peer({ id: deviceId('3'.repeat(32)), name: 'Alpha', paired: true, online: true }),
      ]),
    )
    expect(w.peers.map((p) => p.name)).toEqual(['Alpha', 'Zed', 'Stranger'])
  })
  it('with several paired devices, the window is the drop zone with each device’s status', () => {
    const w = world(snap([peer({ paired: true, online: true }), peer({ id: deviceId('c'.repeat(32)), name: 'Laptop', paired: true, reach: reach('unreachable') })]))
    expect(viewFor(w)).toBe('idle')
    expect(w.peers.map((p) => p.status)).toEqual(['connected', 'unreachable'])
  })
  it('remembers where things go, and falls back to every paired device', () => {
    const two = [peer({ paired: true, online: true }), peer({ id: deviceId('c'.repeat(32)), name: 'Laptop', paired: true, online: true })]
    expect(world(snap(two)).target).toEqual(['b'.repeat(32), 'c'.repeat(32)])
    expect(world({ ...snap(two), me: { ...me, sendTo: [deviceId('c'.repeat(32))] } }).target).toEqual(['c'.repeat(32)])
    // A device that's gone from the list isn't a target any more
    expect(world({ ...snap(two), me: { ...me, sendTo: [deviceId('f'.repeat(32))] } }).target).toEqual(['b'.repeat(32), 'c'.repeat(32)])
  })
  it('focuses on the device being paired, else the only paired one', () => {
    const peers = world(snap([peer({ id: deviceId('1'.repeat(32)), name: 'Nearby' }), peer({ name: 'Mine', paired: true })])).peers
    expect(focusOf(peers)?.name).toBe('Mine')
    expect(focusOf(peers, '1'.repeat(32))?.name).toBe('Nearby')
  })
  it('turns core log lines into Details lines with local times', () => {
    const line: CoreLogLine = { atMs: Date.UTC(2026, 0, 1, 12, 0, 5), tag: 'found', text: 'Found Desk PC on this network', detail: null, tone: null }
    const w = buildWorld(snap([]), appendLog([], line, 300), defaultUi(), 0)
    expect(w.logs).toHaveLength(1)
    expect(w.logs[0].time).toMatch(/^\d\d:\d\d:\d\d$/)
  })
  it('dates the search start from the snapshot', () => {
    expect(world(snap([], 4_000)).searchStartedAt).toBe(996_000)
  })
})

describe('pairing by typed code', () => {
  const pairing: CorePairing = { peerId: deviceId('c'.repeat(32)), peerName: 'Other', peerAddr: '192.168.1.20', mine: false, step: 'code', code: '048213', triesLeft: 3, failed: null, leftMs: 100_000 }
  it('shows the device being paired, where it asks from, and the code in two groups', () => {
    const w = world({ ...snap([peer(), peer({ id: deviceId('c'.repeat(32)), name: 'Other' })]), pairing })
    expect(viewFor(w)).toBe('pairing')
    expect(w.focus?.name).toBe('Other')
    // Review 04 (privacy): when the code stops working, as a clock time to count down to
    expect(w.pairing).toEqual({ peer: 'c'.repeat(32), peerAddr: '192.168.1.20', mine: false, step: 'code', code: '048 213', triesLeft: 3, failed: undefined, expiresAt: 1_100_000 })
  })
  it('has no digits where the code is typed', () => {
    const w = world({ ...snap([peer()]), pairing: { ...pairing, peerId: deviceId('b'.repeat(32)), mine: true, code: null } })
    expect(w.pairing?.code).toBe('')
  })
  it('says when pairing is locked', () => {
    expect(world({ ...snap([]), me: { ...me, pairingLocked: true } }).settings.pairingLocked).toBe(true)
  })
})

const transfer = (over: Partial<CoreTransfer> = {}): CoreTransfer => ({
  shown: 'moving',
  pausedBy: null,
  percentKnown: true,
  id: transferId('00000000000000ff'),
  direction: 'out',
  peerId: deviceId('b'.repeat(32)),
  peerName: 'Desk PC',
  phase: 'running',
  block: null,
  items: [
    { name: 'Photos', folder: true, bytes: 900, files: 12 },
    { name: 'a.pdf', folder: false, bytes: 100, files: 1 },
  ],
  totalBytes: 1000,
  fileCount: 13,
  autoAccepted: false,
  bytes: 250,
  elapsedMs: null,
  link: 'wifi',
  stalled: false,
  result: null,
  failure: null,
  saveTo: null,
  pausedSinceMs: null,
  resuming: false,
  canSendAgain: false,
  ...over,
})

describe('transfers', () => {
  const online = [peer({ paired: true, online: true })]
  const w = (...ts: CoreTransfer[]) => world({ ...snap(online), transfers: ts })

  it('one transfer has its own screen; several are one row each', () => {
    expect(viewFor(w(transfer()))).toBe('session')
    expect(viewFor(w(transfer(), transfer({ id: transferId('00000000000000fe'), peerId: deviceId('c'.repeat(32)) })))).toBe('sessions')
  })
  // Review 04 (four computers, blocks use): more files while transfers run
  describe('sending more while transfers run', () => {
    const two = [peer({ paired: true, online: true }), peer({ id: deviceId('c'.repeat(32)), name: 'Laptop', paired: true, online: true })]
    const queued = { ...defaultUi(), queue: [{ path: '/u/plan.pdf', name: 'plan.pdf', kind: 'file' as const, bytes: 10 }] }
    const busy = (ui = queued, ...ts: CoreTransfer[]) => buildWorld({ ...snap(two), transfers: ts }, [], ui, 1_000_000)
    it('shows the send list instead of hiding it behind the transfers', () => {
      expect(viewFor(busy(queued, transfer()))).toBe('idle')
      expect(viewFor(busy(queued, transfer(), transfer({ id: transferId('00000000000000fe'), peerId: deviceId('c'.repeat(32)) })))).toBe('idle')
    })
    it('but an offer waiting for an answer comes first', () => {
      expect(viewFor(busy(queued, transfer({ direction: 'in', phase: 'offered' })))).toBe('session')
    })
    // Mission 05 §1.5: "Ready to send" only when something can send now
    it('never says Ready to send when every ticked computer is busy', () => {
      const one = (ui = queued, ...ts: CoreTransfer[]) => buildWorld({ ...snap([two[0]]), transfers: ts }, [], ui, 1_000_000)
      expect(sendListTitle(one(queued, transfer()))).toBe('Busy sending to Desk PC.')
      expect(sendListTitle(one(queued, transfer({ direction: 'in' })))).toBe('Busy receiving from Desk PC.')
      expect(sendListTitle(one(queued, transfer({ phase: 'paused' })))).toBe('Busy: a paused transfer with Desk PC.')
      expect(sendListTitle(one(queued))).toBe('Ready to send')
      // One free, one busy: it can send
      expect(sendListTitle(busy(queued, transfer()))).toBe('Ready to send')
    })
    it('a device busy with a transfer isn’t where the next files go', () => {
      const t = targets(busy(queued, transfer({ phase: 'paused' })))
      expect(t.to.map((p) => p.name)).toEqual(['Laptop'])
      expect(t.busy.map((p) => p.name)).toEqual(['Desk PC'])
      // Once it's done, it is again
      expect(targets(busy(queued, transfer({ phase: 'done' }))).to.map((p) => p.name)).toEqual(['Desk PC', 'Laptop'])
    })
  })
  // Review 04 (developer, four computers): the heading counts what's on
  // screen. Mission 08 §4.1: only what's under way is on screen while
  // anything is; several going one way read as one ("Sending to 2 computers").
  it('the list’s heading says what each transfer is doing', () => {
    const t = (over: Partial<CoreTransfer>, id: string) => transfer({ id: transferId(id), peerId: deviceId(id.repeat(2).padEnd(32, '0')), ...over })
    const list = (...ts: CoreTransfer[]) => listTitle(shownSessions(w(...ts)))
    expect(list(t({}, 'a1'), t({ direction: 'in' }, 'a2'), t({ phase: 'paused' }, 'a3'), t({ phase: 'done' }, 'a4'))).toBe('2 moving · 1 paused')
    expect(list(t({ direction: 'in', phase: 'offered' }, 'b1'), t({ direction: 'in', phase: 'offered' }, 'b2'))).toBe('2 waiting for you')
    expect(list(t({ phase: 'offered' }, 'c1'), t({ phase: 'failed' }, 'c2'))).toBe('1 waiting to be accepted')
    expect(list(t({}, 'd1'), t({}, 'd2'))).toBe('Sending to 2 computers')
    expect(list(t({ direction: 'in' }, 'e1'), t({ direction: 'in' }, 'e2'))).toBe('Receiving from 2 computers')
    // Nothing under way: what finished is what's left to see
    expect(list(t({ phase: 'done' }, 'f1'), t({ phase: 'failed' }, 'f2'))).toBe('1 done · 1 stopped')
  })
  it('only what’s moving: a finished transfer leaves the screen when another starts', () => {
    const t = (over: Partial<CoreTransfer>, id: string) => transfer({ id: transferId(id), peerId: deviceId(id.repeat(2).padEnd(32, '0')), ...over })
    const shown = shownSessions(w(t({ direction: 'in', phase: 'done' }, 'g1'), t({ direction: 'in' }, 'g2')))
    expect(shown.map((x) => x.id)).toEqual(['g2'])
  })
  it('a refused or declined transfer is only news to the sender', () => {
    expect(shownSessions(w(transfer({ direction: 'in', phase: 'declined' })))).toEqual([])
    expect(shownSessions(w(transfer({ phase: 'declined' })))).toHaveLength(1)
  })
  it('maps a transfer with its device, direction and items', () => {
    const s = w(transfer()).sessions[0]
    expect(s.peer).toBe('b'.repeat(32))
    expect(s.direction).toBe('out')
    expect(s.phase).toBe('transfer')
    expect(s.payload.items).toEqual([
      { name: 'Photos', kind: 'folder', bytes: 900, count: 12 },
      { name: 'a.pdf', kind: 'file', bytes: 100, count: undefined },
    ])
  })
  it('shows a cancelled send as stopped by this computer, ready to send again', () => {
    const s = w(transfer({ phase: 'cancelled', failure: 'You cancelled it.', canSendAgain: true })).sessions[0]
    expect(s.phase).toBe('failed')
    expect(s.cancelled).toBe(true)
    expect(s.canSendAgain).toBe(true)
    expect(w(transfer({ phase: 'failed' })).sessions[0].cancelled).toBe(false)
  })
  it('shows a paused transfer with what is kept', () => {
    const s = w(transfer({ phase: 'paused', bytes: 400, pausedSinceMs: 5, resuming: true })).sessions[0]
    expect(s.phase).toBe('paused')
    expect(s.pausedSince).toBe(5)
    expect(s.resuming).toBe(true)
    expect(s.startProgress).toBeCloseTo(0.4)
  })
  it('maps a refused send to the blocked state, and carries results and failures', () => {
    expect(w(transfer({ phase: 'blocked', block: 'not_accepted' })).sessions[0].block).toBe('not-accepted')
    const skippedItems = [{ path: 'Docs/link.txt', why: 'a link (shortcut): links aren’t sent' }]
    const renamedItems = [{ path: 'Docs/a:b.txt', why: 'saved as “a_b.txt”: ‘:’ isn’t allowed in Windows names' }]
    const result = { savedTo: '/d', reveal: '/d/Photos', files: 13, bytes: 1000, renamed: 1, skipped: 1, longPaths: 0, keptBytes: 400, skippedItems, renamedItems, notes: ['1 name changed'], firstArrival: false }
    const done = w(transfer({ phase: 'done', elapsedMs: 4000, result })).sessions[0]
    expect(done.elapsed).toBe(4)
    expect(done.result?.revealPath).toBe('/d/Photos')
    // Review 04: the done screen can name which items, and leaves kept bytes out of the speed
    expect(done.result?.skippedItems).toEqual(skippedItems)
    expect(done.result?.renamedItems).toEqual(renamedItems)
    expect(done.result?.keptBytes).toBe(400)
    expect(w(transfer({ phase: 'failed', failure: 'Lost the connection' })).sessions[0].failure).toBe('Lost the connection')
  })
  it('says the connection dropped out while nothing moves', () => {
    expect(w(transfer()).sessions[0].linkNote).toBeNull()
    expect(w(transfer({ stalled: true })).sessions[0].linkNote).toBe('stalled')
  })
})

describe('doctor', () => {
  it('falls back to general suggestions before the core has any', () => {
    expect(world(snap([])).doctor.length).toBeGreaterThan(0)
  })
})

describe('clipboard sync, per device', () => {
  const clip = (over: Partial<NonNullable<CorePeer['clip']>>) => ({ mine: false, ask: false, to: 'clipboard' as const, ...over })
  it('carries each device’s side and the pause', () => {
    const w = world({
      ...snap([peer({ paired: true, online: true, clip: clip({ mine: true }) })]),
      me: { ...me, clipboardSync: true, clipboardPaused: 0 },
    })
    expect(w.peers[0].clip).toEqual(clip({ mine: true }))
    expect(w.clipboard).toMatchObject({ sync: true, paused: 0 })
  })
})

describe('Details: a calm story (Mission 04 §1.6)', () => {
  const at = (h: number, m: number, s = 0) => new Date(2026, 10, 15, h, m, s).getTime()
  const sent = (ms: number, size: string): CoreLogLine => ({ atMs: ms, tag: 'clipboard', text: 'Clipboard sent to Desk PC', detail: `text, ${size}`, tone: null })
  const found: CoreLogLine = { atMs: at(19, 0), tag: 'found', text: 'Found Desk PC on this network', detail: '192.168.1.20:47920 via mDNS', tone: null }

  it('collapses identical lines in a row: ×12, last at 19:31', () => {
    let runs = appendLog([], found, 300)
    for (let i = 0; i < 12; i++) runs = appendLog(runs, sent(at(19, 20 + i), `${i + 1}.0 KB`), 300)
    const lines = toLogLines(runs)
    expect(lines).toHaveLength(2)
    expect(lines[1]).toMatchObject({ text: 'Clipboard sent to Desk PC', count: 12, time: '19:20:00', last: '19:31', detail: 'text, 12.0 KB' })
    expect(lines[0]).toMatchObject({ count: 1, last: undefined })
  })

  it('keeps a line that comes back after another one apart', () => {
    let runs = appendLog([], sent(at(19, 1), '1 KB'), 300)
    runs = appendLog(runs, found, 300)
    runs = appendLog(runs, sent(at(19, 2), '1 KB'), 300)
    expect(toLogLines(runs).map((l) => l.count)).toEqual([1, 1, 1])
  })

  it('a different tone is a different line', () => {
    const warn: CoreLogLine = { ...sent(at(19, 3), '1 KB'), tone: 'warn' }
    expect(toLogLines(appendLog(appendLog([], sent(at(19, 2), '1 KB'), 300), warn, 300))).toHaveLength(2)
  })

  it('repeats take one place, so a burst never pushes the story out', () => {
    let runs = appendLog([], found, 3)
    for (let i = 0; i < 500; i++) runs = appendLog(runs, sent(at(19, 5) + i, '1 KB'), 3)
    expect(toLogLines(runs).map((l) => l.text)).toEqual(['Found Desk PC on this network', 'Clipboard sent to Desk PC'])
    runs = appendLog(runs, { ...found, atMs: at(19, 9) }, 3)
    runs = appendLog(runs, sent(at(19, 10), '1 KB'), 3)
    expect(toLogLines(runs)).toHaveLength(3)
  })
})


describe('appearance (Mission 04 §1.7)', () => {
  it('is System until the core says otherwise, then what was chosen', () => {
    expect(buildWorld(null, [], defaultUi(), 0).appearance).toBe('system')
    expect(world(snap([])).appearance).toBe('system')
    expect(world({ ...snap([]), me: { ...me, appearance: 'dark' } }).appearance).toBe('dark')
  })
})

// Mission 05 §1.8: Sam's Air saw only the PC ("Den_PC" sorts first)
describe('the nearby list', () => {
  const three = [
    peer({ id: deviceId('a'.repeat(32)), name: 'Den_PC', paired: false, online: false }),
    peer({ id: deviceId('b'.repeat(32)), name: 'macbook one', os: 'macos', paired: false, online: false }),
    peer({ id: deviceId('c'.repeat(32)), name: 'Kitchen Mac mini', os: 'macos', paired: false, online: false }),
  ]
  it('lists every nearby computer when nothing is paired, and picks none', () => {
    const w = world(snap(three))
    expect(viewFor(w)).toBe('nearby')
    expect(nearbyRows(w).map((r) => r.peer.name).sort()).toEqual(['Den_PC', 'Kitchen Mac mini', 'macbook one'])
    expect(nearbyRows(w).every((r) => !r.paired)).toBe(true)
  })
  it('marks one that was just paired, so the next can follow', () => {
    const w = world(snap([{ ...three[0], paired: true, online: true }, three[1], three[2]]))
    const rows = nearbyRows(w)
    expect(rows.find((r) => r.peer.name === 'Den_PC')?.paired).toBe(true)
    expect(rows.filter((r) => !r.paired).length).toBe(2)
  })
})

// The owner's round: people pair other people's computers too
describe('your computer or someone else’s', () => {
  it('asks “Is this your computer?” for a paired one not answered yet', () => {
    const unanswered = snap([peer({ paired: true, online: true, yours: null })])
    expect(viewFor(world(unanswered))).toBe('owner')
    // Answered either way: the window as before
    expect(viewFor(world(snap([peer({ paired: true, online: true, yours: false })])))).toBe('idle')
  })

  it('asks again only next time Ithmo opens once it was left without an answer', () => {
    const unanswered = snap([peer({ paired: true, online: true, yours: null })])
    const skipped = buildWorld(unanswered, [], { ...defaultUi(), ownerSkipped: [deviceId('b'.repeat(32))] }, 1_000_000)
    expect(viewFor(skipped)).toBe('idle')
    // A fresh start (a new window state) asks again
    expect(viewFor(world(unanswered))).toBe('owner')
  })
})

describe('Send’s Recent', () => {
  const entry = (id: string, atMs: number): CoreHistoryEntry => ({
    id: historyId(id),
    atMs,
    direction: 'in',
    peerId: deviceId('b'.repeat(32)),
    peerName: 'Desk PC',
    items: [{ name: `${id}.pdf`, folder: false }],
    files: 1,
    bytes: 1000,
    available: true,
    canSendAgain: false,
    reveal: null,
  })
  const withHistory = (history: CoreHistoryEntry[]) => ({ ...snap([peer({ paired: true, online: true })]), history, historyCount: history.length })

  // What the home screen shows: the newest two of what's left (Idle's Recent slices 2)
  const shown = (ui: ReturnType<typeof defaultUi>, s: CoreSnapshot) => buildWorld(s, [], ui, 1_000_000).recent.slice(0, 2)
  const ids = (list: { id: HistoryId }[]) => list.map((e) => e.id)
  /** One ✕ press: the row's id, and the oldest row on screen when it was pressed */
  const takeOff = (ui: ReturnType<typeof defaultUi>, s: CoreSnapshot, id: string) => {
    const on = shown(ui, s)
    return { ...ui, ...takeOffRecent(ui, historyId(id), Math.min(...on.map((e) => e.at))) }
  }
  const three = () => withHistory([entry('new', 3000), entry('middle', 2000), entry('old', 1000)])
  afterEach(() => vi.unstubAllGlobals())

  it('takes off the one row and leaves the others (the owner: ✕ on one cleared them all)', () => {
    const s = three()
    expect(ids(shown(defaultUi(), s))).toEqual(['new', 'middle'])
    // the ✕ on the top row: the row beside it stays
    expect(ids(shown(takeOff(defaultUi(), s, 'new'), s))).toEqual(['middle'])
    // the ✕ on the second row: the top one stays
    expect(ids(shown(takeOff(defaultUi(), s, 'middle'), s))).toEqual(['new'])
  })

  it('never brings back an older one in place of one taken off', () => {
    const s = three()
    // "old" is the third delivery: it must not slide up into the place "new" left
    expect(ids(shown(takeOff(defaultUi(), s, 'new'), s))).not.toContain('old')
    expect(ids(shown(takeOff(defaultUi(), s, 'middle'), s))).not.toContain('old')
  })

  it('shows nothing, and so no section, once every row on screen is taken off', () => {
    const s = three()
    const one = takeOff(defaultUi(), s, 'new')
    const both = takeOff(one, s, 'middle')
    expect(shown(both, s)).toEqual([])
  })

  it('a delivery newer than the ones taken off shows above what stayed', () => {
    const s = three()
    const ui = takeOff(defaultUi(), s, 'new')
    const later = withHistory([entry('newest', 4000), entry('new', 3000), entry('middle', 2000), entry('old', 1000)])
    expect(ids(shown(ui, later))).toEqual(['newest', 'middle'])
  })

  it('takes off by id, so two deliveries logged in the same millisecond are separate rows', () => {
    const s = withHistory([entry('b', 2000), entry('a', 2000), entry('older', 1000)])
    expect(ids(shown(defaultUi(), s))).toEqual(['b', 'a'])
    expect(ids(shown(takeOff(defaultUi(), s, 'b'), s))).toEqual(['a'])
  })

  it('still honours a cutoff saved by an earlier version', () => {
    const s = three()
    const legacy = { ...defaultUi(), recentAfter: 2000 }
    expect(ids(shown(legacy, s))).toEqual(['new'])
  })

  it('keeps what was taken off across a restart (this window’s storage)', () => {
    const s = three()
    const store = new Map<string, string>()
    vi.stubGlobal('localStorage', { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => void store.set(k, v) })
    const ui = takeOff(defaultUi(), s, 'new')
    // what the provider saves when ✕ is pressed
    store.set(RECENT_AFTER_KEY, String(ui.recentAfter))
    store.set(RECENT_HIDDEN_KEY, JSON.stringify(ui.recentHidden))
    // Ithmo starts again: the window's state is rebuilt from storage alone
    expect(ids(shown(defaultUi(), s))).toEqual(['middle'])
  })

  it('starts with nothing taken off when storage is empty, refused or garbled', () => {
    const s = three()
    vi.stubGlobal('localStorage', { getItem: (k: string) => (k === RECENT_HIDDEN_KEY ? '{not json' : null), setItem: () => {} })
    expect(ids(shown(defaultUi(), s))).toEqual(['new', 'middle'])
    vi.stubGlobal('localStorage', { getItem: () => { throw new Error('refused') }, setItem: () => {} })
    expect(ids(shown(defaultUi(), s))).toEqual(['new', 'middle'])
  })

  it('remembers a bounded number of ids, the newest', () => {
    let ui = defaultUi()
    for (let i = 0; i < 300; i++) ui = { ...ui, ...takeOffRecent(ui, historyId(`id${i}`), 1000 + i) }
    expect(ui.recentHidden?.length).toBeLessThanOrEqual(200)
    expect(ui.recentHidden?.[(ui.recentHidden?.length ?? 1) - 1]).toBe('id299')
  })
})

// Mission 09 §2.3: laptop or desktop, as each computer says
describe('a computer’s kind', () => {
  it('is what the computer said, laptop or desktop', () => {
    const w = world(snap([peer({ kind: 'laptop' })]))
    expect(w.focus?.form).toBe('laptop')
    expect(world(snap([peer({ kind: 'desktop' })])).focus?.form).toBe('desktop')
  })
  it('is left out for an older version or a kind this one doesn’t show (the icon is guessed as before)', () => {
    expect(world(snap([peer({})])).focus?.form).toBeUndefined()
    expect(world(snap([peer({ kind: null })])).focus?.form).toBeUndefined()
    expect(world(snap([peer({ kind: 'phone' })])).focus?.form).toBeUndefined()
  })
  it('is this computer’s too, with how it was chosen', () => {
    const w = world({ ...snap([]), me: { ...me, kind: 'desktop', kindChoice: 'auto', kindReason: 'no_battery' } })
    expect(w.me.form).toBe('desktop')
    expect(w.settings.shownAs).toEqual({ form: 'desktop', choice: 'auto', reason: 'no_battery' })
  })
})

/* Mission 10 §1.3: one state per computer, and "Connecting…" only for a real
   attempt after a sighting, for a few seconds. Otherwise a computer nothing can
   find reads "Asleep or off", everywhere. (The core's grace period is 20 s: a
   computer quit from Task Manager read "Connecting…" for all of it while the
   others said "Asleep or off".) */
describe('"Connecting…" is for a real attempt, not for waiting', () => {
  const lostFor = (ms: number, step: 'looking' | 'trying_known' | 'trying_found', state: 'connecting' | 'unreachable' = 'connecting') => ({
    ...reach(state),
    sinceMs: 1_000_000 - ms,
    step,
  })
  const of = (r: ReturnType<typeof lostFor>) => status(snap([peer({ paired: true, reach: r })]))

  it('just lost: Connecting… for a few seconds, while the first attempts run', () => {
    expect(of(lostFor(1_000, 'trying_known'))).toBe('connecting')
    expect(of(lostFor(4_900, 'looking'))).toBe('connecting')
  })
  it('then Asleep or off, when nothing has found it', () => {
    expect(of(lostFor(5_100, 'trying_known'))).toBe('unreachable')
    expect(of(lostFor(12_000, 'looking'))).toBe('unreachable')
    expect(of(lostFor(19_000, 'trying_known'))).toBe('unreachable')
  })
  it('and Connecting… again while an attempt follows a sighting', () => {
    expect(of(lostFor(60_000, 'trying_found'))).toBe('connecting')
    expect(of(lostFor(60_000, 'trying_found', 'unreachable'))).toBe('connecting')
  })
  it('with no word from the core yet it stays Connecting…, as before', () => {
    expect(status(snap([peer({ paired: true })]))).toBe('connecting')
  })
})

