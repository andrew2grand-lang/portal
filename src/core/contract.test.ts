/* The UI ↔ Rust contract (beta.2): every command, called the way the
   window calls it, records the exact JSON `invoke` would send. The Rust side
   (src-tauri/tests/contract.rs) puts each through the argument types the
   command declares, with Tauri's own rule for missing keys. A partial
   Settings patch that Rust can't read (beta.1: every patch without
   clearReceiveNote) fails there, not silently in the app.

   The examples are typed against the real functions, so a new command or a
   new Settings field without an example doesn't compile. `UPDATE_CONTRACT=1
   npx vitest run src/core/contract.test.ts` rewrites the fixture. */
import { readFileSync, writeFileSync } from 'node:fs'
import { describe, expect, it, vi } from 'vitest'
import { clipId, deviceId, historyId, nextId, shelfId, transferId } from '../engine/ids'

const calls: { cmd: string; args: unknown }[] = []
const pressed: { key: string; failed: string | null }[] = []
vi.mock('@tauri-apps/api/core', () => ({
  invoke: (cmd: string, args?: unknown) => {
    if (cmd === 'portal_pressed') pressed.push(args as (typeof pressed)[number])
    else calls.push({ cmd, args: args ?? {} })
    return Promise.resolve(null)
  },
}))

const { core } = await import('./bridge')
type Core = typeof core
type SettingsPatch = Parameters<Core['saveSettings']>[0]

const ID = deviceId('a'.repeat(32))
const TID = transferId('0000000000a1b2c3')
const SHELF = shelfId('a'.repeat(32))

/** One partial patch per field, as Settings, the tray and the menus send them */
const oneField: { [K in keyof Required<SettingsPatch>]: SettingsPatch[K][] } = {
  deviceName: ['Desk PC'],
  deviceKind: ['auto', 'laptop', 'desktop'],
  firstRun: ['welcome', 'done'],
  receiveDir: ['/Users/sam/Downloads'],
  skipJunk: [true, false],
  autoUpdate: [true, false],
  testBuilds: [true, false],
  clipboardSync: [true, false],
  sendTo: [[ID], []],
  appearance: ['system', 'light', 'dark'],
  folderPerDevice: [true, false],
  receiveMode: ['loose', 'app_folder', 'numbered'],
  many: ['folder', 'loose'],
  placeAsked: [false, true],
  keepDates: [true, false],
  clearReceiveNote: [true],
  bringForward: [true, false],
  showPopups: [true, false],
  sayNotShared: [true, false],
  edgeLight: [true, false],
}
const patches: SettingsPatch[] = [
  {},
  ...Object.entries(oneField).flatMap(([k, vs]) => (vs as unknown[]).map((v) => ({ [k]: v }) as SettingsPatch)),
  // Several at once, as some call sites do
  { receiveMode: 'app_folder', folderPerDevice: true },
]

/** Every command, with the arguments the window passes */
const examples: { [K in keyof Core]: Parameters<Core[K]>[] } = {
  snapshot: [[]],
  logs: [[]],
  connect: [['192.168.1.20']],
  retry: [[]],
  screen: [['session: in transfer']],
  looking: [[true], [false]],
  pair: [[ID]],
  pairing: [
    [{ type: 'showCode' }],
    [{ type: 'ignore' }],
    [{ type: 'code', code: '048213' }],
    [{ type: 'cancel' }],
    [{ type: 'dismiss' }],
    [{ type: 'allowAgain' }],
  ],
  removePeer: [[ID]],
  renamePeer: [[ID, 'Desk PC']],
  setIncoming: [[ID, 'ask'], [ID, 'always'], [ID, 'never']],
  setConnected: [[ID, true], [ID, false]],
  saveSettings: patches.map((p) => [p]),
  send: [[[ID], ['/Users/sam/Desktop/Site photos', '/Users/sam/Desktop/plan.pdf']]],
  pick: [[]],
  ready: [[]],
  keepReady: [[['/Users/sam/Desktop/plan.pdf']], [[]]],
  describe: [[['/Users/sam/Desktop/plan.pdf']]],
  preview: [['/Users/sam/Desktop/IMG_2041.HEIC']],
  thumbnail: [['/Users/sam/Pictures/Harbour at dusk.jpg']],
  picture: [['/Users/sam/Pictures/Harbour at dusk.jpg']],
  accept: [[TID, false], [TID, true]],
  decline: [[TID]],
  cancel: [[TID]],
  continueTransfer: [[TID]],
  sendTheRest: [[TID]],
  takeOff: [[TID, [4_294_967_297]], [TID, null]],
  receiveInto: [['/Users/sam/Desktop/New arrivals', null], ['/Users/sam/Desktop/New arrivals', TID]],
  pause: [[TID]],
  resume: [[TID]],
  tryNow: [[ID]],
  openFile: [['/Users/sam/Downloads/plan.pdf']],
  sendAgain: [[TID]],
  history: [[]],
  takeStaged: [[]],
  historySendAgain: [[historyId('00000000000000ab')]],
  copyReceived: [[TID]],
  putAway: [[TID, 'loose'], [TID, 'together'], [TID, 'app_folder'], [TID, 'numbered'], [TID, 'apart']],
  clipNotNow: [[ID]],
  historyRemove: [[[historyId('00000000000000ab')]], [null]],
  clearHistory: [[]],
  fixFirewall: [[]],
  dismiss: [[TID]],
  updateStatus: [[]],
  checkUpdates: [[]],
  restartToUpdate: [[false], [true]],
  writing: [[true], [false]],
  draft: [[]],
  isPrivateCopy: [['Milk, eggs']],
  keepDraft: [[{ note: '', changes: [] }], [{ note: 'one\n\ntwo', changes: [{ id: SHELF, text: 'new text', was: { text: 'text', private: false, stamp: 1_766_500_000_000 } }] }]],
  quit: [[]],
  updateLater: [[]],
  sendText: [[[ID], 'hello', false], [undefined, 'sk_test_123', true]],
  sendClipboard: [[[ID]], []],
  sendPrivate: [[7]],
  clipToShelf: [[7], [null]],
  notePress: [[1, 'send_anyway'], [2, 'put_on_shelf'], [3, 'send_as_file'], [4, 'send_clipboard'], [5, 'copy'], [6, 'show'], [7, 'decline'], [8, 'accept'], [9, 'ignore'], [10, 'open']],
  setClipSync: [[ID, true], [ID, false]],
  clipSyncOff: [[]],
  pauseClipSync: [[60], []],
  resumeClipSync: [[]],
  setClipTo: [[ID, 'clipboard'], [ID, 'shelf']],
  copyClip: [[clipId(1)]],
  clipRead: [[clipId(1)]],
  copyTechnicalLog: [[]],
  openReceived: [[]],
  saveTechnicalLog: [[]],
  saveReport: [['Sending to Desk PC was slow: 12 MB/s over Wi-Fi. Since today.', 'Sending to Desk PC was slow: 12 MB/s over Wi-Fi.', true, 60], ['', '', false, -300]],
  clearClips: [[]],
  removeClip: [[clipId(1)]],
  shelfAdd: [['Wi-Fi password', 'correct horse', true], ['', 'text', false]],
  shelfEdit: [[SHELF, 'New name', null], [SHELF, null, 'new text'], [SHELF, null, 'new text', true], [SHELF, null, null, false, { text: 'text', private: true, stamp: 1_766_500_000_000 }]],
  shelfRemove: [[[SHELF]], [null]],
  shelfUndo: [[]],
  shelfCopy: [[SHELF]],
  shelfReveal: [[SHELF]],
  setShelfShare: [[ID, true], [ID, false]],
  setYours: [[ID, true], [ID, false]],
  copyText: [['https://github.com/andrew2grand-lang/ithmo-releases/releases/latest', false], ['hunter2', true]],
  shelfPutReceived: [[clipId(1)]],
  saveClipImage: [[clipId(1), 'Clipboard image 2026-11-24 10.00.00']],
  textFile: [['Note 2026-12-24 07.15.00', 'a long note']],
  unqueueNext: [[nextId(1)]],
  shortcut: [[]],
  setShortcut: [['CommandOrControl+Alt+Shift+C']],
  loginItemAvailable: [[]],
  loginItemOn: [[]],
}

const FIXTURE = 'src-tauri/tests/fixtures/ui-invokes.json'

describe('the UI ↔ Rust contract', () => {
  it('records the exact JSON of every command the window sends', async () => {
    for (const [name, list] of Object.entries(examples) as [keyof Core, unknown[][]][]) {
      for (const args of list) await (core[name] as (...a: unknown[]) => Promise<unknown>)(...args)
    }
    calls.push(...[null, 'It isn’t connected.'].map((failed) => ({ cmd: 'portal_pressed', args: { key: 'send', failed } })))
    const recorded = JSON.stringify(calls, null, 1) + '\n'
    if (process.env.UPDATE_CONTRACT) writeFileSync(FIXTURE, recorded)
    const saved = readFileSync(FIXTURE, 'utf8')
    expect(saved, `${FIXTURE} is out of date: UPDATE_CONTRACT=1 npx vitest run src/core/contract.test.ts`).toBe(recorded)
  })

  it('says in the log which key was pressed, never with what', async () => {
    pressed.length = 0
    await core.shelfAdd('Wi-Fi password', 'correct horse', true)
    await core.snapshot()
    await Promise.resolve()
    expect(pressed).toEqual([{ key: 'shelf add', failed: null }])
  })

  it('covers every command and every Settings field', () => {
    expect(Object.keys(examples).sort()).toEqual(Object.keys(core).sort())
    for (const k of Object.keys(oneField)) expect(patches.some((p) => Object.keys(p).length === 1 && k in p), k).toBe(true)
  })
})
