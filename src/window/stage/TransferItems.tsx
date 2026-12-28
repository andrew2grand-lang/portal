/* What's sent, or arrives (Mission 11 §3.3, ref 02). One item: its row. More:
   one row with the item in flight and how many are done, and Show all, which
   opens the whole list under it. Files added since then have a line of their
   own at its foot, until they start. */
import { useEffect, useMemo, useRef, useState } from 'react'
import { CaretDownIcon, CheckIcon, PlusIcon } from '@phosphor-icons/react'
import { FileName } from '../../components/FileName/FileName'
import { Spinner } from '../../components/Spinner/Spinner'
import { cloudName } from '../../engine/clouds'
import { usePeer, usePortal } from '../../engine/context'
import { plural } from '../../engine/format'
import { cloudFirst } from '../../engine/transferState'
import type { AddedThing, FileItem, Session } from '../../engine/types'
import { itemCount, itemSize, payloadTitle } from '../../engine/words'
import { focusTitle } from '../focusTitle'
import { ItemTile } from './parts'
import { Rows } from './Rows'
import { RemoveKey } from './ShelfParts'
import { endsOf } from './transferLogic'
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
  /** The list of what was added since: one of the two is open at a time */
  addedOpen: boolean
  onAdded: () => void
}

export function TransferItems({ session, going, open, paged, onToggle, addedOpen, onAdded }: Props) {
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
  // So much of the send is through, up to the item in flight; and what was added since, until all of that is
  const ends = useMemo(() => endsOf(items), [items])
  const through = current < 0 ? Infinity : current ? ends[current - 1] : 0
  const { added, takenOff } = session
  const joined = added?.joined.some((i) => !isThrough(i, through)) ? added.joined : undefined
  const things = useMemo(() => [...(joined ?? []), ...(added?.things ?? [])], [joined, added?.things])
  const line = !!added?.items || !!joined || !!takenOff
  const lists = addedOpen && things.length > 0
  // The last of them was taken off: their line goes, and the keyboard was in it
  const box = useRef<HTMLDivElement>(null)
  const pressed = useRef(false)
  useEffect(() => {
    if (!pressed.current) return
    pressed.current = false
    if (line) return
    const list = box.current?.querySelector<HTMLElement>('[data-list-toggle]')
    if (list) list.focus({ preventScroll: true })
    else focusTitle()
  }, [things.length, line])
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
  const high = `calc(var(--items-head) + 1px + ${lists ? things.length : items.length} * var(--item-row)${line ? ' + var(--items-added)' : ''})`
  return (
    <div ref={box} className={t.box} data-open={open || lists ? '' : undefined} style={(open || lists) && !paged ? { maxHeight: high } : undefined}>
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
              <FileName name={item.name} className={t.name} data-state={item.off ? 'queued' : stateOf(i)} />
              <span className={t.size} data-state={item.off ? 'queued' : stateOf(i)}>
                {item.off ? 'Taken off' : itemSize(item)}
              </span>
              <span className={t.status}>
                {item.off ? null : stateOf(i) === 'done' ? <CheckIcon weight="bold" aria-hidden /> : stateOf(i) === 'active' && going ? <Spinner size={13} /> : null}
                <span className="sr-only">{item.off ? 'Taken off' : stateOf(i) === 'done' ? 'Done' : stateOf(i) === 'active' ? doing : 'Waiting'}</span>
              </span>
            </>
          )}
        </Rows>
      )}
      {line && <Added session={session} items={things} through={through} going={going} open={lists} onToggle={onAdded} onPress={() => (pressed.current = true)} />}
    </div>
  )
}

/** "3 more items added. They go next." until they're through, whether they wait or are a part of the send by now
    (§3.2). It opens like the list above it, and each can be taken off, or all of them, with the Shelf's × that asks
    for a second press (Mission 12 §17): here and, unless its version is older, on the receiving side. */
function Added({ session, items, through, going, open, onToggle, onPress }: { session: Session; items: AddedThing[]; through: number; going: boolean; open: boolean; onToggle: () => void; onPress: () => void }) {
  const { dispatch } = usePortal()
  const { name } = usePeer(session.peer)
  const out = session.direction === 'out'
  const box = useRef<HTMLDivElement>(null)
  /** The row whose × was pressed: the next one there gets the keyboard, or the line's own key */
  const [after, setAfter] = useState<number>()
  useEffect(() => {
    if (after === undefined) return
    setAfter(undefined)
    const key = box.current?.querySelector<HTMLElement>(`[data-added-row="${Math.min(after, items.length - 1)}"] button`)
    ;(key ?? box.current?.querySelector<HTMLElement>('button'))?.focus({ preventScroll: true })
    // eslint-disable-next-line react-hooks/exhaustive-deps -- (once it has gone from the list: that comes anew all the time)
  }, [items.length])
  const waiting = session.added?.items ?? 0
  const left = items.filter((i) => !isThrough(i, through))
  const took = session.takenOff ? `${name} took ${session.takenOff} off.` : ''
  const words = () => {
    if (waiting) {
      const one = waiting === 1
      const then = !out ? `${one ? 'It comes' : 'They come'} next.` : session.added?.asks ? `${name} will be asked.` : `${one ? 'It goes' : 'They go'} next.`
      return (
        <>
          <strong>{plural(waiting, 'more item')}</strong> added. {then} {took}
        </>
      )
    }
    if (left.length)
      return (
        <>
          <strong>{plural(left.length, 'added item')}</strong> {left.length === 1 ? 'is on its way.' : 'are on their way.'} {took}
        </>
      )
    return (
      <>
        <strong>{name}</strong> took {plural(session.takenOff ?? 0, 'added item')} off.
      </>
    )
  }
  const first = left[0]
  const what = plural(waiting + left.filter((i) => i.ends !== undefined).length, 'added item')
  // (what the other computer has still to list, or an older version never does, has no names here)
  const can = out ? waiting > 0 || left.length > 0 : left.length > 0
  return (
    <div ref={box} className={t.addedBox} data-open={open ? '' : undefined}>
      <div className={t.added}>
        <PlusIcon weight="bold" aria-hidden />
        <p className={t.addedWords} role="status">
          {words()}
        </p>
        {/* (its place is there before they're listed: the red Remove lies over it, and nothing moves) */}
        {(left.length > 0 || can) && (
          <button type="button" className={t.addedToggle} disabled={!left.length} aria-expanded={open} aria-label={open ? 'Hide what was added' : 'Show what was added'} onClick={onToggle}>
            {open ? 'Hide' : 'Show'}
            <CaretDownIcon weight="bold" aria-hidden />
          </button>
        )}
        {can && (
          <span className={t.takeOff}>
            <RemoveKey
              key={what}
              label={`the ${what}`}
              title={out ? 'Don’t send these' : 'Don’t take these'}
              onRemove={() => {
                onPress()
                dispatch({ type: 'takeOff', id: session.id, ids: null })
              }}
            />
          </span>
        )}
      </div>
      {open && items.length > 0 && (
        <Rows items={items} label={`Added: ${plural(items.length, 'item')}`}>
          {(item, i) => {
            const thing = items[i]
            const done = isThrough(thing, through)
            const flies = going && !done && thing.ends !== undefined && thing === first
            return (
              <>
                <ItemTile item={item} />
                <FileName name={item.name} className={t.name} data-state={done ? 'done' : flies ? 'active' : 'queued'} />
                <span className={t.size} data-state={done ? 'done' : flies ? 'active' : 'queued'}>
                  {itemSize(item)}
                </span>
                {done ? (
                  <span className={t.status}>
                    <CheckIcon weight="bold" aria-hidden />
                    <span className="sr-only">Done</span>
                  </span>
                ) : (
                  <span className={t.takeOff} data-added-row={i}>
                    <RemoveKey
                      key={thing.id}
                      label={item.name}
                      title={out ? 'Don’t send it' : 'Don’t take it'}
                      onRemove={() => {
                        setAfter(i)
                        onPress()
                        dispatch({ type: 'takeOff', id: session.id, ids: [thing.id] })
                      }}
                    />
                  </span>
                )}
              </>
            )
          }}
        </Rows>
      )}
    </div>
  )
}

/** It's a part of the send, and all of it is out (or there) */
const isThrough = (thing: AddedThing, through: number) => thing.ends !== undefined && thing.ends <= through
