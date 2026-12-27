import { useEffect, useRef } from 'react'
import type { RefObject } from 'react'
import { REMOVE_ARMED_MS } from '../../engine/shelfRemove'

/** A key that's red and waits for its second press (`on`) goes back to what it was: with a press anywhere but on
    `key`, with Esc (which closes nothing else then), or after 3 seconds */
export function useDisarm(on: boolean, key: RefObject<HTMLElement | null>, back: () => void) {
  const goBack = useRef(back)
  useEffect(() => {
    goBack.current = back
  })
  useEffect(() => {
    if (!on) return
    const timer = window.setTimeout(() => goBack.current(), REMOVE_ARMED_MS)
    const onDown = (e: PointerEvent) => {
      if (!key.current?.contains(e.target as Node)) goBack.current()
    }
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault()
        e.stopPropagation()
        goBack.current()
      }
    }
    window.addEventListener('pointerdown', onDown, true)
    window.addEventListener('keydown', onKey, true)
    return () => {
      window.clearTimeout(timer)
      window.removeEventListener('pointerdown', onDown, true)
      window.removeEventListener('keydown', onKey, true)
    }
  }, [on, key])
}
