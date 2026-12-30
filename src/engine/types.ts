import type { ClipId, DeviceId, HistoryId, NextId, ShelfId, TransferId } from './ids'
import type { Shown } from './transferState'

export type { ClipId, DeviceId, HistoryId, NextId, ShelfId, TransferId }

/** The OS this window runs on: its chrome and wording (never "which device") */
export type Side = 'mac' | 'win'
/** What a computer does with files from another one (Settings → Devices) */
export type Incoming = 'ask' | 'always' | 'never'
export type Mode = 'files' | 'project'
/** How the link is labelled: Wi-Fi, direct cable (offline), routed Ethernet, anything else */
export type Link = 'wifi' | 'cable' | 'ethernet' | 'other'
export type Theme = 'light' | 'dark'
/** Settings → Appearance */
export type Appearance = 'system' | 'light' | 'dark'

/** A computer: this one or another (Mission 04 §3: keyed by device id) */
export interface Device {
  id: DeviceId
  name: string
  os: string
  /** Short OS name: "Mac", "PC" */
  short: string
  /** How this machine refers to itself: "this Mac" */
  self: string
  /** The icon */
  kind: 'mac' | 'pc' | 'other'
  /** Laptop or desktop, when the computer said (Mission 09 §2.3); without it
      the icon is guessed from the name, as before */
  form?: 'laptop' | 'desktop'
}

/** Why a paired computer isn't there, only as far as it's known (Mission 12 §12) */
export type Away = 'asleep' | 'closed' | 'other_network' | 'disconnected' | 'not_found' | 'offline'

/** Where this computer stands with another one */
export type DeviceStatus =
  /** Paired and connected */
  | 'connected'
  /** Paired, not connected yet: the core is still trying (and says how) */
  | 'connecting'
  /** Paired, and the core says it isn't reachable (after its grace period) */
  | 'unreachable'
  /** Paired, Disconnect was pressed here */
  | 'disconnected'
  /** Found on the network, not paired */
  | 'nearby'
  /** Runs another protocol version */
  | 'incompatible'
  /** It removed this computer: pair again */
  | 'revoked'

/** How connecting to a device is going (from the core) */
export interface ReachInfo {
  /** What it's doing, in plain words: "Trying the address it was last seen at" */
  doing: string
  /** The last failure, in plain words */
  lastFailure?: string
  attempts: number
}

/** The clipboard with one paired device */
export interface PeerClip {
  /** "Send my copies to <device>" (Mission 08 §2.6): this computer's own switch */
  mine: boolean
  /** Marked yours: "Share your clipboard with <device>?" not answered yet */
  ask: boolean
  /** Where its clipboard items go here */
  to: 'clipboard' | 'shelf'
}

export interface Peer extends Device {
  paired: boolean
  status: DeviceStatus
  link?: Link
  reach?: ReachInfo
  /** Back since a moment, and not shown as there yet: keys for it can be pressed (Mission 12 §21) */
  arriving?: boolean
  /** Status unreachable: why */
  why?: Away
  /** …with `offline`: this computer, which has no network ("this Mac") */
  here?: string
  /** What this computer does with its files */
  incoming: Incoming
  /** What it does with this computer's files, once it has said */
  accepts?: Incoming
  /** More than fifty loose things from here arrive together in one folder there, as it has said (Mission 12 §15) */
  oneFolder?: boolean
  /** Status incompatible: which computer needs the update */
  outdated?: 'peer' | 'self' | 'neither'
  /** Its address, for "MacBook Pro (192.168.1.20) wants to pair" */
  addr?: string
  clip?: PeerClip
  /** Sharing the Shelf with it (paired only) */
  shelf?: { mine: boolean; theirs: boolean; answered: boolean }
  /** Paired: "Is this your computer?" (the owner's round). true: yours
      (files, clipboard, Shelf); false: someone else's (files, clipboard by
      hand); undefined: not answered yet, and it counts as someone else's */
  yours?: boolean
}

/** In-window panels that replace the stage */
/** About and Advanced are Settings' two pages (the restyle: Help · About ·
    Advanced keys at its foot); window state only, never sent to the core */
export type Panel = 'settings' | 'about' | 'advanced' | 'connect' | 'doctor' | 'clipboard' | 'shelf' | 'add' | 'details' | 'help' | 'history'
/** Settings' three tabs, for whatever opens it at one of them (Help's keys do) */
export type SettingsTab = 'general' | 'devices' | 'received'

/** The "Report a problem" sheet: open, then saved */
export interface ReportState {
  /** What Ithmo filled in */
  about: string
  /** …now and in a report that wasn't saved: the names in it are hidden in the file */
  hide: string
  /** What the text box opens with: that, and what was typed and not saved the last time */
  words: string
  saving?: boolean
  /** Couldn't be saved, in plain words */
  error?: string
  /** The saved report */
  path?: string
}

export type CheckStatus = 'pass' | 'fail' | 'likely' | 'unknown'

/** One line of the connection doctor */
export interface DoctorCheck {
  id: string
  status: CheckStatus
  title: string
  /** What to do about it, in plain words */
  fix?: string
  /** A settings page that fixes it */
  action?: { label: string; url: string }
}

/** Pairing by typed code (Mission 04 §2): the asker types, the other shows */
export type PairStep = 'asking' | 'asked' | 'code' | 'checking' | 'wrong' | 'paired'

export interface PairingState {
  /** The device being paired */
  peer: DeviceId
  /** Its address, for "MacBook Pro (192.168.1.20) wants to pair" */
  peerAddr: string
  /** This side asked to pair: its person types the code */
  mine: boolean
  step: PairStep
  /** The code to show, "048 213" (only on the computer that was asked) */
  code: string
  /** Wrong codes still allowed */
  triesLeft: number
  /** Set when pairing ended without trust */
  failed?: string
  /** When this step stops working (epoch ms): the code's countdown */
  expiresAt: number
}

export interface SettingsState {
  deviceName: string
  /** How this computer shows on the others (Mission 09 §2.3): laptop or
      desktop, picked by the person or by Ithmo, and why */
  shownAs: {
    form?: 'laptop' | 'desktop'
    choice: 'auto' | 'laptop' | 'desktop'
    reason: 'battery' | 'no_battery' | 'chassis_laptop' | 'chassis_desktop' | 'guessed' | 'picked'
  }
  receiveDir: string
  skipJunk: boolean
  /** "A folder for each device": Ithmo/From MacBook Pro/… */
  folderPerDevice: boolean
  /** Straight into a folder, in an Ithmo folder, or a numbered folder each delivery */
  receiveMode: 'loose' | 'app_folder' | 'numbered'
  /** Somebody chose a folder of their own, instead of Downloads (Mission 12 §16) */
  receiveChosen: boolean
  /** More than fifty at once, straight into the folder: one folder, or loose */
  many: 'folder' | 'loose'
  /** Keep the sender's dates (off: dated on arrival) */
  keepDates: boolean
  /** "Bring Ithmo forward when something arrives" (Mission 08 §2.4) */
  bringForward: boolean
  /** Ithmo's own pop-ups while its window isn't in front, and the one for a private copy (Mission 11 §7.1) */
  showPopups: boolean
  sayNotShared: boolean
  /** The window-edge light (Mission 08 §2.5) */
  edgeLight: boolean
  /** What changed about received files with the update, said once */
  receiveNote?: string
  /** Too many wrong pairing codes: requests are turned down until allowed again */
  pairingLocked: boolean
  /** Who typed the last wrong code, and when ("14:02") */
  pairingLockedBy?: string
  pairingLockedAt?: string
  /** Settings → About */
  appVersion: string
  osVersion: string
  openAtLogin: boolean
  /** Only a build made on GitHub's computers can register a login item; in any other the switch is greyed out */
  openAtLoginAvailable: boolean
  /** This machine's addresses, for typing into the other side */
  addresses: { label: string; address: string }[]
}

export interface FileItem {
  name: string
  kind: 'folder' | 'file'
  bytes: number
  count?: number
  /** Somebody took it off the send while that went (Mission 12 §17) */
  off?: boolean
}

export interface Payload {
  items: FileItem[]
  /** With what's added, and with what went before it in the same send */
  totalBytes: number
  /** What went before these, as transfers of their own */
  before?: { items: number; bytes: number }
}

export type Phase = 'blocked' | 'offer' | 'transfer' | 'paused' | 'done' | 'declined' | 'failed'
/** The receiver's "Files from <sender>" is set to Never */
export type BlockReason = 'not-accepted'
/** Files waiting for a busy device: "Next for Desk PC: 2 files" */
export interface NextItem {
  id: NextId
  peer: DeviceId
  /** What was dropped, by name */
  names: string[]
  folders: number
  /** The device's slot is taken by a paused transfer, not a moving one */
  afterPaused: boolean
}

/** One delivered transfer in History (Mission 07 §4.4.2) */
export interface HistoryEntry {
  id: HistoryId
  at: number
  direction: 'out' | 'in'
  peer: DeviceId
  peerName: string
  items: { name: string; folder: boolean }[]
  files: number
  /** So many more should have come along, and didn’t */
  missed: number
  bytes: number
  available: boolean
  canSendAgain: boolean
  reveal?: string
}

/** Where files are that aren’t on the computer that sends them */
export type CloudPlace = 'icloud' | 'one_drive' | 'google_drive' | 'dropbox' | 'other'

/** Files that are only in the cloud come first, all of them: how far that is, in files and bytes of what’s
    only there. `added`: only files that were added. `over`: they’re here, and now they’re sent */
export interface FromCloud {
  place: CloudPlace
  files: number
  of: number
  bytes: number
  total: number
  added: boolean
  over: boolean
  /** On the computer that sends: none has come for ten minutes. They're still waited for… */
  slow?: boolean
  /** …and so many could go without them */
  rest?: number
}

/** What a transfer that can't go on by itself asks: Ithmo closed unexpectedly
    twice at the same place; what's left to send is gone; or the file that was
    on its way changed while Ithmo was closed */
export type Asks =
  | { why: 'twice' }
  | { why: 'gone'; name: string; more: number }
  | { why: 'changed'; name: string }
  | { why: 'away'; name: string }
  /** These didn’t come from the cloud, and nothing has gone yet (Mission 12 §36) */
  | { why: 'cloud'; place: CloudPlace; files: number; rest: number; items: ListedItem[] }

/** One transfer with one device */
export interface Session {
  /** The core's transfer id (hex) */
  id: TransferId
  /** The other device */
  peer: DeviceId
  direction: 'out' | 'in'
  payload: Payload
  phase: Phase
  block?: BlockReason
  autoAccepted: boolean
  /** How it's going, while it's under way: `transferState` has the words */
  shown?: Shown
  /** Offered a second ago, and a person there has to answer */
  unanswered?: boolean
  /** "Try again now" was just pressed, and it's being tried (Mission 12 §5) */
  trying?: boolean
  /** Files added since it began: they wait to go with it (Mission 11 §3.2).
      `asks`: a person there is asked first */
  added?: { items: number; asks: boolean; things: AddedThing[]; joined: AddedThing[] }
  /** Sender: the person there took so many of them off (Mission 12 §17) */
  takenOff?: number
  /** While it comes: more than fifty loose things, and they go into one folder (Mission 12 §15) */
  oneFolder?: boolean
  /** It was offered while another was on screen already: it comes in once it
      starts, or once somebody there has to answer */
  late?: boolean
  /** The core is already done; the window is finishing the arrival moment */
  held?: boolean
  elapsed?: number
  linkAtEnd?: Link
  /** Where the files landed and what had to change */
  result?: TransferResult
  /** Not all that should have gone did (Mission 12 §37); with `failed`: none of it */
  missed?: Missed
  /** What Received asks about where it is */
  putAway?: PutAway
  /** Why it stopped */
  failure?: string
  /** It can't go on by itself: what it asks the person here (Mission 11 §2.7) */
  asks?: Asks
  /** The other computer asks the person there */
  waitingThere?: boolean
  /** It waits for this file, which is only in the cloud and is being fetched */
  cloud?: string
  /** Before anything goes: all that’s only in the cloud, here or on the computer that sends */
  fromCloud?: FromCloud
  /** Cancelled by a person on the other computer (Mission 08 §2.3) */
  cancelledBy?: string
  /** The percentage is known for sure (false: don't show one) */
  percentKnown?: boolean
  /** Stopped because Cancel was pressed on this computer */
  cancelled?: boolean
  /** Sender, stopped or cancelled: the same items can go again */
  canSendAgain?: boolean
  /** Receiver: the folder its files are (or will be) saved in */
  saveTo?: string
}

/** So many files of so many didn't go, the first of them by name, each with the reason in a sentence */
export interface Missed {
  files: number
  of: number
  items: ListedItem[]
}

export interface TransferResult {
  savedTo?: string
  /** What Show in Finder shows: the first item, or the folder they're together in */
  revealPath?: string
  /** Which item the success screen shows, by its name (the same one on both computers), and where it is on this one:
      received, where it was saved; sent, where it was sent from. `picture`: its own can stand there, it isn't one of
      a few pixels (Mission 12 §20) */
  cover?: string
  firstPath?: string
  picture?: boolean
  /** One received file that's safe to Open (the core decides: never apps, scripts or archives) */
  openPath?: string
  files: number
  /** What went, in all of the send's parts */
  bytes: number
  renamed: number
  skipped: number
  longPaths: number
  /** Already there after a pause, not sent again (left out of the speed) */
  keptBytes: number
  /** Which items were left out, and why (the first 50) */
  skippedItems: ListedItem[]
  /** Which names changed, to what, and why (the first 50) */
  renamedItems: ListedItem[]
  /** So many of the names were taken where they're saved, and which (the first 50) */
  taken: number
  takenNames: { name: string; savedAs: string }[]
  notes: string[]
}

/** One thing that was added to a send under way. `ends`: where it ends, in bytes, once it's a part of the send */
export interface AddedThing extends FileItem {
  id: number
  ends?: number
}

/** Where a delivery can be put, once it's there */
export type Place = 'loose' | 'together' | 'app_folder' | 'numbered'
/** What can be pressed. `apart`: so many at once, with the first delivery's question, loose after all (the key in the
    line about them; `loose` is the picture, and that's about what comes from now on) */
export type Pressed = Place | 'apart'

/** What Received asks about where it is (Mission 11 §4.5, §8.2) */
export interface PutAway {
  /** More than fifty at once: loose or together. Else the first delivery ever: where files go from now on */
  many: boolean
  /** What was pressed last; while it's `moving`, they're on their way there. (So many at once stay where `together`
      says, whatever is chosen with the first delivery ever) */
  chosen: Place
  /** Somebody has pressed one of them here */
  answered: boolean
  /** …and "Do this whenever more than 50 arrive" was ticked for it here */
  ticked: boolean
  /** The folder they'd be together in, or are in: "From Desk PC, 22 Dec" */
  folder: string
  /** The folder they're loose in, by its name: "Downloads" */
  loose: string
  moving: boolean
  /** "2 files stayed in Downloads." */
  note?: string
  /** With the first delivery ever, when that's more than fifty at once: they're in one folder, or loose (Mission 12 §5) */
  together?: boolean
}

/** An item a done screen names: "Docs/link.txt", "a link (shortcut): links aren’t sent" */
export interface ListedItem {
  path: string
  why: string
}

/** One line of the story Details tells (Mission 04 §1.6) */
export interface LogLine {
  id: number
  /** When it happened ("19:31:04"); the first of a run of repeats */
  time: string
  tag: string
  /** Plain words */
  text: string
  /** The technical part, after */
  detail?: string
  /** Neutral unless something is wrong and affects you (warn) or failed and needs you (err) */
  tone?: 'warn' | 'err' | 'dim'
  /** The same line this many times in a row */
  count: number
  /** When the last of the repeats happened ("19:31") */
  last?: string
}

export interface DevState {
  open: boolean
  theme: Theme
  reducedMotion: boolean
  /** Developer setting: show the Project · Paid tab (off) */
  projectTab: boolean
}

/** Something waiting in the send list: collected, then sent in one go */
export interface QueuedItem {
  path: string
  name: string
  /** null while it's being counted */
  kind: 'file' | 'folder' | null
  bytes?: number
  /** Files in a folder */
  count?: number
  /** Unreadable, or a link: it won't be sent */
  unusable?: boolean
  /** What of it is only in the cloud (`room`: so much this computer could still take, if it says) */
  cloud?: { place: CloudPlace; files: number; bytes: number; room: number | null }
  /** An image: a small picture of it, as a data: URL (the owner's Send review) */
  preview?: string
}

/** Where the app is with updates (Settings → About and the notice) */
export type UpdateState =
  | 'idle'
  | 'checking'
  | 'upToDate'
  /** No feed has anything published yet (before the first stable release) */
  | 'nothingYet'
  /** There's a newer version, but this Mac's macOS is too old for it */
  | 'needsNewer'
  | 'available'
  | 'downloading'
  | 'ready'
  | 'waiting'
  | 'installing'
  | 'failed'

export interface UpdateInfo {
  state: UpdateState
  /** The running version */
  current: string
  /** The version on offer, and what's new in it */
  version?: string
  notes?: string
  percent?: number
  /** Waiting: the device(s) the running transfer is with */
  peer?: string
  /** Failed: what happened, in plain words */
  message?: string
  /** Too new for this Mac: what it needs, "macOS 14" */
  needs?: string
  /** Later was pressed for this version */
  dismissed: boolean
  /** Restart was pressed: the window shows the download and install */
  requested: boolean
  /** Install updates automatically */
  auto: boolean
  /** Get test builds */
  testBuilds: boolean
  checkedAt?: number
}

/** One clipboard item that arrived (the Shelf) */
export interface ClipItem {
  id: ClipId
  from: string
  /** The device it came from */
  fromId?: DeviceId
  at: number
  kind: string
  summary: string
  preview: string
  copyable: boolean
  /** Also put on this computer's clipboard (false: Shelf only) */
  pasted: boolean
  /** Sent as private on purpose: no preview; marked private when copied */
  private: boolean
  /** An image's small preview (data URL) */
  thumb?: string
  /** The same text is on the Shelf: which item it is there */
  shelfId?: ShelfId
}

/** All of an item in Recent, once it's opened: its text, or its picture (data URL) */
export interface ClipWhole {
  text?: string | null
  picture?: string | null
  /** The text goes on: this is only its beginning */
  more?: boolean
}

/** One item on the Shelf (Mission 05 §3.2) */
export interface ShelfItem {
  id: ShelfId
  /** "Vercel key", or empty */
  name: string
  /** The first line; undefined for a private item (its text stays in the core) */
  preview?: string
  private: boolean
  /** Where it was added */
  from: string
  fromName: string
  mine: boolean
  at: number
  /** Its version: another number once it was changed, on whichever computer */
  stamp: number
  /** Kept from Clipboard's Recent: its row says so */
  kept?: boolean
}

/** The version of an item that its page was opened with, and what it said: the core judges a change by it */
export interface ShelfSeen {
  text: string
  private: boolean
  stamp: number
}

/** What's typed for the Shelf and isn't kept yet, as this computer has it written down while it's typed: the new note, and
    items' new texts with the versions they were changed from. Never anything private
    (crates/portal-core/src/draft.rs) */
export interface ShelfDraft {
  note: string
  changes: { id: ShelfId; text: string; was: ShelfSeen }[]
}

/** What became of a change: saved; kept as an item of its own, beside a text that somebody changed on
    another computer meanwhile; or nothing, as the item is gone */
export type ShelfEdited = 'saved' | 'beside' | 'gone'

/** The shared clipboard */
export interface ClipboardInfo {
  /** Copies sync with at least one device right now */
  sync: boolean
  /** Paused here until then (epoch ms; 0: until Ithmo restarts) */
  paused?: number
  /** Accelerator form, e.g. "Control+Alt+Super+C" */
  shortcut: string
  defaultShortcut: string
  shortcutError?: string
  items: ClipItem[]
}

/** Good news, in a note for a few seconds (noteWords.ts, `saidNote`): "Sent to Desk PC" · "Paste it there with ⌘V." */
export interface Said {
  text: string
  more?: string
}

export type NoteIcon = 'lock' | 'ok' | 'warn' | 'photo' | 'file' | 'folder' | 'laptop' | 'desktop'

/** What a key of a note does. The first three are answered in the note itself: a refusal takes the place of
    its line. The others are the window's own: the note goes, and what comes of it is said as ever */
export type NoteDoes =
  /** A key of the core's own message */
  | { type: 'core'; does: string }
  /** Send anyway: the private copy with this change count, and no other */
  | { type: 'sendPrivate'; count: number }
  /** Put on Shelf: that private copy, or (null) whatever text is on the clipboard now */
  | { type: 'clipToShelf'; count: number | null }
  | Action

export interface NoteKey {
  label: string
  /** The one most people will want */
  main?: boolean
  does: NoteDoes
}

/** What failed or needs a decision, and good news, in a note over the card (Mission 11 §7.2) */
export interface Note {
  id: number
  /** What it's about: a newer one about the same takes its place, another waits behind it */
  kind: string
  icon: NoteIcon
  /** "Anna’s laptop" and "wants to send": without room for both, the name gives way */
  title: { name?: string; words: string }
  /** What to know or do about it ('': the title says it all) */
  line: string
  /** At most two. With none it goes by itself */
  keys: NoteKey[]
  /** Something went wrong: a screen reader says it at once */
  failed: boolean
  /** The core's number, for one of its messages */
  core?: number
  /** A key was pressed, and the answer isn't there yet */
  busy?: boolean
  /** Somebody waits for an answer, and it has been seen in what the core says: once it isn't any more, it was
      answered elsewhere */
  asked?: boolean
}

/** What Copy did on a finished delivery (Mission 11 §4.2) */
export interface CopyAnswer {
  id: TransferId
  at: number
  /** It worked, a moment ago: the key says so */
  fresh: boolean
  /** What isn't there any more: some of it, or (nothing was copied) all */
  said?: string
}

export interface World {
  /** The core has answered (until then the stage stays empty: no flash of
      "Looking for your other computer" at start) */
  ready: boolean
  /** This computer */
  me: Device
  /** Every other device: paired first, then nearby */
  peers: Peer[]
  /** Where files and the clipboard go: the remembered choice (device ids) */
  target: DeviceId[]
  /** The device single-device screens talk about: the one being paired, the
      only paired one, else the first that matters */
  focus?: Peer
  /** The shared clipboard (absent until the core answers) */
  clipboard?: ClipboardInfo
  /** Updates (absent until the shell answers) */
  update?: UpdateInfo
  /** When the search for other computers (re)started, epoch ms */
  searchStartedAt: number
  panel: Panel | null
  /** Received came over this page: Done leads back to it (Mission 12, item 10) */
  back?: Panel | 'send'
  /** …and who was asking then: that waits where it was. Whoever asks after that comes first */
  asked?: readonly TransferId[]
  /** "Report a problem", open over whatever screen is there */
  report?: ReportState
  /** Settings opened by a note's key, or by one of Help's: the tab */
  helpTopic?: string
  /** When it was asked for: the same tab can be meant again */
  topicAt?: number
  pairing: PairingState | null
  settings: SettingsState
  doctor: DoctorCheck[]
  connect: { busy: boolean; error?: string }
  /** The doctor's firewall "Fix it" (running, or what it said) */
  fix?: { busy: boolean; ok?: boolean; text?: string }
  /** Files are being dragged over the window (native drag events) */
  dragOver: boolean
  /** Files and folders collected for the next send */
  queue: QueuedItem[]
  /** What goes next to a busy device, earliest first (Mission 05 §1.5) */
  next: NextItem[]
  /** The Shelf, newest first (Mission 05 §3.2) */
  shelf: ShelfItem[]
  /** The newest few delivered transfers, and how many History keeps
      (Mission 07 §4.4.2) */
  recent: HistoryEntry[]
  historyCount: number
  /** Every History entry, while History is open (fetched from the core) */
  history?: HistoryEntry[]
  /** Files were staged by "Send with Ithmo" and there's a choice of where:
      the chooser opens (when) */
  chooseAt?: number
  /** A private Shelf item revealed for a few seconds (memory only) */
  revealed?: { id: ShelfId; text: string }
  /** "Is this your computer?" left unanswered this session: asked again
      next time Ithmo opens */
  ownerSkipped: string[]
  /** Pictures of finished transfers' images, by path (the success screen) */
  previews: Record<string, string>
  /** What Copy did on a finished delivery, until the next press */
  copied?: CopyAnswer
  /** Devices whose pairing request was ignored here (this session) */
  ignored: string[]
  mode: Mode
  /** Every transfer on screen, oldest first */
  sessions: Session[]
  /** What failed or needs a decision, and good news: the first one shows, the others wait */
  notes: Note[]
  logs: LogLine[]
  dev: DevState
  appearance: Appearance
  /** The welcome, once (Mission 09 §2.1): 'welcome' until it's finished or
      skipped. There is no tour any more (Mission 10 §2): first-time tips. */
  firstRun: 'welcome' | 'done'
}

export type Action =
  | { type: 'accept'; id: TransferId; always?: boolean }
  | { type: 'decline'; id: TransferId }
  | { type: 'cancel'; id: TransferId }
  /** Resume, or Send again, on a transfer that asks (`Asks`) */
  | { type: 'continue'; id: TransferId }
  /** What didn’t come from the cloud stays behind */
  | { type: 'sendTheRest'; id: TransferId }
  /** × on what was added to a send, or on all of it (`null`): it doesn't go, or doesn't come, after all (Mission 12 §17) */
  | { type: 'takeOff'; id: TransferId; ids: number[] | null }
  | { type: 'pause'; id: TransferId }
  | { type: 'historySendAgain'; id: HistoryId }
  /** Mission 08 §6.1: Copy on a delivery (its id) */
  | { type: 'copyReceived'; id: TransferId }
  /** One of the pictures on Received: it goes there; with the first delivery ever, all after it too */
  | { type: 'putAway'; id: TransferId; place: Pressed }
  /** Help → Show tips again: also the question on the first delivery (Mission 11 §8.2) */
  | { type: 'showTipsAgain' }
  /** Mission 08 §2.6: "Not now" to the question after pairing */
  | { type: 'clipNotNow'; id: DeviceId }
  /** "Is this your computer?" answered, or changed in Settings */
  | { type: 'setYours'; id: DeviceId; yours: boolean }
  /** Left the question without an answer: asked again next time Ithmo opens */
  | { type: 'ownerSkip'; id: DeviceId }
  /** Send's Recent: take this one delivery off the home screen (it stays in
      History). `oldest` is the time of the oldest row that was showing: nothing
      older slides up into the place it leaves. */
  | { type: 'recentRemove'; id: HistoryId; oldest: number }
  /** "Copy the download link" */
  | { type: 'copyDownloadLink' }
  | { type: 'clearHistory' }
  /** History's ✕ (ids) or Clear all (null): off the list, the files stay */
  | { type: 'historyRemove'; ids: HistoryId[] | null }
  /** A picture of a finished transfer's image (the success screen), once */
  | { type: 'preview'; path: string }
  | { type: 'chooseTargetShown' }
  | { type: 'shelfHide' }
  | { type: 'resume'; id: TransferId }
  /** "Try again now": this computer is looked for at once (Mission 12 §5) */
  | { type: 'tryNow'; id: DeviceId }
  /** The Shelf (Mission 05 §3.2). `answered`: the core's yes or no, for whoever
      asked: what was typed may go only once it's kept (Mission 11 §6) */
  | { type: 'shelfAdd'; name: string; text: string; private: boolean; answered?: (ok: boolean) => void }
  /** A kept item's page: what was changed on it (null: it wasn't), and the version it was opened with.
      `answered`: what became of it; null: refused, and nothing was changed */
  | { type: 'shelfEdit'; id: ShelfId; text: string | null; private: boolean | null; seen: ShelfSeen; answered?: (said: ShelfEdited | null) => void }
  /** A kept item's whole text, for its page. Only whoever asked gets it: a
      private one is nowhere else in the window */
  | { type: 'shelfRead'; id: ShelfId; answered: (text: string) => void }
  | { type: 'shelfRemove'; ids: ShelfId[] | null }
  | { type: 'shelfCopy'; id: ShelfId }
  /** Words of a private note, copied with the keys. `answered`: they're on the clipboard */
  | { type: 'copyPrivate'; text: string; answered?: () => void }
  | { type: 'shelfReveal'; id: ShelfId }
  | { type: 'setShelfShare'; id: DeviceId; on: boolean }
  /** Put on Shelf: from a not-synced private copy, or a received text */
  | { type: 'shelfPutReceived'; id: ClipId }
  | { type: 'saveClipImage'; id: ClipId }
  /** ✕ on files waiting for a busy device */
  | { type: 'unqueueNext'; id: NextId }
  /** The same items again, after a stop or a cancel */
  | { type: 'sendAgain'; id: TransferId }
  /** `asked`: where files go from now on was asked there, and nothing else was chosen */
  /** A delivery is done, and a page is open: Received comes over it */
  | { type: 'showReceived' }
  /** A delivery is done, and something else has the screen: a note says so */
  | { type: 'sayArrived'; id: TransferId }
  | { type: 'dismiss'; id: TransferId; asked?: boolean }
  /** A key of the note showing, by its place, and its × */
  | { type: 'noteKey'; id: number; key: number }
  | { type: 'noteClose'; id: number }
  | { type: 'setMode'; mode: Mode }
  /** Where files and the clipboard go (remembered) */
  | { type: 'setTarget'; ids: DeviceId[] }
  | { type: 'dev'; patch: Partial<DevState> }
  /** `topic`: which of Settings' tabs is meant */
  | { type: 'openPanel'; panel: Panel | null; topic?: string }
  /* Report a problem (Mission 11 §11.2): a sheet over whatever is there. `about` is what
     Ithmo knows already */
  | { type: 'openReport'; about?: string }
  | { type: 'saveReport'; what: string; log: boolean }
  /** Shows the saved one in Finder or File Explorer, and closes the sheet */
  | { type: 'showReport' }
  /** `words`: what's in the box, kept for the next time */
  | { type: 'closeReport'; words: string }
  | { type: 'pair'; id: DeviceId }
  /** Show code, Ignore, Cancel, OK, Allow pairing again */
  | { type: 'pairing'; action: 'showCode' | 'ignore' | 'cancel' | 'dismiss' | 'allowAgain' }
  /** The code as typed (the asker) */
  | { type: 'pairCode'; code: string }
  | { type: 'connect'; address: string }
  | { type: 'retrySearch' }
  | {
      type: 'saveSettings'
      patch: Partial<Pick<SettingsState, 'deviceName' | 'skipJunk' | 'folderPerDevice' | 'receiveMode' | 'many' | 'keepDates' | 'bringForward' | 'showPopups' | 'sayNotShared' | 'edgeLight'>> & {
        autoUpdate?: boolean
        testBuilds?: boolean
        clipboardSync?: boolean
        clearReceiveNote?: boolean
      }
    }
  /** `id`: on Received, where the first delivery goes there, too */
  | { type: 'chooseReceiveDir'; id?: TransferId }
  /** Opens the received-files folder */
  | { type: 'openReceived' }
  | { type: 'setOpenAtLogin'; value: boolean }
  | { type: 'setAppearance'; value: Appearance }
  /** The welcome's Get started or Skip: on to the normal pairing screen, or
      straight to the app when a computer is already paired. `skip`: without the tips (Mission 12, item 34) */
  | { type: 'endWelcome'; skip?: boolean }
  /** Settings → Advanced → Show the welcome again (support and the owner's
      test rounds; it clears the tips too and starts from a clean window) */
  | { type: 'showWelcomeAgain' }
  | { type: 'renamePeer'; id: DeviceId; name: string }
  | { type: 'removePeer'; id: DeviceId }
  | { type: 'setPeerIncoming'; id: DeviceId; value: Incoming }
  /** Disconnect (false) or Connect (true) */
  | { type: 'setConnected'; id: DeviceId; value: boolean }
  | { type: 'pickFiles'; folders?: boolean }
  /** Files that couldn't be read when they were added, or handed over from outside: once more */
  | { type: 'addPaths'; paths: string[] }
  | { type: 'takeStaged' }
  /** The window couldn't read how things are when it opened: it opens again */
  | { type: 'startAgain' }
  /* The send list: collect, then send in one go */
  | { type: 'unqueue'; path: string }
  | { type: 'clearQueue' }
  | { type: 'sendQueue' }
  | { type: 'reveal'; path?: string }
  /** Open a received document, image or media file (Mission 05 §1.6) */
  | { type: 'openFile'; path: string }
  | { type: 'openUrl'; url: string }
  /** The doctor's "Fix it" for Windows Firewall (asks for an administrator) */
  /** What's too long for the Shelf goes to the ticked computers as a file (never a private one). `what`: the new
      note, or the item whose text it is; `answered`: it's on its way, or a note says why not */
  | { type: 'sendNoteAsFile'; text: string; what: ShelfId | 'note'; answered?: () => void }
  | { type: 'fixFirewall' }
  /* Clipboard */
  | { type: 'sendClipboard'; ids?: DeviceId[] }
  /** The Shelf's text box */
  | { type: 'sendText'; ids?: DeviceId[]; text: string; private?: boolean }
  | { type: 'removeClip'; id: ClipId }
  /** Files from the clipboard, as a normal transfer to the ticked devices. `to`: only to these (the ones
      that didn't take them the first time) */
  | { type: 'sendPaths'; paths: string[]; to?: DeviceId[] }
  | { type: 'copyClip'; id: ClipId }
  | { type: 'clipRead'; id: ClipId; answered: (whole: ClipWhole) => void }
  /* Details */
  | { type: 'copyTechnicalLog' }
  | { type: 'saveTechnicalLog' }
  | { type: 'clearClips' }
  | { type: 'setShortcut'; shortcut: string }
  | { type: 'setClipSync'; id: DeviceId; on: boolean }
  | { type: 'clipSyncOff' }
  | { type: 'pauseClipSync'; minutes?: number }
  | { type: 'resumeClipSync' }
  | { type: 'setClipTo'; id: DeviceId; to: 'clipboard' | 'shelf' }
  /* Updates */
  | { type: 'checkUpdates' }
  /** `anyway`: also over a note on the Shelf that isn't kept yet */
  | { type: 'restartToUpdate'; anyway?: boolean }
  | { type: 'updateLater' }
