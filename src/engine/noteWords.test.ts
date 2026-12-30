/* Mission 11 §7.2: every failure text of the window. Each says what happened, what to know or do about it,
   and has a key that does it, or a reason why none can. */
import { readFileSync, readdirSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { clipId, deviceId, historyId, nextId, shelfId, transferId } from './ids'
import { KNOWN, aboutKind, arrivedNote, filesNote, foldersNotAdded, keptBeside, notAdded, notSent, nothingTicked, privateNote, refused, sentWords, startNote } from './noteWords'
import type { CanFail, NoteWords } from './noteWords'
import type { Action, FileItem, NoteDoes, Peer, Session, World } from './types'

const B = deviceId('b'.repeat(32))
const C = deviceId('c'.repeat(32))
const peer = (id: typeof B, name: string, over: Partial<Peer> = {}) => ({ id, name, os: 'Windows', short: 'PC', self: 'this PC', kind: 'pc', paired: true, status: 'connected', incoming: 'ask', yours: true, ...over }) as Peer
const world = (over: Partial<World> = {}): World =>
  ({ ready: true, panel: null, me: { self: 'this Mac' }, peers: [peer(B, 'Desk PC'), peer(C, 'Studio')], target: [B], sessions: [], queue: [], settings: { receiveDir: '/Users/sam/Downloads' }, ...over }) as unknown as World

/** One of every action that can go wrong. (A new one without an example here doesn't compile.) */
const EXAMPLES: { [K in CanFail]: Extract<Action, { type: K }> } = {
  accept: { type: 'accept', id: transferId('01') },
  decline: { type: 'decline', id: transferId('01') },
  cancel: { type: 'cancel', id: transferId('01') },
  continue: { type: 'continue', id: transferId('01') },
  sendTheRest: { type: 'sendTheRest', id: transferId('01') },
  takeOff: { type: 'takeOff', id: transferId('01'), ids: null },
  pause: { type: 'pause', id: transferId('01') },
  resume: { type: 'resume', id: transferId('01') },
  tryNow: { type: 'tryNow', id: B },
  sendAgain: { type: 'sendAgain', id: transferId('01') },
  historySendAgain: { type: 'historySendAgain', id: historyId('01') },
  putAway: { type: 'putAway', id: transferId('01'), place: 'together' },
  dismiss: { type: 'dismiss', id: transferId('01') },
  unqueueNext: { type: 'unqueueNext', id: nextId(1) },
  clipNotNow: { type: 'clipNotNow', id: B },
  setYours: { type: 'setYours', id: B, yours: true },
  copyDownloadLink: { type: 'copyDownloadLink' },
  clearHistory: { type: 'clearHistory' },
  historyRemove: { type: 'historyRemove', ids: [historyId('01')] },
  shelfAdd: { type: 'shelfAdd', name: '', text: 'hello', private: false },
  shelfEdit: { type: 'shelfEdit', id: shelfId('01'), text: 'hello again', private: true, seen: { text: 'hello', private: false, stamp: 1 } },
  shelfRead: { type: 'shelfRead', id: shelfId('01'), answered: () => {} },
  shelfRemove: { type: 'shelfRemove', ids: [shelfId('01')] },
  shelfCopy: { type: 'shelfCopy', id: shelfId('01') },
  shelfReveal: { type: 'shelfReveal', id: shelfId('01') },
  copyPrivate: { type: 'copyPrivate', text: 'hunter2' },
  sendNoteAsFile: { type: 'sendNoteAsFile', text: 'a long note', what: 'note' },
  setShelfShare: { type: 'setShelfShare', id: B, on: true },
  shelfPutReceived: { type: 'shelfPutReceived', id: clipId(1) },
  saveClipImage: { type: 'saveClipImage', id: clipId(1) },
  setTarget: { type: 'setTarget', ids: [B] },
  openPanel: { type: 'openPanel', panel: 'history' },
  pair: { type: 'pair', id: B },
  pairing: { type: 'pairing', action: 'showCode' },
  pairCode: { type: 'pairCode', code: '048213' },
  retrySearch: { type: 'retrySearch' },
  saveSettings: { type: 'saveSettings', patch: { bringForward: true } },
  chooseReceiveDir: { type: 'chooseReceiveDir' },
  openReceived: { type: 'openReceived' },
  setOpenAtLogin: { type: 'setOpenAtLogin', value: true },
  setAppearance: { type: 'setAppearance', value: 'dark' },
  endWelcome: { type: 'endWelcome' },
  showWelcomeAgain: { type: 'showWelcomeAgain' },
  showTipsAgain: { type: 'showTipsAgain' },
  renamePeer: { type: 'renamePeer', id: B, name: 'Office PC' },
  removePeer: { type: 'removePeer', id: B },
  setPeerIncoming: { type: 'setPeerIncoming', id: B, value: 'ask' },
  setConnected: { type: 'setConnected', id: B, value: false },
  pickFiles: { type: 'pickFiles' },
  addPaths: { type: 'addPaths', paths: ['/a/b.jpg'] },
  takeStaged: { type: 'takeStaged' },
  reveal: { type: 'reveal', path: '/Users/sam/Downloads/plan.pdf' },
  openFile: { type: 'openFile', path: '/Users/sam/Downloads/plan.pdf' },
  openUrl: { type: 'openUrl', url: 'https://ithmo.com' },
  sendClipboard: { type: 'sendClipboard', ids: [B] },
  sendText: { type: 'sendText', ids: [B], text: 'hello' },
  removeClip: { type: 'removeClip', id: clipId(1) },
  copyClip: { type: 'copyClip', id: clipId(1) },
  clipRead: { type: 'clipRead', id: clipId(1), answered: () => {} },
  clearClips: { type: 'clearClips' },
  copyTechnicalLog: { type: 'copyTechnicalLog' },
  saveTechnicalLog: { type: 'saveTechnicalLog' },
  saveReport: { type: 'saveReport', what: 'It stopped.', log: true },
  setClipSync: { type: 'setClipSync', id: B, on: true },
  clipSyncOff: { type: 'clipSyncOff' },
  pauseClipSync: { type: 'pauseClipSync' },
  resumeClipSync: { type: 'resumeClipSync' },
  setClipTo: { type: 'setClipTo', id: B, to: 'shelf' },
  checkUpdates: { type: 'checkUpdates' },
  restartToUpdate: { type: 'restartToUpdate' },
  updateLater: { type: 'updateLater' },
}
const actions = Object.values(EXAMPLES) as Action[]
const labels = (n: NoteWords) => n.keys.map((k) => k.label)
const does = (n: NoteWords, label: string): NoteDoes | undefined => n.keys.find((k) => k.label === label)?.does
const said = (a: Action, why?: string, w = world(), side: 'mac' | 'win' = 'mac') => refused(a, why, w, side)

/** The core's own sentences, from its source: "Desk PC isn’t connected right now." with X for what's filled in */
const rust = ['crates/portal-core/src/node/', 'crates/portal-core/src/', 'src-tauri/src/'].flatMap((dir) => readdirSync(dir).filter((f) => f.endsWith('.rs')).map((f) => readFileSync(dir + f, 'utf8')))
const sentences = rust.flatMap((text) => [...text.matchAll(/"((?:[^"\\\n]|\\.)*)"/g)].map((m) => m[1].replace(/\{[^}]*\}/g, '7')))

/** What the core really answers to each, beside what's technical */
const ANSWERS: [Action, string[]][] = [
  [EXAMPLES.sendClipboard, ['Desk PC isn’t connected right now.', 'None of them is connected right now: Desk PC and Studio.', 'Pair with your other computer first.', 'The clipboard is empty. Copy something first.', 'Another app is using the clipboard right now. Try again in a moment.', 'Files are on the clipboard, but they couldn’t be read. Drop them on the window instead.']],
  [EXAMPLES.copyClip, ['That item isn’t kept any more.']],
  [EXAMPLES.clipRead, ['That item isn’t kept any more.']],
  [EXAMPLES.saveClipImage, ['That image isn’t kept any more.']],
  [EXAMPLES.shelfAdd, ['The Shelf holds 200 items. Remove one first.', 'Too long for the Shelf (64 KB at most).']],
  [EXAMPLES.shelfPutReceived, ['Only text goes on the Shelf, and that item isn’t kept any more.', 'The Shelf holds 200 items. Remove one first.', 'Too long for the Shelf (64 KB at most).']],
  [EXAMPLES.shelfEdit, ['This was changed on another computer. Look at it again before you take the lock off.', 'The text must be between 1 byte and 64 KB.', 'The Shelf holds 200 items. Remove one first.']],
  [EXAMPLES.shelfRead, ['That item isn’t on the Shelf any more.']],
  [EXAMPLES.shelfCopy, ['That item isn’t on the Shelf any more.']],
  [EXAMPLES.pair, ['That device isn’t nearby any more.', 'Desk PC isn’t reachable right now.', 'Finish the pairing that’s in progress first.']],
  [EXAMPLES.pairCode, ['Type the 6 digits shown on Desk PC.']],
  [EXAMPLES.openFile, ['It isn’t in Downloads any more. It may have been moved or deleted.', 'That file can’t be opened from here.']],
  [EXAMPLES.continue, ['“plan.pdf” still isn’t there.']],
  [EXAMPLES.putAway, ['That isn’t here any more.', 'That can’t be chosen here.']],
  [EXAMPLES.sendAgain, ['There’s nothing to send again.', 'Desk PC isn’t connected right now.']],
  [EXAMPLES.historySendAgain, ['That isn’t in History any more.', 'That was moved or deleted.', 'Desk PC isn’t paired any more.']],
]
/** Every note this file can make, for the rules about words */
const every: [string, NoteWords][] = [
  ...[...actions.map((a): [Action, undefined[]] => [a, [undefined]]), ...ANSWERS].flatMap(([a, whys]) =>
    whys.flatMap((why) => (['mac', 'win'] as const).map((side): [string, NoteWords] => [`${a.type} · ${why ?? 'technical'} · ${side}`, said(a, why, world(), side)])),
  ),
  ...['Tor Browser', 'KeePassXC', undefined].map((app): [string, NoteWords] => [`private · ${app}`, privateNote(app, 41)]),
  ...['Google Chrome', undefined].map((app): [string, NoteWords] => [`may be a password · ${app}`, privateNote(app, 41, 'password')]),
  ['kept beside', keptBeside],
  ['files', filesNote('2 files on the clipboard', ['/a', '/b'], world())],
  ['nothing ticked', nothingTicked],
  ['not added', notAdded(1)],
  ['not added, several', notAdded(12)],
  ['a folder not added', foldersNotAdded(1)],
  ['folders not added', foldersNotAdded(12)],
  ['folders that may be missing', foldersNotAdded(null)],
  ['start', startNote(true)],
  ['start, in part', startNote(false)],
  ...[
    [{ id: B, why: 'Desk PC isn’t connected right now.' }],
    [{ id: B, why: 'Desk PC isn’t connected right now.' }, { id: C, why: 'Studio isn’t connected right now.' }],
    [{ id: B, why: 'Pair with Desk PC first. Unpaired devices can’t receive files.' }],
    [{ id: B, why: 'Disconnected from Desk PC. Press Connect to send to it again.' }],
    [{ id: B, why: undefined }],
  ].map((r, i): [string, NoteWords] => [`not sent ${i}`, notSent(r, ['/a'], false, world())]),
]

describe('every failure in the window', () => {
  it('says what happened in a few words, without a full stop', () => {
    for (const [name, n] of every) {
      const title = [n.title.name, n.title.words].filter(Boolean).join(' ')
      expect(title, name).toMatch(/^[\p{Lu}“\d][^.!]*$/u)
      expect(title.length, `${name}: ${title}`).toBeLessThanOrEqual(42)
    }
  })
  it('says what to know or do in one or two short sentences', () => {
    for (const [name, n] of every) {
      expect(n.line, name).toMatch(/^[\p{Lu}“\d].*[.?]$/u)
      expect(n.line.length, `${name}: ${n.line}`).toBeLessThanOrEqual(120)
      expect(n.line.split(/[.?](?: |$)/).filter(Boolean).length, `${name}: ${n.line}`).toBeLessThanOrEqual(3)
    }
  })
  it('blames nobody, and knows no technical words', () => {
    for (const [name, n] of every) {
      const text = `${n.title.words} ${n.line} ${labels(n).join(' ')}`
      expect(text, name).not.toMatch(/\b(error|fail\w*|invalid|unable|oops|sorry|please|must|device|devices|os error|args|null|undefined)\b/i)
      expect(text, `${name}: straight quotes`).not.toMatch(/['"]/)
      expect(text, name).not.toMatch(/  |\.\./)
    }
  })
  it('has at most two keys, and the title doesn’t say what the line says', () => {
    for (const [name, n] of every) {
      expect(n.keys.length, name).toBeLessThanOrEqual(2)
      expect(n.line.replace(/\.$/, ''), name).not.toBe(n.title.words)
      for (const l of labels(n)) expect(l.length, `${name}: ${l}`).toBeLessThanOrEqual(21)
    }
  })
  it('has a key that helps, whenever something technical went wrong', () => {
    // Open at login is only ever turned on by its own switch (CLAUDE.md, "This Mac"): no key here does it
    const none = actions.filter((a) => said(a).keys.length === 0).map((a) => a.type)
    expect(none).toEqual(['setOpenAtLogin'])
  })
  it('has no Try again where the core’s answer will be the same', () => {
    for (const [a, why] of [[EXAMPLES.putAway, 'That can’t be chosen here.'], [EXAMPLES.pairCode, 'Type the 6 digits shown on Desk PC.'], [EXAMPLES.pair, 'Finish the pairing that’s in progress first.'], [EXAMPLES.copyClip, 'That item isn’t kept any more.']] as [Action, string][])
      expect(labels(said(a, why)), why).toEqual([])
  })
  it('Try again does the same thing once more', () => {
    for (const a of actions) {
      const again = does(said(a), 'Try again')
      if (again) expect(again, a.type).toEqual(a)
    }
  })
  it('no key turns Open at login on, or names it', () => {
    for (const [name, n] of every) {
      expect(n.keys.map((k) => k.does.type), name).not.toContain('setOpenAtLogin')
      expect(`${n.title.words} ${n.line}`, name).not.toMatch(/log ?in/i)
    }
  })
  it('knows what each is about, so that doing it again takes the note away', () => {
    for (const a of actions) expect(said(a).kind, a.type).toBe(aboutKind(a))
  })
})

describe('the core’s sentences that something helps with', () => {
  it.each(Object.entries(KNOWN))('%s: the core still says it', (_, pattern) => {
    expect(sentences.some((s) => pattern.test(s))).toBe(true)
  })
  it('the answers listed here are the core’s own', () => {
    const plain = (t: string) => t.replace(/“[^”]*”/g, '“7”').replace(/Desk PC and Studio|Desk PC|\bDownloads\b|\b200\b/g, '7')
    expect(ANSWERS.flatMap(([, whys]) => whys).filter((why) => !sentences.includes(plain(why)))).toEqual([])
  })
  it('any other sentence of the core is shown as it is', () => {
    expect(said(EXAMPLES.continue, '“plan.pdf” still isn’t there.')).toMatchObject({ title: { words: 'The transfer can’t go on yet' }, line: '“plan.pdf” still isn’t there.' })
  })
})

describe('Send clipboard', () => {
  const away = 'Desk PC isn’t connected right now.'
  it('a private copy: by which app, and the two ways on (the brief’s own words)', () => {
    const n = privateNote('Tor Browser', 41)
    expect(n.title.words).toBe('Not sent: it’s marked private')
    expect(n.line).toBe('“Tor Browser” asks other apps not to share what you copy there. Password managers do the same.')
    expect(n.keys).toEqual([
      { label: 'Put on Shelf', does: { type: 'clipToShelf', count: 41 } },
      { label: 'Send anyway', does: { type: 'sendPrivate', count: 41 } },
    ])
    expect(n.icon).toBe('lock')
    expect(privateNote(undefined, 41).line).toMatch(/^The app you copied this from asks other apps not to share what you copy there\./)
  })
  // Mission 12, item 24: Chrome marks nothing there, so nothing is said of Chrome that isn’t so
  it('what may be a password from a browser: why it stayed, and the same two ways on', () => {
    const n = privateNote('Google Chrome', 41, 'password')
    expect(n.title.words).toBe('Not sent: it may be a password')
    expect(n.line).toBe('You copied it in Google Chrome itself, not on a web page.')
    expect(labels(n)).toEqual(['Put on Shelf', 'Send anyway'])
    expect(does(n, 'Send anyway')).toEqual({ type: 'sendPrivate', count: 41 })
    // The first walk on a Mac: it said so of what a terminal had copied, and nobody knew
    expect(privateNote(undefined, 41, 'password').line).toBe('Ithmo didn’t see where it was copied.')
  })
  // The review of the whole: Firefox names no page for "Copy email address" on a web page, and a picture is no password
  it('what isn’t known of a copy, or isn’t so, isn’t said', () => {
    const unsaid = privateNote('Firefox', 41, 'unsaid')
    expect([unsaid.title.words, unsaid.line]).toEqual(['Not sent: it may be a password', '“Firefox” doesn’t say where it was copied.'])
    const picture = privateNote('Edge', 41, 'picture')
    expect([picture.title.words, picture.line]).toEqual(['Not sent: it may be private', 'It’s a picture from Edge itself, not from a web page.'])
    expect(does(picture, 'Send anyway')).toEqual({ type: 'sendPrivate', count: 41 })
  })
  it('a password manager isn’t compared with password managers', () => {
    for (const app of ['KeePassXC', 'KeePass', 'Enpass', 'Bitwarden', '1Password', 'LastPass', 'Dashlane', 'Proton Pass', 'Passwords', 'Keychain Access']) expect(privateNote(app, 1).line, app).toBe(`“${app}” asks other apps not to share what you copy there.`)
  })
  it('nobody there: it can wait on the Shelf, if that computer is yours', () => {
    const n = said(EXAMPLES.sendClipboard, away)
    expect(n.line).toBe('Desk PC isn’t connected right now. Put it on the Shelf for when it’s back.')
    expect(labels(n)).toEqual(['Try again', 'Put on Shelf'])
    expect(does(n, 'Put on Shelf')).toEqual({ type: 'clipToShelf', count: null })
    // Somebody else's computer has no part in the Shelf
    const theirs = said(EXAMPLES.sendClipboard, away, world({ peers: [peer(B, 'Desk PC', { yours: false })] }))
    expect(labels(theirs)).toEqual(['Try again'])
    expect(theirs.line).toBe('Desk PC isn’t connected right now. Is Ithmo open there?')
  })
  it('an empty clipboard has no key: only copying something helps', () => {
    expect(said(EXAMPLES.sendClipboard, 'The clipboard is empty. Copy something first.')).toMatchObject({ title: { words: 'The clipboard is empty' }, keys: [] })
  })
  it('files on it: one key sends them', () => {
    const n = filesNote('2 files on the clipboard', ['/a', '/b'], world())
    expect([n.title.words, n.line]).toEqual(['2 files on the clipboard', 'Send them to Desk PC?'])
    expect(does(n, 'Send them')).toEqual({ type: 'sendPaths', paths: ['/a', '/b'] })
    expect(labels(filesNote('1 file on the clipboard', ['/a'], world()))).toEqual(['Send it'])
    expect(n.failed).toBe(false)
  })
})

describe('what Send clipboard answers when it went well', () => {
  it('is short; how to paste it is said where there’s room', () => {
    expect(sentWords('Sent to Desk PC (text, 1.2 KB). Paste it there with Ctrl+V.', world())).toEqual({ said: { text: 'Sent to Desk PC', more: 'Paste it there with Ctrl+V.' } })
    expect(sentWords('Sent to Desk PC (2) and Studio (an image, 24 MB). Paste it there as usual.', world())).toEqual({ said: { text: 'Sent to Desk PC (2) and Studio', more: 'Paste it there as usual.' } })
  })
  it('a private one says that it’s private there as well', () => {
    expect(sentWords('Sent to Desk PC (private text, 1.2 KB). Paste it there with Ctrl+V. It’s marked private there, so clipboard history leaves it.', world())).toEqual({ said: { text: 'Sent to Desk PC', more: 'It’s marked private there too.' } })
  })
  it('not everywhere: that’s a note, with what helps', () => {
    const { note } = sentWords('Sent to Desk PC (text, 1.2 KB). Paste it there with Ctrl+V. Studio isn’t connected, so it didn’t go there.', world({ peers: [peer(B, 'Desk PC'), peer(C, 'Studio', { status: 'unreachable' })] })) as { note: NoteWords }
    expect([note.title.words, note.line]).toEqual(['Sent to Desk PC', 'Studio isn’t connected, so it didn’t go there. Put it on the Shelf for when it’s back.'])
    expect(note.keys).toEqual([{ label: 'Put on Shelf', does: { type: 'clipToShelf', count: null } }])
  })
  it('too big for a clipboard: it goes as a file', () => {
    expect(sentWords('The image is 24 MB, too big for a clipboard, so it’s being sent to Desk PC as a file instead (Clipboard image.png).', world())).toEqual({ said: { text: 'It’s going to Desk PC as a file', more: 'It’s too big for a clipboard.' } })
  })
  it('anything else is said as it is', () => {
    expect(sentWords('Done. All is well.', world())).toEqual({ said: { text: 'Done', more: 'All is well.' } })
    expect(sentWords('Sending', world())).toEqual({ said: { text: 'Sending' } })
  })
})

describe('files that weren’t sent', () => {
  const why = (name: string) => `${name} isn’t connected right now.`
  it('names who didn’t get them, and tries again with those only: the others have them already', () => {
    const n = notSent([{ id: C, why: why('Studio') }], ['/a', '/b'], false, world())
    expect([n.title.words, n.line]).toEqual(['Not sent to Studio', 'It isn’t connected right now. Open Ithmo there, then try again.'])
    expect(does(n, 'Try again')).toEqual({ type: 'sendPaths', paths: ['/a', '/b'], to: [C] })
  })
  it('nothing has started: the list is still there, and goes as it is', () => {
    expect(does(notSent([{ id: B, why: why('Desk PC') }], ['/a'], true, world()), 'Try again')).toEqual({ type: 'sendQueue' })
  })
  it('several', () => {
    const n = notSent([{ id: B, why: why('Desk PC') }, { id: C, why: why('Studio') }], ['/a'], false, world())
    expect([n.title.words, n.line]).toEqual(['Not sent to Desk PC and Studio', 'They aren’t connected right now. Open Ithmo there, then try again.'])
  })
  it('one that isn’t paired any more, and one that was disconnected here, have their own key', () => {
    const pair = notSent([{ id: B, why: 'Pair with Desk PC first. Unpaired devices can’t receive files.' }], ['/a'], false, world())
    expect(pair.keys).toEqual([{ label: 'Pair…', does: { type: 'pair', id: B } }])
    const connect = notSent([{ id: B, why: 'Disconnected from Desk PC. Press Connect to send to it again.' }], ['/a'], false, world())
    expect(connect.keys).toEqual([{ label: 'Connect', does: { type: 'setConnected', id: B, value: true } }])
  })
})

describe('one thing after another', () => {
  it('a lock that doesn’t come off a text nobody here has read: it says why, and trying again wouldn’t help', () => {
    const n = said(EXAMPLES.shelfEdit, 'This was changed on another computer. Look at it again before you take the lock off.')
    expect(n).toMatchObject({ title: { words: 'Not saved on the Shelf' }, line: expect.stringMatching(/^This was changed on another computer/), keys: [] })
  })
  it('the Shelf is full: from Clipboard, one key opens it; on the Shelf itself it’s there already', () => {
    const full = 'The Shelf holds 200 items. Remove one first.'
    expect(does(said(EXAMPLES.shelfPutReceived, full, world({ panel: 'clipboard' })), 'Open the Shelf')).toEqual({ type: 'openPanel', panel: 'shelf' })
    expect(said(EXAMPLES.shelfAdd, full, world({ panel: 'shelf' })).keys).toEqual([])
    expect(said(EXAMPLES.shelfAdd, full).line).toBe('It holds 200 items. Remove one, then keep this.')
  })
  it('a file that isn’t there: its folder opens; one that can’t be opened from here is shown there', () => {
    expect(does(said(EXAMPLES.openFile, 'It isn’t in Downloads any more. It may have been moved or deleted.'), 'Open the folder')).toEqual({ type: 'openReceived' })
    expect(labels(said(EXAMPLES.openFile, 'That file can’t be opened from here.'))).toEqual(['Show in Finder'])
    expect(labels(said(EXAMPLES.openFile, 'That file can’t be opened from here.', world(), 'win'))).toEqual(['Show in File Explorer'])
  })
  it('the folder that doesn’t open can be chosen anew where it’s set', () => {
    expect(does(said(EXAMPLES.openReceived), 'Open Settings')).toEqual({ type: 'openPanel', panel: 'settings', topic: 'received' })
  })
  it('a computer that isn’t nearby any more is looked for', () => {
    expect(does(said(EXAMPLES.pair, 'That device isn’t nearby any more.'), 'Look again')).toEqual({ type: 'retrySearch' })
  })
  it('the technical log can go the other way', () => {
    expect(does(said(EXAMPLES.copyTechnicalLog), 'Save it instead')).toEqual({ type: 'saveTechnicalLog' })
    expect(does(said(EXAMPLES.saveTechnicalLog), 'Copy it instead')).toEqual({ type: 'copyTechnicalLog' })
  })
  it('names the computer and the folder it’s about', () => {
    expect(said(EXAMPLES.removePeer).title.words).toBe('Desk PC wasn’t removed')
    expect(said(EXAMPLES.renamePeer).line).toBe('It’s still called Desk PC.')
    expect(said(EXAMPLES.chooseReceiveDir).line).toBe('Files still go to Downloads.')
  })
})

describe('“… arrived”, with Show', () => {
  const file = (name: string, kind: FileItem['kind'] = 'file') => ({ name, kind, bytes: 1 }) as FileItem
  const came = (items: FileItem[], over: Partial<Session> = {}, before?: { items: number; bytes: number }) =>
    arrivedNote({ id: transferId('01'), peer: B, direction: 'in', phase: 'done', payload: { items, totalBytes: 1, before }, ...over } as Session, world())
  it('names one, counts several, and says from whom', () => {
    expect(came([file('plan.pdf')])).toMatchObject({ title: { name: 'plan.pdf', words: 'arrived' }, line: 'From Desk PC', icon: 'file' })
    expect(came([file('Site photos', 'folder')]).icon).toBe('folder')
    expect(came([file('a.jpg'), file('b.jpg')]).title).toEqual({ words: '2 items arrived' })
  })
  it('counts all parts of a send, as Received does', () => {
    expect(came([file('last.pdf')], {}, { items: 2, bytes: 5 }).title).toEqual({ words: '3 items arrived' })
  })
  // (the review of the whole: "27 items arrived", and then Show said "Received 25 of 27")
  it('what didn’t come isn’t counted as arrived: in the pop-up’s words (news.rs)', () => {
    const missed = (names: string[], of: number) => ({ missed: { files: names.length, of, items: names.map((path) => ({ path, why: '' })) } })
    const all = Array.from({ length: 27 }, (_, i) => file(`IMG_${i}.jpg`))
    expect(came(all, missed(['Trip/IMG_2042.heic', 'IMG_2043.heic'], 27))).toMatchObject({ title: { words: '25 of 27 arrived' }, line: '2 didn’t come: IMG_2042.heic and 1 more' })
    expect(came([file('plan.pdf')], missed(['notes.txt'], 2))).toMatchObject({ title: { words: '1 of 2 arrived' }, line: '1 didn’t come: notes.txt' })
  })
})
