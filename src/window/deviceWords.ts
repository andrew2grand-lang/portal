import type { DeviceId } from '../engine/ids'
import type { Device, Peer, SettingsState, World } from '../engine/types'
import { names } from '../engine/words'
import { APP_NAME } from '../platform'

/** The dot's colour: connected green, trying hollow, trouble orange, else grey */
export type Presence = 'on' | 'active' | 'trying' | 'warn' | 'off'
export function presenceOf(status: Peer['status'] | 'searching'): Presence {
  if (status === 'connected') return 'on'
  if (status === 'connecting') return 'trying'
  // Mission 08 §4.8: away is grey; an update needed is amber (waiting on a person)
  if (status === 'incompatible') return 'warn'
  return 'off'
}

/** A paired computer's state, in a word or two: one honest word, the same
    wherever it shows (the owner's Send review: the header said "Older
    version" while the chip said "Away" for the same computer). Connected,
    Asleep or off, Needs update; Connecting… and Disconnected while they're true. */
export function statusWord(peer: Pick<Peer, 'status' | 'outdated'>): string {
  switch (peer.status) {
    case 'connected':
      return 'Connected'
    case 'connecting':
      return 'Connecting…'
    case 'unreachable':
      // Mission 09 §4: what it most likely is
      return 'Asleep or off'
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
export function statusSentence(peer: Pick<Peer, 'name' | 'status' | 'outdated'>): string {
  switch (peer.status) {
    case 'connected':
      return `${peer.name} is connected`
    case 'connecting':
      return `Connecting to ${peer.name}…`
    case 'unreachable':
      return `${peer.name} is asleep or off`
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

/** The same for several computers that share one state: "A and B are asleep
    or off". Anything connecting wins ("Connecting to B…"). */
export function statusSentences(peers: Pick<Peer, 'name' | 'status' | 'outdated'>[]): string {
  const trying = peers.filter((p) => p.status === 'connecting')
  if (trying.length) return `Connecting to ${names(trying.map((p) => p.name))}…`
  const first = peers[0]
  const same = peers.filter((p) => p.status === first.status && p.outdated === first.outdated)
  if (same.length === 1) return statusSentence(first)
  const one = statusSentence({ ...first, name: '§' })
  return one.replace('§ is', `${names(same.map((p) => p.name))} are`).replace('§', names(same.map((p) => p.name)))
}

/** What a computer is doing with this one right now, in a word or two:
    "Sending", "Receiving", "Paused", "Wants to send" */
export function activity(w: World, id: DeviceId): string | undefined {
  const x = w.sessions.find((s) => s.peer === id && (s.phase === 'transfer' || s.phase === 'paused' || s.phase === 'offer'))
  if (!x) return undefined
  if (x.phase === 'paused') return x.resuming ? 'Resuming…' : 'Paused'
  if (x.phase === 'offer') return x.direction === 'in' ? 'Wants to send' : 'Asked to accept'
  if (x.linkNote === 'stalled') return 'Reconnecting…'
  return x.direction === 'out' ? 'Sending' : 'Receiving'
}

/** Its one line in the device panel: what it's doing, else its state, with
    the dot's colour. One colour per state (Review 07): paused is orange
    whoever paused it, on its way back is hollow. */
export function peerState(w: World, peer: Peer): { word: string; presence: Presence } {
  // Paired a moment ago: "Just paired" while the question is asked (board 1)
  if (w.pairing?.step === 'paired' && w.pairing.peer === peer.id && peer.status === 'connected') return { word: 'Just paired', presence: 'on' }
  const doing = activity(w, peer.id)
  if (!doing) return { word: statusWord(peer), presence: presenceOf(peer.status) }
  const presence: Presence =
    doing === 'Reconnecting…' || doing === 'Resuming…'
      ? 'trying'
      : doing === 'Paused' || doing === 'Wants to send' || doing === 'Asked to accept'
        ? 'warn'
        : 'active'
  return { word: doing, presence }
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
    every one of them looks asleep or off; none otherwise */
export function allAsleep(w: Pick<World, 'peers'>): Peer[] | null {
  const paired = w.peers.filter((p) => p.paired && p.status !== 'revoked')
  return paired.length > 0 && paired.every((p) => p.status === 'unreachable') ? paired : null
}

/** The card's line, by how many are asleep */
export function waitingLine(asleep: string[]): string {
  if (asleep.length === 1) return `${asleep[0]} looks asleep or off. Wake it and open ${APP_NAME} on it.`
  if (asleep.length === 2) return `Both look asleep or off. Wake one and open ${APP_NAME} on it.`
  return `They all look asleep or off. Wake one and open ${APP_NAME} on it.`
}
