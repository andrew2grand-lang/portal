import { Key } from '../../components/Key/Key'
import { Switch } from '../../components/Switch/Switch'
import { formatBytes, plural } from '../../engine/format'
import { payloadTitle } from '../../engine/words'
import { usePeer, usePortal } from '../../engine/context'
import type { Payload, Session } from '../../engine/types'
import { useSide } from '../WindowContext'
import { Actions, Head, ItemList, Pane, Waiting } from './parts'
import { shortFolder } from './where'

/** "3 files", "2 items" (with a folder): what's offered (board 04) */
function offered(p: Payload) {
  return plural(p.items.length, p.items.some((i) => i.kind === 'folder') ? 'item' : 'file')
}

/** Receiver (board 04): who wants to send how many, how big and where it
    saves, the files in a sunken well, Decline / Accept. In the accept
    window, Return and Esc answer, and it says so. */
export function OfferInView({ session, keysHint = false }: { session: Session; keysHint?: boolean }) {
  const side = useSide()
  const { world, dispatch } = usePortal()
  const sender = usePeer(session.peer)
  const p = session.payload
  // Its own folder when "A folder for each device" is on
  const folder = shortFolder(session.saveTo ?? world.settings.receiveDir, side)
  return (
    <Pane>
      <Head title={`${sender.name} wants to send you ${offered(p)}`} sub={`${formatBytes(p.totalBytes)}${folder ? ` · saves to ${folder}` : ''}`} />
      <ItemList items={p.items} />
      <Switch
        checked={sender.incoming === 'always'}
        onChange={(value) => dispatch({ type: 'setPeerIncoming', id: sender.id, value: value ? 'always' : 'ask' })}
      >
        Always accept from {sender.name}
      </Switch>
      <Actions footnote={keysHint ? `${side === 'win' ? 'Enter' : 'Return'} accepts · Esc declines` : undefined}>
        <Key variant="ink" lit onClick={() => dispatch({ type: 'accept', id: session.id })}>
          Accept
        </Key>
        <Key onClick={() => dispatch({ type: 'decline', id: session.id })}>Decline</Key>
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
