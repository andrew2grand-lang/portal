/* Small shared helpers for the stage views: where things go and how folders
   and times are shown. */
import type { PlaceOption } from '../../components/Places/Places'
import type { SettingsState, Side } from '../../engine/types'
import { APP_NAME } from '../../platform'

/* OS conventions for the same action */
export const revealLabel: Record<Side, string> = { mac: 'Show in Finder', win: 'Show in File Explorer' }

/** "Downloads/Ithmo" (the last two parts, in this OS's style) */
export function shortFolder(path: string | undefined, side: Side, parts = 2): string {
  if (!path) return 'Downloads'
  return path.split(/[\\/]/).filter(Boolean).slice(-parts).join(side === 'win' ? '\\' : '/')
}

/** Where files go, as the folder only: "Downloads", "Downloads/Ithmo", "Desktop/New arrivals"; the last two parts
    of it, and never the person's own folder it's in (Mission 12 §16) */
export function goTo(path: string | undefined, side: Side): string {
  return shortFolder(path?.replace(/^(\/(Users|home)\/[^/]+|[A-Z]:\\Users\\[^\\]+)(?=[\\/])/i, ''), side)
}

/** The three ways to receive, the same ones here and in Settings, whatever folder it is (Mission 12 §16) */
export const RECEIVE_WAYS: PlaceOption<SettingsState['receiveMode']>[] = [
  { value: 'loose', title: 'Loose', sub: 'Like a download' },
  { value: 'app_folder', title: `${APP_NAME} folder`, sub: 'All in one place' },
  { value: 'numbered', title: 'New folder each time', sub: 'One per delivery' },
]

export { shownTargets, targets } from '../../engine/views'

const pad = (n: number) => String(n).padStart(2, '0')
/** "14:05", local time */
export const clock = (ms: number) => {
  const d = new Date(ms)
  return `${pad(d.getHours())}:${pad(d.getMinutes())}`
}

/** "now", "2m", "1h", "yesterday", "3d", then the date: how long ago, as
    short as the boards have it (History, the Shelf, Clipboard's Recent) */
export function ago(at: number, now = Date.now()): string {
  const min = Math.max(0, Math.round((now - at) / 60_000))
  if (min < 1) return 'now'
  if (min < 60) return `${min}m`
  const h = Math.round(min / 60)
  if (h < 24) return `${h}h`
  const d = Math.round(h / 24)
  if (d === 1) return 'yesterday'
  return d < 7 ? `${d}d` : new Date(at).toLocaleDateString(undefined, { day: 'numeric', month: 'short' })
}
