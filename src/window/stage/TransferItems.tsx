/* What's sent, or arrives (Mission 11 §3.3, ref 02). One item: its row. More:
   one row with the item in flight and how many are done, and Show all, which
   opens the whole list under it. Files added since then have a line of their
   own at its foot, until they start. */
import { useEffect, useState } from 'react'
import { CaretDownIcon, CheckIcon, PlusIcon, XIcon } from '@phosphor-icons/react'
import { FileName } from '../../components/FileName/FileName'
import { Key } from '../../components/Key/Key'
import { Spinner } from '../../components/Spinner/Spinner'
import { cloudName } from '../../engine/clouds'
import { usePeer, usePortal } from '../../engine/context'
import { plural } from '../../engine/format'
import { cloudFirst } from '../../engine/transferState'
import type { FileItem, Session } from '../../engine/types'
import { itemCount, itemSize, payloadTitle } from '../../engine/words'
import { ItemTile } from './parts'
import { Rows } from './Rows'
import { useCurrentItem } from './useCurrentItem'
import t from './Transfer.module.css'

interface Props {
  session: Session
  /** Something moves: the item in flight turns */
  going: boolean
  open: boolean
  /** The list has a page of its own (a short window) */
  paged?: boolean
  onToggle: () => void
}

export function TransferItems({ session, going, open, paged, onToggle }: Props) {
  const { items } = session.payload
  const current = useCurrentItem(session)
  const all = itemCount(session.payload)
  const before = session.payload.before?.items ?? 0
  const done = before + (current < 0 ? items.length : current)
  const flying: FileItem | undefined = items[current < 0 ? items.length - 1 : current]
  const doing = session.direction === 'out' ? 'Sending' : 'Receiving'
  const stateOf = (i: number) => (current < 0 || i < current ? 'done' : i === current ? 'active' : 'queued')
  // Stays in the page while it closes: the rows don't vanish before the box has
  const [there, setThere] = useState(open)
  if (open && !there) setThere(true)
  useEffect(() => {
    if (open || !there) return
    const id = window.setTimeout(() => setThere(false), 320)
    return () => window.clearTimeout(id)
  }, [open, there])
  if (!flying) return null
  // Files come from the cloud first (Mission 12 §36): how many are still there, instead of what has gone
  const cloud = cloudFirst(session)
  const still = cloud && `${cloud.of - cloud.files} still in ${cloudName[cloud.place]}`
  const toggle = (
    <button type="button" className={t.toggle} aria-expanded={open} data-list-toggle="" onClick={onToggle}>
      {open ? 'Hide' : 'Show all'}
      <CaretDownIcon weight="bold" aria-hidden />
    </button>
  )
  // Open, it's as high as there's room for, and no higher than what's in it
  const high = `calc(var(--items-head) + 1px + ${items.length} * var(--item-row)${session.added ? ' + var(--items-added)' : ''})`
  return (
    <div className={t.box} data-open={open ? '' : undefined} style={open && !paged ? { maxHeight: high } : undefined}>
      <div className={t.boxHead}>
        <ItemTile item={flying} />
        {all === 1 && !still ? (
          <FileName name={flying.name} className={t.name} />
        ) : (
          <span className={t.headWords}>
            {open ? <span className={t.name}>{plural(all, 'item')}</span> : <FileName name={still ? payloadTitle(session.payload) : flying.name} className={t.name} />}
            <span className={t.count}>{still ?? `${done} of ${all} done`}</span>
          </span>
        )}
        {/* (left of what stands at the edge: its room is kept, and never looks like a hole) */}
        <span className={t.spin}>{going && current >= 0 ? <Spinner size={14} /> : null}</span>
        {all === 1 ? <span className={t.size}>{itemSize(flying)}</span> : toggle}
      </div>
      {there && all > 1 && (
        <Rows items={items} label={`${plural(all, 'item')}: ${done} done`} follow={current < 0 ? undefined : current}>
          {(item, i) => (
            <>
              <ItemTile item={item} />
              <FileName name={item.name} className={t.name} data-state={stateOf(i)} />
              <span className={t.size} data-state={stateOf(i)}>
                {itemSize(item)}
              </span>
              <span className={t.status}>
                {stateOf(i) === 'done' ? <CheckIcon weight="bold" aria-hidden /> : stateOf(i) === 'active' && going ? <Spinner size={13} /> : null}
                <span className="sr-only">{stateOf(i) === 'done' ? 'Done' : stateOf(i) === 'active' ? doing : 'Waiting'}</span>
              </span>
            </>
          )}
        </Rows>
      )}
      {session.added && <Added session={session} items={session.added.items} asks={session.added.asks} />}
    </div>
  )
}

/** "3 more items added. They go next." with × until they start (§3.2) */
function Added({ session, items, asks }: { session: Session; items: number; asks: boolean }) {
  const { world, dispatch } = usePortal()
  const { name } = usePeer(session.peer)
  const out = session.direction === 'out'
  const waiting = world.next.filter((n) => n.peer === session.peer)
  const one = items === 1
  const then = !out ? `${one ? 'It comes' : 'They come'} next.` : asks ? `${name} will be asked.` : `${one ? 'It goes' : 'They go'} next.`
  return (
    <div className={t.added}>
      <PlusIcon weight="bold" aria-hidden />
      <p className={t.addedWords} role="status">
        <strong>{plural(items, 'more item')}</strong> added. {then}
      </p>
      {out && waiting.length > 0 && (
        <Key
          size="sm"
          icon={<XIcon />}
          aria-label={`Don’t send the ${plural(items, 'added item')}`}
          title="Don’t send these"
          onClick={() => waiting.forEach((n) => dispatch({ type: 'unqueueNext', id: n.id }))}
        />
      )}
    </div>
  )
}
