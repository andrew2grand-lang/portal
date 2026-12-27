/* The arrival moment (Mission 02 §7.2, changed by Mission 08 §4.2). Every
   transfer shows its screen from the start, and at least `MOMENT_MS` of its
   bar gliding to 100 %, even when the bytes took 0.2 s: only what's drawn
   waits, the file is saved and usable at once. Not when nobody has seen that
   bar: the pop-up has said "arrived", and a window that's opened then shows it
   (Mission 12, item 39). */
import type { CorePhase } from './bridge'

/** Visible progress lasts at least this long (Mission 08 §4.2: about 2 s) */
export const MOMENT_MS = 2000

export interface MomentClock {
  id: string | null
  /** The phase this window first saw it in */
  first: CorePhase | null
  /** Another one was on screen already then */
  late: boolean
  /** When it started moving (or, for an instant one, when it was done) */
  movingSince: number | null
  /** Somebody has been told that it's there: its bar has no time left */
  told?: boolean
}

export interface Shown {
  phase: CorePhase | null
  /** Look again at this time (ms) */
  until: number | null
  clock: MomentClock
}

export const startClock = (): MomentClock => ({ id: null, first: null, late: false, movingSince: null })

const UNDER_WAY: CorePhase[] = ['preparing', 'offered', 'running', 'paused']

/** What the window shows for the core's transfer at `now`. `others`: another one is on screen. */
export function moment(t: { id: string; phase: CorePhase } | null, prev: MomentClock, now: number, others = false): Shown {
  if (!t) return { phase: null, until: null, clock: startClock() }
  const clock: MomentClock = prev.id === t.id ? { ...prev } : { id: t.id, first: t.phase, late: others, movingSince: null }
  // (offered → done with nothing in between: the moment starts now)
  if (clock.movingSince === null && (t.phase === 'running' || (t.phase === 'done' && clock.first !== 'done'))) clock.movingSince = now
  const ends = (clock.movingSince ?? -Infinity) + MOMENT_MS
  if (t.phase === 'done' && !clock.told && now < ends) return { phase: 'running', until: ends, clock }
  return { phase: t.phase, until: null, clock }
}

/** The pop-up says that these are there (`Told` in src-tauri/src/popup) */
export function told(before: Record<string, Shown>, ids: string[], transfers: { id: string; phase: CorePhase }[], now: number): Record<string, Shown> {
  const over = Object.fromEntries(
    ids.map((id) => {
      const was = before[id] ?? { phase: null, until: null, clock: { ...startClock(), id } }
      return [id, { ...was, clock: { ...was.clock, told: true } }]
    }),
  )
  // (kept also while the window hasn't heard of them: 3 KB are there before that)
  return { ...over, ...moments(transfers, { ...before, ...over }, now) }
}

/** Every transfer's moment, from what each one showed before */
export function moments(transfers: { id: string; phase: CorePhase }[], before: Record<string, Shown>, now: number): Record<string, Shown> {
  const next: Record<string, Shown> = {}
  for (const t of transfers) {
    const others = Object.entries(before).some(([id, x]) => id !== t.id && x.phase !== null && UNDER_WAY.includes(x.phase))
    next[t.id] = moment(t, before[t.id]?.clock ?? startClock(), now, others)
  }
  return next
}
