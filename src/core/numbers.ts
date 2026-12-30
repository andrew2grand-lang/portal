/* A transfer's numbers on screen. They change many times a second without
   drawing the window again, and glide to what the core says, never jump. */
import { motionValue } from 'motion/react'
import type { MotionValue } from 'motion/react'
import type { Live } from '../engine/context'
import { etaWords } from '../engine/format'
import { MOMENT_MS } from './moment'

/** How much is there, and how much there is in all */
export interface Amounts {
  bytes: number
  total: number
}

/** The numbers of one transfer; `total` glides too, when files are added */
export interface Numbers extends Live {
  total: MotionValue<number>
  /** The time left, in words. They come at once and the bar glides, so "Finishing…" waits until the bar is at its
      end: until then the words before it stay */
  says: (left: string) => void
}

export const FINISHING = etaWords({ kind: 'finishing' })

/** 0..1 */
export const share = (bytes: number, total: number) => (total > 0 ? Math.min(1, Math.max(0, bytes / total)) : 0)

export function newNumbers(): Numbers {
  const [bytes, total, progress] = [motionValue(0), motionValue(0), motionValue(0)]
  const work = () => progress.set(share(bytes.get(), total.get()))
  bytes.on('change', work)
  total.on('change', work)
  const eta = motionValue('')
  let ends = false
  const says = (left: string) => {
    ends = left === FINISHING && total.get() > 0 && progress.get() < 1
    if (!ends) eta.set(left)
  }
  progress.on('change', (p) => {
    if (ends && p >= 1) says(FINISHING)
  })
  return { bytes, total, progress, rate: motionValue(0), eta, says }
}

/** The whole got larger or smaller: files were added, or taken back (Mission 11 §3.2) */
const GROWS = 0.6

/** How long each number takes to its new place, in seconds (0: at once).
    More came: at least `MOMENT_MS` for all of it, however fast it was (only
    what's drawn: the file is saved at once, Mission 08 §4.2). Less is there
    than was thought (after a pause), seen for the first time, or `still`
    (less motion wanted): at once. `to`: where the bytes are on their way to; news
    that says the same again leaves them to it (null). */
export function glideFor(was: Amounts & { to?: number }, now: Amounts, still: boolean): { bytes: number | null; total: number } {
  if (still || was.total <= 0) return { bytes: 0, total: 0 }
  const came = now.total > 0 ? (now.bytes - was.bytes) / now.total : 0
  return {
    bytes: came <= 0 ? 0 : was.to === now.bytes ? null : Math.max(0.35, (came * MOMENT_MS) / 1000),
    total: now.total === was.total ? 0 : GROWS,
  }
}
