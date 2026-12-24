import { useSyncExternalStore } from 'react'

/** A window under 480 px wide: there are fewer words beside the keys, and a hint is
    shortened, as a textarea's can't end in … (Measured: the box's whole hint needs
    469 px, a private new note's five keys and their word 473. The boards' narrow
    layouts, in the stylesheets, begin at 460.) */
const NARROW = '(max-width: 479.98px)'

export function useNarrow(): boolean {
  return useSyncExternalStore(
    (on) => {
      const mq = window.matchMedia(NARROW)
      mq.addEventListener('change', on)
      return () => mq.removeEventListener('change', on)
    },
    () => window.matchMedia(NARROW).matches,
    () => false,
  )
}
