import type { CoreEta } from '../core/bridge'
import type { Link } from './types'

export function formatBytes(bytes: number): string {
  if (bytes >= 1e9) return `${(bytes / 1e9).toFixed(2)} GB`
  if (bytes >= 1e8) return `${Math.round(bytes / 1e6)} MB`
  if (bytes >= 1e6) return `${(bytes / 1e6).toFixed(1)} MB`
  if (bytes >= 1e3) return `${Math.round(bytes / 1e3)} KB`
  return `${bytes} B`
}

export function formatRate(bytesPerSecond: number): string {
  return `${Math.max(0, Math.round(bytesPerSecond / 1e6))} MB/s`
}

/** A speed as the core rounded it, always in MB/s: "0.9 MB/s", "8.2 MB/s", "120 MB/s" */
export function formatSpeed(bytesPerSecond: number): string {
  const mb = bytesPerSecond / 1e6
  return `${mb < 9.95 ? mb.toFixed(1) : Math.round(mb)} MB/s`
}

/** The core's time left, in words (Mission 11 §3.5's table; `Eta::words` says the same) */
export function etaWords(eta: CoreEta): string {
  switch (eta.kind) {
    case 'unknown':
      return ''
    case 'half_hours':
      return `About ${Math.floor(eta.n / 2)}${eta.n % 2 ? '½' : ''} h left`
    case 'minutes':
      return `About ${eta.n} min left`
    case 'under_a_minute':
      return 'Less than a minute left'
    case 'few_seconds':
      return 'A few seconds left'
    case 'finishing':
      return 'Finishing…'
  }
}

export function formatSeconds(seconds: number): string {
  return seconds < 10 ? `${seconds.toFixed(1)} s` : `${Math.round(seconds)} s`
}

/** "633 MB in 7.4 s (86 MB/s)"; after a pause, only what moved this time
    counts: "633 MB: 353 MB sent in 3.0 s (118 MB/s)" */
export function doneTiming(total: number, kept: number, seconds: number | undefined, verb: 'sent' | 'arrived'): string {
  if (!seconds) return formatBytes(total)
  const moved = Math.max(0, total - kept)
  const took = `in ${formatSeconds(seconds)} (${formatRate(moved / Math.max(seconds, 0.001))})`
  return kept > 0 ? `${formatBytes(total)}: ${formatBytes(moved)} ${verb} ${took}` : `${formatBytes(total)} ${took}`
}

export function clockTime(date = new Date()): string {
  return date.toLocaleTimeString('en-GB', { hour12: false })
}

export function plural(n: number, one: string, many = `${one}s`) {
  return `${n} ${n === 1 ? one : many}`
}


/** The link pill's words. A direct wired link is just Ethernet to people. */
export const linkLabel: Record<Link, string> = {
  wifi: 'Wi-Fi',
  cable: 'Ethernet',
  ethernet: 'Ethernet',
  other: 'Network',
}

/** "…over Wi-Fi" */
export const overLink: Record<Link, string> = {
  wifi: 'over Wi-Fi',
  cable: 'over Ethernet',
  ethernet: 'over Ethernet',
  other: 'over the network',
}

/** "368 of 633 MB", "1.2 of 3.2 GB": in the unit of the whole from start to
    end (Mission 11 §3.5). `fine`: with a decimal up to 100: "6.5 of 58.8 MB", where there's no speed
    beside it to look at (Mission 12 §36) */
export function ofTotal(done: number, total: number, fine = false): string {
  const [size, unit] = total >= 1e9 ? [1e9, 'GB'] : total >= 1e6 ? [1e6, 'MB'] : total >= 1e3 ? [1e3, 'KB'] : [1, 'B']
  // A decimal where a whole number would say too little, the same for both
  const decimals = size >= 1e6 && total / size < (fine ? 100 : 10) ? 1 : 0
  const say = (n: number) => (n > 0 ? (n / size).toFixed(decimals) : '0')
  return `${say(Math.min(done, total))} of ${say(total)} ${unit}`
}
