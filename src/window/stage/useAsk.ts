import { useEffect, useRef, useState } from 'react'
import { TOO_SOON } from '../../engine/pressing'

/** A question that comes in a key's place: `ask` for that key's press, `keep` for the answer that changes
    nothing (Esc too), `sure(does)` for the other one, which the second half of a double click doesn't give.
    By the keyboard the focus goes to the key that keeps it, and back. */
export function useAsk() {
  const [asking, setAsking] = useState(false)
  const since = useRef(0)
  const askKey = useRef<HTMLButtonElement>(null)
  const keepKey = useRef<HTMLButtonElement>(null)
  const byKeyboard = useRef(false)
  const ask = () => {
    since.current = performance.now()
    byKeyboard.current = document.activeElement === askKey.current
    setAsking(true)
  }
  const keep = () => setAsking(false)
  const sure = (does: () => void) => () => {
    if (performance.now() - since.current > TOO_SOON) does()
  }
  useEffect(() => {
    if (byKeyboard.current) (asking ? keepKey : askKey).current?.focus()
    if (!asking) {
      byKeyboard.current = false
      return
    }
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== 'Escape' || e.defaultPrevented) return
      e.preventDefault()
      setAsking(false)
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [asking])
  return { asking, ask, keep, sure, askKey, keepKey }
}
