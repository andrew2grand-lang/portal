import { useState } from 'react'
import type { ReactNode } from 'react'
import { motion } from 'motion/react'
import { PauseIcon, PlayIcon } from '@phosphor-icons/react'
import { Key } from '../../components/Key/Key'
import { APP_NAME } from '../../platform'
import { formatBytes, plural } from '../../engine/format'
import { payloadTitle } from '../../engine/words'
import { useLive, usePeer, usePortal } from '../../engine/context'
import type { Session } from '../../engine/types'
import s from './Stage.module.css'
import { Actions, Head, ItemList, NextList, Pane, TransferRing, TransferStats } from './parts'
import { useCurrentItem, useDelivered } from './useTransfer'

/**
 * Cancel asks first, saying what stays and what goes: pressed by reflex on a
 * 12 GB transfer it would otherwise throw away everything that arrived.
 * Returns the <Actions> element itself (not a wrapper component) so Pane
 * docks it below the scroll area.
 */
function useCancelActions(session: Session, keepLabel: string, main?: ReactNode) {
  const { dispatch } = usePortal()
  const other = usePeer(session.peer).name
  const [asking, setAsking] = useState(false)
  const out = session.direction === 'out'
  if (!asking) {
    return (
      <Actions>
        {main}
        <Key onClick={() => setAsking(true)}>Cancel</Key>
      </Actions>
    )
  }
  const question = out
    ? `Stop sending? Your files here stay; the part on ${other} is removed.`
    : `Stop receiving? What arrived is removed; it stays on ${other}.`
  return (
    <Actions leading={<p className={s.ask}>{question}</p>}>
      <Key variant="ink" lit onClick={() => setAsking(false)}>
        {keepLabel}
      </Key>
      <Key onClick={() => dispatch({ type: 'cancel', id: session.id })}>{out ? 'Stop sending' : 'Stop receiving'}</Key>
    </Actions>
  )
}

/** One transfer, moving (board 03): the ring with the orb, the item in
    flight, how much of how much and to whom, Time left · Speed · Up next,
    then Cancel and Pause (Mission 07 §4.4.1). The edge light does the rest. */
export function TransferView({ session }: { session: Session }) {
  const { world, dispatch } = usePortal()
  const peer = usePeer(session.peer)
  const out = session.direction === 'out'
  const title = out ? `Sending to ${peer.name}` : `Receiving from ${peer.name}`
  const p = session.payload
  const pause = (
    <Key variant="ink" lit icon={<PauseIcon weight="fill" />} onClick={() => dispatch({ type: 'pause', id: session.id })}>
      Pause
    </Key>
  )
  const cancel = useCancelActions(session, out ? 'Keep sending' : 'Keep receiving', pause)
  const file = world.currentFile[session.id]
  const current = useCurrentItem(session.id, p.items)
  const delivered = useDelivered(session.id, p.totalBytes)

  // Too quick for a progress bar: the edge light says it moved
  if (session.brief) {
    return (
      <Pane>
        <Head title={title} sub={payloadTitle(p)} />
        <ItemList items={p.items} />
      </Pane>
    )
  }

  const item = p.items[current === -1 ? p.items.length - 1 : current]
  const rest = current === -1 ? [] : p.items.slice(current + 1)
  // Mission 07 §4.2: the queue is the "Up next" cell too (what's waiting to
  // go to this computer after this transfer), not a list under it
  const queued = world.next.filter((n) => n.peer === session.peer)
  const waiting = rest.length + queued.reduce((k, n) => k + n.names.length, 0)
  const folders = rest.some((i) => i.kind === 'folder') || queued.some((n) => n.folders > 0)
  const upNext = waiting ? plural(waiting, folders ? 'item' : 'file') : undefined
  const stalled = session.linkNote === 'stalled'
  return (
    <Pane>
      <h2 className="sr-only">{title}</h2>
      <div className={s.xfer}>
        <TransferRing id={session.id} orb={out ? 'working' : 'weaving'} stalled={stalled} />
        <p className={s.xferName} title={file ?? item?.name}>
          {item?.name ?? payloadTitle(p)}
        </p>
        <p className={s.xferSub}>
          <motion.span>{delivered}</motion.span> · {out ? 'to' : 'from'} {peer.name}
        </p>
      </div>
      <TransferStats id={session.id} link={session.linkAtEnd ?? peer.link ?? 'wifi'} stalled={stalled} peerName={peer.name} upNext={upNext} />
      {/* Inside a folder: the file in flight */}
      {file && item?.kind === 'folder' && (
        <p className={s.current} title={file}>
          {file}
        </p>
      )}
      {/* three 7: nothing moving, but still connected: say what happens */}
      {stalled && <p className={s.aside}>Nothing is moving right now. It carries on by itself, or pauses if {peer.name} goes away.</p>}
      {world.queue.length > 0 && <p className={s.aside}>{plural(world.queue.length, 'more item')} waiting in the send list.</p>}
      {!out && session.autoAccepted && <p className={s.aside}>Accepted automatically (Always accept).</p>}
      {/* Already delivered: nothing left to cancel */}
      {!session.held && cancel}
    </Pane>
  )
}

/** The connection dropped: both sides keep what's done and wait for each
    other (Mission 03 §2). It continues by itself; Cancel removes what's kept. */
export function PausedView({ session }: { session: Session }) {
  if (session.pausedBy) return <PausedByPerson session={session} />
  if (session.stoppedHere) return <StoppedHere session={session} />
  return <PausedWaiting session={session} />
}

/** Pause pressed, here or on the other computer (Mission 07 §4.4.1): still
    ring and orb, no estimate, Resume (either side may) and Cancel */
function PausedByPerson({ session }: { session: Session }) {
  const { dispatch } = usePortal()
  const other = usePeer(session.peer)
  const out = session.direction === 'out'
  const here = session.pausedBy === 'here'
  const resume = (
    <Key variant="ink" lit icon={<PlayIcon weight="fill" />} onClick={() => dispatch({ type: 'resume', id: session.id })}>
      Resume
    </Key>
  )
  const cancel = useCancelActions(session, 'Keep it paused', resume)
  return (
    <Pane>
      <Head
        title={here ? 'Paused' : `Paused by ${other.name}`}
        sub={`${out ? 'Sending to' : 'Receiving from'} ${other.name}. What’s done is kept for 24 hours.`}
      />
      <TransferRing id={session.id} paused orb={out ? 'working' : 'weaving'} small />
      <NextList peer={session.peer} />
      {cancel}
    </Pane>
  )
}

/** The app was quit (or crashed) partway: Continue or Cancel (Mission 05 §1.4) */
function StoppedHere({ session }: { session: Session }) {
  const { dispatch } = usePortal()
  const other = usePeer(session.peer)
  const out = session.direction === 'out'
  const p = session.payload
  const what = payloadTitle(p)
  const named = p.items.length === 1 ? `‘${what}’` : what
  const [asking, setAsking] = useState(false)
  return (
    <Pane>
      <Head
        title={out ? `Sending ${named} to ${other.name} stopped partway` : `Receiving ${named} from ${other.name} stopped partway`}
        sub={`${APP_NAME} closed before it finished. What’s done is kept for 24 hours.`}
      />
      {session.percentKnown !== false && <TransferRing id={session.id} paused orb={out ? 'working' : 'weaving'} small />}
      {asking ? (
        <Actions leading={<p className={s.ask}>{out ? `Your files here stay; the part on ${other.name} is removed.` : `What arrived is removed; it stays on ${other.name}.`}</p>}>
          <Key variant="ink" lit onClick={() => setAsking(false)}>
            Keep
          </Key>
          <Key onClick={() => dispatch({ type: 'cancel', id: session.id })}>Cancel transfer</Key>
        </Actions>
      ) : (
        <Actions>
          <Key variant="ink" lit onClick={() => dispatch({ type: 'continue', id: session.id })}>
            Resume
          </Key>
          <Key onClick={() => setAsking(true)}>Cancel</Key>
        </Actions>
      )}
    </Pane>
  )
}

function PausedWaiting({ session }: { session: Session }) {
  const { world } = usePortal()
  const { progress } = useLive(session.id)
  const other = usePeer(session.peer)
  const out = session.direction === 'out'
  const p = session.payload
  const cancel = useCancelActions(session, 'Keep waiting')
  const arrived = formatBytes(progress.get() * p.totalBytes)
  // Connected again but not yet moving: say so, never "lost connection"
  const back = session.resuming || other.status === 'connected'
  const way = out ? `Sending to ${other.name}` : `Receiving from ${other.name}`
  const title = session.waitingThere ? `${way}: paused` : back ? `${other.name} is back` : `${way}: paused`
  return (
    <Pane>
      <Head
        title={title}
        sub={
          session.waitingThere
            ? `${APP_NAME} closed on ${other.name} before it finished. Press Resume there.`
            : session.resuming
              ? `Checking the ${arrived} already ${out ? 'there' : 'here'}, then ${out ? 'sending' : 'receiving'} carries on.`
              : back
                ? `${out ? 'Sending' : 'Receiving'} picks up where it stopped in a moment.`
                : `Lost connection. Is ${other.kind === 'mac' ? 'the Mac' : other.kind === 'pc' ? 'the PC' : 'it'} asleep or off the network? It continues by itself.`
        }
      />
      <TransferRing id={session.id} paused checking={session.resuming} orb={out ? 'working' : 'weaving'} small />
      {/* What's safe and for how long (beta.2: cut in Mission 05 §6; a reviewer had praised it) */}
      <p className={s.aside}>
        {out
          ? `Your files are safe on ${world.me.self}. If it can’t finish within 24 hours, the part on ${other.name} is removed.`
          : 'What arrived is kept for 24 hours and checked again before it continues.'}
      </p>
      <NextList peer={session.peer} />
      <ItemList items={p.items} />
      {cancel}
    </Pane>
  )
}
