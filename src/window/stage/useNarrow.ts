import { useSyncExternalStore } from 'react'

/** A window under 460 px wide (the boards' narrow layouts): there are fewer words
    beside the keys, and a hint is shortened, as a textarea's can't end in … */
const NARROW = '(max-width: 459.98px)'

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
