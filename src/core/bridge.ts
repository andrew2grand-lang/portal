/* Types and calls for the Rust core (src-tauri/src/bridge.rs). The webview
   only ever sends paths and choices; file bytes never pass through it. */
import { invoke as ask } from '@tauri-apps/api/core'
import type { ClipId, DeviceId, HistoryId, NextId, ShelfId, TransferId } from '../engine/ids'
import type { Guess } from '../engine/noteWords'
import type { ShelfDraft, ShelfEdited, ShelfSeen } from '../engine/types'
import { OPENS, whileWorking } from './working'

/** What the window asks for by itself: everything else is a key somebody pressed */
const BY_ITSELF = new Set([
  'portal_snapshot', 'portal_logs', 'portal_looking', 'portal_screen', 'portal_describe', 'portal_preview', 'portal_thumbnail', 'portal_picture',
  'portal_history', 'portal_take_staged', 'portal_update_status', 'portal_shortcut', 'portal_login_item_available', 'portal_login_item_on',
  'portal_writing', 'portal_draft', 'portal_keep_draft', 'portal_is_private_copy', 'portal_ready', 'portal_keep_ready',
])

/** What opens a window of the system's: the key that did it isn't at work for as long as that's open */
const OPENS_ONE = new Set(['portal_pick'])

/** Calls the core. A key's press goes into the log with what came of it (Mission 11 §12.7): its name and, when it
    didn't work, the sentence the person got; never what it was pressed with */
function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const answer = ask<T>(cmd, args)
  if (!BY_ITSELF.has(cmd)) {
    const pressed = (failed: string | null) => void ask('portal_pressed', { key: cmd.replace('portal_', '').replaceAll('_', ' '), failed }).catch(() => {})
    answer.then(() => pressed(null), (e: unknown) => pressed(String(e)))
    whileWorking(answer, OPENS_ONE.has(cmd) ? OPENS : undefined)
  }
  return answer
}

/** A computer's kind (Mission 09 §2.3); phones and tablets come later */
export type CoreKind = 'laptop' | 'desktop' | 'phone' | 'tablet' | 'unknown'
export type CoreKindChoice = 'auto' | 'laptop' | 'desktop'
export type CoreKindReason = 'battery' | 'no_battery' | 'chassis_laptop' | 'chassis_desktop' | 'guessed' | 'picked'

/** What a computer does with files from one paired device */
export type CoreIncoming = 'ask' | 'always' | 'never'
export type CoreOs = 'macos' | 'windows' | 'linux' | 'other'
export type CoreLink = 'ethernet' | 'wifi' | 'other'
export type CoreVia = 'mdns' | 'broadcast' | 'known' | 'manual' | 'inbound'
/** Details' tones: amber when wrong and it affects you, red when it failed and needs you */
export type CoreTone = 'warn' | 'err' | 'dim'

export interface CoreAddress {
  label: string
  address: string
}

export interface CoreMe {
  id: DeviceId
  name: string
  os: CoreOs
  port: number
  /** Protocol version this computer speaks */
  proto: number
  receiveDir: string
  skipJunk: boolean
  /** Install updates automatically (Settings → About) */
  autoUpdate: boolean
  /** Get test builds (Settings → About): the beta feed is checked too */
  testBuilds: boolean
  /** Copies sync with at least one device right now (both agreed, not paused) */
  clipboardSync: boolean
  /** Sync is paused here until then (epoch ms; 0: until Ithmo restarts) */
  clipboardPaused: number | null
  /** Where files and the clipboard go: the remembered choice */
  sendTo: DeviceId[]
  /** The Send clipboard shortcut, if changed from the default */
  clipboardShortcut: string | null
  /** Settings → Appearance (the tray has it too) */
  appearance: 'system' | 'light' | 'dark'
  /** Mission 09: 'welcome' on a new install until Get started or Skip is pressed */
  firstRun?: 'welcome' | 'done'
  /** "A folder for each device" */
  folderPerDevice: boolean
  receiveMode: CoreReceiveMode
  /** Somebody chose a folder of their own: files go there, or into one inside it, and not to Downloads (Mission 12 §16) */
  receiveChosen: boolean
  /** More than fifty at once, straight into the folder: together in one, or loose (Mission 12 §15) */
  many: CoreMany
  keepDates: boolean
  /** Mission 08 §2.4 and §2.5 */
  bringForward?: boolean
  edgeLight?: boolean
  /** Ithmo's pop-ups while its window isn't in front, and the one for a private copy (Mission 11 §7.1) */
  showPopups?: boolean
  sayNotShared?: boolean
  receiveNote: string | null
  /** Too many wrong pairing codes: requests are turned down until allowed again */
  pairingLocked: boolean
  /** Who typed the last wrong code: "Desk PC (192.168.1.31)" */
  pairingLockedBy?: string | null
  /** When (epoch ms) */
  pairingLockedAtMs?: number | null
  /** What this computer shows as on the others, and why (Mission 09 §2.3).
      Older cores leave them out. */
  kind?: CoreKind
  kindChoice?: CoreKindChoice
  kindReason?: CoreKindReason
  /** "0.4.0", "macOS 15.1 (24B83)": Settings → About, and a report */
  appVersion: string
  osVersion: string
  addresses: CoreAddress[]
}

export interface CorePeer {
  id: DeviceId
  name: string
  os: CoreOs
  paired: boolean
  online: boolean
  /** It's back since a moment, and not shown as there yet: whatever is pressed for it goes (Mission 12 §21) */
  arriving?: boolean
  link: CoreLink | null
  addr: string | null
  via: CoreVia | null
  /** What this computer does with files from it */
  incoming: CoreIncoming
  /** What it does with files from this computer, once it has said */
  accepts: CoreIncoming | null
  /** More than fifty loose things from here arrive together in one folder there, as it has said (Mission 12 §15) */
  oneFolder: boolean
  incompatible: number | null
  /** With `incompatible`: which side needs the update, decided by the core
      from the app versions (then the protocol numbers). Older cores leave it out. */
  outdated?: 'self' | 'peer' | 'neither' | null
  /** Its app version ("0.6.0-beta.3"), when it sent one */
  theirApp?: string | null
  /** Laptop or desktop, when it said (Mission 09 §2.3); older versions don't */
  kind?: CoreKind | null
  revoked: boolean
  /** Paired, but Disconnect was pressed here */
  disconnected: boolean
  /** Paired and not connected: how connecting is going (the core decides
      when it "isn't reachable"; the UI never guesses from timers) */
  reach: CoreReach | null
  /** Paired: the clipboard with it */
  clip: CoreClipPeer | null
  shelf?: CoreShelfPeer | null
  /** Paired: "Is this your computer?" (null until answered: counts as someone else's) */
  yours?: boolean | null
}

export interface CoreClipPeer {
  /** "Share my clipboard with <device>" (only a computer marked yours) */
  mine: boolean
  /** Marked yours: "Share your clipboard with <device>?" not answered yet */
  ask: boolean
  /** Where its clipboard items go here */
  to: 'clipboard' | 'shelf'
}

export interface CoreReach {
  state: 'connecting' | 'unreachable'
  /** Why it isn't there: only what's known (Mission 12 §12) */
  why?: 'asleep' | 'closed' | 'other_network' | 'disconnected' | 'not_found' | 'offline'
  sinceMs: number
  attempts: number
  lastFailure: string | null
  nextTryMs: number | null
  step: 'looking' | 'trying_known' | 'trying_found'
}

/** Where a pairing by typed code is (Mission 04 §2) */
export type CorePairStep = 'asking' | 'asked' | 'code' | 'checking' | 'wrong' | 'paired'

export interface CorePairing {
  peerId: DeviceId
  peerName: string
  /** Its address: "MacBook Pro (192.168.1.20) wants to pair" */
  peerAddr: string
  /** This computer asked: its person types the code */
  mine: boolean
  step: CorePairStep
  /** The code to show (the computer that was asked, after Show code) */
  code: string | null
  /** Wrong codes still allowed in this pairing */
  triesLeft: number
  failed: string | null
  /** How long this step has left (a code works for 2 minutes), at the snapshot */
  leftMs: number
}

/** What the person did about a pairing */
export type CorePairAction =
  | { type: 'showCode' }
  | { type: 'ignore' }
  | { type: 'code'; code: string }
  | { type: 'cancel' }
  | { type: 'dismiss' }
  | { type: 'allowAgain' }

export type CoreDirection = 'out' | 'in'
/** Where files are that aren’t on the computer that sends them (proto.rs) */
export type CoreCloudPlace = 'icloud' | 'one_drive' | 'google_drive' | 'dropbox' | 'other'
export type CorePhase =
  | 'preparing'
  | 'offered'
  | 'running'
  | 'paused'
  | 'done'
  | 'failed'
  | 'cancelled'
  | 'declined'
  | 'blocked'

/** "Docs/link.txt", "a link (shortcut): links aren’t sent" */
export interface CoreListedItem {
  path: string
  why: string
}

export interface CoreResult {
  savedTo: string | null
  reveal: string | null
  /** Which item the success screen shows, by its name in `items`, and where it is on this computer: the same one on
      both (Mission 12 §20). `picture`: its own picture is large enough to stand there (looked at after the finish) */
  cover?: string
  first: string | null
  picture?: boolean
  /** One file that's safe to Open (documents, images, media; never apps or scripts) */
  open?: string | null
  files: number
  bytes: number
  renamed: number
  skipped: number
  longPaths: number
  /** Already there after a pause, not sent again (left out of the speed) */
  keptBytes: number
  /** Which items were left out, and why (the first 50) */
  skippedItems: CoreListedItem[]
  /** Which names changed, to what, and why (the first 50) */
  renamedItems: CoreListedItem[]
  /** Receiver: names that were taken there, and what each is saved as (the first 50) */
  taken: number
  takenNames: { name: string; savedAs: string }[]
  notes: string[]
}

export type CoreReceiveMode = 'loose' | 'app_folder' | 'numbered'
export type CoreMany = 'folder' | 'loose'
/** Where a delivery can be put, once it's there */
export type CorePlace = CoreReceiveMode | 'together'
/** What can be pressed. `apart`: so many at once, with the first delivery's question, loose after all (the key in the
    line about them; `loose` is the picture, and that's about what comes from now on) */
export type CorePressed = CorePlace | 'apart'

/** What Received asks (Mission 11 §4.5, §8.2) */
export interface CorePutAway {
  /** More than fifty at once: loose or together. Else the first delivery ever: where files go from now on */
  many: boolean
  /** What was pressed last; while it's `moving`, they're on their way there. (So many at once stay where `together`
      says, whatever is chosen with the first delivery ever) */
  chosen: CorePlace
  /** Somebody has pressed one of them here */
  answered: boolean
  /** …and "Do this whenever more than 50 arrive" was ticked for it here */
  ticked: boolean
  /** "From Desk PC, 22 Dec": the folder they'd be together in, or are in */
  folder: string
  /** The folder they're loose in: "Downloads" */
  loose: string
  moving: boolean
  /** "2 files stayed in Downloads." */
  note?: string | null
  /** With the first delivery ever, when that's more than fifty at once: they're in one folder, or loose */
  together?: boolean | null
}

/** One thing that was added to a send that's under way. `ends`: where it ends, in bytes of the whole send, once it's a part of that */
export interface CoreAddedThing {
  id: number
  name: string
  folder: boolean
  bytes: number
  files: number
  ends?: number
}

export interface CoreTransfer {
  id: TransferId
  direction: CoreDirection
  peerId: DeviceId
  peerName: string
  phase: CorePhase
  /** Accepted here, getting the folder ready (still `offered` for a moment):
      shown as receiving (Mission 08 §1.3) */
  accepting?: boolean
  /** The receiver's "Files from <this computer>" is Never */
  block: 'not_accepted' | null
  items: { name: string; folder: boolean; bytes: number; files: number; off?: boolean }[]
  /** With what's `added` */
  totalBytes: number
  fileCount: number
  /** Files added while it's under way, waiting to join it (Mission 11 §3.2).
      `asks`: the other computer asks its person first */
  added?: {
    items: number
    files: number
    bytes: number
    asks: boolean
    /** Each of them, once they're listed: they can be taken off again (Mission 12 §17). On the receiver only when the sender's version can do that */
    things?: CoreAddedThing[]
    /** …and those that are a part of the send by now, until the last of them is through */
    joined?: CoreAddedThing[]
  } | null
  /** Sender: the other computer's person took so many of them off */
  takenOff?: { items: number } | null
  /** What went before it in the same send, as transfers of their own */
  earlier?: { items: number; files: number; bytes: number } | null
  /** Offered a second ago, and a person there has to answer */
  unanswered: boolean
  /** "Try again now" was just pressed, and it's being tried */
  trying?: boolean
  autoAccepted: boolean
  bytes: number
  elapsedMs: number | null
  link: CoreLink | null
  result: CoreResult | null
  /** Files that should have gone and didn’t, by name and with the reason (Mission 12 §37). With
      phase 'failed': none of it went */
  missed?: { files: number; of: number; items: CoreListedItem[] } | null
  failure: string | null
  /** Receiver: the folder its files are (or will be) saved in */
  saveTo: string | null
  /** Receiver, done: what Received asks about where it is */
  putAway?: CorePutAway | null
  /** While it comes: more than fifty loose things, and they go into one folder (Mission 12 §15) */
  oneFolder?: boolean
  /** How it's going, as shown (Mission 11 §2.8); null once it's over */
  shown: CoreShown | null
  /** It can't go on by itself: what it asks the person here (§2.7) */
  asks?: CoreAsks | null
  /** Sender, waiting: for this file, which is only in the cloud (§13.7) */
  cloud?: string | null
  /** Files that are only in the cloud come first, all of them (Mission 12 §36): here, or on the
      computer that sends. `over`, on the sender: they’re here, and now they’re sent; `slow`: none has come for ten
      minutes, and `rest`: so many could go without them */
  fromCloud?: { place: CoreCloudPlace; files: number; of: number; bytes: number; total: number; added: boolean; over: boolean; slow?: boolean; rest?: number } | null
  /** Mission 08 §2.3: a person on the other computer cancelled it */
  cancelledBy?: string | null
  /** False while the percentage is a guess */
  percentKnown: boolean
  /** Sender, stopped or cancelled: Send again sends the same items */
  canSendAgain: boolean
}

/** What one path would send (null: unreadable, or a link) */
export interface CoreItem {
  name: string
  folder: boolean
  bytes: number
  files: number
  /** What of it is only in the cloud, and how much this computer could still take (Mission 12 §36) */
  cloud?: { place: CoreCloudPlace; files: number; bytes: number; room: number | null }
}

export interface CoreProgress {
  id: TransferId
  /** Bytes that arrived (the sender: what the receiver confirmed) */
  bytes: number
  total: number
  /** Bytes per second over the last 10 s */
  rate: number
  /** The speed to show (changes at most every 2 s, 2 significant figures);
      null for the first seconds of a run */
  speed: number | null
  /** Time left, decided by the core; the UI only words it */
  eta: CoreEta
  file: string
}

export interface CoreNext {
  id: NextId
  peerId: DeviceId
  peerName: string
  names: string[]
  folders: number
  /** The device's slot is taken by a paused transfer */
  waitingForPaused: boolean
}

/** The state of a transfer under way (the core's `transfer/shown.rs`) */
export type CoreShown =
  | 'moving'
  | 'waiting'
  | 'reconnecting'
  | 'looking'
  | 'asleep'
  | 'closed'
  | 'other_network'
  | 'offline'
  | 'paused_here'
  | 'paused_there'
  | 'paused_both'
  | 'asks'

/** Closed unexpectedly twice at the same place; what's left to send is gone;
    or the file that was on its way changed while Ithmo was closed */
export type CoreAsks =
  | { why: 'twice' }
  | { why: 'gone'; name: string; more: number }
  | { why: 'changed'; name: string }
  | { why: 'away'; name: string }
  | { why: 'cloud'; place: CoreCloudPlace; files: number; rest: number; items: CoreListedItem[] }

/** Time left (`transfer/estimate.rs` `Eta`); `etaWords` says it */
export type CoreEta =
  | { kind: 'unknown' }
  | { kind: 'half_hours'; n: number }
  | { kind: 'minutes'; n: number }
  | { kind: 'under_a_minute' }
  | { kind: 'few_seconds' }
  | { kind: 'finishing' }

/** What Send clipboard came to */
export interface CoreClipSent {
  said: string
  /** Files were on the clipboard: nothing was sent, and these can go as a transfer */
  files: string[]
  /** It's marked private, so nothing was sent (Mission 11 §7.2): by which app, where that's known, and the
      clipboard's change count, so that Send anyway means this copy and no other. `guessed`: no app marked it, and
      this is why it stayed (Mission 12, item 24) */
  private?: { app?: string; count: number; guessed?: Guess } | null
}

/** Something worth saying to somebody who isn't looking (Mission 11 §7.1; `news.rs` in the core has every word of it):
    the same in the pop-up over the desktop and, when Ithmo is in front, in the note in its window */
export type CoreNewsKind =
  | 'not_shared'
  | 'clipboard_sent'
  | 'clipboard_not_sent'
  | 'arrived'
  | 'sent'
  | 'wants_to_send'
  | 'wants_to_pair'
  | 'stopped'
  | 'not_synced'
  | 'shelf_full'
  | 'pairing_locked'
  | 'not_done'
export type CoreNewsIcon = 'lock' | 'ok' | 'warn' | 'photo' | 'file' | 'folder' | 'laptop' | 'desktop'
/** What one of its keys does */
export type CoreDoes =
  | 'send_anyway'
  | 'put_on_shelf'
  | 'send_as_file'
  | 'send_clipboard'
  | 'copy'
  | 'show'
  | 'decline'
  | 'accept'
  | 'ignore'
  | 'open'
export interface CoreMessage {
  kind: CoreNewsKind
  icon: CoreNewsIcon
  /** "Anna’s laptop" and "wants to send": without room for both, the name gives way */
  title: { name?: string; words: string }
  /** Open, it adds this line */
  line: string
  /** The names in it, which give way when there isn't room for all of it */
  names?: string[]
  /** At most two, the main one last */
  keys: { does: CoreDoes; label: string; main: boolean }[]
  /** It has a × of its own */
  close: boolean
  /** So long (ms); null: until it's answered, or taken back */
  stays: number | null
}

export interface CoreNotice {
  kind: 'offer' | 'received' | 'failed' | 'paused' | 'clipboard' | 'clipboard_sync'
  title: string
  body: string
}

export interface CoreCheck {
  id: string
  status: 'pass' | 'fail' | 'likely' | 'unknown'
  title: string
  fix: string | null
  action: { label: string; url: string } | null
}

export interface SettingsPatch {
  deviceName?: string
  /** "Show it as" (Mission 09 §2.3) */
  deviceKind?: CoreKindChoice
  receiveDir?: string
  skipJunk?: boolean
  autoUpdate?: boolean
  testBuilds?: boolean
  /** true: agree with every paired device; false: off with all */
  clipboardSync?: boolean
  /** Where files and the clipboard go (remembered) */
  sendTo?: DeviceId[]
  appearance?: 'system' | 'light' | 'dark'
  /** The welcome (Mission 09): 'done' once Get started or Skip was pressed */
  firstRun?: 'welcome' | 'done'
  folderPerDevice?: boolean
  /** Mission 05 §4: how received files are put away, and their dates */
  receiveMode?: CoreReceiveMode
  many?: CoreMany
  /** false: Received asks once more where files go (Help → Show tips again) */
  placeAsked?: boolean
  keepDates?: boolean
  bringForward?: boolean
  edgeLight?: boolean
  showPopups?: boolean
  sayNotShared?: boolean
  clearReceiveNote?: boolean
}

/** One device's answer to a send */
export interface CoreSendResult {
  peerId: DeviceId
  /** Why it didn't start, in plain words */
  error: string | null
}

/** One clipboard item received (its contents stay in the core) */
export interface CoreClip {
  id: ClipId
  from: string
  /** The device it came from */
  fromId: DeviceId | null
  atMs: number
  kind: string
  /** "text, 1.2 KB" */
  summary: string
  /** “meeting notes…” or "An image, 1200 × 800" */
  preview: string
  copyable: boolean
  /** Also put on the clipboard here (false: Shelf only) */
  pasted: boolean
  /** Sent as private on purpose: no preview; marked private when copied */
  private?: boolean
  /** An image: a small preview (data URL) */
  thumb?: string | null
  /** The same text is on the Shelf: which item it is there (Mission 12, item 28) */
  shelf?: ShelfId | null
}

/** All of an item in Recent, to look at: its text, or its picture (data URL, no larger than it's shown) */
export interface CoreClipWhole {
  text?: string | null
  picture?: string | null
  /** The text goes on: this is only its beginning */
  more?: boolean
}

/** Sharing the Shelf with one paired device (Mission 05 §3.2) */
export interface CoreShelfPeer {
  mine: boolean
  theirs: boolean
  answered: boolean
}

/** One Shelf item (a private one's text stays in the core) */
export interface CoreShelfItem {
  id: ShelfId
  name: string
  preview: string | null
  private: boolean
  fromId: DeviceId
  fromName: string
  mine: boolean
  atMs: number
  /** Its version: another number once it was changed, on whichever computer */
  stamp: number
  /** Kept from Clipboard's Recent */
  kept?: boolean
}

/** The Send clipboard shortcut (src-tauri/src/clipboard.rs) */
export interface CoreShortcut {
  /** Accelerator form, e.g. "Control+Alt+Super+C" */
  shortcut: string
  default: string
  /** Why it isn't working, if it isn't */
  error: string | null
}

/** Where the app is with updates (src-tauri/src/updates.rs) */
export type CoreUpdateState =
  | { state: 'idle' }
  | { state: 'checking' }
  | { state: 'upToDate' }
  | { state: 'nothingYet' }
  | { state: 'needsNewer'; needs: string }
  | { state: 'available' }
  | { state: 'downloading'; percent: number }
  | { state: 'ready' }
  | { state: 'waiting'; peer: string }
  | { state: 'installing' }
  | { state: 'failed'; message: string }

export type CoreUpdate = CoreUpdateState & {
  /** The running version */
  current: string
  /** The version on offer, and what's new in it */
  version: string | null
  notes: string | null
  /** Later was pressed for this version */
  dismissed: boolean
  /** Restart was pressed: show the download and install in the window */
  requested: boolean
  checkedMs: number | null
}

export interface CoreSnapshot {
  me: CoreMe
  peers: CorePeer[]
  pairing: CorePairing | null
  /** Every transfer on screen, oldest first (Mission 04 §3) */
  transfers: CoreTransfer[]
  doctor: CoreCheck[]
  searchMs: number
  /** Clipboard items received, newest first */
  clips: CoreClip[]
  /** What goes next to a busy device (Mission 05 §1.5) */
  next: CoreNext[]
  /** The Shelf, newest first (Mission 05 §3.2) */
  shelf: CoreShelfItem[]
  /** The newest few delivered transfers (Mission 07 §4.4.2: Send's Recent) */
  history: CoreHistoryEntry[]
  /** How many History keeps in all */
  historyCount: number
}

/** One delivered transfer in History (Mission 07 §4.4.2) */
export interface CoreHistoryEntry {
  id: HistoryId
  atMs: number
  direction: 'out' | 'in'
  peerId: DeviceId
  peerName: string
  items: { name: string; folder: boolean }[]
  files: number
  /** So many more should have come along, and didn’t (Mission 12 §37) */
  missed?: number
  bytes: number
  /** Sent: every item still where it was. Received: something still saved there */
  available: boolean
  canSendAgain: boolean
  /** Received: what to show in Finder / File Explorer, if still there */
  reveal: string | null
}

export interface CoreLogLine {
  atMs: number
  tag: string
  /** Plain words */
  text: string
  /** The technical part */
  detail: string | null
  tone: CoreTone | null
}

/** One of the core's messages, for the note in the window: the app sends it while Ithmo is in front
    (else it's the pop-up over the desktop). `id` is what `notePress` answers to */
export interface CoreNote {
  id: number
  message: CoreMessage
}

export type CoreEvent =
  | ({ type: 'snapshot' } & CoreSnapshot)
  | ({ type: 'log' } & CoreLogLine)
  | ({ type: 'progress' } & CoreProgress)
  | ({ type: 'notice' } & CoreNotice)
  | ({ type: 'note' } & CoreNote)
  /** The pop-up says that these transfers are there: their bars' moment is over (moment.ts) */
  | { type: 'told'; transfers: string[] }

export const EVENT = 'portal:event'
export const UPDATE_EVENT = 'portal:update'
/** Paths from "Send with Ithmo" or a Dock drop are waiting (`takeStaged`) */
export const STAGED_EVENT = 'portal:staged'
/** Somebody can see the window (true), or nobody can any more: closed, or minimised (`tell_the_core` in src-tauri/src/window.rs) */
export const SHOWING_EVENT = 'portal:showing'
/** The pop-up over the desktop was pressed: go to this place in the window (`open_at` in src-tauri/src/window.rs) */
export const OPEN_EVENT = 'portal:open'
export type CorePlaceToOpen = 'send' | 'clipboard' | 'shelf' | 'devices'
/** Quit was pressed, and something typed here isn't kept yet: the window asks (src-tauri/src/quit.rs) */
export const QUIT_EVENT = 'portal:quit'

export const core = {
  snapshot: () => invoke<CoreSnapshot>('portal_snapshot'),
  logs: () => invoke<CoreLogLine[]>('portal_logs'),
  connect: (address: string) => invoke<CorePeer>('portal_connect', { address }),
  retry: () => invoke<void>('portal_retry'),
  /** The page that's showing now, for the log */
  screen: (name: string) => invoke<void>('portal_screen', { name }),
  /** Mission 11 §2.3: a screen that looks for computers is showing, or not any more */
  looking: (on: boolean) => invoke<void>('portal_looking', { on }),
  pair: (peerId: DeviceId) => invoke<void>('portal_pair', { peerId }),
  pairing: (action: CorePairAction) => invoke<void>('portal_pairing', { action }),
  removePeer: (peerId: DeviceId) => invoke<void>('portal_remove_peer', { peerId }),
  renamePeer: (peerId: DeviceId, name: string) => invoke<void>('portal_rename_peer', { peerId, name }),
  setIncoming: (peerId: DeviceId, value: CoreIncoming) => invoke<void>('portal_set_incoming', { peerId, value }),
  setConnected: (peerId: DeviceId, value: boolean) => invoke<void>('portal_set_connected', { peerId, value }),
  saveSettings: (patch: SettingsPatch) => invoke<void>('portal_save_settings', { patch }),
  /** One transfer per device; says per device what didn't start */
  send: (peerIds: DeviceId[], paths: string[]) => invoke<CoreSendResult[]>('portal_send', { peerIds, paths }),
  /** What was under Ready to send before the window was loaded or made anew */
  ready: () => invoke<string[]>('portal_ready'),
  /** That's what's there now */
  keepReady: (paths: string[]) => invoke<void>('portal_keep_ready', { paths }),
  /** Windows' own file dialog, which hands over the folders that are marked, too. null: Cancel. What was picked waits for
      `takeStaged`, also when this page is loaded anew while the dialog is open. `leftOut`: marked, and not on a disk;
      `folders`: folders that were marked and weren't handed over (null: Windows didn't say) */
  pick: () => invoke<{ leftOut: number; folders: number | null } | null>('portal_pick'),
  describe: (paths: string[]) => invoke<(CoreItem | null)[]>('portal_describe', { paths }),
  /** A small picture of an image on the send list, as a data: URL (null: not one this computer can read) */
  preview: (path: string) => invoke<string | null>('portal_preview', { path }),
  /** A thumbnail for the Ready to send grid (Mission 10 §10): a JPEG or PNG of at most 256 px as a data: URL,
      made off the UI thread, three at a time, and cached. null: none can be made (the tile keeps its type icon) */
  thumbnail: (path: string) => invoke<string | null>('portal_thumbnail', { path }),
  /** The one picture that stands large on Ready to send in a wide window (Mission 12, item 6): at most 1600 px, and never
      larger than it is. null: none can be made */
  picture: (path: string) => invoke<string | null>('portal_picture', { path }),
  accept: (transferId: TransferId, always: boolean) => invoke<void>('portal_accept', { transferId, always }),
  decline: (transferId: TransferId) => invoke<void>('portal_decline', { transferId }),
  cancel: (transferId: TransferId) => invoke<void>('portal_cancel', { transferId }),
  continueTransfer: (transferId: TransferId) => invoke<void>('portal_continue', { transferId }),
  sendTheRest: (transferId: TransferId) => invoke<void>('portal_send_the_rest', { transferId }),
  receiveInto: (dir: string, transferId: TransferId | null) => invoke<void>('portal_receive_into', { dir, transferId }),
  takeOff: (transferId: TransferId, ids: number[] | null) => invoke<void>('portal_take_off', { transferId, ids }),
  pause: (transferId: TransferId) => invoke<void>('portal_pause', { transferId }),
  resume: (transferId: TransferId) => invoke<void>('portal_resume', { transferId }),
  /** "Try again now" (Mission 12 §5): this computer is tried at once */
  tryNow: (peerId: DeviceId) => invoke<void>('portal_try_now', { peerId }),
  openFile: (path: string) => invoke<void>('portal_open_file', { path }),
  sendAgain: (transferId: TransferId) => invoke<void>('portal_send_again', { transferId }),
  history: () => invoke<CoreHistoryEntry[]>('portal_history'),
  takeStaged: () => invoke<string[]>('portal_take_staged'),
  historySendAgain: (id: HistoryId) => invoke<void>('portal_history_send_again', { id }),
  /** Mission 08 §6.1: a delivery's files on the clipboard, as files */
  copyReceived: (id: TransferId) => invoke<string | null>('portal_copy_received', { transferId: id }),
  /** One of the pictures on Received: this delivery goes there, and with the first one ever, all after it */
  putAway: (id: TransferId, place: CorePressed) => invoke<void>('portal_put_away', { transferId: id, place }),
  /** Mission 08 §2.6: "Not now" to "Send your copies to <device>?" */
  clipNotNow: (peerId: DeviceId) => invoke<void>('portal_clip_not_now', { peerId }),
  /** History's ✕ (ids) or Clear all (null): off the list, the files stay */
  historyRemove: (ids: HistoryId[] | null) => invoke<void>('portal_history_remove', { ids }),
  clearHistory: () => invoke<void>('portal_clear_history'),
  fixFirewall: () => invoke<string>('portal_fix_firewall'),
  dismiss: (transferId: TransferId) => invoke<void>('portal_dismiss', { transferId }),
  updateStatus: () => invoke<CoreUpdate | null>('portal_update_status'),
  checkUpdates: () => invoke<void>('portal_update_check'),
  /** `anyway`: also over a note on the Shelf that isn't kept yet */
  restartToUpdate: (anyway: boolean) => invoke<void>('portal_update_restart', { anyway }),
  /** What was typed for the Shelf and isn't kept on it yet, from before a start (Mission 12, item 27) */
  draft: () => invoke<ShelfDraft>('portal_draft'),
  /** Something was pasted into a note: is it a private copy? */
  isPrivateCopy: (text: string) => invoke<boolean>('portal_is_private_copy', { text }),
  /** That's what's typed by now, never anything private. False: what was handed over before couldn't be written */
  keepDraft: (draft: ShelfDraft) => invoke<boolean>('portal_keep_draft', { draft }),
  /** Something typed on the Shelf would be lost (it's private), or no more: yes or no, never what. No update restarts over it by itself */
  writing: (on: boolean) => invoke<void>('portal_writing', { on }),
  /** "Quit anyway": Ithmo ends, and there's no answer */
  quit: () => invoke<void>('portal_quit'),
  updateLater: () => invoke<void>('portal_update_later'),
  /** To these devices, or (none) the remembered choice */
  /** The Shelf's text box: typed text, sent like a copy */
  sendText: (peerIds: DeviceId[] | undefined, text: string, isPrivate: boolean) =>
    invoke<string>('portal_send_text', { peerIds: peerIds ?? null, text, private: isPrivate }),
  sendClipboard: (peerIds?: DeviceId[]) => invoke<CoreClipSent>('portal_send_clipboard', { peerIds: peerIds ?? null }),
  /** Send anyway (Mission 11 §7.2): the private copy with this change count, to the person's own computers. What
      was said, or a refusal that's a sentence ("Something else has been copied since.") */
  sendPrivate: (count: number) => invoke<string>('portal_send_private', { count }),
  /** Put on Shelf, for what's on the clipboard now: the private copy with this change count (it's kept
      locked), or (null) whatever text is there. It refuses with a sentence too */
  clipToShelf: (count: number | null) => invoke<void>('portal_clip_to_shelf', { count }),
  /** A key of a note that shows one of the core's messages. It may refuse with a sentence */
  notePress: (id: number, does: CoreDoes) => invoke<string | null>('portal_note_press', { id, does }),
  setClipSync: (peerId: DeviceId, on: boolean) => invoke<void>('portal_set_clip_sync', { peerId, on }),
  clipSyncOff: () => invoke<void>('portal_clip_sync_off'),
  pauseClipSync: (minutes?: number) => invoke<void>('portal_pause_clip_sync', { minutes: minutes ?? null }),
  resumeClipSync: () => invoke<void>('portal_resume_clip_sync'),
  setClipTo: (peerId: DeviceId, to: 'clipboard' | 'shelf') => invoke<void>('portal_set_clip_to', { peerId, to }),
  copyClip: (id: ClipId) => invoke<void>('portal_copy_clip', { id }),
  clipRead: (id: ClipId) => invoke<CoreClipWhole>('portal_clip_read', { id }),
  /** Details → Copy technical log (not synced to other computers) */
  copyTechnicalLog: () => invoke<void>('portal_copy_technical_log'),
  /** Opens the received-files folder */
  openReceived: () => invoke<void>('portal_open_received'),
  /** Saves the technical log in Downloads; its path */
  saveTechnicalLog: () => invoke<string>('portal_save_technical_log'),
  /** "Report a problem": what's in the box, which begins with what Ithmo filled in (`about`:
      names are hidden in that part), and (or not) the end of the log with every name, address
      and file name hidden. A text file in Downloads: its path.
      The log's times are UTC; the report has them as this computer's clock shows them, so
      many minutes ahead of it. */
  saveReport: (what: string, about: string, log: boolean, utcOffsetMin: number) => invoke<string>('portal_save_report', { what, about, log, utcOffsetMin }),
  clearClips: () => invoke<void>('portal_clear_clips'),
  removeClip: (id: ClipId) => invoke<void>('portal_remove_clip', { id }),
  shelfAdd: (name: string, text: string, isPrivate: boolean) => invoke<void>('portal_shelf_add', { name, text, private: isPrivate }),
  /** Only what was changed (null: it wasn't). `seen`: the version its page was opened with; if that isn't
      the newest any more, the core decides, and no text is lost */
  shelfEdit: (id: ShelfId, name: string | null, text: string | null, isPrivate: boolean | null = null, seen: ShelfSeen | null = null) =>
    invoke<ShelfEdited>('portal_shelf_edit', { id, name, text, private: isPrivate, seen }),
  shelfRemove: (ids: ShelfId[] | null) => invoke<void>('portal_shelf_remove', { ids }),
  shelfUndo: () => invoke<void>('portal_shelf_undo'),
  shelfCopy: (id: ShelfId) => invoke<void>('portal_shelf_copy', { id }),
  shelfReveal: (id: ShelfId) => invoke<string | null>('portal_shelf_reveal', { id }),
  setShelfShare: (peer: DeviceId, on: boolean) => invoke<void>('portal_set_shelf_share', { peer, on }),
  /** "Is this your computer?": yours (files, clipboard, Shelf) or someone else's (files) */
  setYours: (peer: DeviceId, yours: boolean) => invoke<void>('portal_set_yours', { peer, yours }),
  /** Text of the app's own on the clipboard (the download link) */
  copyText: (text: string, isPrivate: boolean) => invoke<void>('portal_copy_text', { text, private: isPrivate }),
  shelfPutReceived: (id: ClipId) => invoke<void>('portal_shelf_put_received', { id }),
  saveClipImage: (id: ClipId, name: string) => invoke<string>('portal_save_clip_image', { id, name }),
  /** Text that's too long for the Shelf, as a file to be sent: its path */
  textFile: (name: string, text: string) => invoke<string>('portal_text_file', { name, text }),
  unqueueNext: (id: NextId) => invoke<void>('portal_unqueue_next', { id }),
  shortcut: () => invoke<CoreShortcut>('portal_shortcut'),
  setShortcut: (shortcut: string) => invoke<CoreShortcut>('portal_set_shortcut', { shortcut }),
  /** Whether this build can have an Open at login switch: only a build made on GitHub's computers */
  loginItemAvailable: () => invoke<boolean>('portal_login_item_available'),
  /** Windows: does it really start Ithmo at login? null: not on Windows, ask the plugin */
  loginItemOn: () => invoke<boolean | null>('portal_login_item_on'),
}
