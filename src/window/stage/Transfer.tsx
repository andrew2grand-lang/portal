import { useState } from 'react'
import type { ReactNode } from 'react'
import { PauseIcon, PlayIcon } from '@phosphor-icons/react'
import { Key } from '../../components/Key/Key'
import { APP_NAME } from '../../platform'
import { formatBytes, plural } from '../../engine/format'
import { payloadTitle } from '../../engine/words'
import { useLive, usePeer, usePortal } from '../../engine/context'
import type { Session } from '../../engine/types'
import s from './Stage.module.css'
import { Actions, Head, LiveItemList, NextList, Pane, TransferMeter } from './parts'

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

/** One transfer, moving (Mission 08 §4.1: the old layout in the new style):
    "Sending to <device>" with what's going under it, the big percentage with
    the orb beside it, the gradient bar, one stats line, the items (the one
    in flight marked, the rest greyed, finished ones ticked), then Cancel and
    Pause. No line for each file's path. The edge light does the rest. */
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
  const stalled = session.linkNote === 'stalled'
  return (
    <Pane>
      <Head title={title} sub={payloadTitle(p)} />
      <TransferMeter
        id={session.id}
        total={p.totalBytes}
        out={out}
        orb={out ? 'working' : 'connecting'}
        stalled={stalled}
        peerName={peer.name}
        link={session.linkAtEnd ?? peer.link ?? 'wifi'}
      />
      <LiveItemList id={session.id} items={p.items} moving={out ? 'Sending' : 'Receiving'} />
      <NextList peer={session.peer} />
      {world.queue.length > 0 && <p className={s.aside}>{plural(world.queue.length, 'more item')} waiting in the send list.</p>}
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

/** Pause pressed, here or on the other computer (Mission 07 §4.4.1, Mission
    08 §2.2): still bar and orb, no estimate. A pause belongs to whoever
    pressed it: "Paused by <device>" here has Resume greyed, and Cancel. */
function PausedByPerson({ session }: { session: Session }) {
  const { dispatch } = usePortal()
  const other = usePeer(session.peer)
  const out = session.direction === 'out'
  const by = session.pausedBy
  const mine = by === 'here' || by === 'both'
  // Only the one who paused can resume: no greyed key that can never be
  // pressed (review 08 round 2); the line under the title says who can
  const resume = mine ? (
    <Key variant="ink" lit icon={<PlayIcon weight="fill" />} onClick={() => dispatch({ type: 'resume', id: session.id })}>
      Resume
    </Key>
  ) : undefined
  const cancel = useCancelActions(session, 'Keep it paused', resume)
  const title = by === 'here' ? 'Paused' : by === 'both' ? `Paused here and on ${other.name}` : `Paused by ${other.name}`
  const sub =
    by === 'there'
      ? `Only ${other.name} can resume it. What’s done is kept for 24 hours.`
      : by === 'both'
        ? `It goes on once both resume. What’s done is kept for 24 hours.`
        : `${out ? 'Sending to' : 'Receiving from'} ${other.name}. What’s done is kept for 24 hours.`
  return (
    <Pane>
      <Head title={title} sub={sub} />
      <TransferMeter id={session.id} total={session.payload.totalBytes} out={out} orb={out ? 'working' : 'connecting'} paused peerName={other.name} link={session.linkAtEnd ?? other.link ?? 'wifi'} />
      {/* Nothing moves: the meter, not the item list (the owner's rule: no busier than beta.1) */}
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
        title={`${out ? 'Sending to' : 'Receiving from'} ${other.name}: stopped partway`}
        sub={`${named.charAt(0).toUpperCase() + named.slice(1)}. ${APP_NAME} closed before it finished; what’s done is kept for 24 hours.`}
      />
      {/* One progress style, moving or still (review 08: a ring here read as another app) */}
      {session.percentKnown !== false && (
        <TransferMeter id={session.id} total={p.totalBytes} out={out} orb={out ? 'working' : 'connecting'} paused peerName={other.name} link={session.linkAtEnd ?? other.link ?? 'wifi'} />
      )}
      {asking ? (
        <Actions leading={<p className={s.ask}>{out ? `Your files here stay; the part on ${other.name} is removed.` : `What arrived is removed; it stays on ${other.name}.`}</p>}>
          <Key variant="ink" lit onClick={() => setAsking(false)}>
            Keep
          </Key>
          <Key onClick={() => dispatch({ type: 'cancel', id: session.id })}>Cancel transfer</Key>
        </Actions>
      ) : (
        <Actions>
          <Key variant="ink" lit icon={<PlayIcon weight="fill" />} onClick={() => dispatch({ type: 'continue', id: session.id })}>
            Resume
          </Key>
          <Key onClick={() => setAsking(true)}>Cancel</Key>
        </Actions>
      )}
    </Pane>
  )
}

function PausedWaiting({ session }: { session: Session }) {
  const { world, dispatch } = usePortal()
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
      <TransferMeter
        id={session.id}
        total={p.totalBytes}
        out={out}
        orb={out ? 'working' : 'connecting'}
        paused
        checking={session.resuming}
        peerName={other.name}
        link={session.linkAtEnd ?? other.link ?? 'wifi'}
      />
      {/* What's safe and for how long (beta.2: cut in Mission 05 §6; a reviewer had praised it) */}
      <p className={s.aside}>
        {out
          ? `Your files are safe on ${world.me.self}. If it can’t finish within 24 hours, the part on ${other.name} is removed.`
          : 'What arrived is kept for 24 hours and checked again before it continues.'}
        {/* Mission 10 §1.2: fast automatic reconnecting is the fix; this only asks it to look
            now. Only while it's the computer that's missing (not "closed there", not back). */}
        {!back && !session.waitingThere && (
          <>
            {' '}
            <button type="button" className={s.inlineLink} onClick={() => dispatch({ type: 'tryNow', peer: session.peer })}>
              Try now
            </button>
          </>
        )}
      </p>
      <NextList peer={session.peer} />
      {cancel}
    </Pane>
  )
}
