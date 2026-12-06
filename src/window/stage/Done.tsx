import { ArrowClockwiseIcon, CheckIcon, CopyIcon, FolderOpenIcon, InfoIcon, XIcon } from '@phosphor-icons/react'
import { Key } from '../../components/Key/Key'
import { formatBytes, plural } from '../../engine/format'
import { usePeer, usePortal } from '../../engine/context'
import type { Session, TransferResult } from '../../engine/types'
import { useSide } from '../WindowContext'
import s from './Stage.module.css'
import { Actions, Head, ItemTile, Pane, StateTile } from './parts'
import { revealLabel, shortFolder } from './where'


/** Plain notes from the core (renames, skipped links, long paths), then
    which items they mean, one click away */
function Notes({ result }: { result?: TransferResult }) {
  if (!result) return null
  const lists = [
    { key: 'skipped', label: `Show the ${plural(result.skipped, 'item')} left out`, items: result.skippedItems, total: result.skipped },
    { key: 'renamed', label: `Show the ${plural(result.renamed, 'changed name')}`, items: result.renamedItems, total: result.renamed },
  ].filter((l) => l.items.length > 0)
  // Each thing said once (review 08 round 2): a note that a "Show the…" row
  // already says goes, and so does reassurance on success
  const notes = result.notes.filter(
    (n) =>
      !(lists.some((l) => l.key === 'skipped') && /left out/.test(n)) &&
      !(lists.some((l) => l.key === 'renamed') && /names? changed/.test(n)) &&
      !/^Continued after/.test(n),
  )
  if (!notes.length && !lists.length) return null
  return (
    <>
      {notes.length > 0 && (
        <ul className={s.notes}>
          {notes.map((n) => (
            <li key={n}>
              <InfoIcon aria-hidden />
              {n}
            </li>
          ))}
        </ul>
      )}
      {lists.map((l) => (
        <details key={l.key} className={s.which}>
          <summary>{l.label}</summary>
          <ul>
            {l.items.map((i) => (
              <li key={i.path}>
                <span className={s.whichPath}>{i.path}</span>
                <span className={s.whichWhy}>{i.why}</span>
              </li>
            ))}
            {l.total > l.items.length && <li className={s.whichWhy}>…and {l.total - l.items.length} more</li>}
          </ul>
        </details>
      ))}
    </>
  )
}

/** "big10g.bin", "Site photos", "3 files", "3 items": what was delivered */
function deliveredWhat(p: Session['payload']): string {
  if (p.items.length === 1) return p.items[0].name
  const folders = p.items.some((i) => i.kind === 'folder')
  return folders ? `${p.items.length} items` : `${p.items.length} files`
}

/** What arrived, at a glance (Mission 08 §4.3): the image itself when one
    PNG arrived, else its kind's icon, on the tick tile's backlight */
function Arrived({ p, thumb }: { p: Session['payload']; thumb?: string }) {
  const one = p.items.length === 1 ? p.items[0] : undefined
  return (
    <span className={s.arrived} aria-hidden>
      <StateTile tone="done">
        <CheckIcon weight="bold" />
      </StateTile>
      <span className={s.arrivedWhat}>{thumb ? <img src={thumb} alt="" className={s.arrivedThumb} /> : one ? <ItemTile item={one} /> : <ItemTile item={{ name: 'files', kind: 'folder', bytes: p.totalBytes }} />}</span>
    </span>
  )
}

/** Receiver: the delivery landed (Mission 08 §4.3): the tick with the
    backlight and a picture of what came, its name or "3 files", the size
    and who from; Open (safe types only), Show in Finder / File Explorer,
    Copy (to paste the files anywhere). Items left out are said here. */
export function DoneInView({ session }: { session: Session }) {
  const side = useSide()
  const { dispatch } = usePortal()
  const from = usePeer(session.peer)
  const p = session.payload
  const r = session.result
  const where = shortFolder(r?.savedTo, side)
  const what = deliveredWhat(p)
  return (
    <Pane>
      <div className={s.moment}>
        <Arrived p={p} thumb={r?.thumb} />
        <Head
          title={`Received ${p.items.length === 1 ? `‘${what}’` : what}`}
          sub={`${formatBytes(p.totalBytes)} from ${from.name} · saved in ${where}`}
        />
      </div>
      <Notes result={r} />
      <Actions>
        <Key variant="ink" lit icon={<FolderOpenIcon />} onClick={() => dispatch({ type: 'reveal', path: r?.revealPath ?? r?.savedTo })}>
          {revealLabel[side]}
        </Key>
        {r?.openPath && <Key onClick={() => dispatch({ type: 'openFile', path: r.openPath! })}>Open</Key>}
        <Key icon={<CopyIcon />} onClick={() => dispatch({ type: 'copyReceived', id: session.id })}>
          Copy
        </Key>
        <Key onClick={() => dispatch({ type: 'dismiss', id: session.id })}>Done</Key>
      </Actions>
    </Pane>
  )
}

/** Sender: delivered (the same moment as the receiver's): the tick, what
    went, to whom; Done */
export function DoneOutView({ session }: { session: Session }) {
  const { dispatch } = usePortal()
  const peer = usePeer(session.peer)
  const p = session.payload
  const r = session.result
  const what = deliveredWhat(p)
  return (
    <Pane>
      <div className={s.moment}>
        <Arrived p={p} />
        <Head title={`Sent ${p.items.length === 1 ? `‘${what}’` : what}`} sub={`${formatBytes(p.totalBytes)} to ${peer.name}`} />
      </div>
      <Notes result={r} />
      <Actions>
        <Key variant="ink" lit onClick={() => dispatch({ type: 'dismiss', id: session.id })}>
          Done
        </Key>
      </Actions>
    </Pane>
  )
}

/** Sender: the other side said no */
export function DeclinedView({ session }: { session: Session }) {
  const { world, dispatch } = usePortal()
  const peer = usePeer(session.peer)
  return (
    <Pane align="center">
      <StateTile>
        <XIcon />
      </StateTile>
      <Head title={`${peer.name} declined`} sub={`Nothing was sent. Everything is still on ${world.me.self}.`} />
      <Actions>
        <Key variant="ink" lit onClick={() => dispatch({ type: 'dismiss', id: session.id })}>
          OK
        </Key>
      </Actions>
    </Pane>
  )
}

/** Either side: the transfer stopped (cancelled, disk full, damaged). The
    sender can send the same items again without picking them again. */
export function FailedView({ session }: { session: Session }) {
  const { dispatch } = usePortal()
  const again = session.canSendAgain && session.direction === 'out'
  return (
    <Pane align="center">
      <StateTile tone={session.cancelled ? 'neutral' : 'danger'}>
        <XIcon />
      </StateTile>
      <Head
        big
        title={session.cancelledBy ? `Cancelled by ${session.cancelledBy}` : session.cancelled ? 'Cancelled' : 'Transfer stopped'}
        sub={(session.cancelledBy ? session.failure?.replace(`Cancelled by ${session.cancelledBy}. `, '') : session.failure) ?? 'Nothing was saved.'}
      />
      <Actions>
        {again && (
          <Key variant="ink" lit icon={<ArrowClockwiseIcon />} onClick={() => dispatch({ type: 'sendAgain', id: session.id })}>
            Send again
          </Key>
        )}
        <Key variant={again ? 'plain' : 'ink'} lit={!again} onClick={() => dispatch({ type: 'dismiss', id: session.id })}>
          OK
        </Key>
      </Actions>
    </Pane>
  )
}
