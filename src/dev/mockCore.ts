/* A fake Rust core for working on the real app's screens in a browser
   (`npm run dev`, then /?mock=<scenario>&os=mac|win[&devices=6]). Dev builds
   only. Speaks the same snapshot and commands as src-tauri/src/bridge.rs. */
import { mockIPC, mockWindows } from '@tauri-apps/api/mocks'
import { emit } from '@tauri-apps/api/event'
import type { CoreClip, CoreClipSent, CoreEta, CoreEvent, CoreHistoryEntry, CoreLogLine, CoreMany, CoreMessage, CorePairAction, CorePairing, CorePeer, CorePlace, CorePressed, CoreReach, CoreReceiveMode, CoreResult, CoreSnapshot, CoreTransfer, CoreUpdate, SettingsPatch } from '../core/bridge'
import { installMockHandle } from './mockHandle'
import { noteSamples } from './noteSamples'
import type { NoteSample } from './noteSamples'
import { scenarioList } from './scenarioList'
import type { Scenario } from './scenarioList'
import { clipId, deviceId, historyId, nextId, shelfId, transferId } from '../engine/ids'
import { plainLines } from '../engine/shelfNote'
import type { ShelfDraft, ShelfEdited, ShelfSeen } from '../engine/types'
import type { DeviceId } from '../engine/ids'

export { scenarioList as scenarios }

type Os = 'mac' | 'win'

/** The device every single-device scenario is about */
function mainPeer(over: Partial<CorePeer>, os: Os): CorePeer {
  const peerIsMac = os === 'win'
  return {
    id: deviceId('b'.repeat(32)),
    name: peerIsMac ? 'MacBook Pro' : 'Desk PC',
    os: peerIsMac ? 'macos' : 'windows',
    paired: false,
    online: false,
    link: 'wifi',
    addr: peerIsMac ? '192.168.1.24:47920' : '192.168.1.31:47920',
    via: 'mdns',
    // A pairing's defaults since Mission 08 §2.1: Ask every time, the Shelf shared
    incoming: 'ask',
    accepts: null,
    oneFolder: true,
    incompatible: null,
    revoked: false,
    disconnected: false,
    reach: null,
    clip: null,
    shelf: { mine: true, theirs: true, answered: true },
    // The owner's round: the demo's computers are the owner's own (`&yours=ask`
    // asks "Is this your computer?"; `&theirs=1` makes the last one someone else's)
    yours: true,
    ...over,
  }
}

const pairedClip = { mine: false, ask: false, to: 'clipboard' as const }

/** More paired devices for `&devices=N`: a household of computers.
    `&away=1`: all of them away (the owner's Send review, board 4) */
function extraPeers(n: number): CorePeer[] {
  const allAway = new URLSearchParams(window.location.search).get('away') === '1'
  const list: [string, CorePeer['os'], CorePeer['link'], boolean, boolean][] = [
    ['Studio iMac', 'macos', 'ethernet', true, false],
    ['MacBook Air', 'macos', 'wifi', true, false],
    ['Old Laptop', 'windows', null, false, true],
    ['Office PC', 'windows', 'ethernet', true, false],
    ['Kitchen Mac mini', 'macos', null, false, false],
  ]
  return list
    .slice(0, Math.max(0, n))
    .map(([name, os, link, online, unreachable]): (typeof list)[number] => (allAway ? [name, os, null, false, true] : [name, os, link, online, unreachable]))
    .map(([name, os, link, online, unreachable], i) => ({
    ...mainPeer({}, 'mac'),
    id: deviceId(`${i + 1}`.repeat(32).slice(0, 32)),
    name,
    os,
    link,
    online,
    paired: true,
    addr: `192.168.1.${40 + i}:47920`,
    reach: online
      ? null
      : unreachable
        ? { state: 'unreachable', why: whyAway(i + 1), sinceMs: Date.now() - 60_000, attempts: 30, lastFailure: `No answer from 192.168.1.${40 + i}`, nextTryMs: null, step: 'trying_known' }
        : { state: 'connecting', sinceMs: Date.now() - 3000, attempts: 3, lastFailure: null, nextTryMs: null, step: 'trying_found' },
    clip: pairedClip,
  }))
}

/** `&why=closed`, or one for each computer: `&why=asleep,not_found` (Mission 12 §12) */
function whyAway(i: number): CoreReach['why'] {
  const whys = (new URLSearchParams(window.location.search).get('why') ?? 'not_found').split(',') as NonNullable<CoreReach['why']>[]
  return whys[i % whys.length]
}

/** A drawn landscape for an image's preview, its colours by its name (the
    mock has no real photos) */
function mockPreview(name: string): string {
  const dusk = /dusk|sunset|harbour|2041/i.test(name)
  // IMG_2042 is a photo taken upright
  if (/2042/.test(name)) {
    const svg =
      `<svg xmlns='http://www.w3.org/2000/svg' width='120' height='160' viewBox='0 0 120 160'>` +
      `<defs><linearGradient id='s' x1='0' y1='0' x2='0' y2='1'><stop offset='0' stop-color='#9fd3ff'/><stop offset='1' stop-color='#e9f6ff'/></linearGradient></defs>` +
      `<rect width='120' height='160' fill='url(#s)'/><circle cx='80' cy='44' r='13' fill='#ffffff'/>` +
      `<path d='M0 112 Q30 84 60 104 T120 98 V160 H0Z' fill='#3f8a5a'/><path d='M0 128 Q40 114 80 128 T120 124 V160 H0Z' fill='#3f8a5a' opacity='0.7'/></svg>`
    return `data:image/svg+xml;utf8,${encodeURIComponent(svg)}`
  }
  const [top, bottom, sun, land] = dusk ? ['#ffb27a', '#7c6fd6', '#fff1c2', '#2e3a5c'] : ['#9fd3ff', '#e9f6ff', '#ffffff', '#3f8a5a']
  const svg =
    `<svg xmlns='http://www.w3.org/2000/svg' width='160' height='120' viewBox='0 0 160 120'>` +
    `<defs><linearGradient id='s' x1='0' y1='0' x2='0' y2='1'><stop offset='0' stop-color='${top}'/><stop offset='1' stop-color='${bottom}'/></linearGradient></defs>` +
    `<rect width='160' height='120' fill='url(#s)'/><circle cx='108' cy='46' r='15' fill='${sun}'/>` +
    `<path d='M0 88 Q40 58 80 82 T160 74 V120 H0Z' fill='${land}'/><path d='M0 100 Q50 84 100 100 T160 96 V120 H0Z' fill='${land}' opacity='0.7'/></svg>`
  return `data:image/svg+xml;utf8,${encodeURIComponent(svg)}`
}

/** A copied picture, 1280 × 853, drawn this wide */
const copiedPicture = (wide: number) =>
  mockThumbnail('dusk').replace(encodeURIComponent("width='256' height='192'"), encodeURIComponent(`width='${wide}' height='${Math.round((wide * 853) / 1280)}' preserveAspectRatio='xMidYMid slice'`))

function hashOf(text: string): number {
  let h = 2166136261
  for (let i = 0; i < text.length; i++) h = Math.imul(h ^ text.charCodeAt(i), 16777619)
  return h >>> 0
}

/** A thumbnail as the core makes them: a picture of at most 256 px on its long side, here a
    drawn landscape in a colour that depends on the name (portrait for IMG_2042, wide for the
    wallpaper), so a grid of them reads as a grid of different photos */
function mockThumbnail(name: string): string {
  const h = hashOf(name)
  // The two the boards use: a harbour at dusk, and the lilac one
  if (/dusk|harbour/i.test(name) || /2041/.test(name)) {
    const [top, bottom, land, sea] = /2041/.test(name) ? ['#a9b3f8', '#d7bff0', '#3b477f', '#222b57'] : ['#f6b48e', '#f4d2b8', '#2b3050', '#1b2033']
    const svg =
      `<svg xmlns='http://www.w3.org/2000/svg' width='256' height='192' viewBox='0 0 256 192'>` +
      `<defs><linearGradient id='s' x1='0' y1='0' x2='0' y2='1'><stop offset='0' stop-color='${top}'/><stop offset='1' stop-color='${bottom}'/></linearGradient></defs>` +
      `<rect width='256' height='192' fill='url(#s)'/><circle cx='168' cy='70' r='20' fill='#fdecc6'/>` +
      `<path d='M0 138 Q64 96 128 130 T256 118 V192 H0Z' fill='${land}'/><path d='M0 160 Q80 140 160 160 T256 154 V192 H0Z' fill='${sea}'/></svg>`
    return `data:image/svg+xml;utf8,${encodeURIComponent(svg)}`
  }
  const hue = h % 360
  const hue2 = (hue + 40 + ((h >> 8) % 60)) % 360
  const [w, ht] = /2042/.test(name) ? [144, 192] : /wallpaper/.test(name) ? [256, 144] : [256, 192]
  const sun = 20 + ((h >> 4) % 60)
  const svg =
    `<svg xmlns='http://www.w3.org/2000/svg' width='${w}' height='${ht}' viewBox='0 0 ${w} ${ht}'>` +
    `<defs><linearGradient id='s' x1='0' y1='0' x2='0' y2='1'><stop offset='0' stop-color='hsl(${hue} 85% 72%)'/><stop offset='1' stop-color='hsl(${hue2} 70% 80%)'/></linearGradient></defs>` +
    `<rect width='${w}' height='${ht}' fill='url(#s)'/><circle cx='${w * (sun / 100)}' cy='${ht * 0.36}' r='${ht * 0.1}' fill='#fff7d6'/>` +
    `<path d='M0 ${ht * 0.72} Q${w * 0.25} ${ht * 0.5} ${w * 0.5} ${ht * 0.68} T${w} ${ht * 0.62} V${ht} H0Z' fill='hsl(${hue2} 35% 26%)'/>` +
    `<path d='M0 ${ht * 0.84} Q${w * 0.3} ${ht * 0.74} ${w * 0.6} ${ht * 0.84} T${w} ${ht * 0.8} V${ht} H0Z' fill='hsl(${hue2} 40% 16%)'/></svg>`
  return `data:image/svg+xml;utf8,${encodeURIComponent(svg)}`
}

/** In the order they go: the smallest first (Mission 11 §3.4) */
const ITEMS = [
  { name: 'Résumé_ Q3_.pdf', folder: false, bytes: 2_400_000, files: 1 },
  { name: 'Floor plan.dwg', folder: false, bytes: 18_700_000, files: 1 },
  { name: 'Site photos', folder: true, bytes: 611_400_000, files: 212 },
]

/** `&items=1`: one film; `&items=427` (or any number): so many photos, 633 MB of them for 427,
    the smallest first. A photo's name can be there twice, as from two folders. */
function manyItems(n: number): CoreTransfer['items'] {
  if (n === 1) return [{ name: 'Holiday in the mountains.mov', folder: false, bytes: 3_200_000_000, files: 1 }]
  return Array.from({ length: n }, (_, i) => ({
    name: `IMG_${String(1400 + (i % 5 === 4 ? i - 1 : i)).padStart(4, '0')}.HEIC`,
    folder: false,
    bytes: Math.round(560_000 + 2_770_000 * (i / n) ** 2),
    files: 1,
  }))
}

/** What the page's address says about what's sent, if it says it */
function asked(): Pick<CoreTransfer, 'items' | 'totalBytes' | 'fileCount'> | undefined {
  const n = Number(new URLSearchParams(window.location.search).get('items') ?? 0)
  if (!(n > 0)) return undefined
  const items = manyItems(n)
  return { items, totalBytes: items.reduce((sum, i) => sum + i.bytes, 0), fileCount: n }
}

function baseTransfer(os: Os, over: Partial<CoreTransfer> = {}): CoreTransfer {
  return {
    id: transferId('0000000000a1b2c3'),
    direction: 'out',
    peerId: deviceId('b'.repeat(32)),
    peerName: os === 'win' ? 'MacBook Pro' : 'Desk PC',
    phase: 'running',
    block: null,
    items: ITEMS,
    totalBytes: 632_500_000,
    fileCount: 214,
    unanswered: false,
    autoAccepted: false,
    bytes: 0,
    elapsedMs: null,
    link: 'wifi',
    result: null,
    failure: null,
    saveTo: null,
    shown: 'moving',
    percentKnown: true,
    canSendAgain: false,
    ...over,
  }
}

/** What a file or folder of this name holds, for the mock */
function holds(name: string): CoreTransfer['items'][number] {
  const folder = !name.includes('.') && !/^(Makefile|LICENSE|README)$/.test(name)
  return folder ? { name, folder, bytes: 611_400_000, files: 212 } : { name, folder, bytes: name.endsWith('.pdf') ? 2_400_000 : 18_700_000, files: 1 }
}

/** "Desk PC and MacBook Air" (not engine/words: that loads platform.ts,
    which must only load once the mock has set up the Tauri globals) */
const names = (list: string[]) => (list.length > 1 ? `${list.slice(0, -1).join(', ')} and ${list.at(-1)}` : (list[0] ?? ''))

/** How long a pairing step lasts in the core */
const PAIR_TIMEOUT = 120_000

/** The file moving at `bytes`: the item there, or a photo inside a folder */
function fileAt(t: CoreTransfer, bytes: number): string {
  let start = 0
  for (const item of t.items) {
    if (bytes < start + item.bytes || item === t.items.at(-1)) {
      if (!item.folder) return item.name
      const each = item.bytes / Math.max(1, item.files)
      const n = Math.min(item.files - 1, Math.floor((bytes - start) / each))
      return `${item.name}/IMG_${String(400 + n).padStart(4, '0')}.HEIC`
    }
    start += item.bytes
  }
  return ''
}

/** `&got=`: what a finished transfer held (the owner's success screen):
    a landscape or portrait photo, a PDF with a long name, a Word file, a
    folder, or three files. The first item's path is where it is here. */
const GOT: Record<string, { items: CoreTransfer['items']; file: string }> = {
  photo: { items: [{ name: 'IMG_2041.jpg', folder: false, bytes: 3_400_000, files: 1 }], file: 'IMG_2041.jpg' },
  portrait: { items: [{ name: 'IMG_2042.HEIC', folder: false, bytes: 2_900_000, files: 1 }], file: 'IMG_2042.HEIC' },
  pdf: { items: [{ name: 'The_Big_Kitchen_Renovation_-_Final_Quote_2027.pdf', folder: false, bytes: 7_700_000, files: 1 }], file: 'The_Big_Kitchen_Renovation_-_Final_Quote_2027.pdf' },
  word: { items: [{ name: 'Proposal.docx', folder: false, bytes: 1_200_000, files: 1 }], file: 'Proposal.docx' },
  folder: { items: [{ name: 'Site photos', folder: true, bytes: 611_400_000, files: 212 }], file: 'Site photos' },
  three: {
    items: [
      { name: 'Floor plan.dwg', folder: false, bytes: 18_700_000, files: 1 },
      { name: 'Budget 2027.xlsx', folder: false, bytes: 420_000, files: 1 },
      { name: 'Notes.txt', folder: false, bytes: 4_000, files: 1 },
    ],
    file: 'Floor plan.dwg',
  },
}

/** A finished transfer as `&got=` says, if it says */
function gotWhat(t: CoreTransfer, os: Os): CoreTransfer {
  const got = GOT[new URLSearchParams(window.location.search).get('got') ?? '']
  if (!got || !t.result) return t
  const dir = t.direction === 'in' ? (os === 'mac' ? '/Users/sam/Downloads/' : 'C:\\Users\\Sam\\Downloads\\') : os === 'mac' ? '/Users/sam/Pictures/' : 'C:\\Users\\Sam\\Pictures\\'
  const totalBytes = got.items.reduce((n, i) => n + i.bytes, 0)
  return {
    ...t,
    items: got.items,
    totalBytes,
    bytes: totalBytes,
    fileCount: got.items.reduce((n, i) => n + i.files, 0),
    result: { ...t.result, reveal: dir + got.file, first: dir + got.file, open: t.direction === 'in' && !got.items[0].folder && got.items.length === 1 ? dir + got.file : null, skipped: 0, skippedItems: [], renamed: 0, renamedItems: [], notes: [] },
  }
}

/** `&taken=1`, `&taken=3`, `&taken=60`: so many of its names were taken there */
/** `&tiny=1`: the first one is a picture of a few pixels, and so are the others: the drawing stays */
const tiny = (t: CoreTransfer): CoreTransfer => (t.result && new URLSearchParams(window.location.search).has('tiny') ? { ...t, result: { ...t.result, picture: false } } : t)

function someTaken(t: CoreTransfer): CoreTransfer {
  const n = Number(new URLSearchParams(window.location.search).get('taken') ?? 0)
  if (!n || !t.result || t.direction !== 'in') return t
  const numbered = (name: string) => (name.includes('.') ? name.replace(/(\.[^.]*)$/, ' (2)$1') : `${name} (2)`)
  const more = Array.from({ length: Math.min(n, 50) }, (_, i) => `IMG_${2042 + i}.jpg`) // (the core names fifty)
  const all = [...new Set([...t.items.map((i) => i.name), 'Floor plan.dwg', 'IMG_2041.jpg', 'Notes.txt', ...more])].slice(0, 50)
  return { ...t, result: { ...t.result, taken: n, takenNames: all.slice(0, n).map((name) => ({ name, savedAs: numbered(name) })) } }
}

/** The receive folder: Downloads, or one of the person's own (`&dir=From the PC`) */
/** Another folder was chosen since (`portal_receive_into`) */
let chosen: string | null = null
function receivesIn(os: Os): string {
  if (chosen) return chosen
  const own = new URLSearchParams(window.location.search).get('dir')
  const [home, sep] = os === 'mac' ? ['/Users/sam', '/'] : ['C:\\Users\\Sam', '\\']
  return own ? [home, 'Desktop', own].join(sep) : [home, 'Downloads'].join(sep)
}
/** What's added to a send in `added` */
const MORE = [
  { name: 'Budget 2027.xlsx', folder: false, bytes: 8_000_000, files: 1 },
  { name: 'Harbour at dusk.jpg', folder: false, bytes: 60_000_000, files: 1 },
  { name: 'More site photos', folder: true, bytes: 500_000_000, files: 212 },
]
const lastPart = (path: string) => path.split(/[\\/]/).at(-1)!

/** What Settings says of many at once when that's where they're put */
const everyTime = (p: CorePlace): CoreMany => (p === 'together' ? 'folder' : 'loose')

/** Where a delivery goes with each of the pictures on Received, as the core has it */
function putWhere(place: CorePlace, os: Os, from: string): { dir: string; base: string } {
  const sep = os === 'mac' ? '/' : '\\'
  const base = receivesIn(os)
  const own = { loose: '', together: `From ${from}, 22 Dec`, app_folder: 'Ithmo', numbered: `Ithmo 001 – from ${from}` }[place]
  return { base, dir: own ? base + sep + own : base }
}

/** With the first delivery ever, more than fifty at once: where they are is said in a line of its own */
const soMany = (t: CoreTransfer) => typeof t.putAway?.together === 'boolean'

/** It's there: everything that says where it is follows */
function putThere(t: CoreTransfer, place: CorePlace, os: Os, note?: string): CoreTransfer {
  if (!t.putAway || !t.result) return t
  const { dir } = putWhere(place, os, t.peerName)
  const at = dir + (os === 'mac' ? '/' : '\\') + t.items[0].name
  return {
    ...t,
    // (so many at once, with the first question: that has an answer of its own)
    putAway: { ...t.putAway, chosen: soMany(t) ? t.putAway.chosen : place, moving: false, note },
    result: { ...t.result, savedTo: dir, reveal: place === 'together' ? dir : at, first: at, open: t.result.open ? at : null },
  }
}

/** Received with a question: 427 files at once, or the first delivery ever (`&items=427`: and that's so many) */
function asksWhere(t: CoreTransfer, many: boolean, os: Os): CoreTransfer {
  const p = new URLSearchParams(window.location.search)
  const both = !many && p.has('items')
  const items = many || both ? manyItems(Number(p.get('items') ?? 427)) : GOT[p.get('got') ?? 'word']?.items ?? ITEMS
  const totalBytes = items.reduce((n, i) => n + i.bytes, 0)
  const asked: CoreTransfer = {
    ...t,
    items,
    totalBytes,
    bytes: totalBytes,
    fileCount: items.reduce((n, i) => n + i.files, 0),
    // (many are together already: the setting's default, Mission 12 §15)
    putAway: { many, chosen: 'loose', answered: false, ticked: false, folder: `From ${t.peerName}, 22 Dec`, loose: lastPart(receivesIn(os)), moving: false, together: both ? p.get('put') !== 'loose' : undefined },
    result: t.result && { ...t.result, open: items.length > 1 || items[0].folder ? null : 'one file', renamed: 0, renamedItems: [], skipped: 0, skippedItems: [], notes: [] },
  }
  return putThere(asked, (p.get('put') ?? (many || both ? 'together' : 'loose')) as CorePlace, os, p.has('stayed') ? (many ? '2 files stayed in Downloads.' : 'It couldn’t be moved. It’s where it was.') : undefined)
}

function transfersFor(s: Scenario, os: Os): CoreTransfer[] {
  const called = new URLSearchParams(window.location.search).get('peer')
  return transfersForScenario(s, os)
    .map((t, i) => (called && !i ? { ...t, peerName: called } : t))
    .map((t) => (t.phase === 'done' && !t.putAway ? gotWhat(t, os) : t))
    .map((t, i) => (i === 0 && !t.putAway ? asAsked(t) : t))
    .map((t) => (t.phase === 'done' ? tiny(someTaken(t)) : t))
}

/** `&items=` and `&done=`: the first transfer holds that, and is so far (in %) */
function asAsked(t: CoreTransfer): CoreTransfer {
  const what = asked()
  const done = new URLSearchParams(window.location.search).get('done')
  const own = what?.totalBytes ?? t.totalBytes - (t.added?.bytes ?? 0)
  const share = done !== null ? Number(done) / 100 : t.bytes / (t.totalBytes - (t.added?.bytes ?? 0))
  const oneFolder = t.direction === 'in' && (what?.items ?? t.items).length > 50
  return { ...t, ...what, oneFolder, totalBytes: own + (t.added?.bytes ?? 0), bytes: Math.round(share * own) }
}

/** Not all of it went, or none (Mission 12 §37), in the core's words for each side */
function partOf(base: CoreTransfer, s: Scenario, os: Os, done: CoreResult): CoreTransfer {
  const out = s === 'done-part' || s === 'nothing-sent'
  const none = s === 'nothing-sent' || s === 'nothing-arrived'
  const files = Number(new URLSearchParams(window.location.search).get('missed') ?? (none ? 1 : 2))
  const on = out ? '' : ` on ${base.peerName}`
  const me = os === 'mac' ? 'this Mac' : 'this PC'
  const why = none ? (os === 'mac' && out ? `iCloud didn’t answer. Is ${me} online?` : `OneDrive isn’t running on ${out ? me : base.peerName}.`) : `iCloud didn’t answer${out ? `. Is ${me} online?` : `${on}.`}`
  const names = none ? ['House plan.pdf'] : ['IMG_2042 the whole family by the lake at sunset.heic', 'Floor plan.dwg']
  const named = (i: number) => names[i] ?? `IMG_${2050 + i}.heic`
  const items = Array.from({ length: Math.min(files, 50) }, (_, i) => ({ path: none ? named(i) : `Client photos/${named(i)}`, why: i === 1 ? `Another app has it open${on}.` : why }))
  const total = none ? files : Math.max(27, files + 5)
  const missed = { files, of: total, items }
  const sent = { ...base, direction: out ? ('out' as const) : ('in' as const), bytes: base.totalBytes, elapsedMs: 7_400, missed }
  if (none) {
    const help = !out ? '' : os === 'mac' ? ' Try again in a moment.' : ' Open it, then try again.'
    const failure = files > 1 ? `None of the ${files} files could be read${on}.` : why + help
    return { ...sent, items: items.map((i) => ({ name: i.path, folder: false, bytes: 1_100_000, files: 1 })), totalBytes: files * 1_100_000, fileCount: files, phase: 'failed', failure, canSendAgain: out }
  }
  const items2 = [{ name: 'Client photos', folder: true, bytes: 58_800_000, files: total }]
  const result = { ...done, files: total - files, bytes: 54_400_000, skipped: 0, skippedItems: [], renamed: 0, renamedItems: [], notes: [] }
  return { ...sent, items: items2, totalBytes: 58_800_000, fileCount: total, phase: 'done', result }
}

function transfersForScenario(s: Scenario, os: Os): CoreTransfer[] {
  const peerName = os === 'win' ? 'MacBook Pro' : 'Desk PC'
  const base = baseTransfer(os)
  // Names change only for a Windows receiver (macOS takes what Windows allows)
  const renamedItems = [{ path: 'Résumé: Q3?.pdf', why: 'saved as “Résumé_ Q3_.pdf”: ‘:’ and ‘?’ aren’t allowed in Windows names' }]
  const skippedItems = [
    // System files are left out silently (decision 435); these two are said
    { path: 'Site photos/latest.jpg', why: 'a link to something outside what was sent' },
    { path: 'Site photos/raw/the best ones', why: 'a link (shortcut): links aren’t sent' },
  ]
  const doneResult = {
    savedTo: os === 'mac' ? '/Users/sam/Downloads' : 'C:\\Users\\Sam\\Downloads',
    reveal: os === 'mac' ? '/Users/sam/Downloads/Site photos' : 'C:\\Users\\Sam\\Downloads\\Site photos',
    first: null,
    files: 214,
    bytes: 632_500_000,
    renamed: os === 'win' ? 1 : 0,
    skipped: 2,
    longPaths: 0,
    keptBytes: 0,
    skippedItems,
    renamedItems: os === 'win' ? renamedItems : [],
    notes: [
      ...(os === 'win' ? ['1 name changed so it works on Windows.'] : []),
      `2 items left out on ${peerName}: 2 links.`,
    ],
    taken: 0,
    takenNames: [],
  }
  const me = os === 'mac' ? 'this Mac' : 'this PC'
  const moving = { ...base, bytes: 280_000_000 }
  /** Its connection is gone, or somebody paused it */
  const held = { ...moving, phase: 'paused' as const }
  const p = new URLSearchParams(window.location.search)
  /** …and one whose files come from the cloud first */
  const photos = { ...base, items: [{ name: 'Client photos', folder: true, bytes: 58_800_000, files: 27 }], totalBytes: 58_800_000, fileCount: 27 }
  const fromCloud = { place: os === 'mac' ? ('icloud' as const) : ('one_drive' as const), files: 3, of: 27, bytes: 6_500_000, total: 58_800_000, added: false, over: false, slow: p.has('slow'), rest: 3 }
  // (`&added=5000`: so many small ones; `&joined=1`: the first is on its way; `&took=1`: the person there took one off)
  const many = Number(p.get('added') ?? 0)
  const each = many ? manyItems(many) : MORE
  const things = each.map((i, n) => ({ ...i, id: n + 1 }))
  const moreBytes = each.reduce((n, i) => n + i.bytes, 0)
  const takenOff = p.get('took') ? { items: Number(p.get('took')) } : null
  const added = (asks: boolean): CoreTransfer => {
    if (p.has('joined')) {
      const joined = things.map((t, n) => ({ ...t, ends: base.totalBytes + each.slice(0, n + 1).reduce((sum, i) => sum + i.bytes, 0) }))
      return { ...moving, items: [...base.items, ...each], totalBytes: base.totalBytes + moreBytes, bytes: base.totalBytes + Math.round(moreBytes / 3), added: { items: 0, files: 0, bytes: 0, asks, things: [], joined }, takenOff }
    }
    return { ...moving, totalBytes: base.totalBytes + moreBytes, added: { items: things.length, files: each.reduce((n, i) => n + i.files, 0), bytes: moreBytes, asks, things, joined: [] }, takenOff }
  }
  switch (s) {
    case 'offer-in':
    case 'instant':
      return [{ ...base, direction: 'in', phase: 'offered' }]
    case 'offering':
      return [{ ...base, phase: 'offered' }]
    case 'offer-out':
      return [{ ...base, phase: 'offered', unanswered: true }]
    case 'sending':
      return [moving]
    case 'receiving':
    case 'next':
      return [{ ...moving, direction: 'in' }]
    case 'added':
    case 'added-asks':
      return [added(s === 'added-asks')]
    case 'added-in':
      return [{ ...added(false), direction: 'in' }]
    case 'finishing':
      return [{ ...base, bytes: base.totalBytes }]
    // Mission 11 §2.8. A link that has only gone quiet is still there; one that's closed is held
    case 'waiting':
      return [{ ...moving, shown: 'waiting' }]
    case 'from-cloud':
      return [{ ...photos, fromCloud }]
    case 'from-cloud-in':
      return [{ ...photos, direction: 'in', fromCloud }]
    case 'cloud-asks': {
      const files = Number(new URLSearchParams(window.location.search).get('missed') ?? 1)
      const why = os === 'mac' ? 'iCloud didn’t answer. Is this Mac online?' : 'OneDrive isn’t running on this PC.'
      const items = Array.from({ length: Math.min(files, 50) }, (_, i) => ({ path: `Client photos/IMG_${2042 + i}${i === 1 ? ' the whole family by the lake at sunset' : ''}.heic`, why: i === 2 ? 'There’s no room for it on this Mac.' : why }))
      return [{ ...photos, phase: 'paused', shown: 'asks', asks: { why: 'cloud', place: fromCloud.place, files, rest: 27 - Math.min(files, 26), items } }]
    }
    case 'back-in-cloud':
      return [{ ...moving, shown: 'waiting', cloud: 'IMG_2042 the whole family by the lake at sunset.heic' }]
    case 'reconnecting':
      return [{ ...held, shown: 'reconnecting' }]
    case 'reconnecting-in':
      return [{ ...held, direction: 'in', shown: 'reconnecting' }]
    case 'looking':
      return [{ ...held, shown: 'looking' }]
    case 'asleep':
    case 'closed':
      return [{ ...held, shown: s }]
    case 'other-network':
      return [{ ...held, shown: 'other_network' }]
    case 'no-network':
      return [{ ...held, shown: 'offline' }]
    // Mission 11 §2.7: it can't go on by itself, and asks
    case 'asks-gone':
      return [{ ...held, shown: 'asks', asks: { why: 'gone', name: 'Holiday in the mountains.mov', more: 0 } }]
    case 'asks-changed':
      return [{ ...held, shown: 'asks', asks: { why: 'changed', name: 'Holiday in the mountains.mov' } }]
    case 'asks-twice':
      return [{ ...held, shown: 'asks', asks: { why: 'twice' } }]
    case 'asks-twice-in':
      return [{ ...held, direction: 'in', shown: 'asks', asks: { why: 'twice' } }]
    case 'asks-away':
      return [{ ...held, direction: 'in', shown: 'asks', asks: { why: 'away', name: 'Photos and films 2026' } }]
    // …and the other computer waits for it
    case 'waiting-there':
      return [{ ...held, direction: 'in', shown: 'waiting' }]
    // Mission 07 §4.4.1: Pause pressed here, or on the other computer
    case 'paused-here':
      return [{ ...held, shown: 'paused_here' }]
    case 'paused-there':
      return [{ ...held, direction: 'in', shown: 'paused_there' }]
    // Mission 08 §2.2: both pressed Pause; each lifts only their own
    case 'paused-both':
      return [{ ...held, shown: 'paused_both' }]
    case 'done-in':
      return [{ ...base, direction: 'in', phase: 'done', bytes: base.totalBytes, elapsedMs: 7_400, result: doneResult }]
    case 'done-many':
    case 'done-first':
      if (new URLSearchParams(window.location.search).has('missed')) return [asksWhere(partOf(base, 'done-part-in', os, doneResult), s === 'done-many', os)]
      return [asksWhere({ ...base, direction: 'in', phase: 'done', elapsedMs: 7_400, result: doneResult }, s === 'done-many', os)]
    case 'done-out':
      return [
        {
          ...base,
          phase: 'done',
          bytes: base.totalBytes,
          elapsedMs: 7_400,
          result: {
            ...doneResult,
            savedTo: os === 'mac' ? 'C:\\Users\\Sam\\Downloads' : '/Users/sam/Downloads',
            reveal: null,
            first: null,
            keptBytes: 280_000_000,
            renamed: os === 'mac' ? 1 : 0,
            renamedItems: os === 'mac' ? renamedItems : [],
            notes: [
              `Continued after the connection dropped: the 280 MB already on ${peerName} wasn’t sent again.`,
              ...(os === 'mac' ? ['1 name changed so it works on Windows.'] : []),
              '2 items left out: 2 links.',
            ],
          },
        },
      ]
    case 'done-part':
    case 'done-part-in':
    case 'nothing-sent':
    case 'nothing-arrived':
      return [partOf(base, s, os, doneResult)]
    case 'failed':
      return [
        {
          ...base,
          phase: 'failed',
          bytes: 120_000_000,
          canSendAgain: true,
          failure: `${peerName} ran out of space. Your files are still on ${me}; nothing was saved on ${peerName}.`,
        },
      ]
    case 'cancelled':
      return [{ ...base, phase: 'cancelled', bytes: 280_000_000, canSendAgain: true, failure: `You cancelled it. Your files are still on ${me}; nothing was saved on ${peerName}.` }]
    case 'cancelled-in':
      return [{ ...base, direction: 'in', phase: 'cancelled', bytes: 280_000_000, failure: `You cancelled it. What had arrived was removed. The files are still on ${peerName}.` }]
    // Mission 08 §2.3: cancelled on the other computer, said at once
    case 'cancelled-there':
      return [{ ...base, direction: 'in', phase: 'cancelled', bytes: 280_000_000, cancelledBy: peerName, failure: `Cancelled by ${peerName}. Nothing was saved.` }]
    case 'blocked-peer':
      return [{ ...base, phase: 'blocked', block: 'not_accepted' }]
    case 'declined':
      return [{ ...base, phase: 'declined' }]
    // Several devices: side by side, one each
    case 'many-sending':
      return [
        { ...base, bytes: 280_000_000 },
        { ...base, id: transferId('0000000000a1b2c4'), peerId: deviceId('1'.repeat(32)), peerName: 'Studio iMac', bytes: 420_000_000, link: 'ethernet' },
      ]
    case 'many-mixed':
      return [
        { ...base, bytes: 280_000_000 },
        {
          ...base,
          id: transferId('0000000000a1b2c5'),
          direction: 'in',
          peerId: deviceId('2'.repeat(32)),
          peerName: 'MacBook Air',
          items: [{ name: 'Holiday video.mov', folder: false, bytes: 4_200_000_000, files: 1 }],
          totalBytes: 4_200_000_000,
          fileCount: 1,
          bytes: 1_300_000_000,
        },
        // (as in ref 03: paused by the person here)
        { ...base, id: transferId('0000000000a1b2c6'), peerId: deviceId('3'.repeat(32)), peerName: 'Old Laptop', phase: 'paused', bytes: 120_000_000, shown: 'paused_here' },
        {
          ...base,
          id: transferId('0000000000a1b2c7'),
          peerId: deviceId('4'.repeat(32)),
          peerName: 'Office PC',
          phase: 'done',
          bytes: base.totalBytes,
          elapsedMs: 9_100,
          result: { ...doneResult, savedTo: 'C:\\Users\\Sam\\Downloads', reveal: null, first: null, notes: [] },
        },
      ]
    case 'many-offers':
      return [
        { ...base, direction: 'in', phase: 'offered' },
        { ...base, id: transferId('0000000000a1b2c8'), direction: 'in', phase: 'offered', peerId: deviceId('2'.repeat(32)), peerName: 'MacBook Air', items: [ITEMS[1]], totalBytes: ITEMS[1].bytes, fileCount: 1 },
      ]
    default:
      return []
  }
}

/** What the real core writes to Details for each transfer state */
function transferLogs(s: Scenario, os: Os): CoreLogLine[] {
  const peerName = os === 'win' ? 'MacBook Pro' : 'Desk PC'
  const at = (ago: number) => Date.now() - ago
  const line = (ago: number, tag: string, text: string, detail: string | null = null, tone: CoreLogLine['tone'] = null): CoreLogLine => ({
    atMs: at(ago),
    tag,
    text,
    detail,
    tone,
  })
  const out = !['receiving', 'next', 'offer-in', 'instant', 'reconnecting-in', 'asks-twice-in', 'asks-away', 'waiting-there', 'done-in', 'cancelled-in'].includes(s)
  const offer = out ? line(9000, 'offer', `Offered 3 items to ${peerName}`, '632.5 MB') : line(9000, 'offer', `${peerName} offers 3 items`, '632.5 MB')
  const accepted = out ? line(8000, 'accept', `${peerName} accepted; sending`, '1 MiB chunks') : line(8000, 'accept', 'Accepted here')
  const pause = line(6000, 'pause', `Lost the connection to ${peerName} at 44 %; it continues when ${peerName} is back`, '280 MB of 632.5 MB', 'warn')
  switch (s) {
    case 'sending':
    case 'receiving':
    case 'next':
    case 'many-sending':
    case 'waiting':
    case 'from-cloud':
    case 'from-cloud-in':
    case 'cloud-asks':
    case 'back-in-cloud':
    case 'finishing':
      return [offer, accepted]
    case 'added':
    case 'added-asks':
      return [offer, accepted, line(3000, 'next', `Added to what goes to ${peerName}`)]
    case 'reconnecting':
    case 'reconnecting-in':
    case 'looking':
    case 'asleep':
    case 'closed':
    case 'other-network':
    case 'no-network':
      return [offer, accepted, pause]
    case 'many-mixed':
      return [
        offer,
        accepted,
        line(7000, 'offer', 'MacBook Air offers Holiday video.mov', '4.2 GB'),
        line(6900, 'accept', 'Accepted here'),
        line(6000, 'pause', 'Lost the connection to Old Laptop at 18 %; it continues when Old Laptop is back', '120 MB of 632.5 MB', 'warn'),
        line(3000, 'sent', 'Sent 214 files (632.5 MB) to Office PC', 'in 9.1 s, 70 MB/s'),
      ]
    case 'done-in':
      return [
        offer,
        accepted,
        ...(os === 'win' ? [line(1500, 'rename', 'Renamed Résumé: Q3?.pdf to Résumé_ Q3_.pdf', '‘:’ and ‘?’ aren’t allowed in Windows names')] : []),
        line(1400, 'skip', `${peerName} left out Site photos/latest.jpg`, 'link (shortcut), skipped', 'dim'),
        line(1300, 'skip', `Couldn’t read Site photos/raw/DSC_0412.NEF`, 'left out', 'dim'),
        line(1000, 'verify', 'Every file checked ✓', 'BLAKE3, 214 files'),
        line(900, 'saved', 'Saved 3 items in Downloads', `632.5 MB, ${os === 'mac' ? '/Users/sam/Downloads' : 'C:\\Users\\Sam\\Downloads'}`),
      ]
    case 'done-out':
      return [
        offer,
        accepted,
        pause,
        line(4000, 'resume', 'Resumed at 280 MB (nothing sent twice)', `${peerName} has 280 MB of 632.5 MB, continuing from 44 % (file 3 of 214)`),
        ...(os === 'mac' ? [line(1100, 'rename', `Renamed on ${peerName}: Résumé: Q3?.pdf to Résumé_ Q3_.pdf`, '‘:’ and ‘?’ aren’t allowed in Windows names')] : []),
        line(1000, 'verify', `Every file checked on ${peerName} ✓`, 'BLAKE3'),
        line(900, 'sent', `Sent 214 files (632.5 MB) to ${peerName}`, '352.5 MB in 5.5 s, 64.1 MB/s; 280 MB was already there'),
      ]
    case 'failed':
      return [offer, accepted, line(1000, 'stop', `${peerName} ran out of space, so the transfer stopped at 61 %. Free up space there and send it again.`, 'disk_full', 'err')]
    case 'cancelled':
      return [offer, accepted, line(1000, 'cancel', `Cancelled; the partial files on ${peerName} were removed`)]
    case 'cancelled-in':
      return [offer, accepted, line(1000, 'cancel', 'Cancelled; the partial files were removed')]
    default:
      return []
  }
}

const connected = (over: Partial<CorePeer> = {}): Partial<CorePeer> => ({ paired: true, online: true, clip: pairedClip, ...over })

/** `&devices=N` on the nearby scenario: N computers nearby */
const nearbyCount = () => Number(new URLSearchParams(window.location.search).get('devices') ?? '1') || 1

function peersFor(s: Scenario, os: Os): CorePeer[] {
  const p = (over: Partial<CorePeer>) => mainPeer(over, os)
  switch (s) {
    case 'first-run':
    case 'searching':
    case 'searching-long':
      return []
    // Every computer nearby, none paired (Mission 05 §1.8): `&devices=` adds more
    case 'nearby':
      return [p({}), ...extraPeers(nearbyCount() - 1).map((x) => ({ ...x, paired: false, online: false, link: null, clip: null, reach: null }))]
    case 'revoked':
      return [p({ revoked: true, online: true })]
    case 'pairing-incoming':
    case 'pairing-show':
    case 'pairing-wrong-there':
    case 'pairing-type':
    case 'pairing-wrong-here':
    // Paired a moment ago: the question waits (the owner's round, board 1);
    // `&devices=2` adds a computer paired before
    case 'pairing-paired':
      return [p({ online: true, paired: true, yours: null, shelf: { mine: false, theirs: false, answered: true } })]
    case 'pairing-locked':
      return [p({})]
    case 'online-ethernet':
      // The PC on Ethernet through the router, the Mac on its Wi-Fi
      return [p(connected({ link: os === 'win' ? 'ethernet' : 'wifi' }))]
    case 'connecting':
      return [p({ paired: true, link: null, via: null, clip: pairedClip, reach: { state: 'connecting', sinceMs: Date.now() - 4000, attempts: 4, lastFailure: null, nextTryMs: null, step: 'trying_found' } })]
    case 'offline':
      return [
        p({
          paired: true,
          link: null,
          via: null,
          clip: pairedClip,
          reach: { state: 'unreachable', why: whyAway(0), sinceMs: Date.now() - 45_000, attempts: 23, lastFailure: `No answer from ${os === 'win' ? '192.168.1.24' : '192.168.1.31'}`, nextTryMs: null, step: 'trying_known' },
        }),
      ]
    case 'disconnected':
      return [p({ paired: true, link: null, via: null, disconnected: true, clip: pairedClip })]
    // Usually a paired computer that hasn't been updated yet
    // The core says which side is behind (from the app versions)
    case 'incompatible':
      return [p({ incompatible: 1, outdated: 'peer', theirApp: '0.3.1', paired: true })]
    case 'incompatible-self':
      return [p({ incompatible: 7, outdated: 'self', theirApp: '0.7.0', paired: true })]
    case 'blocked-peer':
      return [p(connected({ accepts: 'never' }))]
    case 'add-device':
      return [p({}), ...extraPeers(2)]
    // A transfer is held up because the other computer went away: as the core
    // shows it, that computer isn't connected meanwhile
    case 'reconnecting':
    case 'reconnecting-in':
    case 'looking':
    case 'asleep':
    case 'closed':
    case 'other-network':
    case 'no-network':
      return [
        p({
          paired: true,
          link: null,
          via: null,
          clip: pairedClip,
          reach: {
            state: s === 'looking' ? 'unreachable' : 'connecting',
            sinceMs: Date.now() - (s === 'looking' ? 15_000 : 8_000),
            attempts: 9,
            lastFailure: `No answer from ${os === 'win' ? '192.168.1.24' : '192.168.1.31'}`,
            nextTryMs: null,
            step: 'trying_known',
          },
        }),
      ]
    default:
      return [p(connected())]
  }
}

function initial(s: Scenario, os: Os, devices: number): CoreSnapshot {
  const me = {
    id: deviceId('a'.repeat(32)),
    name: os === 'mac' ? 'MacBook Pro' : 'Desk PC',
    os: os === 'mac' ? ('macos' as const) : ('windows' as const),
    port: 47920,
    proto: 3,
    receiveDir: s === 'done-first' && new URLSearchParams(window.location.search).get('put') === 'app_folder' ? putWhere('app_folder', os, '').dir : receivesIn(os),
    receiveChosen: new URLSearchParams(window.location.search).has('dir'),
    skipJunk: true,
    autoUpdate: true,
    // A test build's own default (decision 402)
    testBuilds: true,
    clipboardSync: false,
    clipboardPaused: null as number | null,
    sendTo: [] as DeviceId[],
    clipboardShortcut: null,
    // &theme=dark|light|system (Mission 09; &appearance= still works)
    appearance: (new URLSearchParams(window.location.search).get('theme') ??
      new URLSearchParams(window.location.search).get('appearance') ??
      'system') as CoreSnapshot['me']['appearance'],
    folderPerDevice: false, receiveMode: (s === 'done-first' ? (new URLSearchParams(window.location.search).get('put') ?? 'loose') : 'loose') as CoreReceiveMode, many: 'folder' as CoreMany, keepDates: true, receiveNote: null,
    pairingLocked: s === 'pairing-locked',
    pairingLockedBy: s === 'pairing-locked' ? `Stranger’s laptop (192.168.1.57)` : null,
    pairingLockedAtMs: s === 'pairing-locked' ? Date.now() - 6 * 60_000 : null,
    // Mission 09: the welcome, on a new install
    firstRun: (s === 'first-run' || new URLSearchParams(window.location.search).get('first') === '1' ? 'welcome' : 'done') as CoreSnapshot['me']['firstRun'],
    kind: (os === 'mac' ? 'laptop' : 'desktop') as CoreSnapshot['me']['kind'],
    kindChoice: 'auto' as CoreSnapshot['me']['kindChoice'],
    kindReason: (os === 'mac' ? 'battery' : 'chassis_desktop') as CoreSnapshot['me']['kindReason'],
    appVersion: '0.6.0-beta.2',
    osVersion: os === 'mac' ? 'macOS 15.1 (24B83)' : 'Windows 11 24H2 (build 26100)',
    addresses: [{ label: 'Wi-Fi', address: os === 'mac' ? '192.168.1.24' : '192.168.1.31' }],
  }
  let peers = peersFor(s, os)
  // `&devices=N` (or a many-* scenario): N paired devices in all
  const wanted = s.startsWith('many-') ? Math.max(devices, 6) : devices
  const pairedNow = peers.filter((p) => p.paired).length
  if (wanted > 1 && pairedNow > 0) peers = [...peers, ...extraPeers(wanted - pairedNow)]
  // This computer has no network: then none is there, and that's why (also `&why=offline`)
  if (s === 'no-network' || whyAway(0) === 'offline')
    peers = peers.map((p) => ({ ...p, online: false, link: null, reach: { state: 'unreachable', why: 'offline', sinceMs: Date.now() - 8000, attempts: 0, lastFailure: null, nextTryMs: null, step: 'looking' } }))
  // Laptop or desktop, as each says (Mission 09 §2.3); &kinds=0: older
  // versions that don't say
  if (new URLSearchParams(window.location.search).get('kinds') !== '0')
    peers = peers.map((p) => ({ ...p, kind: p.kind ?? (/book|laptop|air/i.test(p.name) ? 'laptop' : 'desktop') }))
  const pairStates: Partial<Record<Scenario, Pick<CorePairing, 'mine' | 'step' | 'code' | 'triesLeft'>>> = {
    'pairing-incoming': { mine: false, step: 'asked', code: null, triesLeft: 3 },
    'pairing-show': { mine: false, step: 'code', code: '048213', triesLeft: 3 },
    'pairing-wrong-there': { mine: false, step: 'wrong', code: '048213', triesLeft: 2 },
    'pairing-type': { mine: true, step: 'code', code: null, triesLeft: 3 },
    'pairing-wrong-here': { mine: true, step: 'wrong', code: null, triesLeft: 1 },
    'pairing-paired': { mine: true, step: 'paired', code: null, triesLeft: 3 },
  }
  // `&peer=DESKTOP-4F7K2Q`: what the other computer is called
  const called = new URLSearchParams(window.location.search).get('peer')
  if (called) peers = peers.map((p, i) => (i ? p : { ...p, name: called }))
  const ps = pairStates[s]
  const pairing: CorePairing | null = ps
    ? { peerId: deviceId('b'.repeat(32)), peerName: peers[0].name, peerAddr: os === 'mac' ? '192.168.1.31' : '192.168.1.24', failed: null, leftMs: PAIR_TIMEOUT, ...ps }
    : null
  const live = peers.filter((p) => p.paired && p.online)
  const online = live.map((p) => p.name)
  const doctor: CoreSnapshot['doctor'] =
    s === 'searching-long' || s === 'offline'
      ? os === 'mac'
        ? [
            ...(s === 'offline'
              ? [{ id: 'local-network', status: 'pass' as const, title: 'Local network access is on', fix: null, action: null }]
              : [
                  { id: 'local-network', status: 'likely' as const, title: 'Ithmo may need Local Network access on this Mac', fix: 'Turn Ithmo on in System Settings → Privacy & Security → Local Network. Until then, on the PC, press Type its address and enter this Mac’s address: 192.168.1.24.', action: { label: 'Open Settings', url: 'x-apple.systempreferences:com.apple.preference.security?Privacy_LocalNetwork' } },
                  { id: 'isolation', status: 'likely' as const, title: 'Your network may be keeping devices apart', fix: 'Guest, school and office Wi-Fi often do. Use your home network, or press Type its address.', action: null },
                ]),
            { id: 'peer-open', status: 'unknown', title: 'Is Ithmo open on the other computer?', fix: 'Open Ithmo there too. It keeps running from the menu bar or system tray.', action: null },
            { id: 'network', status: 'pass', title: 'On Wi-Fi', fix: null, action: null },
            { id: 'vpn', status: 'pass', title: 'No VPN in the way', fix: null, action: null },
          ]
        : [
            { id: 'firewall-block', status: 'fail', title: 'A Windows Firewall rule blocks Ithmo', fix: 'Usually left by pressing Cancel when Windows asked about Ithmo. Fix it lets Ithmo through again; Windows asks for an administrator first.', action: { label: 'Fix it', url: 'ithmo:fix-firewall' } },
            { id: 'profile', status: 'pass', title: 'Windows treats “Home Wi-Fi” as a public network; Ithmo is allowed on it', fix: null, action: null },
            { id: 'peer-open', status: 'unknown', title: 'Is Ithmo open on the other computer?', fix: 'Open Ithmo there too. It keeps running from the menu bar or system tray.', action: null },
            { id: 'network', status: 'pass', title: 'On Wi-Fi', fix: null, action: null },
          ]
      : // What the core says while paired devices are connected: that first
        [
          ...(online.length ? [{ id: 'connected', status: 'pass' as const, title: `Connected to ${names(online)} right now`, fix: 'So this network and this computer’s settings work for Ithmo.', action: null }] : []),
          { id: 'network', status: 'pass', title: live.some((p) => p.link === 'ethernet') ? 'On Ethernet' : 'On Wi-Fi', fix: null, action: null },
          { id: 'vpn', status: 'pass', title: 'No VPN in the way', fix: null, action: null },
        ]
  // Mission 05 §1.5: files waiting for a busy device; with a send under way, what was added to it
  const waits = (names: string[], folders: number) => [{ id: nextId(1), peerId: peers[0]?.id ?? deviceId(''), peerName: peers[0]?.name ?? '', names, folders, waitingForPaused: false }]
  const next: CoreSnapshot['next'] =
    s === 'next' ? waits(['notes.txt', 'plan.pdf'], 0) : s === 'added' || s === 'added-asks' ? waits(['Harbour at dusk.jpg', 'Budget 2027.xlsx', 'More site photos'], 1) : []
  const history = historyFor(s, os, peers)
  return { doctor, me, peers, pairing, transfers: transfersFor(s, os), searchMs: s === 'searching-long' || new URLSearchParams(window.location.search).get('looked') === '1' ? 16_000 : 0, clips: [], next, shelf: [], history: history.slice(0, 3), historyCount: history.length }
}

/** History (Mission 07 §4.4.2): a few deliveries with a paired computer;
    `&history=0` for none (a fresh install) */
function historyFor(s: Scenario, os: Os, peers: CorePeer[]): CoreHistoryEntry[] {
  const peer = peers.find((p) => p.paired)
  if (!peer || new URLSearchParams(window.location.search).get('history') === '0' || s === 'nearby' || s.startsWith('searching') || s.startsWith('pairing')) return []
  const home = os === 'mac' ? '/Users/sam/Downloads' : 'C:\\Users\\Sam\\Downloads'
  const now = Date.now()
  const entry = (n: number, direction: 'out' | 'in', items: { name: string; folder: boolean }[], files: number, bytes: number, agoMin: number, available = true): CoreHistoryEntry => ({
    id: historyId(`00000000000000${(n + 160).toString(16)}`),
    atMs: now - agoMin * 60_000,
    direction,
    peerId: peer.id,
    peerName: peer.name,
    items,
    files,
    bytes,
    available,
    canSendAgain: direction === 'out' && available,
    reveal: direction === 'in' && available ? `${home}${os === 'mac' ? '/' : '\\'}${items[0].name}` : null,
  })
  return [
    entry(1, 'out', [{ name: 'Quarterly report.pdf', folder: false }], 1, 2_400_000, 12),
    entry(2, 'in', [{ name: 'Site photos', folder: true }], 212, 611_400_000, 95),
    entry(3, 'out', [{ name: 'notes.txt', folder: false }, { name: 'plan.dwg', folder: false }, { name: 'logo.svg', folder: false }], 3, 18_900_000, 60 * 26, false),
    entry(4, 'in', [{ name: 'Invoice 0412.pdf', folder: false }], 1, 310_000, 60 * 50),
  ]
}

/** A delivery's line in History. Its id is its own, not the transfer's, as in
    the core: handing on the wrong one of the two is how Copy never worked. */
function historyOf(t: CoreTransfer, n: number): CoreHistoryEntry {
  return {
    id: historyId((0xfeed_0000 + n).toString(16).padStart(16, '0')),
    atMs: Date.now() - n,
    direction: t.direction,
    peerId: t.peerId,
    peerName: t.peerName,
    items: t.items.map(({ name, folder }) => ({ name, folder })),
    files: t.fileCount,
    bytes: t.totalBytes,
    available: true,
    canSendAgain: t.direction === 'out',
    reveal: t.direction === 'in' ? (t.result?.reveal ?? null) : null,
  }
}

/** `&update=…`: where updates stand (Settings → About and the notice) */
function updateFor(kind: string | null): CoreUpdate {
  const base = { current: '0.6.0-beta.2', version: null, notes: null, dismissed: false, requested: false, checkedMs: Date.now() - 600_000 }
  const next = {
    version: '0.6.0-beta.3',
    notes: 'Pair by typing a code, send to several computers at once, and keep text on the Shelf, shared with the computers you choose.',
  }
  switch (kind) {
    case 'ready':
      return { ...base, ...next, state: 'ready' }
    case 'available':
      return { ...base, ...next, state: 'available' }
    case 'old-mac':
      return { ...base, version: next.version, state: 'needsNewer', needs: 'macOS 14' }
    case 'waiting':
      return { ...base, ...next, state: 'waiting', peer: 'Desk PC', requested: true }
    case 'downloading':
      return { ...base, ...next, state: 'downloading', percent: 42, requested: true }
    case 'failed':
      return {
        ...base,
        ...next,
        requested: true,
        state: 'failed',
        message: 'The update didn’t download correctly, so it was thrown away. Nothing on this computer changed; Ithmo 0.3.1 keeps running and tries again later.',
      }
    case 'offline':
      return { ...base, state: 'failed', message: 'Couldn’t reach the update server. Check the internet connection; Ithmo tries again later.' }
    default:
      return { ...base, state: 'upToDate' }
  }
}

/** The core's time left (`estimate.rs` `Eta::of`), in seconds */
export function etaOf(left: number): CoreEta {
  if (left <= 0) return { kind: 'finishing' }
  if (left >= 5400) return { kind: 'half_hours', n: Math.max(3, Math.round(left / 1800)) }
  if (left >= 600) return { kind: 'minutes', n: Math.min(90, Math.max(10, Math.round(left / 300) * 5)) }
  if (left >= 60) return { kind: 'minutes', n: left < 90 ? 1 : Math.min(10, Math.max(2, Math.round(left / 60))) }
  return { kind: left >= 10 ? 'under_a_minute' : 'few_seconds' }
}

/** What a row of the Shelf shows of a text (node/shelf.rs, `preview`): its first two lines with words */
function previewOf(text: string): string {
  const lines = text.split('\n').map((l) => l.trim()).filter(Boolean)
  const shown = [...lines.slice(0, 2).join('\n')]
  return shown.slice(0, 160).join('') + (shown.length > 160 || lines.length > 2 ? '…' : '')
}

/** A note of more than a page */
const LONG_NOTE = `Harbour walk, Sunday

Train at 9.12 from platform 3. Coffee first: the kiosk at the far end opens at 8.

Out along the sea wall to the lighthouse, about 5 km. Take the thick coats, it’s always windier than it looks.

Lunch at the café by the boatyard. They only take cards.

If it rains, the museum is free on Sundays, and the tea room upstairs has the better view anyway.

Things to bring
– charger for the camera
– the old map (the new one has the path wrong)
– something the gulls can’t open`

const ACTIVE: CoreTransfer['phase'][] = ['preparing', 'offered', 'running', 'paused']

/** Ids are checked where they come in, as the argument types in bridge.rs do:
    one of the wrong shape never reaches a command. */
function checkIds(cmd: string, a: Record<string, unknown>) {
  const refuse = (key: string, why: string) => {
    throw `invalid args \`${key}\` for command \`${cmd}\`: ${why}`
  }
  const digits = (key: string, value: unknown, what: string) => {
    if (typeof value === 'string' && !/^[0-9a-f]{16}$/i.test(value)) refuse(key, `invalid value: string "${value}", expected ${what}`)
  }
  digits('transferId', a.transferId, 'a transfer\'s id')
  if (cmd.startsWith('portal_history')) for (const id of [a.id, ...((a.ids as unknown[] | null) ?? [])]) digits('id', id, 'the id of an entry in History')
  for (const key of ['peerId', 'peer', 'peerIds'])
    for (const id of [a[key]].flat()) if (typeof id === 'string' && !/^[0-9a-f]{32}$/.test(id)) refuse(key, `invalid device id "${id}"`)
}

/** Presses these keys, by what's written on them, each as soon as it's there and can be pressed */
function pressInTurn(names: string[]) {
  const [name, ...rest] = names
  const key = [...document.querySelectorAll<HTMLElement>('button, [role="switch"]')].find((b) => [b.textContent?.trim(), b.getAttribute('aria-label')].includes(name))
  if (!key || (key as HTMLButtonElement).disabled) return void window.setTimeout(() => pressInTurn(names), 100)
  key.click()
  if (rest.length) window.setTimeout(() => pressInTurn(rest), 500)
}

export function installMockCore(scenario: string, os: Os) {
  const s = (scenarioList as readonly string[]).includes(scenario) ? (scenario as Scenario) : 'searching'
  const params = new URLSearchParams(window.location.search)
  let snap = initial(s, os, Number(params.get('devices') ?? '1'))
  // The owner's round. `&yours=ask`: nothing answered yet (pairings from
  // before the update); `&theirs=1`: the last paired computer is someone else's
  const notYours = (p: CorePeer, yours: boolean | null): CorePeer => ({
    ...p,
    yours,
    shelf: { mine: false, theirs: false, answered: true },
    clip: { ...pairedClip, ...p.clip, mine: false, ask: false },
  })
  if (params.get('yours') === 'ask') snap = { ...snap, peers: snap.peers.map((p) => (p.paired ? notYours(p, null) : p)) }
  if (params.get('theirs') === '1') {
    const last = [...snap.peers].reverse().find((p) => p.paired)
    if (last) snap = { ...snap, peers: snap.peers.map((p) => (p.id === last.id ? notYours(p, false) : p)) }
  }
  let history = [...snap.transfers.filter((t) => t.phase === 'done').map((t, i) => historyOf(t, i)), ...historyFor(s, os, snap.peers)]
  let stagedTaken = false
  let ready: string[] = []
  /** Picked in Windows' dialog, and waiting for `portal_take_staged` */
  const left: string[] = []
  let removedShelf: CoreSnapshot['shelf'] = []
  let update = updateFor(params.get('update'))
  /** Something typed on the Shelf isn't kept yet, says the window */
  let unkept = false
  /** `&draft=keep`: what's typed on the Shelf is there again when the page is loaded once more, as after a start */
  const KEPT = 'ithmo.mock.draft'
  const keeps = params.get('draft') === 'keep'
  let draft: ShelfDraft = JSON.parse((keeps && sessionStorage.getItem(KEPT)) || '{"note":"","changes":[]}')
  // `&clip=history|sync|asking|request|private|picture|files|taken|paused`: the clipboard's states
  // (`private`: a private copy, from `&app=Tor Browser`, or `&app=none`: nobody knows which; `picture`: a private picture)
  const clipKind = params.get('clip')
  const clipApp = params.get('app') ?? 'Tor Browser'
  /** The system's own number of the last change to the clipboard: Send anyway means that copy and no other */
  let clipCount = 41
  const main = snap.peers.find((p) => p.paired) ?? snap.peers[0]
  const setClip = (id: string | undefined, clip: Partial<NonNullable<CorePeer['clip']>>) =>
    (snap = { ...snap, peers: snap.peers.map((p) => (p.id === id ? { ...p, clip: { ...pairedClip, ...p.clip, ...clip } } : p)) })
  if (clipKind === 'asking') setClip(main?.id, { mine: true })
  if (clipKind === 'request') setClip(main?.id, { ask: true })
  if (clipKind === 'sync' || clipKind === 'paused') {
    setClip(main?.id, { mine: true })
    snap = { ...snap, me: { ...snap.me, clipboardSync: clipKind === 'sync', clipboardPaused: clipKind === 'paused' ? Date.now() + 50 * 60_000 : null } }
  }
  let shortcut = {
    shortcut: os === 'mac' ? 'Control+Alt+Super+C' : 'Control+Alt+Shift+C',
    default: os === 'mac' ? 'Control+Alt+Super+C' : 'Control+Alt+Shift+C',
    error: clipKind === 'taken' ? 'Another app uses that shortcut, or it can’t be used. Try another.' : null,
  }
  if (clipKind === 'history') setClip(main?.id, { mine: true })
  if (clipKind === 'history' || clipKind === 'sync' || clipKind === 'paused' || clipKind === 'many' || clipKind === 'old' || clipKind === 'mixed') {
    const from = main?.name ?? 'Desk PC'
    const at = Date.now()
    const item = (over: Partial<CoreClip> & Pick<CoreClip, 'id'>): CoreClip => ({
      from,
      fromId: main?.id ?? null,
      atMs: at,
      kind: 'text',
      summary: 'text, 1.2 KB',
      preview: '“Meeting notes, Thursday: budg…”',
      copyable: true,
      pasted: true,
      ...over,
    })
    const here = (over: Partial<CoreClip> & Pick<CoreClip, 'id'>): CoreClip => item({ from: snap.me.name, fromId: snap.me.id, ...over })
    // Recent's rules, as the core keeps them: the last 7, each for a day
    const keepRecent = (clips: CoreClip[]) => clips.filter((c) => c.atMs > at - 24 * 3_600_000).slice(0, 7)
    const clips: CoreClip[] =
      clipKind === 'many'
        ? // Nine copies a minute apart: the 8th and 9th are gone
          Array.from({ length: 9 }, (_, i) => here({ id: clipId(9 - i), atMs: at - (i + 1) * 60_000, preview: `“Copy number ${9 - i}”` }))
        : clipKind === 'mixed'
          ? // As in the drawing of Mission 12 (ref 05): a text of several lines, a picture, an address; and one that's very long
            [
              item({ id: clipId(4), atMs: at - 2 * 60_000, preview: '“Meeting moved to 4pm, room 2B…”' }),
              here({ id: clipId(3), atMs: at - 20 * 60_000, kind: 'image', summary: 'image, 240 KB', preview: 'An image, 1280 × 853', thumb: copiedPicture(96) }),
              item({ id: clipId(2), atMs: at - 3_600_000, preview: '“Flat 3, 18 Example Road”' }),
              here({ id: clipId(1), atMs: at - 2 * 3_600_000, preview: '“Harbour walk, Sunday”' }),
            ]
        : clipKind === 'old'
          ? // Copied more than a day ago: Recent has let them go
            [item({ id: clipId(2), atMs: at - 25 * 3_600_000, preview: '“Meeting moved to 4pm, room 2B”' }), here({ id: clipId(1), atMs: at - 30 * 3_600_000, preview: '“Flat 3, 18 Example Road”' })]
          : [
              // As on board 2: copied there, copied here, and an hour ago
              item({ id: clipId(3), atMs: at - 2 * 60_000, preview: '“Meeting moved to 4pm, room 2B”' }),
              here({ id: clipId(2), atMs: at - 20 * 60_000, preview: '“https://example.com/brief”' }),
              item({ id: clipId(1), atMs: at - 3_600_000, preview: '“Flat 3, 18 Example Road”' }),
            ]
    snap = { ...snap, clips: keepRecent(clips) }
  }
  // `&note=not_shared`, `&note=stopped,not_synced`: the core's messages while Ithmo is in front (noteSamples.ts),
  // one after the other, once the window has asked how things are
  const samples = noteSamples(main?.name, clipApp)
  let noteIds = 0
  const sayNote = (name: string, over: Partial<CoreMessage> = {}) => {
    const message = samples[name as NoteSample]
    if (!message) throw new Error(`There’s no message “${name}” (noteSamples.ts).`)
    void emit('portal:event', { type: 'note', id: ++noteIds, message: { ...message, ...over } } satisfies CoreEvent)
  }
  let notesToSay = params.get('note')?.split(',') ?? []
  // `&refuse=portal_send_clipboard:Desk PC isn’t connected right now.`: that command says no, in these words
  const refusals = new Map(params.getAll('refuse').map((r) => [r.slice(0, r.indexOf(':')), r.slice(r.indexOf(':') + 1)] as const))
  // `&press=Clipboard,Send clipboard`: these keys are pressed, one after the other, once they're there
  const presses = params.get('press')?.split(',') ?? []
  // `&shelf=1`: things kept on the Shelf, shared with the first device (Mission 05 §3.2);
  // `&shelf=long`: the newest is a long note (Mission 11 §6)
  if (params.get('shelf')) {
    const other = snap.peers.find((p) => p.paired)
    const at = Date.now()
    snap = {
      ...snap,
      peers: snap.peers.map((p) => (p.paired ? { ...p, shelf: { mine: true, theirs: true, answered: true } } : p)),
      // As on board 4: kept here yesterday, a private one from the other
      // computer, an address, and one kept from Clipboard. (Their ids are no
      // computer's: as in the core, so that one can't pass for the other.)
      shelf: [
        { id: shelfId('5a'.repeat(16)), name: '', preview: params.get('shelf') === 'long' ? previewOf(LONG_NOTE) : 'Wi-Fi: Home-5G', private: false, fromId: snap.me.id, fromName: snap.me.name, mine: true, atMs: at - 26 * 3_600_000, stamp: at },
        { id: shelfId('5b'.repeat(16)), name: '', preview: null, private: true, fromId: other?.id ?? snap.me.id, fromName: other?.name ?? snap.me.name, mine: !other, atMs: at - 2 * 86_400_000, stamp: at },
        { id: shelfId('5c'.repeat(16)), name: '', preview: 'Flat 3, 18 Example Road', private: false, fromId: snap.me.id, fromName: snap.me.name, mine: true, atMs: at - 3 * 86_400_000, stamp: at },
        { id: shelfId('5d'.repeat(16)), name: '', preview: 'https://example.com/brief', private: false, fromId: snap.me.id, fromName: snap.me.name, mine: true, atMs: at - 3 * 86_400_000 - 60_000, stamp: at, kept: true },
      ],
    }
  }
  const pushUpdate = (next: CoreUpdate) => {
    update = next
    void emit('portal:update', update)
  }
  // What the core writes, in the order it happened (newest last), and only
  // what this state's screen agrees with
  const first = snap.peers[0]
  const over = first?.link === 'ethernet' ? 'Ethernet' : 'Wi-Fi'
  const ago = (ms: number) => Date.now() - ms
  const linked = first && (first.online || first.reach || first.incompatible)
  const logs: CoreLogLine[] = [
    { atMs: ago(60_000), tag: 'start', text: `Ithmo started as ${snap.me.name}`, detail: 'port 47920, protocol 3', tone: 'dim' as const },
    ...(first ? [{ atMs: ago(58_000), tag: 'found', text: `Found ${first.name} on this network`, detail: `${first.addr} via mDNS`, tone: null }] : []),
    ...(linked && !first.incompatible
      ? [
          {
            atMs: ago(57_900),
            tag: 'link',
            text: first.paired ? `Connected to ${first.name} over ${over}` : `${first.name} can be reached over ${over}; not paired`,
            detail: `${first.addr}, dialled`,
            tone: null,
          },
        ]
      : []),
    ...(first?.incompatible
      ? [{ atMs: ago(57_900), tag: 'error', text: `${first.name} runs another version of Ithmo`, detail: `its protocol ${first.incompatible}, this one 3`, tone: 'warn' as const }]
      : []),
    ...(first?.reach
      ? [
          { atMs: ago(50_000), tag: 'link', text: `The connection to ${first.name} closed`, detail: 'connection reset', tone: 'dim' as const },
          ...(first.reach.state === 'unreachable'
            ? [{ atMs: ago(40_000), tag: 'link', text: `${first.name} isn’t reachable; trying again by itself`, detail: first.reach.lastFailure, tone: 'warn' as const }]
            : []),
        ]
      : []),
    ...(s === 'blocked-peer' ? [{ atMs: ago(5000), tag: 'block', text: `${first?.name} doesn’t accept files from this computer`, detail: 'Files from: Never there', tone: 'warn' as const }] : []),
    ...transferLogs(s, os),
    // A run of the same line: Details shows it once, "×3, last at …" (kept in time order below)
    ...(clipKind === 'history'
      ? [3000, 2000, 1000].map((ago, i) => ({
          atMs: Date.now() - ago,
          tag: 'clipboard',
          text: `Clipboard sent to ${snap.peers[0]?.name ?? 'Desk PC'}`,
          detail: `text, ${i + 1}.2 KB`,
          tone: null,
        }))
      : []),
  ].sort((x, y) => x.atMs - y.atMs)
  const shelfTexts = new Map<string, string>(params.get('shelf') === 'long' ? [['5a'.repeat(16), LONG_NOTE]] : [])
  /** What an item of Recent says in full */
  const clipText = (c: CoreClip) => {
    const words = c.preview.replace(/^“(.*?)…?”$/s, '$1')
    if (words.startsWith('Meeting moved')) return `${words}.\n\nPlease bring the floor plan and the two quotes. Sam has the key to the side door.`
    if (params.get('book') && words.startsWith('Flat 3')) return `${words}. All of it. `.repeat(4000)
    if (words.startsWith('Harbour walk')) return `${words}\n${'\nTrain at 9.12 from platform 3. Coffee first: the kiosk at the far end opens at 8.\n'.repeat(30)}`
    return words
  }
  /** Which of them are on the Shelf, as the core says it: by their text */
  const onShelf = (s: CoreSnapshot) => s.clips.map((c) => ({ ...c, shelf: s.shelf.find((i) => shelfTexts.get(i.id) === clipText(c))?.id ?? null }))
  // Like the core: each pairing step has 2 minutes (a shown code too)
  let pairSince = Date.now()
  let pairStep = snap.pairing?.step
  const push = (pushed: CoreSnapshot) => {
    const next = { ...pushed, clips: onShelf(pushed) }
    if (next.pairing && next.pairing.step !== pairStep && ['asking', 'asked', 'code'].includes(next.pairing.step)) pairSince = Date.now()
    pairStep = next.pairing?.step
    snap = next.pairing ? { ...next, pairing: { ...next.pairing, leftMs: Math.max(0, PAIR_TIMEOUT - (Date.now() - pairSince)) } } : next
    void emit('portal:event', { type: 'snapshot', ...snap } satisfies CoreEvent)
  }
  window.setInterval(() => {
    const pr = snap.pairing
    if (!pr || pr.failed || pr.step === 'paired' || Date.now() - pairSince < PAIR_TIMEOUT) return
    const failed = pr.mine
      ? pr.step === 'asking'
        ? `No answer from ${pr.peerName} within 2 minutes. Nothing was paired.`
        : 'The code expired after 2 minutes. Nothing was paired. Press Pair again for a new one.'
      : `The code expired after 2 minutes. Nothing was paired. To try again, press Pair on ${pr.peerName}.`
    push(pr.step === 'asked' ? { ...snap, pairing: null } : { ...snap, pairing: { ...pr, failed } })
  }, 1000)
  const setTransfers = (f: (ts: CoreTransfer[]) => CoreTransfer[]) => push({ ...snap, transfers: f(snap.transfers) })
  // `&list=open`: the list of what's sent was left open the last time
  if (params.get('list')) localStorage.setItem('ithmo.send.list', params.get('list') === 'open' ? 'open' : 'closed')
  /** What waits for a computer counts in what goes there (node/join.rs, `count_in`) */
  const countIn = (peerId: DeviceId) => {
    const waiting = snap.next.filter((n) => n.peerId === peerId).flatMap((n) => n.names).map(holds)
    const things = waiting.map((i, n) => ({ ...i, id: n + 1 }))
    const added = waiting.length ? { items: waiting.length, files: waiting.reduce((n, i) => n + i.files, 0), bytes: waiting.reduce((n, i) => n + i.bytes, 0), asks: s === 'added-asks', things, joined: [] } : null
    setTransfers((ts) =>
      ts.map((t) => {
        if (t.peerId !== peerId || t.direction !== 'out' || !ACTIVE.includes(t.phase)) return t
        return { ...t, added, totalBytes: t.totalBytes - (t.added?.bytes ?? 0) + (added?.bytes ?? 0), fileCount: t.fileCount - (t.added?.files ?? 0) + (added?.files ?? 0) }
      }),
    )
  }
  installMockHandle({ snap: () => snap, push, transfer: (over) => baseTransfer(os, over), holds, note: sayNote, copied: () => ++clipCount, refuse: (cmd, why) => (why === null ? refusals.delete(cmd) : refusals.set(cmd, why)) })
  // Files waiting for a busy device start when its transfer ends (the core's queue)
  let nextIds = 100
  /** What a thing on the Shelf says: its own text, or the preview of one that was there from the start */
  const textOf = (i: CoreSnapshot['shelf'][number]) => shelfTexts.get(i.id) ?? i.preview ?? 'sk_live_51H…demo'
  const NOT_ON_SHELF = 'That item isn’t on the Shelf any more.'
  /** A version newer than anything before it, whatever the clock says */
  let stamped = Date.now()
  const stamp = () => (stamped = Math.max(Date.now(), stamped + 1))
  const COPIED_SINCE = 'Something else has been copied since.'
  const keepOnShelf = (over: Partial<CoreSnapshot['shelf'][number]>, text: string) => {
    const id = shelfId(Math.random().toString(16).slice(2).padEnd(32, '0').slice(0, 32))
    shelfTexts.set(id, text)
    push({ ...snap, shelf: [{ id, name: '', preview: null, private: false, fromId: snap.me.id, fromName: snap.me.name, mine: true, atMs: Date.now(), stamp: stamp(), ...over }, ...snap.shelf] })
  }
  /** Who the clipboard or a text goes to, or why nobody (node/clip.rs, `clip_targets`) */
  const clipTargets = (ids: DeviceId[] | null | undefined) => {
    const paired = snap.peers.filter((p) => p.paired && (!ids?.length || ids.includes(p.id)))
    if (!paired.length) throw 'Pair with your other computer first.'
    const to = paired.filter((p) => p.online)
    if (!to.length) throw paired.length === 1 ? `${paired[0].name} isn’t connected right now.` : `None of them is connected right now: ${names(paired.map((p) => p.name))}.`
    return to
  }
  const startSend = (peerId: DeviceId, items?: CoreTransfer['items']) => {
    const p = snap.peers.find((x) => x.id === peerId)
    const id = transferId(`0000000000f${String(Date.now()).slice(-5)}`)
    const what = items && { items, totalBytes: items.reduce((n, i) => n + i.bytes, 0), fileCount: items.reduce((n, i) => n + i.files, 0) }
    setTransfers((ts) => [...ts.filter((t) => t.peerId !== peerId), baseTransfer(os, { id, peerId, peerName: p?.name ?? '', phase: 'offered', ...what })])
  }
  window.setInterval(() => {
    const ready = snap.next.find((n) => !snap.transfers.some((t) => t.peerId === n.peerId && ACTIVE.includes(t.phase)))
    if (!ready) return
    const items = ready.names.map(holds)
    const fresh = baseTransfer(os, { id: transferId(`0000000000e${String(ready.id).padStart(5, '0')}`), peerId: ready.peerId, peerName: ready.peerName, phase: 'offered', items, totalBytes: items.reduce((n, i) => n + i.bytes, 0), fileCount: items.reduce((n, i) => n + i.files, 0) })
    push({ ...snap, next: snap.next.filter((n) => n.id !== ready.id), transfers: [...snap.transfers.filter((t) => t.peerId !== ready.peerId || ACTIVE.includes(t.phase)), fresh] })
  }, 700)
  // Running transfers move, so the progress bar and edge glow can be seen live,
  // and finish. `&still=1` (the layout check) holds them where they start, so
  // a state can't turn into another while it's being measured.
  const still = params.get('still') === '1'
  const finishing = new Set<string>()
  let cloudAt = Date.now()
  window.setInterval(() => {
    if (still) return
    for (const t of snap.transfers) {
      if (t.phase !== 'running' || t.shown !== 'moving') continue
      // All that's only in the cloud comes first (Mission 12 §36); the core tells of it twice a second
      const c = t.fromCloud
      if (c && !c.over) {
        if (Date.now() - cloudAt < 500) continue
        cloudAt = Date.now()
        const files = Math.min(c.of, c.files + 2)
        const next = { ...c, files, bytes: Math.round((c.total * files) / c.of), over: c.files >= c.of }
        setTransfers((ts) => ts.map((x) => (x.id === t.id ? { ...x, fromCloud: next.over && t.direction === 'in' ? null : next } : x)))
        continue
      }
      const own = t.totalBytes - (t.added?.bytes ?? 0)
      if (t.bytes >= own && t.added) {
        // Everything it had is out: what was added joins it (node/join.rs)
        const joining = snap.next.filter((n) => n.peerId === t.peerId).flatMap((n) => n.names).map(holds)
        push({ ...snap, next: snap.next.filter((n) => n.peerId !== t.peerId), transfers: snap.transfers.map((x) => (x.id === t.id ? { ...x, items: [...x.items, ...joining], added: null } : x)) })
        continue
      }
      if (t.bytes >= t.totalBytes) {
        // All there: the other side checks the last of it, then it's done
        if (!finishing.has(t.id)) {
          finishing.add(t.id)
          window.setTimeout(() => {
            const done: CoreResult = {
              savedTo: t.direction === 'in' ? (os === 'mac' ? '/Users/sam/Downloads' : 'C:\\Users\\Sam\\Downloads') : null,
              reveal: null,
              first: null,
              files: t.fileCount,
              bytes: t.totalBytes,
              renamed: 0,
              skipped: 0,
              longPaths: 0,
              keptBytes: 0,
              skippedItems: [],
              renamedItems: [],
              taken: 0,
              takenNames: [],
              notes: [],
            }
            setTransfers((ts) => ts.map((x) => (x.id === t.id ? { ...x, phase: 'done', elapsedMs: Math.round((t.totalBytes / 64_000_000) * 1000), result: done } : x)))
          }, 1200)
        }
        continue
      }
      const bytes = Math.min(own, t.bytes + 6_400_000)
      snap = { ...snap, transfers: snap.transfers.map((x) => (x.id === t.id ? { ...x, bytes } : x)) }
      // What the core says: a calm speed and time left (Mission 04 §1.2)
      void emit('portal:event', {
        type: 'progress',
        id: t.id,
        bytes,
        total: t.totalBytes,
        rate: 64_000_000,
        speed: 64_000_000,
        eta: etaOf((t.totalBytes - bytes) / 64_000_000),
        file: fileAt(t, bytes),
      } satisfies CoreEvent)
    }
  }, 100)
  mockWindows('main')
  // `window.__mock.slow = 1500`: from then on every answer takes that long (scripts/slow-keys.mjs)
  const inTime = (answer: () => unknown) => {
    const ms = window.__mock?.slow ?? 0
    return ms > 0 ? new Promise<void>((done) => window.setTimeout(done, ms)).then(answer) : answer()
  }
  mockIPC(
    (cmd, args) => {
      const a = (args ?? {}) as Record<string, unknown>
      const tid = String(a.transferId ?? '')
      const calls = window.__mock?.calls
      calls?.push({ cmd, args: a })
      if (calls && calls.length > 300) calls.shift()
      return inTime(() => {
      // `&fail=portal_save_settings`: that command fails, as beta.1's Settings did
      if (params.get('fail')?.split(',').includes(cmd)) throw `invalid args \`patch\` for command \`${cmd}\`: missing field \`clearReceiveNote\``
      checkIds(cmd, a)
      const refusal = refusals.get(cmd)
      if (refusal) throw refusal
      switch (cmd) {
        case 'portal_snapshot':
          notesToSay.forEach((name, i) => window.setTimeout(() => sayNote(name), 120 * (i + 1)))
          notesToSay = []
          return snap
        case 'portal_logs':
          return logs
        case 'portal_retry':
          // `&looked=1`: the 15 seconds have passed already (No computers found)
          push({ ...snap, searchMs: params.get('looked') === '1' ? 16_000 : 0 })
          return null
        // "Is this your computer?": the Shelf and the clipboard follow it
        case 'portal_set_yours': {
          const yours = !!a.yours
          snap = {
            ...snap,
            peers: snap.peers.map((p) =>
              p.id === a.peer
                ? {
                    ...p,
                    yours,
                    shelf: { mine: yours, theirs: !!p.shelf?.theirs, answered: true },
                    clip: { ...pairedClip, ...p.clip, mine: yours && !!p.clip?.mine, ask: yours && !p.clip?.mine },
                  }
                : p,
            ),
          }
          push(snap)
          return null
        }
        case 'portal_copy_text':
          return null
        case 'portal_connect': {
          // Like the core: a real IPv4 address (an optional port), and the
          // devices already known stay as they are
          const address = String(a.address ?? '').trim()
          const m = /^(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})(?::(\d{1,5}))?$/.exec(address)
          if (!m || m.slice(1, 5).some((o) => Number(o) > 255) || (m[5] && Number(m[5]) > 65535)) {
            throw 'That doesn’t look like an IP address. Try something like 192.168.1.20.'
          }
          const host = m.slice(1, 5).join('.')
          const known = snap.peers.find((p) => p.addr?.replace(/:\d+$/, '') === host)
          if (known) {
            const found = { ...known, online: true, reach: null }
            push({ ...snap, peers: snap.peers.map((p) => (p.id === known.id ? found : p)) })
            return found
          }
          const found: CorePeer = { ...mainPeer({ via: 'manual', addr: `${host}:47920`, online: true }, os), id: deviceId('e'.repeat(32)), name: os === 'mac' ? 'Spare PC' : 'Spare Mac' }
          push({ ...snap, peers: [...snap.peers, found] })
          return found
        }
        case 'portal_pair': {
          // Asks; the other computer's person shows a code after a moment
          const target = snap.peers.find((p) => p.id === a.peerId)
          if (!target) throw 'That device isn’t nearby any more.'
          const addr = target.addr?.replace(/:\d+$/, '') ?? '192.168.1.31'
          push({ ...snap, pairing: { peerId: target.id, peerName: target.name, peerAddr: addr, mine: true, step: 'asking', code: null, triesLeft: 3, failed: null, leftMs: PAIR_TIMEOUT } })
          window.setTimeout(() => snap.pairing?.step === 'asking' && push({ ...snap, pairing: { ...snap.pairing, step: 'code' } }), 1500)
          return null
        }
        case 'portal_pairing': {
          const act = a.action as CorePairAction
          const pr = snap.pairing
          if (act.type === 'allowAgain') {
            push({ ...snap, me: { ...snap.me, pairingLocked: false, pairingLockedBy: null, pairingLockedAtMs: null } })
            return null
          }
          if (!pr) return null
          if (act.type === 'showCode') push({ ...snap, pairing: { ...pr, step: 'code', code: '048213' } })
          else if (act.type === 'code') {
            // The mock's code is 048 213, exactly (the core compares nothing
            // else: a wrong code fails the key exchange)
            push({ ...snap, pairing: { ...pr, step: 'checking' } })
            window.setTimeout(() => {
              const right = act.code === '048213'
              if (right) {
                push({
                  ...snap,
                  pairing: { ...pr, step: 'paired' },
                  peers: snap.peers.map((p) => (p.id === pr.peerId ? { ...p, paired: true, online: true, revoked: false, clip: pairedClip } : p)),
                })
              } else if (pr.triesLeft > 1) push({ ...snap, pairing: { ...pr, step: 'wrong', triesLeft: pr.triesLeft - 1 } })
              else push({ ...snap, pairing: { ...pr, failed: `That wasn’t the code shown on ${pr.peerName}, 3 times. Nothing was paired. Pair again for a new code.` } })
            }, 700)
          } else push({ ...snap, pairing: null })
          return null
        }
        case 'portal_save_settings': {
          const patch = a.patch as SettingsPatch
          push({
            ...snap,
            me: {
              ...snap.me,
              name: patch.deviceName ?? snap.me.name,
              skipJunk: patch.skipJunk ?? snap.me.skipJunk,
              receiveDir: patch.receiveDir ?? snap.me.receiveDir,
              autoUpdate: patch.autoUpdate ?? snap.me.autoUpdate,
              testBuilds: patch.testBuilds ?? snap.me.testBuilds,
              sendTo: patch.sendTo ?? snap.me.sendTo,
              appearance: patch.appearance ?? snap.me.appearance,
              firstRun: patch.firstRun ?? snap.me.firstRun,
              // "Show it as": a pick, or back to what was found
              ...(patch.deviceKind && {
                kindChoice: patch.deviceKind,
                kind: patch.deviceKind === 'auto' ? (os === 'mac' ? 'laptop' : 'desktop') : patch.deviceKind,
                kindReason: patch.deviceKind === 'auto' ? (os === 'mac' ? 'battery' : 'chassis_desktop') : 'picked',
              }),
              folderPerDevice: patch.folderPerDevice ?? snap.me.folderPerDevice,
              receiveMode: patch.receiveMode ?? snap.me.receiveMode,
              ...(patch.receiveMode && { receiveDir: putWhere(patch.receiveMode === 'app_folder' ? 'app_folder' : 'loose', os, '').dir }),
              many: patch.many ?? snap.me.many,
              keepDates: patch.keepDates ?? snap.me.keepDates,
              bringForward: patch.bringForward ?? snap.me.bringForward,
              showPopups: patch.showPopups ?? snap.me.showPopups,
              sayNotShared: patch.sayNotShared ?? snap.me.sayNotShared,
            },
            transfers: snap.transfers.map((t) => (patch.many && t.putAway?.many ? { ...t, putAway: { ...t.putAway, ticked: t.putAway.answered && everyTime(t.putAway.chosen) === patch.many } } : t)),
          })
          return null
        }
        case 'portal_set_clip_sync': {
          const on = !!a.on
          snap = {
            ...snap,
            peers: snap.peers.map((p) => (p.id !== a.peerId ? p : { ...p, clip: { ...pairedClip, ...p.clip, mine: on, ask: false } })),
          }
          push({ ...snap, me: { ...snap.me, clipboardSync: snap.peers.some((p) => p.clip?.mine) } })
          return null
        }
        case 'portal_clip_not_now':
          snap = { ...snap, peers: snap.peers.map((p) => (p.id !== a.peerId || !p.clip ? p : { ...p, clip: { ...p.clip, ask: false } })) }
          push(snap)
          return null
        case 'portal_copy_received': {
          const t = snap.transfers.find((x) => x.id === tid && x.direction === 'in' && x.phase === 'done')
          if (!t) throw 'That isn’t here to copy any more.'
          // `&moved=1`: somebody has moved it since; `&moved=some`: a part of it
          const moved = params.get('moved')
          const [it, They] = t.items.length === 1 ? ['It isn’t', 'It'] : ['They aren’t', 'They']
          if (moved === '1') throw `${it} in Downloads any more. ${They} may have been moved or deleted.`
          return moved === 'some' ? '1 of them isn’t in Downloads any more, so it wasn’t copied.' : null
        }
        case 'portal_open_file':
          if (params.get('moved') === '1') throw 'It isn’t in Downloads any more. It may have been moved or deleted.'
          return null
        case 'portal_put_away': {
          const t = snap.transfers.find((x) => x.id === tid)
          const pressed = a.place as CorePressed
          if (!t?.putAway) throw 'That isn’t here any more.'
          // (the first delivery ever, and so many: the key in the line under the question is about these only, and the
          // pictures never are)
          const both = soMany(t)
          const these = both && (pressed === 'together' || pressed === 'apart')
          if (!these && (t.putAway.many ? pressed !== 'loose' && pressed !== 'together' : pressed === 'together' || pressed === 'apart')) throw 'That can’t be chosen here.'
          const place: CorePlace = pressed === 'apart' ? 'loose' : both && !these ? (t.putAway.together ? 'together' : 'loose') : pressed
          // With the first delivery ever it's the setting too
          const { base, dir } = putWhere(pressed === 'apart' ? 'loose' : pressed, os, t.peerName)
          // ("every time" goes along only if it was ticked here)
          const always = t.putAway.ticked ? everyTime(place) : snap.me.many
          const me = these ? snap.me : t.putAway.many ? { ...snap.me, many: always } : { ...snap.me, receiveMode: pressed as CoreReceiveMode, receiveDir: pressed === 'app_folder' ? dir : base }
          const change = (f: (x: CoreTransfer) => CoreTransfer) => snap.transfers.map((x) => (x.id === t.id ? f(x) : x))
          push({ ...snap, me, transfers: change((x) => ({ ...x, putAway: { ...x.putAway!, chosen: these ? x.putAway!.chosen : (pressed as CorePlace), answered: these ? x.putAway!.answered : true, moving: these || !both, note: undefined, together: both ? place === 'together' : undefined } })) })
          // `&moving=1`: it never gets there
          if (!params.has('moving')) window.setTimeout(() => push({ ...snap, transfers: change((x) => ((both ? x.putAway?.together === (place === 'together') : x.putAway?.chosen === place) ? putThere(x, place, os) : x)) }), 120)
          return null
        }
        case 'portal_clip_sync_off':
          push({
            ...snap,
            me: { ...snap.me, clipboardSync: false, clipboardPaused: null },
            peers: snap.peers.map((p) => (p.clip ? { ...p, clip: { ...p.clip, mine: false, ask: false } } : p)),
          })
          return null
        case 'portal_pause_clip_sync':
          push({ ...snap, me: { ...snap.me, clipboardPaused: a.minutes ? Date.now() + Number(a.minutes) * 60_000 : 0 } })
          return null
        case 'portal_resume_clip_sync':
          push({ ...snap, me: { ...snap.me, clipboardPaused: null } })
          return null
        case 'portal_set_clip_to':
          push({ ...snap, peers: snap.peers.map((p) => (p.id === a.peerId ? { ...p, clip: { ...pairedClip, ...p.clip, to: a.to as 'clipboard' | 'shelf' } } : p)) })
          return null
        case 'portal_set_connected':
          push({ ...snap, peers: snap.peers.map((p) => (p.id === a.peerId ? { ...p, disconnected: !a.value, online: !!a.value, reach: null } : p)) })
          return null
        case 'portal_set_incoming':
          push({ ...snap, peers: snap.peers.map((p) => (p.id === a.peerId ? { ...p, incoming: a.value as CorePeer['incoming'] } : p)) })
          return null
        case 'portal_rename_peer':
          push({ ...snap, peers: snap.peers.map((p) => (p.id === a.peerId ? { ...p, name: String(a.name) } : p)) })
          return null
        case 'portal_remove_peer':
          // As the core does: what it sent leaves the Shelf too
          push({
            ...snap,
            peers: snap.peers.map((p) => (p.id === a.peerId ? { ...p, paired: false, revoked: false, clip: null } : p)),
            clips: snap.clips.filter((c) => c.fromId !== a.peerId),
          })
          return null
        case 'portal_send': {
          const ids = (a.peerIds as DeviceId[]) ?? []
          return ids.map((id, i) => {
            const p = snap.peers.find((x) => x.id === id)
            if (!p?.paired) return { peerId: id, error: `Pair with ${p?.name ?? 'that computer'} first. Unpaired devices can’t receive files.` }
            if (s === 'refused' || (!p.online && !snap.transfers.some((t) => t.peerId === id && ACTIVE.includes(t.phase)))) return { peerId: id, error: `${p.name} isn’t connected right now.` }
            const names = ((a.paths as string[]) ?? []).map((x) => x.split(/[\\/]/).pop() ?? x)
            // Busy: they wait and go next, as the core does (Mission 05 §1.5); with a send under way
            // they're counted in it, and join it (Mission 11 §3.2)
            const busy = snap.transfers.find((t) => t.peerId === id && ACTIVE.includes(t.phase))
            if (busy) {
              const entry = { id: nextId(++nextIds), peerId: id, peerName: p.name, names, folders: names.filter((n) => holds(n).folder).length, waitingForPaused: busy.phase === 'paused' }
              push({ ...snap, next: [...snap.next, entry] })
              countIn(id)
              return { peerId: id, error: null }
            }
            const items = names.map(holds)
            const what = { items, totalBytes: items.reduce((n, x) => n + x.bytes, 0), fileCount: items.reduce((n, x) => n + x.files, 0) }
            const fresh = baseTransfer(os, { id: transferId(`0000000000f${i}${String(Date.now()).slice(-4)}`), peerId: id, peerName: p.name, phase: 'offered', ...(items.length ? what : {}) })
            setTransfers((ts) => [...ts.filter((t) => t.peerId !== id), fresh])
            return { peerId: id, error: null }
          })
        }
        case 'portal_describe': {
          // A moment of "Counting…", then what each path holds
          const paths = (a.paths as string[]) ?? []
          return new Promise((done) =>
            window.setTimeout(
              () =>
                done(
                  paths.map((p, i) => {
                    const name = p.split(/[\\/]/).pop() ?? p
                    if (name.startsWith('Shortcut')) return null
                    // `&cloud=12`: so many files of the first one are only in the cloud; `&room=20`: there's room for so many MB
                    const [what, up] = [holds(name), Number(params.get('cloud') ?? 0)]
                    if (!up || i) return what
                    const files = Math.min(up, what.files)
                    return { ...what, cloud: { place: os === 'mac' ? 'icloud' : 'one_drive', files, bytes: Math.round((what.bytes * files) / what.files), room: Number(params.get('room') ?? 90_000) * 1_000_000 } }
                  }),
                ),
              1500,
            ),
          )
        }
        case 'portal_accept':
          setTransfers((ts) => ts.map((t) => (t.id === tid && t.phase === 'offered' && t.direction === 'in' ? { ...t, phase: 'running' as const } : t)))
          if (s === 'instant') {
            window.setTimeout(() => setTransfers((ts) => ts.map((t) => (t.id === tid ? { ...transfersFor('done-in', os)[0], elapsedMs: 40 } : t))), 40)
          }
          return null
        case 'plugin:window|close':
          document.body.dataset.closed = ''
          return null
        case 'portal_cancel':
          setTransfers((ts) =>
            ts.flatMap((t) => {
              if (t.id !== tid || !ACTIVE.includes(t.phase)) return [t]
              if (t.phase !== 'running' && t.phase !== 'paused') return []
              const out = t.direction === 'out'
              const failure = out
                ? `You cancelled it. Your files are still on this computer; nothing was saved on ${t.peerName}.`
                : `You cancelled it. What had arrived was removed. The files are still on ${t.peerName}.`
              return [{ ...t, phase: 'cancelled' as const, canSendAgain: out, failure }]
            }),
          )
          return null
        case 'portal_fix_firewall':
          // A moment for the administrator question, then the check passes
          return new Promise((done) =>
            window.setTimeout(() => {
              push({ ...snap, doctor: snap.doctor.filter((c) => c.id !== 'firewall-block') })
              done('Fixed. Windows Firewall allows Ithmo again.')
            }, 1500),
          )
        case 'portal_history':
          return history
        // `&staged=1`: files right-clicked → Send with Ithmo, once
        case 'portal_ready':
          return ready
        case 'portal_keep_ready':
          ready = a.paths as string[]
          return
        case 'portal_take_staged': {
          if (left.length) return left.splice(0)
          if (params.get('staged') !== '1' || stagedTaken) return []
          stagedTaken = true
          const home = os === 'mac' ? '/Users/sam/Desktop/' : 'C:\\Users\\Sam\\Desktop\\'
          return [`${home}Site photos`, `${home}Floor plan.dwg`]
        }
        case 'portal_history_send_again': {
          const e = history.find((h) => h.id === a.id)
          if (!e) throw 'That isn’t in History any more.'
          if (e.direction === 'in') throw 'Only what was sent from here can be sent again.'
          if (!e.canSendAgain) throw 'That was moved or deleted.'
          startSend(e.peerId, e.items.map((i) => ({ ...i, bytes: Math.round(e.bytes / e.items.length), files: 1 })))
          return null
        }
        case 'portal_clear_history':
          history = []
          push({ ...snap, history: [], historyCount: 0 })
          return null
        // History's ✕ (ids) or Clear all (null)
        case 'portal_history_remove': {
          const ids = a.ids as string[] | null
          history = history.filter((h) => ids && !ids.includes(h.id))
          push({ ...snap, history: history.slice(0, 3), historyCount: history.length })
          return null
        }
        case 'portal_send_again':
          if (!snap.transfers.some((t) => t.id === tid && t.direction === 'out' && !ACTIVE.includes(t.phase))) throw 'There’s nothing to send again.'
          setTransfers((ts) => ts.map((t) => (t.id === tid ? { ...t, phase: 'offered' as const, failure: null, canSendAgain: false, bytes: 0 } : t)))
          return null
        case 'portal_decline':
          setTransfers((ts) => ts.filter((t) => t.id !== tid || t.phase !== 'offered' || t.direction !== 'in'))
          return null
        case 'portal_dismiss':
          setTransfers((ts) => ts.filter((t) => t.id !== tid || ACTIVE.includes(t.phase)))
          return null
        case 'portal_shelf_add': {
          const id = shelfId(Math.random().toString(16).slice(2).padEnd(32, '0').slice(0, 32))
          const text = String(a.text)
          // No, as node/shelf.rs says it
          if (!text.trim()) throw 'Nothing to keep: the text is empty.'
          if (new TextEncoder().encode(text).length > 64 * 1024) throw 'Too long for the Shelf (64 KB at most).'
          if (snap.shelf.length >= 200) throw 'The Shelf holds 200 items. Remove one first.'
          const item = { id, name: String(a.name ?? ''), preview: a.private ? null : previewOf(text), private: !!a.private, fromId: snap.me.id, fromName: snap.me.name, mine: true, atMs: Date.now(), stamp: stamp() }
          shelfTexts.set(id, text)
          push({ ...snap, shelf: [item, ...snap.shelf] })
          return null
        }
        case 'portal_shelf_edit': {
          const item = snap.shelf.find((i) => i.id === a.id)
          if (!item) return 'gone' satisfies ShelfEdited
          let [text, lock] = [a.text as string | null, a.private as boolean | null]
          if (typeof text === 'string' && (!text.trim() || new TextEncoder().encode(text).length > 64 * 1024)) throw 'The text must be between 1 byte and 64 KB.'
          // Changed since its page was opened (crates/portal-core/src/shelf.rs, `judge`)
          const seen = a.seen as ShelfSeen | null | undefined
          if (seen) {
            if (text !== null && plainLines(text) === plainLines(seen.text)) text = null
            if (lock === seen.private) lock = null
          }
          if (seen && seen.stamp !== item.stamp) {
            const retyped = plainLines(textOf(item)) !== plainLines(seen.text)
            const here = lock ?? seen.private
            if (text === null) {
              if (lock === false && retyped && item.private) throw 'This was changed on another computer. Look at it again before you take the lock off.'
            } else if (retyped && plainLines(textOf(item)) !== plainLines(text)) {
              const isPrivate = item.private || here
              const mine = { ...item, id: shelfId(Math.random().toString(16).slice(2).padEnd(32, '0').slice(0, 32)), preview: isPrivate ? null : previewOf(text), private: isPrivate, fromId: snap.me.id, fromName: snap.me.name, mine: true, atMs: Date.now(), stamp: stamp(), kept: false }
              shelfTexts.set(mine.id, text)
              push({ ...snap, shelf: [mine, ...snap.shelf] })
              return 'beside' satisfies ShelfEdited
            } else lock = item.private !== seen.private ? item.private || here : here
          }
          const isPrivate = lock ?? item.private
          const says = text ?? textOf(item)
          shelfTexts.set(item.id, says)
          const next = { ...item, name: typeof a.name === 'string' ? a.name : item.name, private: isPrivate, preview: isPrivate ? null : previewOf(says), stamp: stamp() }
          push({ ...snap, shelf: snap.shelf.map((i) => (i.id === item.id ? next : i)) })
          return 'saved' satisfies ShelfEdited
        }
        case 'portal_shelf_remove': {
          const ids = a.ids as string[] | null
          const gone = snap.shelf.filter((i) => !ids || ids.includes(i.id))
          if (gone.length === 0) return null
          removedShelf = gone
          push({ ...snap, shelf: snap.shelf.filter((i) => !gone.includes(i)) })
          return null
        }
        case 'portal_shelf_undo':
          if (!removedShelf.length) throw 'Nothing to undo.'
          push({ ...snap, shelf: [...removedShelf, ...snap.shelf] })
          removedShelf = []
          return null
        case 'portal_shelf_copy':
          if (!snap.shelf.some((i) => i.id === a.id)) throw NOT_ON_SHELF
          return null
        case 'portal_shelf_reveal': {
          const item = snap.shelf.find((i) => i.id === a.id)
          return item ? textOf(item) : null
        }
        case 'portal_set_shelf_share':
          push({ ...snap, peers: snap.peers.map((p) => (p.id === a.peer ? { ...p, shelf: { mine: !!a.on, theirs: !!p.shelf?.theirs, answered: true } } : p)) })
          return null
        case 'portal_shelf_put_received': {
          // As the core does: the text goes on the Shelf (private stays private)
          const clip = snap.clips.find((c) => c.id === Number(a.id))
          if (!clip) throw 'Only text goes on the Shelf, and that item isn’t kept any more.'
          const text = clip.private ? 'sk_test_51Hx3…private' : clipText(clip)
          keepOnShelf({ preview: clip.private ? null : text.slice(0, 80), private: !!clip.private, kept: true }, text)
          return null
        }
        case 'portal_save_clip_image':
          if (!snap.clips.some((c) => c.id === Number(a.id) && c.kind === 'image')) throw 'That image isn’t kept any more.'
          return os === 'mac' ? '/Users/sam/Downloads/Clipboard image.png' : 'C:\\Users\\Sam\\Downloads\\Clipboard image.png'
        case 'portal_unqueue_next': {
          const gone = snap.next.find((n) => n.id === Number(a.id))
          push({ ...snap, next: snap.next.filter((n) => n !== gone) })
          if (gone) countIn(gone.peerId)
          return null
        }
        case 'portal_pause':
          setTransfers((ts) => ts.map((t) => (t.id === tid && (t.phase === 'running' || t.phase === 'paused') ? { ...t, phase: 'paused' as const, shown: t.shown === 'paused_there' ? 'paused_both' : 'paused_here' } : t)))
          return null
        case 'portal_resume':
          setTransfers((ts) =>
            ts.map((t) => {
              if (t.id !== tid || t.phase !== 'paused') return t
              // The other side's pause is still there; a computer that's gone is still gone
              if (t.shown === 'paused_both') return { ...t, shown: 'paused_there' as const }
              const online = snap.peers.some((p) => p.id === t.peerId && p.online)
              return online ? { ...t, phase: 'running' as const, shown: 'moving' as const } : { ...t, shown: 'reconnecting' as const }
            }),
          )
          return null
        // It tries, and nobody is there (`__mock.back()` brings them back)
        case 'portal_try_now': {
          const waits = snap.transfers.filter((t) => t.peerId === a.peerId && ['reconnecting', 'looking', 'asleep', 'closed', 'other_network'].includes(t.shown ?? '') && !t.trying)
          const of = (t: CoreTransfer) => waits.find((w) => w.id === t.id)
          setTransfers((ts) => ts.map((t) => (of(t) ? { ...t, shown: 'reconnecting' as const, trying: true } : t)))
          window.setTimeout(() => setTransfers((ts) => ts.map((t) => (of(t) && t.trying ? { ...t, shown: t.shown === 'reconnecting' ? of(t)!.shown : t.shown, trying: false } : t))), 4000)
          return null
        }
        case 'portal_continue': {
          // What's gone still is: the core says so, and it goes on asking
          const asks = snap.transfers.find((t) => t.id === tid)?.asks
          if (!asks) return null
          if (asks.why === 'gone') throw `“${asks.name}” still isn’t there.`
          setTransfers((ts) => ts.map((t) => (t.id === tid ? { ...t, phase: 'running' as const, shown: 'moving' as const, asks: null } : t)))
          return null
        }
        case 'portal_receive_into': {
          const dir = String(a.dir)
          if (dir.startsWith('/not/there/')) throw `“${lastPart(dir)}” isn’t there any more.`
          if (params.get('dirs') === 'refused') throw `Ithmo isn’t allowed to save in “${lastPart(dir)}”.`
          chosen = dir
          const mode = snap.me.receiveMode
          const moves = (x: CoreTransfer) => x.id === a.transferId && !!x.putAway && !x.putAway.many
          push({
            ...snap,
            me: { ...snap.me, receiveDir: putWhere(mode === 'app_folder' ? mode : 'loose', os, '').dir, receiveChosen: true },
            transfers: snap.transfers.map((x) => (moves(x) ? putThere({ ...x, putAway: { ...x.putAway!, answered: true, loose: lastPart(dir) } }, soMany(x) ? (x.putAway!.together ? 'together' : 'loose') : x.putAway!.chosen, os) : x)),
          })
          return null
        }
        case 'portal_take_off': {
          const t = snap.transfers.find((x) => x.id === tid)
          const ids = a.ids as number[] | null
          const off = (x: { id: number }) => !ids || ids.includes(x.id)
          const { things = [], joined = [] } = t?.added ?? {}
          const gone = [...things, ...joined.filter((x) => x.ends! > t!.bytes)].filter(off)
          if (!t?.added || !gone.length) throw 'That isn’t waiting any more.'
          const left = things.filter((x) => !off(x))
          const stay = joined.filter((x) => !gone.includes(x))
          const sum = (of: typeof things, what: 'bytes' | 'files') => of.reduce((n, i) => n + i[what], 0)
          const names = new Set(gone.map((x) => x.name))
          push({
            ...snap,
            // (on this side they wait as what goes next)
            next: t.direction === 'out' ? snap.next.map((n) => (n.peerId === t.peerId ? { ...n, names: n.names.filter((x) => !names.has(x)) } : n)).filter((n) => n.names.length) : snap.next,
            transfers: snap.transfers.map((x) =>
              x.id !== t.id ? x : { ...x, totalBytes: x.totalBytes - (sum(things, 'bytes') - sum(left, 'bytes')), items: x.items.map((i, at) => (at >= x.items.length - joined.length && names.has(i.name) ? { ...i, off: true } : i)), added: left.length || stay.length ? { ...x.added!, items: left.length, files: sum(left, 'files'), bytes: sum(left, 'bytes'), things: left, joined: stay } : null },
            ),
          })
          return null
        }
        case 'portal_send_the_rest': {
          const t = snap.transfers.find((t) => t.id === tid)
          if (t?.asks?.why !== 'cloud' && !t?.fromCloud?.slow) throw 'It isn’t waiting for that any more.'
          setTransfers((ts) => ts.map((t) => (t.id === tid ? { ...t, phase: 'running' as const, shown: 'moving' as const, asks: null, fromCloud: null } : t)))
          return null
        }
        // Windows' own dialog, asked in the core: the same things, and `&pick=left-out` two more without a path
        case 'portal_pick':
        case 'plugin:dialog|open': {
          const picks = () => {
          const dir = (a.options as { directory?: boolean } | undefined)?.directory
          const home = os === 'mac' ? '/Users/sam' : 'C:\\Users\\Sam'
          const sep = os === 'mac' ? '/' : '\\'
          // Where files go (it begins in the folder it is now): `&dirs=none`: the picker is closed again
          if (dir && (a.options as { defaultPath?: string }).defaultPath) return params.get('dirs') === 'none' ? null : `${home}${sep}Desktop${sep}New arrivals`
          // Mission 10 §10, Ready to send: what the file picker hands back, by `&pick=`
          //   few      two photos
          //   one      one file with a long name (the owner's screenshot)
          //   many     500 photos (no stutter, memory stays small); a number: so many
          //   names    long and odd names: a folder, no type, a shortcut, photos with no thumbnail
          //   folders  four folders
          //   doc      one document; tiny: one picture of 64 px (Mission 12, item 6)
          const pickSet = params.get('pick')
          if (!dir && pickSet === 'few') return [`${home}${sep}Pictures${sep}Harbour at dusk.jpg`, `${home}${sep}Pictures${sep}IMG_2042.jpg`]
          if (!dir && pickSet === 'one')
            return [`${home}${sep}Pictures${sep}black-noisy-background-grainy-gradient-dark-monochrome-wallpaper.png`]
          if (!dir && (pickSet === 'many' || Number(pickSet) > 0))
            return Array.from({ length: Number(pickSet) || 500 }, (_, i) => `${home}${sep}Pictures${sep}Holiday${sep}IMG_${String(i + 1).padStart(4, '0')}.jpg`)
          if (!dir && pickSet === 'names')
            return [
              `${home}${sep}Pictures${sep}A very long photo name that goes on and on 2027.jpg`,
              `${home}${sep}Pictures${sep}IMG_2041.HEIC`,
              `${home}${sep}Pictures${sep}DSC_0044.NEF`,
              `${home}${sep}Pictures${sep}broken-photo.jpg`,
              `${home}${sep}Documents${sep}Budget 2027 final FINAL v3.xlsx`,
              `${home}${sep}Documents${sep}Makefile`,
              `${home}${sep}Documents${sep}index.html`,
              `${home}${sep}Documents${sep}Résumé Q3.pdf`,
              `${home}${sep}Desktop${sep}Shortcut to Notes.lnk`,
              `${home}${sep}Documents${sep}Site photos`,
            ]
          if (!dir && pickSet === 'doc') return [`${home}${sep}Documents${sep}Budget 2027 final FINAL v3.xlsx`]
          if (!dir && pickSet === 'tiny') return [`${home}${sep}Pictures${sep}favicon.png`]
          if (!dir && pickSet === 'folders')
            return [`${home}${sep}Documents${sep}Site photos`, `${home}${sep}Documents${sep}Invoices`, `${home}${sep}Documents${sep}Plans`, `${home}${sep}Desktop${sep}Archive`]
          // `&pick=mixed`: photos and Office files (the owner's Send review)
          if (!dir && params.get('pick') === 'mixed')
            return [
              `${home}${sep}Pictures${sep}Harbour at dusk.jpg`,
              `${home}${sep}Pictures${sep}IMG_2041.HEIC`,
              `${home}${sep}Documents${sep}Budget 2027.xlsx`,
              `${home}${sep}Documents${sep}Proposal.docx`,
              `${home}${sep}Documents${sep}Pitch deck.pptx`,
              `${home}${sep}Documents${sep}Floor plan.dwg`,
            ]
          return dir
            ? [`${home}${sep}Pictures${sep}Site photos`]
            : [`${home}${sep}Documents${sep}Floor plan.dwg`, `${home}${sep}Documents${sep}Résumé Q3.pdf`, `${home}${sep}Desktop${sep}Shortcut to Notes.lnk`]
          }
          const set = params.get('pick')
          if (cmd !== 'portal_pick') return picks()
          left.push(...(picks() ?? []))
          return { leftOut: set === 'left-out' ? 2 : 0, folders: set === 'folders-left' ? 2 : 0 }
        }
        // A small picture of an image on the send list: a drawn landscape
        case 'portal_preview': {
          const name = String(a.path ?? '').split(/[\\/]/).pop() ?? ''
          if (!/\.(jpe?g|png|gif|webp|bmp|heic|heif|tiff?|avif)$/i.test(name)) return null
          return new Promise((done) => window.setTimeout(() => done(mockPreview(name)), 400))
        }
        // Mission 10 §10: a thumbnail for the Ready to send grid. Late and out of order, as the
        // real ones are (three at a time, each its own time), so the layout is tried against it.
        // No thumbnail (null: the tile keeps its type icon): HEIC on Windows, a damaged photo.
        // `&thumbs=late`: after the tiles, however slow the computer is.
        case 'portal_thumbnail': {
          const name = String(a.path ?? '').split(/[\\/]/).pop() ?? ''
          if (!/\.(jpe?g|png|gif|webp|bmp|heic|heif|tiff?|avif)$/i.test(name)) return null
          if (/\.(heic|heif)$/i.test(name) && os === 'win') return null
          if (/broken/i.test(name)) return null
          return new Promise((done) => window.setTimeout(() => done(mockThumbnail(name)), (params.get('thumbs') === 'late' ? 700 : 60) + (hashOf(name) % 240)))
        }
        // Mission 12, item 6: the one picture that stands large in a wide window. The same drawing, as large as a photo;
        // `favicon.png` is as small as its name says, and a frame is no place for it
        case 'portal_picture': {
          const name = String(a.path ?? '').split(/[\\/]/).pop() ?? ''
          if (!/\.(jpe?g|png|gif|webp|bmp|heic|heif|tiff?|avif)$/i.test(name)) return null
          if (/broken/i.test(name) || (/\.(heic|heif)$/i.test(name) && os === 'win')) return null
          const px = /favicon/i.test(name) ? 64 : 1600
          const sized = decodeURIComponent(mockThumbnail(name)).replace(/width='(\d+)' height='(\d+)'/, (_, w: string, h: string) => `width='${px}' height='${Math.round((px * Number(h)) / Number(w))}'`)
          return new Promise((done) => window.setTimeout(() => done(sized.replace(/^(data:[^,]*,)(.*)$/s, (_, type: string, svg: string) => type + encodeURIComponent(svg))), 120))
        }
        case 'plugin:autostart|is_enabled':
          return false
        // A build made on GitHub's computers has the switch; `&autostart=off` shows any other
        // (this Mac's own builds): greyed out, "Not available in this build"
        case 'portal_login_item_available':
          return new URLSearchParams(window.location.search).get('autostart') !== 'off'
        // (not Windows, as far as this goes: the plugin's answer counts)
        case 'portal_login_item_on':
          return null
        case 'portal_update_status':
          return update
        case 'portal_shortcut':
          return shortcut
        case 'portal_tray_pulse':
          return null
        case 'portal_set_shortcut': {
          const want = String(a.shortcut ?? '') || shortcut.default
          if (want.endsWith('+V')) throw 'Another app uses that shortcut, or it can’t be used. Try another.'
          shortcut = { ...shortcut, shortcut: want, error: null }
          return shortcut
        }
        case 'portal_send_clipboard': {
          const asked = a.peerIds as DeviceId[] | null
          const to = clipTargets(asked)
          // (once something else was copied it's no private copy any more: `__mock.copyAgain()`)
          if ((clipKind === 'private' || clipKind === 'picture') && clipCount === 41) return { said: '', files: [], private: { ...(clipApp !== 'none' && { app: clipApp }), count: clipCount, ...(params.has('guessed') && { guessed: clipKind === 'picture' ? ('picture' as const) : ('password' as const) }) } } satisfies CoreClipSent
          if (clipKind === 'files') {
            const dir = os === 'mac' ? '/Users/sam/Desktop/' : 'C:\\Users\\Sam\\Desktop\\'
            return { said: '2 files on the clipboard', files: [`${dir}Floor plan.dwg`, `${dir}Site photos`] } satisfies CoreClipSent
          }
          if (clipKind === 'huge') return { said: `The image is 24 MB, too big for a clipboard, so it’s being sent to ${names(to.map((p) => p.name))} as a file instead (Clipboard image.png).`, files: [] } satisfies CoreClipSent
          const joined = names(to.map((p) => p.name))
          const away = snap.peers.filter((p) => p.paired && asked?.includes(p.id) && !p.online).map((p) => p.name)
          logs.push({ atMs: Date.now(), tag: 'clipboard', text: `Clipboard sent to ${joined}`, detail: 'text, 1.2 KB', tone: null })
          const paste = `Paste it there ${to.length > 1 ? 'as usual' : `with ${os === 'mac' ? 'Ctrl+V' : '⌘V'}`}.`
          const rest = away.length ? ` ${names(away)} ${away.length > 1 ? 'aren’t' : 'isn’t'} connected, so it didn’t go there.` : ''
          return { said: `Sent to ${joined} (text, 1.2 KB). ${paste}${rest}`, files: [] } satisfies CoreClipSent
        }
        case 'portal_send_private': {
          if (Number(a.count) !== clipCount) throw COPIED_SINCE
          const to = clipTargets(null).filter((p) => p.yours !== false)
          return `Sent to ${names(to.map((p) => p.name))} (private text, 1.2 KB). Paste it there with ${os === 'mac' ? 'Ctrl+V' : '⌘V'}. It’s marked private there, so clipboard history leaves it.`
        }
        case 'portal_clip_to_shelf': {
          if (a.count !== null && Number(a.count) !== clipCount) throw COPIED_SINCE
          if (clipKind === 'picture') throw 'Only text goes on the Shelf.'
          const isPrivate = a.count !== null
          keepOnShelf({ preview: isPrivate ? null : 'Meeting moved to 4pm, room 2B', private: isPrivate }, isPrivate ? 'sk_test_51Hx3…private' : 'Meeting moved to 4pm, room 2B')
          return null
        }
        // Its key was pressed; what it came to is said like Send clipboard's answer, if there's anything to say
        case 'portal_note_press':
          return a.does === 'send_anyway' || a.does === 'send_clipboard' ? `Sent to ${main?.name ?? 'Desk PC'} (text, 1.2 KB). Paste it there with ${os === 'mac' ? 'Ctrl+V' : '⌘V'}.` : null
        case 'portal_send_text':
          if (!String(a.text ?? '').trim()) throw 'Type something to send first.'
          clipTargets(a.peerIds as DeviceId[] | null)
          return a.private
            ? `Sent to ${snap.peers[0]?.name ?? 'Desk PC'} (private text, ${String(a.text).length} bytes). Paste it there as usual. It’s marked private there, so clipboard history leaves it.`
            : `Sent to ${snap.peers[0]?.name ?? 'Desk PC'} (text, ${String(a.text).length} bytes). Paste it there as usual.`
        case 'portal_remove_clip':
          push({ ...snap, clips: snap.clips.filter((c) => c.id !== Number(a.id)) })
          return null
        case 'portal_copy_clip':
          if (!snap.clips.some((c) => c.id === Number(a.id))) throw 'That item isn’t kept any more.'
          return null
        case 'portal_clip_read': {
          const clip = snap.clips.find((c) => c.id === Number(a.id) && c.copyable && !c.private)
          if (!clip) throw 'That item isn’t kept any more.'
          const text = clipText(clip)
          return clip.kind === 'image' ? { text: null, picture: copiedPicture(1280) } : { text: text.slice(0, 65_536), picture: null, more: text.length > 65_536 }
        }
        case 'portal_copy_technical_log':
        case 'portal_open_received':
          return null
        case 'portal_save_technical_log': {
          // Stamped like the core: now, in UTC
          const stamp = `${new Date().toISOString().slice(0, 16).replace('T', ' ').replace(':', '-')} UTC`
          return os === 'win' ? `C:\\Users\\Sam\\Downloads\\Ithmo technical log ${stamp}.txt` : `/Users/sam/Downloads/Ithmo technical log ${stamp}.txt`
        }
        // `&report=fails`: there's no room, or Downloads can't be written to; `&report=slow`: a long log, until
        // `__mock.reportEnds()` (or for ten seconds); `&report=slow-fails`: both
        case 'portal_save_report': {
          const [how, full] = [params.get('report') ?? '', 'There’s no room left on this disk.']
          if (how === 'fails') throw full
          const name = `Ithmo report ${new Date().toLocaleDateString('en-GB', { day: 'numeric', month: 'short' })}.txt`
          const path = os === 'win' ? `C:\\Users\\Sam\\Downloads\\${name}` : `/Users/sam/Downloads/${name}`
          if (!how.startsWith('slow')) return path
          return new Promise((done, not) => {
            const ends = () => (how === 'slow' ? done(path) : not(full))
            window.setTimeout(ends, 10_000)
            if (window.__mock) window.__mock.reportEnds = ends
          })
        }
        case 'portal_clear_clips':
          push({ ...snap, clips: [] })
          return null
        case 'portal_update_check':
          pushUpdate({ ...update, state: 'checking' })
          window.setTimeout(() => pushUpdate({ ...updateFor(null), checkedMs: Date.now() }), 1200)
          return null
        case 'portal_writing':
          unkept = !!a.on
          return null
        // (what `copyPrivate` and `&clip=private` have put there says so; `slow` holds the answer back)
        case 'portal_is_private_copy':
          return String(a.text).includes('hunter2')
        case 'portal_draft':
          return draft
        case 'portal_keep_draft':
          draft = a.draft as ShelfDraft
          if (keeps) sessionStorage.setItem(KEPT, JSON.stringify(draft))
          return true
        // (the real one is gone after this)
        case 'portal_quit':
          return null
        case 'portal_text_file':
          return os === 'win' ? `C:\\Users\\Sam\\AppData\\Roaming\\com.ithmo.desktop\\texts-out\\${a.name}.txt` : `/Users/sam/Library/Application Support/com.ithmo.desktop/texts-out/${a.name}.txt`
        case 'portal_update_restart': {
          const running = snap.transfers.find((t) => t.phase === 'running')
          // As the shell's last look before it installs: a note that isn't kept puts it off (updates.rs)
          if (!running && unkept && !a.anyway) {
            pushUpdate({ ...update, state: 'ready', requested: false })
            return null
          }
          pushUpdate(running ? { ...update, state: 'waiting', peer: running.peerName, requested: true } : { ...update, state: 'installing', requested: true })
          return null
        }
        case 'portal_update_later':
          pushUpdate({ ...update, dismissed: true, requested: false, ...(update.state === 'waiting' ? { state: 'ready' } : {}) })
          return null
        default:
          return null
      }
      })
    },
    { shouldMockEvents: true },
  )
  // (now that there's somebody to tell)
  if (params.get('long') === '1') window.__mock?.long()
  if (presses.length) pressInTurn(presses)
}
