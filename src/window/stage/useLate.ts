import { useEffect, useState } from 'react'

/** `on` for longer than a moment. What's over at once isn't worth a word: a key that flickers looks like a fault */
export function useLate(on: boolean, ms = 500): boolean {
  const [late, setLate] = useState(false)
  useEffect(() => {
    if (!on) return
    const timer = window.setTimeout(() => setLate(true), ms)
    return () => {
      window.clearTimeout(timer)
      setLate(false)
    }
  }, [on, ms])
  return on && late
}
