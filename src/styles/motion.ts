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

/* Ithmo's pop-up over the desktop (Mission 11 §7.1, ref 11) */
/** Without bounce, there after about 0.38 s, and it can turn round half way. Given by its stiffness: a
    spring that's given by its duration forgets how fast it was going, and would stop dead first */
const popSpring = { type: 'spring', stiffness: 625, damping: 50 } as const
export const pop = {
  /** It comes up from this far below (px), at this much of its size, and goes back down the same way */
  below: 26,
  smaller: 0.9,
  in: { duration: 0.52, ease: easeOut },
  out: { duration: 0.22, ease: [0.5, 0, 0.8, 0.3] },
  /** It opens and gets small again: from 0 to 1, up to 350 px, so it ends where the rest is no pixel */
  open: { ...popSpring, restDelta: 0.0005, restSpeed: 0.02 },
  /** Its width (px), when other words take the place of what it said */
  glide: { ...popSpring, restDelta: 0.2, restSpeed: 5 },
  /** Its line and its keys, once there's room for them, and when it gets small again: the keys are
      gone before its edge gets to them, the line before its lower edge does */
  show: { duration: 0.14, ease: 'easeOut' },
  hideKeys: { duration: 0.06, ease: 'easeOut' },
  hideLine: { duration: 0.1, ease: 'easeOut' },
  /** Other words in the same place: the old ones go, and the new ones come once it's wide enough for them */
  wordsGo: { duration: 0.1 },
  wordsCome: { duration: 0.16, delay: 0.18 },
  /** …the keys last: they stand at its right edge, which has to be past them first */
  keysCome: { duration: 0.14, delay: 0.27 },
  /** With reduced motion everything only fades */
  fade: { duration: 0.16 },
} satisfies Record<string, Transition | number>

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
