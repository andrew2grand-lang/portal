import { useId } from 'react'
import { Piece } from '../FileArt/Piece'

/* On a grid of 60 × 44, its size in the send list: each straight line is on a whole pixel there,
   and at one and a half times and twice that, its sizes on Received. */
const BACK = 'M0 6a6 6 0 0 1 6-6H19.6a6.5 6.5 0 0 1 4.83 2.15l2.07 2.3a4.7 4.7 0 0 0 3.5 1.55H54a6 6 0 0 1 6 6V38H0Z'
const FRONT = 'M0 20a6 6 0 0 1 6-6H54a6 6 0 0 1 6 6V38a6 6 0 0 1-6 6H6a6 6 0 0 1-6-6Z'

/** A folder, drawn like the page beside it (components/FileArt): a back with its tab, a strip of
    paper, a front. It fills the box it's given. */
export function FolderArt({ className }: { className?: string }) {
  const id = `folder${useId().replace(/[^a-zA-Z0-9]/g, '')}`
  return (
    <svg className={className} data-art="folder" viewBox="0 0 60 44" preserveAspectRatio="none" overflow="visible" aria-hidden focusable="false">
      <linearGradient id={`${id}-face`} x1="0" y1="0" x2="0" y2="1">
        <stop offset="0" stopColor="var(--folder-front-1)" />
        <stop offset="1" stopColor="var(--folder-front-2)" />
      </linearGradient>
      <Piece id={`${id}-back`} d={BACK} face="var(--folder-back)" edge="var(--folder-edge)" />
      <rect x="6" y="10" width="48" height="20" rx="2.4" fill="var(--folder-paper)" />
      <Piece id={`${id}-front`} d={FRONT} face={`url(#${id}-face)`} edge="var(--folder-edge)" />
    </svg>
  )
}
