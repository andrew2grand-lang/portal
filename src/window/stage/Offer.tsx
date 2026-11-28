import { CheckIcon, XIcon } from '@phosphor-icons/react'
import { Checkbox } from '../../components/Checkbox/Checkbox'
import { Key } from '../../components/Key/Key'
import { formatBytes, plural } from '../../engine/format'
import { payloadTitle } from '../../engine/words'
import { usePeer, usePortal } from '../../engine/context'
import type { Payload, Session } from '../../engine/types'
import { useSide } from '../WindowContext'
import s from './Stage.module.css'
import { Actions, Head, ItemList, Pane, Waiting } from './parts'
import { shortFolder } from './where'
import { DeviceIcon } from '../PortalWindow'

/** "3 files · 18 MB", "1 item · 611 MB" */
function summary(p: Payload) {
  const folders = p.items.some((i) => i.kind === 'folder')
  const what = folders ? plural(p.items.length, 'item') : plural(p.items.length, 'file')
  return `${what} · ${formatBytes(p.totalBytes)}`
}

/** Receiver: someone wants to send (Mission 06, board 03). Who, with soft
    pulsing rings; what; where it goes; ✕ and ✓. */
export function OfferInView({ session }: { session: Session }) {
  const side = useSide()
  const { world, dispatch } = usePortal()
  const sender = usePeer(session.peer)
  const p = session.payload
  // Its own folder when "A folder for each device" is on
  const folder = shortFolder(session.saveTo ?? world.settings.receiveDir, side)
  return (
    <Pane>
      <div className={s.offer}>
        <p className={s.offerKicker}>Incoming</p>
        <span className={s.offerFrom} aria-hidden>
          <span className={s.ping} />
          <span className={s.ping} />
          <span className={s.offerTile}>
            <DeviceIcon device={sender} />
          </span>
        </span>
        <h2 className={s.offerName}>{sender.name}</h2>
        <p className={s.offerWhat}>
          wants to send you <strong>{summary(p)}</strong>
        </p>
      </div>
      <ItemList items={p.items} />
      {folder && <p className={s.offerWhere}>Saves to {folder}</p>}
      <span className={s.offerAlways}>
        <Checkbox
          checked={sender.incoming === 'always'}
          onChange={(value) => dispatch({ type: 'setPeerIncoming', id: sender.id, value: value ? 'always' : 'ask' })}
        >
          Always accept from {sender.name}
        </Checkbox>
      </span>
      <Actions kind="answer">
        <button type="button" className={s.answerKey} data-accept="" aria-label="Accept" title="Accept" onClick={() => dispatch({ type: 'accept', id: session.id })}>
          <CheckIcon weight="bold" aria-hidden />
        </button>
        <button type="button" className={s.answerKey} aria-label="Decline" title="Decline" onClick={() => dispatch({ type: 'decline', id: session.id })}>
          <XIcon weight="bold" aria-hidden />
        </button>
      </Actions>
    </Pane>
  )
}

/** Sender: waiting for the other side */
export function OfferOutView({ session }: { session: Session }) {
  const { dispatch } = usePortal()
  const peer = usePeer(session.peer)
  const p = session.payload
  return (
    <Pane>
      <Head title={`Waiting for ${peer.name} to accept`} sub={payloadTitle(p)} />
      <ItemList items={p.items} dim />
      <Waiting>Asked {peer.name} just now</Waiting>
      <Actions>
        <Key onClick={() => dispatch({ type: 'cancel', id: session.id })}>Cancel</Key>
      </Actions>
    </Pane>
  )
}
