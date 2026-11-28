/* Thinking orb (the thinking-orbs package, MIT, decision 77): shown only
   while files move, at the centre of the transfer ring. Its ink is tinted
   from tokens.css (--orb-send blue, --orb-land orange; the package takes a
   colour value, so it's read from the token); still under reduced motion
   (OS or dev panel) and whenever there's nothing to show moving. */
import { useMemo } from 'react'
import { useReducedMotionConfig } from 'motion/react'
import { ThinkingOrb } from 'thinking-orbs'
import type { OrbState } from 'thinking-orbs'
import s from './Orb.module.css'

export type { OrbState }

/** A colour token's value ("#4f6bff"), or nothing outside a page */
function token(name: string): string | undefined {
  if (typeof document === 'undefined') return undefined
  return getComputedStyle(document.documentElement).getPropertyValue(name).trim() || undefined
}

export function Orb({
  state,
  size = 32,
  paused = false,
  tone,
}: {
  state: OrbState
  size?: 20 | 32 | 64
  paused?: boolean
  /** send: the blue ink; land: the orange; none: the package's grey */
  tone?: 'send' | 'land'
}) {
  const reduced = useReducedMotionConfig()
  const color = useMemo(() => (tone ? token(tone === 'land' ? '--orb-land' : '--orb-send') : undefined), [tone])
  // Decorative: the percentage beside it says what's happening
  return <ThinkingOrb state={state} size={size} theme="light" color={color} paused={paused || !!reduced} className={s.orb} aria-hidden />
}
