import { useEffect, useState } from 'react'

/** Shorter than this, a transfer's meter is one line and its add row one key (Mission 11 §9) */
export const SHORT_CARD = 680

/** A short window: under 700 px tall there are fewer rings and smaller tiles (Mission 09 §11) */
export function useShort(under = 700): boolean {
  const query = `(max-height: ${under - 0.02}px)`
  const [short, setShort] = useState(() => (typeof window !== 'undefined' && window.matchMedia?.(query).matches) || false)
  useEffect(() => {
    const mq = window.matchMedia?.(query)
    if (!mq) return
    const on = () => setShort(mq.matches)
    on()
    mq.addEventListener('change', on)
    return () => mq.removeEventListener('change', on)
  }, [query])
  return short
}
