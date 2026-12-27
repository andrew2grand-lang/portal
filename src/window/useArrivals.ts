/* A delivery that's done shows, whatever page is open (Mission 12, item 10). Not in the middle of something: whoever
   types in a field, has a card or a menu open, or is just pressing a key, is let finish first. The page stays as it is
   behind Received, and Done leads back to it (stage/Stage.tsx). */
import { useEffect, useRef, useState } from 'react'
import { usePortal } from '../engine/context'
import { receivedIds, receivedWaits, shownSessions } from '../engine/views'

const FIELD = 'textarea, [contenteditable="true"], input:not([type="checkbox"], [type="radio"])'
const OPEN = '[data-sheet], [role="menu"], [data-popover]'
/** So often it's looked whether somebody is done (ms) */
const LOOKS = 150

export function useArrivals() {
  const { world, dispatch } = usePortal()
  const pressing = useRef(false)
  useEffect(() => {
    const down = () => (pressing.current = true)
    // (the click it stands for comes right after it)
    const up = () => window.setTimeout(() => (pressing.current = false))
    window.addEventListener('pointerdown', down, true)
    for (const type of ['pointerup', 'pointercancel'] as const) window.addEventListener(type, up, true)
    return () => {
      window.removeEventListener('pointerdown', down, true)
      for (const type of ['pointerup', 'pointercancel'] as const) window.removeEventListener(type, up, true)
    }
  }, [])

  const [waits, setWaits] = useState(false)
  const done = receivedIds(world).join()
  const seen = useRef<string[] | null>(null)
  useEffect(() => {
    if (!world.ready) return
    const now = done.split(',').filter(Boolean)
    // (what was there before this window was isn't news)
    if (seen.current && now.some((id) => !seen.current!.includes(id))) setWaits(true)
    seen.current = now
  }, [done, world.ready])

  const may = receivedWaits(world)
  useEffect(() => {
    if (!waits) return
    if (!may) return setWaits(false)
    const look = () => {
      const typing = document.hasFocus() && !!document.activeElement?.matches(FIELD)
      if (typing || pressing.current || document.querySelector(OPEN)) return
      setWaits(false)
      dispatch({ type: 'showReceived' })
    }
    look()
    const id = window.setInterval(look, LOOKS)
    return () => window.clearInterval(id)
  }, [waits, may, dispatch])

  // Received went by another way than Done: there's nothing left to come back from
  const over = !!world.back && !shownSessions(world).length
  useEffect(() => {
    if (over) dispatch({ type: 'openPanel', panel: null })
  }, [over, dispatch])
}
