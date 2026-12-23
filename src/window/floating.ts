/* What a note (Mission 11 §7.2) and a tip (§8.1) have in common besides their place: their time, and where the
   focus goes when they go. */
import { useCallback, useEffect, useLayoutEffect, useRef } from 'react'
import type { FocusEvent, RefObject } from 'react'

/** At least this long after the pointer left it (ms) */
const AFTER_POINTER = 2000

/** Its time in ms (null: it stays until somebody closes it). It stands still while the pointer is on it, also when
    the pointer was there before: somebody has just pressed its key, and reads what came of it */
export function useClock(stays: number | null, over: () => void) {
  const end = useRef(over)
  useEffect(() => {
    end.current = over
  })
  const [timer, until, on] = [useRef(0), useRef(0), useRef(false)]
  const go = useCallback(() => {
    window.clearTimeout(timer.current)
    if (!on.current) timer.current = window.setTimeout(() => end.current(), Math.max(0, until.current - Date.now()))
  }, [timer, until, on])
  useEffect(() => {
    if (stays === null) return
    until.current = Date.now() + stays
    go()
    return () => window.clearTimeout(timer.current)
  }, [stays, go, timer, until])
  return {
    hold: () => {
      on.current = true
      window.clearTimeout(timer.current)
    },
    letGo: () => {
      on.current = false
      until.current = Math.max(until.current, Date.now() + AFTER_POINTER)
      if (stays !== null) go()
    },
  }
}

/** When it goes while the focus is in it, the focus goes back to where it came from */
export function useFocusBack(card: RefObject<HTMLElement | null>) {
  const before = useRef<Element | null>(null)
  useLayoutEffect(() => {
    const el = card.current
    return () => {
      if (el?.contains(document.activeElement)) (before.current as HTMLElement | null)?.focus?.({ preventScroll: true })
    }
  }, [card])
  return {
    came: (e: FocusEvent) => {
      if (e.relatedTarget && !e.currentTarget.contains(e.relatedTarget)) before.current = e.relatedTarget
    },
  }
}
