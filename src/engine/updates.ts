/* What the window says about updates (Mission 03 §3), as pure functions. */
import { APP_NAME } from '../platform'
import type { UpdateInfo } from './types'
import { names } from './words'

/** What the notice says, or null when it stays out of the way. `paused`:
    the devices a paused transfer waits for (they continue after a restart).
    Mission 07 §4.6: an update that's ready, available or downloading is
    expected, so it isn't a banner (About says it, the gear has a dot, the
    tray menu has Restart); the notice is for what the person asked for that
    didn't happen yet (waiting for a transfer, installing) or didn't work. */
export function noticeFor(
  u: UpdateInfo | undefined,
  paused: string[] = [],
): { title: string; sub?: string; keys: 'offer' | 'later' | 'failed' | null } | null {
  if (!u) return null
  const next = `${APP_NAME} ${u.version ?? ''}`.trim()
  const transfers = paused.length > 1 ? 'transfers' : 'transfer'
  const kept = paused.length ? `The paused ${transfers} with ${names(paused)} continue${paused.length > 1 ? '' : 's'}` : ''
  switch (u.state) {
    case 'waiting':
      return {
        title: `${APP_NAME} restarts to update when the transfer finishes`,
        sub: `${APP_NAME} waits for the transfer with ${u.peer}, then installs ${u.version}. Nothing is lost.`,
        keys: 'later',
      }
    case 'installing':
      return { title: `Installing ${next}`, sub: `${APP_NAME} restarts in a moment.${kept ? ` ${kept} after it.` : ''}`, keys: null }
    case 'failed':
      return u.requested ? { title: 'The update didn’t install', sub: u.message, keys: 'failed' } : null
    default:
      return null
  }
}

/** The key that installs: it names the app, so nobody thinks the computer restarts */
export function restartLabel(u: UpdateInfo): string {
  return u.state === 'ready' ? `Restart ${APP_NAME} to update` : `Update and restart ${APP_NAME}`
}

const pad = (n: number) => String(n).padStart(2, '0')

/** "at 14:05", "yesterday at 14:05", "on 21 Dec at 14:05": a time alone would be today's */
function when(at: number, now: number): string {
  const d = new Date(at)
  const time = `at ${pad(d.getHours())}:${pad(d.getMinutes())}`
  const days = Math.round((new Date(now).setHours(12, 0, 0, 0) - new Date(at).setHours(12, 0, 0, 0)) / 86_400_000)
  if (days <= 0) return time
  return days === 1 ? `yesterday ${time}` : `on ${d.toLocaleDateString(undefined, { day: 'numeric', month: 'short' })} ${time}`
}

/** One sentence on where updates stand, said plainly */
export function updateLine(u: UpdateInfo, now = Date.now()): string {
  const next = `${APP_NAME} ${u.version ?? ''}`.trim()
  switch (u.state) {
    case 'idle':
      return 'Checks for updates by itself every few hours.'
    case 'checking':
      return 'Checking for updates…'
    case 'upToDate': {
      // With test builds on, the beta feed answered: say so (beta.2)
      const what = u.testBuilds ? 'You have the newest test version.' : 'Up to date.'
      return u.checkedAt ? `${what} Checked ${when(u.checkedAt, now)}.` : what
    }
    case 'nothingYet':
      // Nothing published on the feeds checked yet: not an error (beta.2)
      return 'No updates yet.'
    case 'needsNewer':
      return `${next} is out. This update needs ${u.needs}.`
    case 'available':
      return `${next} is available.`
    case 'downloading':
      return `Downloading ${next}… ${u.percent ?? 0}%`
    case 'ready':
      return `${next} is ready. Restart ${APP_NAME} to install it.`
    case 'waiting':
      return `Restarts to install ${u.version} when the transfer with ${u.peer} finishes.`
    case 'installing':
      return `Installing ${next}…`
    case 'failed':
      return u.message ?? 'Couldn’t check for updates.'
  }
}

