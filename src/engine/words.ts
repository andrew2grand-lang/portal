/* Shared words for the window: the doctor's fallback checks and how a
   delivery is named. */
import { APP_NAME } from '../platform'
import { formatBytes } from './format'
import type { DoctorCheck, FileItem, Payload } from './types'

/** How many things a delivery holds, with what went before in the same send */
export const itemCount = (p: Payload): number => p.items.length + (p.before?.items ?? 0)

/** "Site photos and 2 more", "report.pdf" */
export function payloadTitle(p: Payload): string {
  const [first] = p.items
  if (!first) return 'Nothing'
  const more = itemCount(p) - 1
  return more ? `${first.name} and ${more} more` : first.name
}

/** How many files there are in it, in its folders too */
export const payloadFiles = (p: Payload): number => p.items.reduce((n, i) => n + (i.kind === 'folder' ? (i.count ?? 0) : 1), 0)

/** "212 files · 611 MB", "2.4 MB": what stands beside an item's name */
export function itemSize(item: FileItem): string {
  return item.kind === 'folder' && item.count ? `${item.count} files · ${formatBytes(item.bytes)}` : formatBytes(item.bytes)
}

/** "Desk PC", "Desk PC and MacBook Air", "Desk PC, MacBook Air and Studio" */
export function names(list: string[]): string {
  if (list.length <= 1) return list[0] ?? ''
  return `${list.slice(0, -1).join(', ')} and ${list.at(-1)}`
}

/** What the doctor says when nothing has been found yet */
export const genericDoctor: DoctorCheck[] = [
  {
    id: 'peer-open',
    status: 'unknown',
    title: `${APP_NAME} is open on the other computer`,
    fix: `Open ${APP_NAME} there too. It keeps running from the menu bar or system tray.`,
  },
  {
    id: 'same-network',
    status: 'unknown',
    title: 'Both are on the same network',
    fix: 'Put both on the same home network: its Wi-Fi, or plugged into its router.',
  },
  {
    id: 'isolation',
    status: 'likely',
    title: 'Your network may keep devices apart',
    fix: 'Guest, school and office Wi-Fi often do. Use your home network, or press Type its address.',
  },
]
