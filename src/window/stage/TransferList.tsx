/* Several transfers at once (Mission 04 §3, Mission 11 §3.7, ref 03): a row
   each, with its own bar across the row, its numbers on one line under it, and
   its own Pause or Resume and ×. What a row says comes from the one table
   (`transferState`). Across computers they run side by side; files added here
   go to the ones ticked at the top, as everywhere. */
import type { ReactNode, RefObject } from 'react'
import { motion, useTransform } from 'motion/react'
import { ArrowClockwiseIcon, FolderOpenIcon, PauseIcon, PlayIcon, XIcon } from '@phosphor-icons/react'
import { Key } from '../../components/Key/Key'
import { askWords } from '../../engine/asks'
import { cloudNumbers, useLive, usePeer, usePortal } from '../../engine/context'
import { formatBytes, plural } from '../../engine/format'
import { cloudFirst, transferState } from '../../engine/transferState'
import type { TransferState } from '../../engine/transferState'
import type { Session } from '../../engine/types'
import { listTitle, underWay } from '../../engine/views'
import { payloadTitle } from '../../engine/words'
import { DeviceIcon } from '../PortalWindow'
import { useSide } from '../WindowContext'
import { AddRow } from './AddToSend'
import { Head, NextList } from './parts'
import { cancelQuestion } from './transferLogic'
import { revealLabel, shortFolder } from './where'
import { useAsk } from './useAsk'
import s from './Stage.module.css'
import t from './Transfer.module.css'

export function TransferList({ sessions }: { sessions: Session[] }) {
  return (
    <div className={s.pane}>
      {/* (window/useFreeSpot.ts: a note leaves its rows' keys free, or it can be scrolled out from under it) */}
      <div className={s.paneBody} data-note-room="" data-row-keys="">
        <Head title={listTitle(sessions)} />
        <ul className={s.rows} aria-label="Transfers">
          {sessions.map((x) => (
            <TransferRow key={x.id} session={x} />
          ))}
        </ul>
        <NextList />
      </div>
      {sessions.some((x) => x.direction === 'out' && underWay(x)) && (
        <div className={s.paneFooter} data-main-keys="">
          <AddRow several={sessions.length > 1} />
        </div>
      )}
    </div>
  )
}

/** What a row that isn't under way says */
function overTitle(x: Session, name: string): string {
  switch (x.phase) {
    case 'offer':
      return `${name} wants to send`
    case 'done':
      return `${x.direction === 'out' ? 'Sent' : 'Received'}${x.missed ? ` ${x.missed.of - x.missed.files} of ${x.missed.of}` : ''} ${x.direction === 'out' ? 'to' : 'from'} ${name}`
    case 'declined':
      return `${name} declined`
    case 'blocked':
      return `${name} doesn’t accept files from this computer`
    default:
      if (x.missed) return x.direction === 'out' ? `Nothing was sent to ${name}` : `Nothing arrived from ${name}`
      return x.cancelled ? `Cancelled: ${name}` : `Stopped: ${name}`
  }
}

function TransferRow({ session: x }: { session: Session }) {
  const side = useSide()
  const { world, dispatch } = usePortal()
  const peer = usePeer(x.peer)
  const asked = x.phase === 'offer' && x.direction === 'in'
  const state = underWay(x) && !asked ? transferState(x, peer.name, world.me.self) : undefined
  // "Stop?" belongs to one that's under way: once it's over, the row says so
  const stop = useAsk()
  const asking = stop.asking && !!state && !x.held
  // (the size stays in one piece where the line is broken)
  const what = `${payloadTitle(x.payload)} · ${formatBytes(x.payload.totalBytes).replace(' ', '\u00a0')}`
  const question = cancelQuestion(x, peer.name)
  // An offer says where it would go; a finished one that it was checked
  const meta = asked
    ? `${what} · saved in ${shortFolder(x.saveTo ?? world.settings.receiveDir, side)} if you accept`
    : x.phase === 'done'
      ? `${what} · ${x.missed ? `${plural(x.missed.files, 'file')} ${x.direction === 'out' ? 'didn’t go' : 'didn’t come'}` : 'every file checked'}`
      : x.phase === 'failed' && x.failure
        ? x.failure
        : what
  return (
    <li className={s.row} data-phase={x.phase}>
      <span className={s.itemTile} aria-hidden>
        <DeviceIcon device={peer} />
      </span>
      <div className={s.rowText}>
        <p className={t.rowTitle}>{state ? state.row.title : overTitle(x, peer.name)}</p>
        <p className={s.rowMeta} role={asking ? 'alert' : undefined}>
          {asking ? question : meta}
        </p>
        {state && <RowProgress session={x} state={state} name={peer.name} />}
      </div>
      {asking ? (
        <div className={s.rowKeys}>
          <Key size="sm" variant="remove" onClick={stop.sure(() => dispatch({ type: 'cancel', id: x.id }))}>
            Stop
          </Key>
          <Key ref={stop.keepKey} size="sm" variant="ink" onClick={stop.keep}>
            Keep
          </Key>
        </div>
      ) : state ? (
        <WayKeys session={x} state={state} name={peer.name} cancelKey={stop.askKey} onCancel={() => (x.phase === 'offer' ? dispatch({ type: 'cancel', id: x.id }) : stop.ask())} />
      ) : (
        <div className={s.rowKeys}>
          <OverKeys session={x} />
        </div>
      )}
    </li>
  )
}

/** Under way: Pause, or Resume (or what it asks), and × (it asks first); while nobody
    answers also "Try again now". By their
    icons: their names, with the computer's, are for the tooltip and for screen readers */
function WayKeys({ session: x, state, name, onCancel, cancelKey }: { session: Session; state: TransferState; name: string; onCancel: () => void; cancelKey: RefObject<HTMLButtonElement | null> }) {
  const { world, dispatch } = usePortal()
  const doing = x.direction === 'out' ? `sending to ${name}` : `receiving from ${name}`
  const words = state.key === 'continue' && x.asks ? askWords(x.asks, world.me.self) : undefined
  let main: ReactNode = null
  if (words) {
    main = (
      <>
        {x.asks?.why === 'cloud' && (
          <Key size="sm" onClick={() => dispatch({ type: 'sendTheRest', id: x.id })}>
            Send the rest
          </Key>
        )}
        <Key size="sm" variant="ink" onClick={() => dispatch({ type: 'continue', id: x.id })}>
          {words.key}
        </Key>
      </>
    )
  } else if (state.key === 'rest') {
    main = (
      <Key size="sm" onClick={() => dispatch({ type: 'sendTheRest', id: x.id })}>
        Send the rest
      </Key>
    )
  } else if (state.key === 'resume') {
    main = <Key size="sm" variant="ink" icon={<PlayIcon weight="fill" />} aria-label={`Resume ${doing}`} title="Resume" onClick={() => dispatch({ type: 'resume', id: x.id })} />
  } else if (state.key === 'pause' || x.phase === 'offer') {
    main = <Key size="sm" icon={<PauseIcon weight="fill" />} aria-label={`Pause ${doing}`} title="Pause" disabled={x.phase === 'offer' || x.held} onClick={() => dispatch({ type: 'pause', id: x.id })} />
  }
  return (
    <div className={s.rowKeys} data-icons={words ? undefined : ''}>
      {state.again && <Key size="sm" icon={<ArrowClockwiseIcon />} aria-label={`Try to reach ${name} again now`} title="Try again now" disabled={x.held || x.trying} onClick={() => dispatch({ type: 'tryNow', id: x.peer })} />}
      {main}
      <Key ref={cancelKey} size="sm" icon={<XIcon />} aria-label={`Cancel ${doing}`} title="Cancel" disabled={x.held} onClick={onCancel} />
    </div>
  )
}

/** Not under way: an offer to answer, a refusal, or how it ended */
function OverKeys({ session: x }: { session: Session }) {
  const side = useSide()
  const { dispatch } = usePortal()
  const { id } = x
  if (x.phase === 'offer')
    return (
      <>
        <Key size="sm" onClick={() => dispatch({ type: 'decline', id })}>
          Decline
        </Key>
        <Key size="sm" variant="ink" onClick={() => dispatch({ type: 'accept', id })}>
          Accept
        </Key>
      </>
    )
  if (x.phase === 'blocked')
    return (
      <Key size="sm" onClick={() => dispatch({ type: 'cancel', id })}>
        Cancel
      </Key>
    )
  return (
    <>
      {x.phase === 'done' && x.direction === 'in' && (
        <Key size="sm" icon={<FolderOpenIcon />} onClick={() => dispatch({ type: 'reveal', path: x.result?.revealPath ?? x.result?.savedTo })}>
          {revealLabel[side]}
        </Key>
      )}
      {x.phase === 'failed' && x.canSendAgain && (
        <Key size="sm" icon={<ArrowClockwiseIcon />} onClick={() => dispatch({ type: 'sendAgain', id })}>
          {x.missed ? 'Try again' : 'Send again'}
        </Key>
      )}
      <Key size="sm" icon={<XIcon />} aria-label="Clear" title="Clear from the list" onClick={() => dispatch({ type: 'dismiss', id })} />
    </>
  )
}

/** The bar across the row, then "52% · About 1 min left", or how it goes when it doesn't */
function RowProgress({ session: x, state, name }: { session: Session; state: TransferState; name: string }) {
  // (what comes from the cloud first has numbers of its own: Mission 12 §36)
  const { progress, eta } = useLive(cloudFirst(x) && x.direction === 'out' ? cloudNumbers(x.id) : x.id)
  const known = x.percentKnown !== false
  const width = useTransform(progress, (p) => `inset(0 ${((1 - p) * 100).toFixed(2)}% 0 0 round 999px)`)
  const numbers = useTransform(() => {
    const percent = known ? `${Math.floor(progress.get() * 100 + 1e-6)}%` : ''
    const rest = state.row.numbers === 'live' ? eta.get() : state.row.numbers
    return [percent, rest].filter(Boolean).join(' · ')
  })
  return (
    <div className={t.rowProgress} data-dim={state.dim ? '' : undefined}>
      <div className={s.rowBar} role="progressbar" aria-label={x.direction === 'out' ? `Sending to ${name}` : `Receiving from ${name}`}>
        <motion.span className={s.fill} style={{ clipPath: width }} />
      </div>
      <motion.p className={t.rowNumbers}>{numbers}</motion.p>
    </div>
  )
}
