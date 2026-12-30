import type { Away, Device, Peer, SettingsState, World } from '../engine/types'
import { transferState } from '../engine/transferState'
import type { Presence } from '../engine/transferState'
import { busyWith } from '../engine/views'
import { names } from '../engine/words'
import { APP_NAME } from '../platform'

export type { Presence }
export function presenceOf(status: Peer['status'] | 'searching'): Presence {
  if (status === 'connected') return 'on'
  if (status === 'connecting') return 'trying'
  // Mission 08 §4.8: away is grey; an update needed is amber (waiting on a person)
  if (status === 'incompatible') return 'warn'
  return 'off'
}

/** A computer that isn't there: only what Ithmo knows (Mission 12 §12; it was one word for
    all of them, also for one on another network). Asleep and closed there it has said itself;
    another network is where this computer is, and not where the two last met; disconnected means that
    somebody pressed Disconnect there; anything else wasn't found. And without a network of its own this
    computer knows nothing of any other: then it's about this one (`offline`). The menu's words (`tray.rs`) are the same: `src-tauri/tests/fixtures/away.json` */
const AWAY: Record<Exclude<Away, 'offline'>, { word: string; sentence: (name: string) => string }> = {
  asleep: { word: 'Asleep', sentence: (name) => `${name} is asleep` },
  closed: { word: `${APP_NAME} is closed there`, sentence: (name) => `${APP_NAME} is closed on ${name}` },
  other_network: { word: 'On another network', sentence: (name) => `${name} is on another network` },
  disconnected: { word: 'Disconnected', sentence: (name) => `${name} disconnected from this computer` },
  not_found: { word: 'Not found', sentence: (name) => `${name} wasn’t found` },
}
/** "This Mac is offline" */
const offline = (here = 'this computer') => `${here.charAt(0).toUpperCase()}${here.slice(1)} is offline`
const whyAway = (p: Pick<Peer, 'status' | 'why'>): Away | undefined => (p.status === 'unreachable' ? (p.why ?? 'not_found') : undefined)

/** A paired computer's state, in a word or two: one honest word, the same
    wherever it shows (the owner's Send review: the header said "Older
    version" while the chip said "Away" for the same computer). Connected,
    Needs update; Connecting… and Disconnected while they're true; and for one
    that isn't there only what's known (`AWAY`, Mission 12 §12). */
export function statusWord(peer: Pick<Peer, 'status' | 'outdated' | 'why' | 'here'>): string {
  switch (peer.status) {
    case 'connected':
      return 'Connected'
    case 'connecting':
      return 'Connecting…'
    case 'unreachable':
      return peer.why === 'offline' ? offline(peer.here) : AWAY[peer.why ?? 'not_found'].word
    case 'disconnected':
      return 'Disconnected'
    case 'incompatible':
      // "Needs update" only for a computer that's behind; when this one is,
      // it says so (beta.1 called a newer computer "Older version")
      return peer.outdated === 'self' ? 'Update this computer' : peer.outdated === 'neither' ? 'Not compatible' : 'Needs update'
    case 'nearby':
      return 'Not paired'
    case 'revoked':
      return 'Removed this computer'
  }
}

/** A computer's state as a sentence about it, from the same word the tile
    shows (Mission 10 §1.3): Clipboard, the Send screen and the rest never
    word it themselves. */
export function statusSentence(peer: Pick<Peer, 'name' | 'status' | 'outdated' | 'why' | 'here'>): string {
  switch (peer.status) {
    case 'connected':
      return `${peer.name} is connected`
    case 'connecting':
      return `Connecting to ${peer.name}…`
    case 'unreachable':
      return peer.why === 'offline' ? offline(peer.here) : AWAY[peer.why ?? 'not_found'].sentence(peer.name)
    case 'disconnected':
      return `${peer.name} is disconnected`
    case 'incompatible':
      return peer.outdated === 'self' ? 'Update this computer' : peer.outdated === 'neither' ? `Not compatible with ${peer.name}` : `${peer.name} needs an update`
    case 'nearby':
      return `${peer.name} isn’t paired`
    case 'revoked':
      return `${peer.name} removed this computer`
  }
}

/** The same for several computers that share one state: "A and B are asleep".
    Anything connecting wins ("Connecting to B…"). */
export function statusSentences(peers: Pick<Peer, 'name' | 'status' | 'outdated' | 'why' | 'here'>[]): string {
  const trying = peers.filter((p) => p.status === 'connecting')
  if (trying.length) return `Connecting to ${names(trying.map((p) => p.name))}…`
  const first = peers[0]
  const same = peers.filter((p) => p.status === first.status && p.outdated === first.outdated && whyAway(p) === whyAway(first))
  if (same.length === 1) return statusSentence(first)
  const one = statusSentence({ ...first, name: '§' })
  const all = names(same.map((p) => p.name))
  return one.replace('§ is', `${all} are`).replace('§ wasn’t', `${all} weren’t`).replace('§', all)
}

/** Its one line in the device panel: what it's doing with this computer, in
    the words of the one table (Mission 11 §2.8), else its state; with the
    dot's colour */
export function peerState(w: World, peer: Peer): { word: string; presence: Presence } {
  // Paired a moment ago: "Just paired" while the question is asked (board 1)
  if (w.pairing?.step === 'paired' && w.pairing.peer === peer.id && peer.status === 'connected') return { word: 'Just paired', presence: 'on' }
  const x = busyWith(w, peer.id)
  if (!x) return { word: statusWord(peer), presence: presenceOf(peer.status) }
  if (x.phase === 'offer' && x.direction === 'in') return { word: 'Wants to send', presence: 'warn' }
  return transferState(x, peer.name, w.me.self).tile
}

/** What to do when computers can't talk, on each side (Mission 09 §9.2):
    the one behind updates itself, the newer one says which needs it, and on
    the same version neither is blamed. */
export function versionAdvice(who: string[], outdated: Peer['outdated']): string {
  const many = who.length > 1
  if (outdated === 'self') return `Update this computer to use ${APP_NAME} with ${names(who)}.`
  if (outdated === 'neither') return `${names(who)} ${many ? 'aren’t' : 'isn’t'} compatible with this version.`
  return `${names(who)} ${many ? 'need' : 'needs'} an update to work with this one.`
}

/** Laptop or desktop, for a computer's icon (Mission 09 §2.3): what it says it
    is, else a name that says ("Studio iMac", "Old Laptop", Review 07), else a
    Mac is taken for a laptop and anything else for a desktop */
export function isLaptop(device: Pick<Device, 'kind' | 'form'> & { name?: string }): boolean {
  if (device.form) return device.form === 'laptop'
  const name = device.name ?? ''
  if (/book|laptop|notebook|surface|thinkpad/i.test(name)) return true
  if (/imac|mac ?mini|mac ?studio|mac ?pro\b|desktop|tower|\bpc\b/i.test(name)) return false
  return device.kind === 'mac'
}

/** "Mac laptop", "Windows desktop" (Mission 09 §2.3, the pairing list); the
    system's name alone when the computer didn't say */
export function kindWords(device: Pick<Device, 'kind' | 'os' | 'form'>): string {
  if (!device.form) return device.os
  const system = device.kind === 'mac' ? 'Mac' : device.os
  return `${system} ${device.form}`
}

/** The Change sheet's reason line (Mission 09 §2.2): why this computer shows
    as what it does */
export function kindReasonLine(
  reason: SettingsState['shownAs']['reason'],
  form: 'laptop' | 'desktop',
  side: 'mac' | 'win',
): string {
  const picked = `${APP_NAME} picked ${form === 'laptop' ? 'Laptop' : 'Desktop'}`
  const self = side === 'mac' ? 'this Mac' : 'this PC'
  switch (reason) {
    case 'battery':
      return `${picked} because ${self} has a battery.`
    case 'no_battery':
      return `${picked} because ${self} has no battery.`
    case 'chassis_laptop':
      return `${picked} because Windows says this PC is a laptop.`
    case 'chassis_desktop':
      return `${picked} because Windows says this PC is a desktop.`
    case 'picked':
      return 'You picked this.'
    case 'guessed':
      return `${APP_NAME} couldn’t tell, so it guessed.`
  }
}

/** Waiting for your computers (Mission 09 §4): the paired computers when
    none of them is there; none otherwise */
export function allAsleep(w: Pick<World, 'peers'>): Peer[] | null {
  const paired = w.peers.filter((p) => p.paired && p.status !== 'revoked')
  return paired.length > 0 && paired.every((p) => p.status === 'unreachable') ? paired : null
}

/** The card's line: why they aren't there, and what to do about it */
export function waitingLine(gone: Pick<Peer, 'name' | 'status' | 'why' | 'here'>[]): string {
  const [first, second] = gone
  const why = whyAway(first)
  if (why === 'offline') return `${statusSentence(first)}. ${gone.length > 1 ? 'They connect by themselves' : `${first.name} connects by itself`} when the network is back.`
  if (gone.length === 1) return `${statusSentence(first)}. ${WAITING[why ?? 'not_found'][0]}`
  if (gone.every((p) => whyAway(p) === why)) return WAITING[why ?? 'not_found'][gone.length === 2 ? 1 : 2]
  if (gone.length === 2) return `${statusSentence(first)}, and ${statusSentence(second)}.`
  return `None of them is there right now. Wake one and open ${APP_NAME} on it.`
}
/** What to do with one, with two of the same and with more */
const WAITING: Record<Exclude<Away, 'offline'>, [string, string, string]> = {
  asleep: ['Wake it, and it connects by itself.', 'Both are asleep. Wake one, and it connects by itself.', 'They’re all asleep. Wake one, and it connects by itself.'],
  closed: [
    'Open it there, and it connects by itself.',
    `${APP_NAME} is closed on both. Open it on one, and it connects by itself.`,
    `${APP_NAME} is closed on all of them. Open it on one, and it connects by itself.`,
  ],
  // (two on one guest network that can't see each other look just like this)
  other_network: [
    'Put both on the same network. Some guest Wi-Fis keep devices apart.',
    'Both are on another network. Put all three on the same network. Some guest Wi-Fis keep devices apart.',
    'They’re all on another network. Put them on the same network as this computer. Some guest Wi-Fis keep devices apart.',
  ],
  disconnected: [
    'Press Connect there.',
    'Both disconnected from this computer. Press Connect on one of them.',
    'They all disconnected from this computer. Press Connect on one of them.',
  ],
  not_found: [
    'It may be off, asleep or on another Wi-Fi.',
    'Neither was found. They may be off, asleep or on another Wi-Fi.',
    'None of them was found. They may be off, asleep or on another Wi-Fi.',
  ],
}
