/* Thinking orb (the thinking-orbs package, MIT): shown only while files
   move, beside the percentage. Monochrome dots on a canvas that follow the
   page theme (`data-theme`); still under reduced motion (OS or dev panel)
   and whenever there's nothing to show moving.

   Mission 08 §4.4, which state goes with what: sending `working` (particles
   leaving on their orbits); receiving `connecting` (packets running along
   the links: more energy than the old `weaving`, which the owner found
   too calm); both faster when the transfer is (`orbSpeed`). */
import { useReducedMotionConfig } from 'motion/react'
import { ThinkingOrb } from 'thinking-orbs'
import type { OrbState } from 'thinking-orbs'
import s from './Orb.module.css'

export type { OrbState }

export function Orb({
  state,
  size = 32,
  paused = false,
  speed = 1,
}: {
  state: OrbState
  size?: 20 | 32 | 64
  paused?: boolean
  /** A multiplier on the state's own speed */
  speed?: number
}) {
  const reduced = useReducedMotionConfig()
  // Decorative: the percentage beside it says what's happening
  return <ThinkingOrb state={state} size={size} speed={speed} paused={paused || !!reduced} className={s.orb} aria-hidden />
}
