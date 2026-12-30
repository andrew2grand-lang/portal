/* The ⓘ next to a speed (Mission 10 §4): what the speed depends on, in the owner's
   words, and a way to report one that seems far too slow. */
import { APP_NAME } from '../platform'
import type { Link } from './types'

export const SPEED_TITLE = 'About this speed'
export const SPEED_ASKS = 'Seems far too slow?'
export const SPEED_REPORT = 'Report it'

export function speedNote(link: Link): string {
  const what = link === 'wifi' ? 'Wi-Fi' : 'network'
  return `It depends on your ${what}: the router, how far away it is and what else is using the network. ${APP_NAME} sends as fast as your network allows.`
}

type Box = { left: number; top: number; width: number; height: number }

/** Where the note goes in the card: under the ⓘ, ending just past it, or over it where there's no
    room under it. Never out of the card: the ⓘ stands where its line of numbers ends, at the far
    left before a speed is known. */
export function notePlace(card: Box, info: Box, note: { width: number; height: number }): { x: number; y: number } {
  const [EDGE, GAP] = [12, 8]
  const x = Math.max(EDGE, Math.min(info.left + info.width + 10 - note.width - card.left, card.width - note.width - EDGE))
  const [under, over] = [info.top + info.height + GAP - card.top, info.top - GAP - note.height - card.top]
  const lowest = card.height - note.height - EDGE
  return { x: Math.round(x), y: Math.round(under <= lowest ? under : over >= EDGE ? over : lowest) }
}
