import { useEffect, useMemo, useRef, useState } from 'react'
import { useMotionValueEvent } from 'motion/react'
import { useLive } from '../../engine/context'
import type { Session } from '../../engine/types'
import { currentItem, endsOf } from './transferLogic'

/** Small files fly by, many in each frame: their names change ten times a second at most.
    More can't be read, and each time the list is drawn again */
const CALM = 100

/** Which item is in flight (-1: all of them are there), following the bytes */
export function useCurrentItem(session: Session): number {
  const { bytes } = useLive(session.id)
  const { items, before } = session.payload
  const ends = useMemo(() => endsOf(items), [items])
  // (what went before these in the same send comes first in the numbers)
  const at = () => currentItem(ends, bytes.get() - (before?.bytes ?? 0))
  const [current, setCurrent] = useState(at)
  const timer = useRef(0)
  const look = useRef(at)
  useEffect(() => {
    look.current = at
  })
  useMotionValueEvent(bytes, 'change', () => {
    if (timer.current) return
    timer.current = window.setTimeout(() => {
      timer.current = 0
      setCurrent(look.current())
    }, CALM)
  })
  // Another list (files joined, the next transfer of the same send): at once
  useEffect(() => setCurrent(look.current()), [ends, bytes])
  useEffect(() => () => window.clearTimeout(timer.current), [])
  return current < items.length ? current : at()
}
