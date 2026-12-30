/* What the note in the window says (Mission 11 §7.2): every failure of the window's own, each with what
   happened, what to know or do about it, and a key that does it. Short, plain, nobody's fault. The core's own
   sentences are shown as they are, but for the few that something here helps with (`KNOWN`). What's technical
   isn't said: it's in Details. (The core's messages have their words from the core: core/messages.ts.) */
import { APP_NAME } from '../platform'
import { goTo, revealLabel } from '../window/stage/where'
import type { DeviceId } from './ids'
import type { Action, Missed, Note, NoteDoes, NoteKey, Said, Session, Side, World } from './types'
import { targets } from './views'
import { itemCount, names } from './words'

/** A note's words, before it has a number */
export type NoteWords = Omit<Note, 'id'>

/** The actions that ask the core or the system for something, so that they can go wrong. (Not here: what has its
    own place for that, on its field or on its screen: Type its address, the shortcut, the firewall's Fix it, Copy on
    Received; and a picture that can't be made, whose icon just stays.) */
export type CanFail = Exclude<
  Action['type'],
  | 'showReceived' | 'sayArrived' | 'setMode' | 'dev' | 'unqueue' | 'clearQueue' | 'recentRemove' | 'ownerSkip' | 'shelfHide' | 'chooseTargetShown' | 'noteKey' | 'noteClose' | 'startAgain' | 'openReport' | 'closeReport'
  // (that's `reveal`, once the sheet is closed)
  | 'showReport'
  | 'connect' | 'setShortcut' | 'fixFirewall' | 'copyReceived' | 'preview'
  // (which computers didn't get them, and why: `notSent`)
  | 'sendQueue' | 'sendPaths'
>

/** The core's sentences that something here helps with (noteWords.test.ts finds each in the core's source) */
export const KNOWN = {
  /** "Desk PC isn’t connected right now.", "None of them is connected right now: A and B." */
  away: /^.+ (?:isn’t|is) connected right now[.:]/,
  noComputer: /^Pair with your other computer first\.$/,
  notPaired: /^Pair with .+ first\. /,
  disconnected: /^Disconnected from .+\. Press Connect/,
  empty: /^The clipboard is empty\./,
  noFiles: /^Files are on the clipboard, but they couldn’t be read\./,
  goneFromRecent: /^That item isn’t kept any more\.$/,
  goneFromShelf: /^That item isn’t on the Shelf any more\.$/,
  goneImage: /^That image isn’t kept any more\.$/,
  onlyText: /^Only text goes on the Shelf/,
  shelfFull: /^The Shelf holds \d+ items\./,
  /** The lock would have come off a text that nobody here has read */
  shelfUnread: /^This was changed on another computer\. Look at it again/,
  shelfTooLong: /^(?:Too long for the Shelf|The text must be between)/,
  notNearby: /^That device isn’t nearby any more\.$/,
  notReachable: /^.+ isn’t reachable right now\.$/,
  onlyFromFolder: /^That file can’t be opened from here\.$/,
  moved: / any more\. (?:It|They) may have been moved or deleted\.$/,
  noMoreAgain: /^There’s nothing to send again\.$/,
} satisfies Record<string, RegExp>
const is = (what: keyof typeof KNOWN, said: string | undefined): said is string => !!said && KNOWN[what].test(said)

/** What a note is about (`Note.kind`): the window's own, beside the core's kinds */
type About = 'clipboard' | 'shelf' | 'send' | 'transfer' | 'setting' | 'computer' | 'pairing' | 'folder' | 'files' | 'history' | 'update' | 'log' | 'start'

const key = (label: string, does: NoteDoes): NoteKey => ({ label, does })
const openPanel = (panel: 'settings' | 'shelf' | 'add', topic?: string): Action => ({ type: 'openPanel', panel, ...(topic && { topic }) })
const failed = (kind: About, title: string, line: string, keys: NoteKey[] = []): NoteWords => ({ kind, icon: 'warn', title: { words: title }, line, keys, failed: true })

/** What happened and what to know about it (the core's own sentence, if it has one, takes the line's place), with
    Try again: the same thing once more */
type Plain = [about: About, title: string, line: string]
/** An action's words: plain ones, or by what was asked for and what the core said to it */
type Row<A> = Plain | ((a: A, said: string | undefined, w: World, side: Side) => NoteWords | Plain)
const again = (a: Action) => key('Try again', a)
const SAVED = 'It’s as it was before.'
const setting: Plain = ['setting', 'That setting wasn’t saved', SAVED]
const CLIPBOARD_BUSY = 'Another app may be using the clipboard.'

/** The Shelf refused some text: what's full or too long is so whatever is tried again */
function shelfRefused(said: string | undefined, w: World): NoteWords | undefined {
  if (is('shelfFull', said)) return failed('shelf', 'The Shelf is full', `It holds ${/\d+/.exec(said)?.[0]} items. Remove one, then keep this.`, w.panel === 'shelf' ? [] : [key('Open the Shelf', openPanel('shelf'))])
  if (is('shelfTooLong', said)) return failed('shelf', 'Too long for the Shelf', 'It takes up to 64 KB of text.')
}

/** What's on the clipboard can wait there for a computer that's away: so many are */
const onShelf = (away: number) => `Put it on the Shelf for when ${away > 1 ? 'they’re' : 'it’s'} back.`
const PUT_ON_SHELF = key('Put on Shelf', { type: 'clipToShelf', count: null })

/** Send clipboard, or text, that didn't go */
function clipRefused(a: Extract<Action, { type: 'sendClipboard' | 'sendText' }>, said: string | undefined, w: World): NoteWords {
  const not = 'Clipboard not sent'
  if (is('noComputer', said)) return failed('clipboard', not, 'There’s no other computer yet. Pair one first.', [key('Pair…', openPanel('add'))])
  if (is('empty', said)) return failed('clipboard', 'The clipboard is empty', 'Copy something first, then press Send clipboard.')
  if (is('noFiles', said)) return failed('clipboard', 'Those files couldn’t be read', 'Drop them on the window, or choose them here.', [key('Add files', { type: 'pickFiles' })])
  if (is('away', said)) {
    const asked = w.peers.filter((p) => p.paired && (a.ids?.length ? a.ids : w.target).includes(p.id))
    // (it reaches a person's own computers only)
    if (asked.some((p) => p.yours)) return failed('clipboard', not, `${said} ${onShelf(asked.length)}`, [again(a), PUT_ON_SHELF])
    return failed('clipboard', not, `${said} Is ${APP_NAME} open there?`, [again(a)])
  }
  return failed('clipboard', not, said ?? 'It’s still on the clipboard here.', [again(a)])
}

/** Windows: marked in the file dialog, and there's no path to them (a phone's folder, say) */
export const notAdded = (n: number): NoteWords =>
  failed('files', n === 1 ? '1 item wasn’t added' : `${n} items weren’t added`, `${n === 1 ? 'It isn’t' : 'They aren’t'} on a disk of this PC. Copy ${n === 1 ? 'it' : 'them'} there first.`)

/** Windows: folders were marked in the file dialog, and something else was typed: only that was added. null: Windows
    didn't say what was marked */
export const foldersNotAdded = (n: number | null): NoteWords =>
  failed(
    'files',
    n === null ? 'Folders may be missing' : n === 1 ? '1 folder wasn’t added' : `${n} folders weren’t added`,
    n === null ? 'Windows didn’t say what was marked. Add folders here.' : `What you typed was added. Add ${n === 1 ? 'the folder' : 'the folders'} here.`,
    [key('Add folder', { type: 'pickFiles', folders: true })],
  )

const nameOf = (w: World, id: DeviceId) => w.peers.find((p) => p.id === id)?.name ?? 'That computer'

const logNotSaved = (a: Action, said: string | undefined) =>
  failed('log', 'The technical log wasn’t saved', said ?? 'It couldn’t be written to Downloads.', [key('Copy it instead', { type: 'copyTechnicalLog' }), again(a)])

/** (the core has let go of the one that stopped by then: there's nothing to press again) */
function notSentAgain(_: Action, said: string | undefined): NoteWords {
  const line = is('away', said) ? `${said} Add the files again when it’s back.` : said && !is('noMoreAgain', said) ? said : 'Add the files again.'
  return failed('send', 'It wasn’t sent again', line, [key('Add files', { type: 'pickFiles' })])
}

const WORDS: { [K in CanFail]: Row<Extract<Action, { type: K }>> } = {
  // A transfer
  accept: ['transfer', 'The files weren’t accepted', 'They’re still waiting for your answer.'],
  decline: ['transfer', 'The files weren’t declined', 'They’re still waiting for your answer.'],
  cancel: ['transfer', 'The transfer wasn’t cancelled', 'It goes on for now.'],
  pause: ['transfer', 'The transfer isn’t paused', 'It goes on for now.'],
  resume: ['transfer', 'The transfer didn’t resume', 'It’s still paused. Nothing is lost.'],
  continue: ['transfer', 'The transfer can’t go on yet', 'Nothing is lost.'],
  tryNow: ['transfer', 'That wasn’t tried', 'It’s tried again by itself.'],
  sendTheRest: ['transfer', 'The rest wasn’t sent', 'Nothing is lost.'],
  takeOff: ['transfer', 'Nothing was taken off', 'It may be there already.'],
  dismiss: ['transfer', 'That’s still on the screen', 'It couldn’t be put away.'],
  putAway: (a, said) => failed('transfer', 'Nothing was moved', said ?? 'The files are where they were.', said ? [] : [again(a)]),
  unqueueNext: ['transfer', 'That still goes next', 'It couldn’t be taken off.'],
  sendAgain: notSentAgain,
  historySendAgain: notSentAgain,

  // Files to send
  pickFiles: (a) => ['files', `The ${a.folders ? 'folder' : 'file'} picker didn’t open`, 'You can also drop them on the window.'],
  addPaths: ['files', 'What you added couldn’t be read', 'It isn’t on the list.'],
  takeStaged: ['files', 'The files weren’t picked up', 'They’re where they were. You can also drop them on the window.'],

  // The clipboard
  sendClipboard: clipRefused,
  sendText: clipRefused,
  copyClip: (_, said) => (is('goneFromRecent', said) ? failed('clipboard', 'That isn’t in Recent any more', 'It keeps the last 7 things, each for a day.') : ['clipboard', 'Not copied', CLIPBOARD_BUSY]),
  clipRead: (_, said) => (is('goneFromRecent', said) ? failed('clipboard', 'That isn’t in Recent any more', 'It keeps the last 7 things, each for a day.') : ['clipboard', 'That couldn’t be opened', 'It’s still in Recent.']),
  copyDownloadLink: ['clipboard', 'The link wasn’t copied', CLIPBOARD_BUSY],
  removeClip: ['clipboard', 'That’s still in Recent', 'It couldn’t be removed.'],
  clearClips: ['clipboard', 'Recent wasn’t cleared', 'It’s all still there.'],
  saveClipImage: (_, said) => (is('goneImage', said) ? failed('clipboard', 'The picture wasn’t saved', 'It isn’t in Recent any more.') : ['clipboard', 'The picture wasn’t saved', 'It’s still in Recent.']),

  // The Shelf
  shelfAdd: (_, said, w) => shelfRefused(said, w) ?? ['shelf', 'Not kept on the Shelf', 'Nothing was saved.'],
  shelfPutReceived: (_, said, w) =>
    is('onlyText', said) ? failed('shelf', 'Not kept on the Shelf', 'Only text goes there, and only while it’s in Recent.') : (shelfRefused(said, w) ?? ['shelf', 'Not kept on the Shelf', 'It’s still in Recent.']),
  // (one that's gone is no failure: its page says so, and keeps the text)
  shelfEdit: (_, said, w) =>
    is('shelfUnread', said) ? failed('shelf', 'Not saved on the Shelf', said) : (shelfRefused(said, w) ?? ['shelf', 'Not saved on the Shelf', SAVED]),
  shelfRead: (_, said) =>
    is('goneFromShelf', said) ? failed('shelf', 'That isn’t on the Shelf any more', 'It was removed here, or on another of your computers.') : ['shelf', 'That couldn’t be opened', 'It’s still on the Shelf.'],
  shelfRemove: (a) => (a.ids ? ['shelf', 'That’s still on the Shelf', 'It couldn’t be removed.'] : ['shelf', 'The Shelf wasn’t cleared', 'It’s all still there.']),
  shelfCopy: (_, said) =>
    is('goneFromShelf', said) ? failed('shelf', 'That isn’t on the Shelf any more', 'It was removed here, or on another of your computers.') : ['shelf', 'Not copied', CLIPBOARD_BUSY],
  copyPrivate: ['clipboard', 'Not copied', CLIPBOARD_BUSY],
  shelfReveal: ['shelf', 'That couldn’t be shown', 'It’s still on the Shelf.'],
  // (the file couldn't be made; that it didn't go is `notSent`)
  sendNoteAsFile: ['send', 'The note wasn’t sent', 'It’s still where you typed it.'],

  // Computers
  pair: (a, said) => {
    const not = 'Pairing didn’t start'
    if (is('notNearby', said)) return failed('pairing', not, `It isn’t nearby any more. Is ${APP_NAME} still open there?`, [key('Look again', { type: 'retrySearch' })])
    if (is('notReachable', said)) return failed('pairing', not, `${said} Is ${APP_NAME} open there?`, [again(a)])
    // (one is under way: it's on the screen)
    return failed('pairing', not, said ?? 'Nothing was paired.', said ? [] : [again(a)])
  },
  pairing: (a) => ['pairing', { showCode: 'The code couldn’t be shown', ignore: 'The request is still there', cancel: 'Pairing wasn’t cancelled', dismiss: 'That’s still on the screen', allowAgain: 'Pairing is still locked' }[a.action], 'Nothing was paired.'],
  pairCode: (a, said) => failed('pairing', 'Pairing didn’t go through', said ?? 'Nothing was paired yet.', said ? [] : [again(a)]),
  retrySearch: ['pairing', 'The search didn’t start again', `${APP_NAME} goes on looking by itself.`],
  renamePeer: (a, _, w) => ['computer', 'The new name wasn’t saved', `It’s still called ${nameOf(w, a.id)}.`],
  removePeer: (a, _, w) => ['computer', `${nameOf(w, a.id)} wasn’t removed`, 'It’s still paired.'],
  setConnected: (a, _, w) => ['computer', `${nameOf(w, a.id)} is still ${a.value ? 'disconnected' : 'connected'}`, 'That setting wasn’t saved.'],

  // Settings
  saveSettings: setting,
  setAppearance: setting,
  setPeerIncoming: setting,
  setYours: ['setting', 'Your answer wasn’t saved', 'You can also give it in Settings.'],
  clipNotNow: setting,
  setShelfShare: setting,
  setClipSync: setting,
  clipSyncOff: setting,
  pauseClipSync: setting,
  resumeClipSync: setting,
  setClipTo: setting,
  setTarget: ['setting', 'Your choice wasn’t saved', `It holds until ${APP_NAME} closes.`],
  // No key: only its own switch ever changes it (CLAUDE.md, "This Mac")
  setOpenAtLogin: () => failed('setting', 'That setting wasn’t changed', 'Its switch shows how it is now. Try it there again.'),
  // (the core says why, when nothing can be saved in the one that was picked)
  chooseReceiveDir: (_, __, w, side) => ['folder', 'The folder wasn’t changed', `Files still go to ${goTo(w.settings.receiveDir, side)}.`],
  endWelcome: ['setting', 'That wasn’t saved', 'The welcome may show again next time.'],
  showWelcomeAgain: ['setting', 'The welcome didn’t open', 'Nothing was changed.'],
  showTipsAgain: ['setting', 'Only the tips start over', 'Where files go isn’t asked again yet.'],

  // Files and folders that are here
  openReceived: (a, said) => failed('folder', 'The folder didn’t open', said ?? 'It may have been moved or renamed.', [again(a), key('Open Settings', openPanel('settings', 'received'))]),
  openFile: (a, said, _, side) => {
    const show = key(revealLabel[side], { type: 'reveal', path: a.path })
    if (is('moved', said)) return failed('folder', 'That file didn’t open', said, [key('Open the folder', { type: 'openReceived' })])
    if (is('onlyFromFolder', said)) return failed('folder', 'That file didn’t open', 'It can’t be opened from here. Open it from its folder.', [show])
    return failed('folder', 'That file didn’t open', said ?? 'You can open it from its folder.', [again(a), show])
  },
  reveal: (_, said) => failed('folder', 'That couldn’t be shown', said ?? 'It may have been moved or deleted.', [key('Open the folder', { type: 'openReceived' })]),
  openUrl: ['folder', 'That page didn’t open', 'You can open it by hand.'],

  // History, updates, the log
  openPanel: (a) => (a.panel === 'history' ? ['history', 'The history couldn’t be read', 'It’s still on this computer.'] : ['pairing', 'The search didn’t start again', `${APP_NAME} goes on looking by itself.`]),
  clearHistory: ['history', 'The history wasn’t cleared', 'It’s all still there.'],
  historyRemove: (a) => (a.ids ? ['history', 'That’s still in the history', 'It couldn’t be removed.'] : ['history', 'The history wasn’t cleared', 'It’s all still there.']),
  checkUpdates: ['update', 'Couldn’t check for updates', `${APP_NAME} stays as it is.`],
  restartToUpdate: ['update', 'The update didn’t start', `${APP_NAME} stays as it is.`],
  updateLater: ['update', 'The update still waits', 'It couldn’t be put off.'],
  copyTechnicalLog: (a, said) => failed('log', 'The technical log wasn’t copied', said ?? CLIPBOARD_BUSY, [key('Save it instead', { type: 'saveTechnicalLog' }), again(a)]),
  saveTechnicalLog: logNotSaved,
  // (in the sheet while it's open; here when it was closed meanwhile. What was typed is there again)
  saveReport: (_, said) => failed('log', 'The report wasn’t saved', said ?? 'It couldn’t be written to Downloads.', [key('Report a problem', { type: 'openReport' })]),
}

/** An action went wrong. `said`: the core's own sentence, if it's one for a person (core/errors.ts) */
export function refused(a: Action, said: string | undefined, w: World, side: Side): NoteWords {
  // (each row takes its own kind of action, which is the one it's found by)
  const row = (WORDS as Partial<Record<Action['type'], Row<Action>>>)[a.type] ?? (['setting', 'That didn’t work', 'Nothing was changed.'] satisfies Plain)
  const words = typeof row === 'function' ? row(a, said, w, side) : row
  if (!Array.isArray(words)) return words
  const [about, title, line] = words
  return failed(about, title, said ?? line, [again(a)])
}

const NOBODY = { peers: [], target: [], settings: { receiveDir: '' }, panel: null } as unknown as World
/** What a note about this action is about: when it's done again, that note goes */
export function aboutKind(a: Action): string | undefined {
  if (a.type === 'sendQueue' || a.type === 'sendPaths') return 'send'
  // (any other panel is just another place)
  if (!(a.type in WORDS) || (a.type === 'openPanel' && a.panel !== 'history' && a.panel !== 'add')) return undefined
  return refused(a, undefined, NOBODY, 'mac').kind
}

/* ---- Send clipboard ------------------------------------------------------------------------ */

/** They mark everything that's copied in them: "Password managers do the same" would be about themselves */
const PASSWORD_APP = /pass|warden|dashlane|keychain/i

/** Why Ithmo holds back a copy that no app marked (`Guess` in the core's clip.rs): from a browser's own window or
    page it may be a password; `unsaid`: the browser doesn't say of everything where it was copied (Firefox);
    `picture`: one of the browser's own, and no password */
export type Guess = 'password' | 'unsaid' | 'picture'

/** What's on the clipboard is marked private, so it wasn't sent. `count`: that copy, and no other. `guessed`: nobody
    marked it, and this is why it stayed (Mission 12, item 24) */
export function privateNote(app: string | undefined, count: number, guessed?: Guess): NoteWords {
  const asks = `${app ? `“${app}”` : 'The app you copied this from'} asks other apps not to share what you copy there.`
  const line = app && PASSWORD_APP.test(app) ? asks : `${asks} Password managers do the same.`
  return {
    kind: 'clipboard',
    icon: 'lock',
    title: { words: !guessed ? 'Not sent: it’s marked private' : guessed === 'picture' ? 'Not sent: it may be private' : 'Not sent: it may be a password' },
    // (no app: it's from before Ithmo was opened, on a Mac, and nothing says afterwards where it was copied)
    line: guessed ? heldLine(app, guessed) : line,
    keys: [key('Put on Shelf', { type: 'clipToShelf', count }), key('Send anyway', { type: 'sendPrivate', count })],
    failed: true,
  }
}

function heldLine(app: string | undefined, guessed: Guess): string {
  if (guessed === 'picture') return `It’s a picture from ${app ?? 'the browser'} itself, not from a web page.`
  if (!app) return 'Ithmo didn’t see where it was copied.'
  return guessed === 'unsaid' ? `“${app}” doesn’t say where it was copied.` : `You copied it in ${app} itself, not on a web page.`
}

/** Files are on the clipboard ("2 files on the clipboard", says the core): they go as a transfer, after one press */
export function filesNote(said: string, paths: string[], w: World): NoteWords {
  const { to, busy } = targets(w)
  const who = [...to, ...busy].map((p) => p.name)
  const send = paths.length === 1 ? 'Send it' : 'Send them'
  return {
    kind: 'clipboard',
    icon: 'file',
    title: { words: said },
    line: `${send} to ${who.length > 2 ? `${who.length} computers` : names(who) || 'the ticked computers'}?`,
    keys: [key(send, { type: 'sendPaths', paths })],
    failed: false,
  }
}

/** What the core says when something was sent: "Sent to Desk PC (text, 1.2 KB). Paste it there with ⌘V. …" Good
    news says it in a few words; that it didn't go everywhere has a line of its own */
export function sentWords(answer: string, w: World): { said: Said } | { note: NoteWords } {
  const file = /too big for a clipboard, so it’s being sent to (.+) as a file instead/.exec(answer)
  if (file) return { said: { text: `It’s going to ${file[1]} as a file`, more: 'It’s too big for a clipboard.' } }
  const sent = /^(Sent to .+) \([^()]*\)\. (.*)$/s.exec(answer)
  const [text, rest] = sent ? [sent[1], sent[2]] : [answer.replace(/\.(?: .*)?$/s, ''), /\. (.*)$/s.exec(answer)?.[1] ?? '']
  const sentences = rest.split(/(?<=\.) /).filter(Boolean)
  const away = sentences.find((s) => / connected, so it didn’t go there\.$/.test(s))
  if (away) {
    const missed = w.peers.filter((p) => away.includes(p.name) && p.status !== 'connected')
    const shelf = missed.some((p) => p.yours)
    return {
      note: {
        kind: 'clipboard',
        icon: 'warn',
        title: { words: text },
        line: shelf ? `${away} ${onShelf(missed.length)}` : away,
        keys: shelf ? [PUT_ON_SHELF] : [],
        failed: false,
      },
    }
  }
  const more = sentences.some((s) => s.startsWith('It’s marked private there')) ? 'It’s marked private there too.' : sentences.join(' ')
  return { said: more ? { text, more } : { text } }
}

/* ---- Files that weren't sent ---------------------------------------------------------------- */

export const nothingTicked: NoteWords = failed('send', 'Nothing was sent', 'Tick a computer at the top first.')

/** These computers didn't get the files, and why each (`why` undefined: something technical). `listed`: none
    has started, so the list is still there to be sent */
export function notSent(refusals: { id: DeviceId; why: string | undefined }[], paths: string[], listed: boolean, w: World): NoteWords {
  const who = refusals.map((r) => nameOf(w, r.id))
  const title = `Not sent to ${who.length > 2 ? `${who.length} computers` : names(who)}`
  // Only to the ones that didn't take them: the others have them already
  const retry = key('Try again', listed ? { type: 'sendQueue' } : { type: 'sendPaths', paths, to: refusals.map((r) => r.id) })
  const all = (what: keyof typeof KNOWN) => refusals.every((r) => is(what, r.why))
  const [first] = refusals
  if (all('away')) return failed('send', title, `${who.length > 1 ? 'They aren’t' : 'It isn’t'} connected right now. Open ${APP_NAME} there, then try again.`, [retry])
  if (refusals.length === 1 && is('notPaired', first.why)) return failed('send', title, 'It isn’t paired with this computer any more.', [key('Pair…', { type: 'pair', id: first.id })])
  if (refusals.length === 1 && is('disconnected', first.why)) return failed('send', title, 'You disconnected from it. Connect, then send it again.', [key('Connect', { type: 'setConnected', id: first.id, value: true })])
  return failed('send', title, first.why ?? 'The files are where they were.', [retry])
}

/** A change was saved while another computer had changed the same text: both are there */
export const keptBeside: NoteWords = { kind: 'shelf', icon: 'ok', title: { words: 'This was changed on another computer' }, line: 'Yours is kept beside it.', keys: [], failed: false }

/** Good news: where every other message stands, at every size (Mission 12, item 33) */
export const saidNote = ({ text, more }: Said): NoteWords => ({ kind: 'said', icon: 'ok', title: { words: text }, line: more ?? '', keys: [], failed: false })

/** A delivery is done while another transfer, or a list that's to be sent, has the screen: "3 items arrived" (Mission
    12, item 10). Show brings Received up, with all it has to say and to ask */
export function arrivedNote({ payload, peer, missed }: Session, w: World): NoteWords {
  const n = itemCount(payload)
  const [first] = payload.items
  const from = w.peers.find((p) => p.id === peer)?.name
  return {
    kind: 'arrived',
    icon: first && n === 1 && first.kind === 'folder' ? 'folder' : 'file',
    title: missed ? { words: `${missed.of - missed.files} of ${missed.of} arrived` } : n === 1 && first ? { name: first.name, words: 'arrived' } : { words: `${n} items arrived` },
    line: missed ? didntCome(missed) : from ? `From ${from}` : '',
    keys: [{ ...key('Show', { type: 'showReceived' }), main: true }],
    failed: false,
  }
}

/** "2 didn’t come: IMG_2042.heic and 1 more": the pop-up's words for it (news.rs, `Part`) */
function didntCome({ files, items }: Missed): string {
  const name = items[0]?.path.split('/').at(-1)
  return `${files} didn’t come${name ? `: ${name}` : ''}${name && files > 1 ? ` and ${files - 1} more` : ''}`
}

/** A key of a note was pressed, and what went wrong is nothing a person can read */
export const NOT_THIS_TIME = 'That didn’t work this time.'

/* ---- The window itself ------------------------------------------------------------------------ */

/** The window couldn't read how things are when it opened: all of it, or a part */
export const startNote = (all: boolean): NoteWords =>
  failed('start', all ? `${APP_NAME} didn’t start properly` : `${APP_NAME} didn’t start completely`, all ? `If this stays, quit ${APP_NAME} and open it again.` : 'A part of it couldn’t be read. Details says which.', [key('Try again', { type: 'startAgain' })])
