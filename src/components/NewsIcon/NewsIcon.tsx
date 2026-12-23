/* The icon of a message that isn't said in the window's own screens (Mission 11 §7.1, ref 11):
   bolder than the app's other icons, because the pop-up shows it at 15 px. Drawn on a 24 grid;
   takes the colour and the size of what it's in. */
import type { ReactNode } from 'react'
import type { CoreNewsIcon } from '../../core/bridge'

const DRAWINGS: Record<CoreNewsIcon, ReactNode> = {
  lock: (
    <>
      <rect x="5" y="11" width="14" height="9.5" rx="2.5" fill="currentColor" stroke="none" />
      <path d="M8 11V8a4 4 0 0 1 8 0v3" />
    </>
  ),
  ok: (
    <>
      <circle cx="12" cy="12" r="11" fill="currentColor" stroke="none" />
      <path d="M7.5 12.5l3 3 6-6.5" stroke="var(--pop-ok-tick)" />
    </>
  ),
  warn: (
    <>
      <path d="M12 4.3 21.1 19.7H2.9Z" />
      <path d="M12 10.3v3.1" />
      <path d="M12 16.3v.01" />
    </>
  ),
  photo: (
    <>
      <rect x="3" y="5" width="18" height="14" rx="3" />
      <path d="M4 17l5-5 4 4 3-3 4 4" />
      <circle cx="15.5" cy="9.5" r="1" fill="currentColor" />
    </>
  ),
  file: (
    <>
      <path d="M13 3.5H7.5A1.5 1.5 0 0 0 6 5v14a1.5 1.5 0 0 0 1.5 1.5h9A1.5 1.5 0 0 0 18 19V8.500Z" />
      <path d="M13 3.5v5h5" />
    </>
  ),
  folder: <path d="M3.5 7h6l2 2.5h9V18a1.5 1.5 0 0 1-1.5 1.5H5A1.5 1.5 0 0 1 3.5 18Z" />,
  laptop: (
    <>
      <rect x="5" y="5" width="14" height="10" rx="2" />
      <path d="M3 19h18" />
    </>
  ),
  desktop: (
    <>
      <rect x="3" y="4" width="18" height="12" rx="2" />
      <path d="M12 16v4M8 20h8" />
    </>
  ),
}

export function NewsIcon({ icon }: { icon: CoreNewsIcon }) {
  return (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2.4} strokeLinecap="round" strokeLinejoin="round" aria-hidden>
      {DRAWINGS[icon]}
    </svg>
  )
}
