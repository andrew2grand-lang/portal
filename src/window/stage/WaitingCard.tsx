// Waiting for your computers (Mission 09 §4, refs 09 and 15): every paired
// computer looks asleep or off. A card in the free space under the file list,
// the Ithmo tile breathing: three rings with room, one at a medium height,
// none with the tile beside the words when it's short. It goes as soon as one
// wakes; it sits below the list, so nothing above it moves.
import { useEffect, useRef, useState } from 'react'
import { IthmoTile } from '../../components/IthmoTile/IthmoTile'
import type { Peer } from '../../engine/types'
import { waitingLine } from '../deviceWords'
import s from './Stage.module.css'

/** Room the card needs for three rings, and for one (its own measured height) */
const FULL = 232
const MEDIUM = 148

export function WaitingCard({ asleep }: { asleep: Peer[] }) {
  const card = useRef<HTMLDivElement>(null)
  const [height, setHeight] = useState(0)
  useEffect(() => {
    const el = card.current
    if (!el) return
    const ro = new ResizeObserver(([e]) => setHeight(e.contentRect.height))
    ro.observe(el)
    return () => ro.disconnect()
  }, [])
  const size = height >= FULL ? 'full' : height >= MEDIUM ? 'medium' : 'small'
  return (
    <div ref={card} className={s.waitCard} data-size={size} role="status">
      <IthmoTile size="sm" px={size === 'full' ? 44 : 40} rings={size === 'full' ? 3 : size === 'medium' ? 1 : 0} pulse />
      <div className={s.waitCardText}>
        <p className={s.waitCardTitle}>Waiting for your computers</p>
        <p className={s.waitCardLine}>{waitingLine(asleep.map((p) => p.name))}</p>
      </div>
    </div>
  )
}
