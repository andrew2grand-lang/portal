import { useEffect, useRef, useState } from 'react'
import { Key } from '../../components/Key/Key'
import { usePortal } from '../../engine/context'
import type { Peer } from '../../engine/types'
import { DeviceIcon } from '../PortalWindow'
import s from './Stage.module.css'
import { Head, Pane, StateTile } from './parts'

/** "Is this your computer?" (the owner's round, board 1): people pair other
    people's computers too. Two cards, nothing chosen, Done greyed until one
    is. Yours: files, the clipboard and the Shelf; someone else's: files,
    and the clipboard only by hand. Right after pairing, and once for each
    computer paired before this version. Left without an answer, it counts
    as someone else's and is asked again next time Ithmo opens. */
export function OwnerAsk({ peer, onDone }: { peer: Peer; onDone?: () => void }) {
  const { dispatch } = usePortal()
  const [yours, setYours] = useState<boolean | null>(null)
  const answered = useRef(false)
  // Left without Done (Settings or a transfer took the window): asked again
  // next time Ithmo opens. Closing the window leaves the question there.
  useEffect(
    () => () => {
      if (!answered.current) dispatch({ type: 'ownerSkip', id: peer.id })
    },
    [dispatch, peer.id],
  )
  const done = () => {
    if (yours === null) return
    answered.current = true
    dispatch({ type: 'setYours', id: peer.id, yours })
    onDone?.()
  }
  const card = (value: boolean, title: string, sub: string) => (
    <button
      type="button"
      role="radio"
      aria-checked={yours === value}
      className={s.ownerCard}
      data-on={yours === value ? '' : undefined}
      onClick={() => setYours(value)}
    >
      <span className={s.ownerCardTitle}>{title}</span>
      <span className={s.ownerCardSub}>{sub}</span>
    </button>
  )
  return (
    <Pane align="center">
      <StateTile>
        <DeviceIcon device={peer} />
      </StateTile>
      <Head title={`Paired with ${peer.name}`} sub="Is this your computer?" />
      <div className={s.owner}>
        <div className={s.ownerCards} role="radiogroup" aria-label="Is this your computer?">
          {card(true, 'It’s mine', 'Files, clipboard and the Shelf')}
          {card(false, 'Someone else’s', 'Files only. Send your clipboard by hand.')}
        </div>
        <div className={s.ownerKey}>
          <Key variant="ink" lit size="lg" className={s.ownerDone} disabled={yours === null} onClick={done}>
            Done
          </Key>
        </div>
        <p className={s.ownerNote}>You can change this later in Settings.</p>
      </div>
    </Pane>
  )
}
