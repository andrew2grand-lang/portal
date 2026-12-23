import { useId } from 'react'
import { Piece } from './Piece'

/* On a grid of 96 × 120, its size on Received */
const SHEET = 'M14 0H73L96 23V106a14 14 0 0 1-14 14H14A14 14 0 0 1 0 106V14A14 14 0 0 1 14 0Z'
const FOLD = 'M73 0V17a6 6 0 0 0 6 6H96Z'

/** A file: a page with its corner folded over (Mission 11 §4.3), the same one on Received, on Sent
    and in the send list. It fills the box it's given; its type is laid over it. */
export function FileArt({ className }: { className?: string }) {
  const id = `file${useId().replace(/[^a-zA-Z0-9]/g, '')}`
  return (
    <svg className={className} data-art="page" viewBox="0 0 96 120" preserveAspectRatio="none" overflow="visible" aria-hidden focusable="false">
      <linearGradient id={`${id}-face`} x1="0" y1="0" x2="0" y2="1">
        <stop offset="0" stopColor="var(--page-1)" />
        <stop offset="1" stopColor="var(--page-2)" />
      </linearGradient>
      <Piece id={`${id}-sheet`} d={SHEET} face={`url(#${id}-face)`} edge="var(--page-edge)" />
      <Piece id={`${id}-fold`} d={FOLD} face="var(--page-fold)" edge="var(--page-edge)" />
    </svg>
  )
}
