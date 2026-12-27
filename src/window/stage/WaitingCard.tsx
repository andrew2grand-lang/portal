// Waiting for your computers (Mission 09 §4, refs 09 and 15): every paired
// computer looks asleep or off. A card in the free space under the file list,
// the Ithmo tile breathing in its three rings, always three (Mission 12, item 1,
// ref 08): over the words with enough room, else beside them, and smaller on a
// very low card. It goes as soon as one wakes; it sits below the list, so
// nothing above it moves.
import { useLayoutEffect, useRef, useState } from 'react'
import { flushSync } from 'react-dom'
import { IthmoTile } from '../../components/IthmoTile/IthmoTile'
import type { Peer } from '../../engine/types'
import { waitingLine } from '../deviceWords'
import s from './Stage.module.css'

/** The card's own height (px) from which the rings stand over the words, and from which they're the larger ones beside them */
const FULL = 264
const LOW = 180
export const formFor = (height: number): 'full' | 'low' | 'lowest' => (height >= FULL ? 'full' : height >= LOW ? 'low' : 'lowest')

export function WaitingCard({ asleep }: { asleep: Peer[] }) {
  const card = useRef<HTMLDivElement>(null)
  const [size, setSize] = useState<ReturnType<typeof formFor>>('lowest')
  // (before it's painted: it never comes in one form and changes to another)
  useLayoutEffect(() => {
    const el = card.current
    if (!el) return
    const look = () => setSize(formFor(el.offsetHeight))
    look()
    const ro = new ResizeObserver(look)
    ro.observe(el)
    // A window that's snapped jumps far: the observer's answer is drawn a frame later, and until then the large rings
    // would be cut off on the low card. This one comes first, in the same frame
    const now = () => flushSync(look)
    window.addEventListener('resize', now)
    return () => {
      ro.disconnect()
      window.removeEventListener('resize', now)
    }
  }, [])
  return (
    <div ref={card} className={s.waitCard} data-size={size} role="status">
      <IthmoTile size="sm" card={size === 'full' ? undefined : size} pulse />
      <div className={s.waitCardText}>
        <p className={s.waitCardTitle}>Waiting for your computers</p>
        <p className={s.waitCardLine}>{waitingLine(asleep.map((p) => p.name))}</p>
      </div>
    </div>
  )
}
