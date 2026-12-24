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

/** What somebody typed in a report that wasn't saved, and what Ithmo had filled in before it.
    For the next time it's opened; in memory only, and gone once a report is saved. */
export interface Kept {
  about: string
  typed: string
  /** All that Ithmo had filled in so far. Somebody may have written in front of it or in the middle: the names in
      it are hidden in the file wherever they still stand */
  hide: string
}

/** What the box opens with: what Ithmo knows now, else what it knew then, and after it what was
    typed. The two stay apart all the way to the file: Ithmo's part has names, which are hidden
    there; what somebody typed stays as they typed it. */
export function opensWith(about: string, kept?: Kept | null): { about: string; words: string; hide: string } {
  const [first, typed] = [about || (kept?.about ?? ''), kept?.typed ?? '']
  const hide = [...new Set([first, ...(kept?.hide ?? '').split('\n')])].filter(Boolean).join('\n')
  return { about: first, words: first + (first && /^\S/.test(typed) ? ' ' : '') + typed, hide }
}

/** What's left when it's closed without a report. Nothing typed since it opened: what there was. */
export function keeps(words: string, opened: { about: string; words: string; hide: string }, kept?: Kept | null): Kept | null {
  if (words.trim() === opened.words.trim()) return kept ?? null
  const about = words.startsWith(opened.about) ? opened.about : ''
  const typed = words.slice(about.length)
  return typed.trim() ? { about, typed, hide: opened.hide } : null
}
