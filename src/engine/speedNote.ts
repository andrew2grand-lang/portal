/* The ⓘ next to a speed (Mission 10 §4): what the speed depends on, in the owner's
   words, and a way to report one that seems far too slow. */
import { APP_NAME } from '../platform'
import type { Link } from './types'

export const SPEED_TITLE = 'About this speed'
export const SPEED_REPORT = 'Seems far too slow? Report it'

export function speedNote(link: Link): string {
  const what = link === 'wifi' ? 'Wi-Fi' : 'network'
  return `It depends on your ${what}: the router, how far away it is and what else is using the network. ${APP_NAME} sends as fast as your network allows.`
}
