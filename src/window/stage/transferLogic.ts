/* A transfer's screen, the parts that can be tried without one. */
import type { FileItem, Session } from '../../engine/types'
import { itemCount } from '../../engine/words'
import { plural } from '../../engine/format'

/** Where each item ends, in bytes from the first one's start */
export function endsOf(items: FileItem[]): number[] {
  let sum = 0
  return items.map((i) => (sum += i.bytes))
}

/** The item in flight when so many bytes are there (-1: all are). They go one
    after the other, in the list's order, and an empty one is there with the
    one before it. Asked many times a second, of thousands: it halves its way. */
export function currentItem(ends: number[], bytes: number): number {
  let [low, high] = [0, ends.length]
  while (low < high) {
    const mid = (low + high) >> 1
    if (ends[mid] > bytes) high = mid
    else low = mid + 1
  }
  return low < ends.length ? low : -1
}

/** Cancel asks first, saying what stays and what goes: pressed by reflex it
    would throw away everything that arrived (§3.2) */
export function cancelQuestion(session: Pick<Session, 'direction' | 'payload'>, name: string): string {
  if (session.direction === 'in') return `Stop receiving? What arrived is removed; it stays on ${name}.`
  // (as transfers of their own: they were delivered)
  const before = session.payload.before?.items
  return `Stop sending? ${before ? `The first ${before === 1 ? 'one stays' : `${plural(before, 'item')} stay`} on ${name}.` : `Nothing is kept on ${name}.`}`
}

/** The key that keeps it, beside the one that stops it */
export function keepWords(session: Pick<Session, 'direction' | 'shown'>): string {
  if (session.shown?.startsWith('paused')) return 'Keep it paused'
  if (session.shown === 'asks') return 'Keep it'
  return session.direction === 'out' ? 'Keep sending' : 'Keep receiving'
}

/** Two or more: the list folds, and its rows are counted */
export const isMany = (session: Pick<Session, 'payload'>) => itemCount(session.payload) > 1

const KEY = 'ithmo.send.list'

/** Whether the list was left open the last time (kept on this computer) */
export function listLeftOpen(): boolean {
  try {
    return globalThis.localStorage?.getItem(KEY) === 'open'
  } catch {
    return false
  }
}

export function leaveList(open: boolean) {
  try {
    globalThis.localStorage?.setItem(KEY, open ? 'open' : 'closed')
  } catch {
    // Storage refused: it holds until Ithmo quits
  }
}
