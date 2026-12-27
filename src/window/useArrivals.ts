/* A delivery that's done shows, whatever page is open and whatever else is under way (Mission 12, item 10). Not in the
   middle of something: whoever is typing in a field, has a card or a menu open, or is just pressing a key, is let finish
   first. The page stays as it is behind Received, and Done leads back to it (stage/Stage.tsx). On the Send page itself
   another transfer, or a list that's to be sent, keeps the screen: a note says that something arrived, and its Show
   brings Received up. */
import { useEffect, useRef, useState } from 'react'
import { usePortal } from '../engine/context'
import type { TransferId } from '../engine/ids'
import { isWriting } from '../engine/shelfNote'
import { isAsked, receivedIds, receivedWaits, showsReceived } from '../engine/views'
import { focusAgain, focusTitle } from './focusTitle'

const FIELD = 'textarea, [contenteditable="true"], input:not([type="checkbox"], [type="radio"])'
const OPEN = '[data-sheet], [role="menu"], [data-popover]'
/** So often it's looked whether somebody is done (ms) */
const LOOKS = 150

export function useArrivals() {
  const { world, dispatch } = usePortal()
  const pressing = useRef(false)
  /** The field in which something was typed last */
  const typed = useRef<EventTarget | null>(null)
  useEffect(() => {
    const down = () => (pressing.current = true)
    // (the click it stands for comes right after it)
    const up = () => window.setTimeout(() => (pressing.current = false))
    const types = (e: Event) => (typed.current = e.target)
    window.addEventListener('pointerdown', down, true)
    window.addEventListener('input', types, true)
    for (const type of ['pointerup', 'pointercancel'] as const) window.addEventListener(type, up, true)
    return () => {
      window.removeEventListener('pointerdown', down, true)
      window.removeEventListener('input', types, true)
      for (const type of ['pointerup', 'pointercancel'] as const) window.removeEventListener(type, up, true)
    }
  }, [])

  /** Has arrived, and wasn't on screen yet */
  const [news, setNews] = useState<TransferId[]>([])
  const ids = receivedIds(world)
  const done = ids.join()
  const seen = useRef<TransferId[] | null>(null)
  useEffect(() => {
    if (!world.ready) return
    // (what was there before this window was isn't news; and nothing is news twice, whatever hid it meanwhile)
    const came = seen.current ? ids.filter((id) => !seen.current!.includes(id)) : []
    seen.current = ids
    if (came.length) setNews((n) => [...n, ...came])
  }, [done, world.ready]) // eslint-disable-line react-hooks/exhaustive-deps

  const shown = showsReceived(world)
  const waits = receivedWaits(world)
  const asked = isAsked(world)
  const { panel, pairing } = world
  const before = useRef<Element | null>(null)
  useEffect(() => {
    if (!news.length) return
    if (shown) return setNews([])
    // A question first: nothing lies over it, and Show would bring nothing up beside it
    if (asked) return
    if (!panel && !pairing) {
      // Another transfer has the screen, or a list that's to be sent
      setNews([])
      return dispatch({ type: 'sayArrived', id: news.at(-1)! })
    }
    if (!waits) return
    const look = () => {
      const field = document.hasFocus() ? document.activeElement : null
      // Only read, it isn't typing; and what's kept on the Shelf by now isn't either
      const typing = !!field?.matches(FIELD) && (field.closest('[data-stage-view="shelf"]') ? isWriting() : typed.current === field)
      if (typing || pressing.current || document.querySelector(OPEN)) return
      setNews([])
      before.current = document.activeElement
      dispatch({ type: 'showReceived' })
    }
    look()
    const id = window.setInterval(look, LOOKS)
    return () => window.clearInterval(id)
  }, [news, shown, asked, waits, panel, pairing, dispatch])

  // The keyboard goes along: to Received's title, and with Done to what had it before
  const over = !!world.back
  const was = useRef(false)
  useEffect(() => {
    if (over === was.current) return
    was.current = over
    if (over) return focusTitle()
    focusAgain(before.current)
    before.current = null
  }, [over])

  // Received went by another way than Done: there's nothing left to come back from
  const gone = over && !ids.length
  const back = world.back
  useEffect(() => {
    if (gone) dispatch({ type: 'openPanel', panel: back && back !== 'send' ? back : null })
  }, [gone, back, dispatch])
}
