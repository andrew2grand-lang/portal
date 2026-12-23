/* "Report a problem" (Mission 11 §11.2): the words it opens with where Ithmo already
   knows what went wrong, so nobody has to describe it. They're only a start: the
   person can change them, and what's in the box is what the report says. */
import { formatSpeed, overLink } from './format'
import type { Link } from './types'

type Way = { direction: 'in' | 'out'; name: string }

const moving = ({ direction, name }: Way) => (direction === 'out' ? `Sending to ${name}` : `Receiving from ${name}`)

/** From the ⓘ beside a speed */
export function slowWords({ rate, link, ...way }: Way & { rate: number; link: Link }): string {
  return `${moving(way)} was slow${rate > 0 ? `: ${formatSpeed(rate)}` : ','} ${overLink[link]}.`
}

/** From a transfer that stopped, with the reason its screen gives */
export function stoppedWords({ failure, ...way }: Way & { failure?: string }): string {
  return [`${moving(way)} stopped.`, failure].filter(Boolean).join(' ')
}

/** "Ithmo report 22 Dec.txt", from its whole path on either system */
export const fileName = (path: string) => path.split(/[\\/]/).pop() ?? path
