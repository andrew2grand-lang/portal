import type { Transition } from 'motion/react'

/* Motion tokens, the JS half of tokens.css.
   Default is critically damped (no overshoot); bounce is reserved for keys
   springing back, because a key press carries momentum. */
export const spring = {
  ui: { type: 'spring', bounce: 0, duration: 0.42 },
  layout: { type: 'spring', bounce: 0.08, duration: 0.45 },
  press: { type: 'spring', bounce: 0, duration: 0.1 },
  release: { type: 'spring', bounce: 0.35, duration: 0.3 },
} satisfies Record<string, Transition>

export const easeOut = [0.16, 1, 0.3, 1] as const

/* State-to-state: surfaces rise into place. Opacity and position only:
   never an animated blur (Mission 06 §3.9) */
/* A screen change is a cross-fade with almost no overlap: the old screen leaves in about 0.12 s,
   the new one starts 0.05 s in. (With one curve for both, two screens' words were both half
   there for ~100 ms: the fresh-eyes review called it ghosting, Mission 10 §13.7.) The new screen
   is mounted, at its final size, from the first frame; only its opacity waits. */
export const materialize = {
  initial: { opacity: 0, y: 10 },
  animate: { opacity: 1, y: 0, transition: { delay: 0.05, duration: 0.4, ease: easeOut } },
  exit: { opacity: 0, y: -6, transition: { duration: 0.12, ease: 'easeIn' as const } },
}
export const fadeOnly = {
  initial: { opacity: 0 },
  animate: { opacity: 1 },
  exit: { opacity: 0 },
}

/* What floats over the window, a note or a tip (Mission 11 §7.2, §8.1): it fades in 0.16 s and rises 6 px into its
   place, never from the side and never changing its width. The one before it has gone by then. */
export const floats = (reduced: boolean) => ({
  initial: { opacity: 0, y: reduced ? 0 : 6 },
  animate: { opacity: 1, y: 0 },
  exit: { opacity: 0 },
  transition: { duration: 0.16, ease: 'easeOut' as const },
})

/* Edge glow: which way the light travels. Clockwise both ways (Mission 06
   §3.10): receiving used to turn the other way (Mission 05 §1.1), which the
   owner didn't like; it keeps its warm colours. */
export const glowTurn = {
  sending: '1turn',
  receiving: '1turn',
  working: '1turn',
  off: '1turn',
} as const satisfies Record<'sending' | 'receiving' | 'working' | 'off', '1turn' | '-1turn'>

/* Edge glow: seconds per lap around the window */
export const glowLap = {
  wifi: 2.8,
  cable: 1.05,
  ethernet: 1.6,
  other: 2.8,
  working: 3.6,
}

/* Simulated link rates (bytes per second). Demo durations derive from these. */
export const linkRate = {
  wifi: 64e6,
  cable: 410e6,
  ethernet: 110e6,
  other: 64e6,
}
