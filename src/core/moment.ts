/* The arrival moment (Mission 02 §7.2, changed by Mission 08 §4.2). Every
   transfer shows its bar from the start ("Sending…" until bytes move, never
   "0 %"), and at least `MOMENT_MS` of it gliding to 100 %, even when the bytes
   took 0.2 s: only the animation waits, the file is saved and usable at once. */
import type { CorePhase } from './bridge'

/** Visible progress lasts at least this long (Mission 08 §4.2: about 2 s) */
export const MOMENT_MS = 2000
/** The bar shows from the start (Mission 08 §4.2; it was 400 ms) */
export const BAR_AFTER_MS = 0

export interface MomentClock {
  id: string | null
  /** The phase this window first saw it in */
  first: CorePhase | null
  /** When it started moving (or, for an instant one, when it was done) */
  movingSince: number | null
  /** When the core said done */
  doneAt: number | null
}

export interface Shown {
  phase: CorePhase | null
  /** Show the progress bar */
  bar: boolean
  /** Look again at this time (ms) */
  until: number | null
  clock: MomentClock
}

export const startClock = (): MomentClock => ({ id: null, first: null, movingSince: null, doneAt: null })

/** What the window shows for the core's transfer at `now` */
export function moment(t: { id: string; phase: CorePhase } | null, prev: MomentClock, now: number): Shown {
  if (!t) return { phase: null, bar: false, until: null, clock: startClock() }
  const clock: MomentClock = prev.id === t.id ? { ...prev } : { id: t.id, first: t.phase, movingSince: null, doneAt: null }
  if (t.phase === 'running' && clock.movingSince === null) clock.movingSince = now
  if (t.phase === 'done' && clock.doneAt === null) {
    clock.doneAt = now
    // Offered → done with nothing in between: the moment starts now
    if (clock.movingSince === null && clock.first !== 'done') clock.movingSince = now
  }
  const since = clock.movingSince

  if (t.phase === 'running' && since !== null) {
    const bar = now - since >= BAR_AFTER_MS
    return { phase: 'running', bar, until: bar ? null : since + BAR_AFTER_MS, clock }
  }
  if (t.phase === 'done' && since !== null && now < since + MOMENT_MS) {
    // Keep the bar only if it had already appeared
    const bar = (clock.doneAt ?? now) - since >= BAR_AFTER_MS
    return { phase: 'running', bar, until: since + MOMENT_MS, clock }
  }
  return { phase: t.phase, bar: t.phase === 'running', until: null, clock }
}
