import { useLayoutEffect, useState } from 'react'
import { recentRows, ROWS } from './recentRows'

/** How many rows of Recent a screen has room for, and the ref to give it: known before it's drawn, and
    again when its height changes. (The screen comes and goes while this stays, so it's kept as state) */
export function useRecentRows(): [number, (screen: HTMLElement | null) => void] {
  const [rows, setRows] = useState<number>(ROWS[0])
  const [screen, setScreen] = useState<HTMLElement | null>(null)
  useLayoutEffect(() => {
    if (!screen) return
    const look = () => setRows(recentRows(screen.clientHeight))
    look()
    const sizes = new ResizeObserver(look)
    sizes.observe(screen)
    return () => sizes.disconnect()
  }, [screen])
  return [rows, setScreen]
}
