import { useEffect, useState } from 'react'

/** A short window (under 700 px tall): fewer rings, smaller tiles (Mission 09 §11) */
export function useShort(): boolean {
  const query = '(max-height: 699.98px)'
  const [short, setShort] = useState(() => window.matchMedia?.(query).matches ?? false)
  useEffect(() => {
    const mq = window.matchMedia?.(query)
    if (!mq) return
    const on = () => setShort(mq.matches)
    mq.addEventListener('change', on)
    return () => mq.removeEventListener('change', on)
  }, [])
  return short
}
