import { useEffect, useEffectEvent, useId, useMemo, useRef, useState } from 'react'
import { AnimatePresence, useIsPresent } from 'motion/react'
import { EyeIcon, EyeSlashIcon, LockSimpleIcon, PencilSimpleIcon, TextAlignLeftIcon, XIcon } from '@phosphor-icons/react'
import { useContextMenu } from '../../components/More/useContextMenu'
import { Key } from '../../components/Key/Key'
import { usePortal } from '../../engine/context'
import type { ShelfId } from '../../engine/ids'
import { forgetRead, isChanged, isUnsaved, itemIsNow, leaveChange, openChange, pageOf, pickUp, putDown, useSmall, useWriting, writing } from '../../engine/shelfNote'
import type { Place } from '../../engine/shelfNote'
import type { Peer, ShelfItem } from '../../engine/types'
import { names } from '../../engine/words'
import { ago } from './where'
import { NoteBox } from './ShelfBox'
import { NotePage } from './ShelfPage'
import { RemoveKey } from './ShelfParts'
import { Head, Pane } from './parts'
import { goTo } from './textPlace'
import { useAsk } from './useAsk'
import s from './Stage.module.css'
import n from './Shelf.module.css'

/** What's open on the page over the Shelf: a kept item's id, or a new note */
interface Open {
  id?: ShelfId
  shown?: boolean
  /** Where somebody was in it when it was small */
  place?: Place | null
}

/** The Shelf (the owner's round, board 4): kept on purpose, on your own
    computers only (the ones marked "It's mine"). One text box with the lock
    and Add; rows with Copy (a private one as dots, with Reveal). The box's
    arrows, and a press on an item, open a page as big as the card to write, read
    and change it on (Mission 11 §6). An item's × removes it (after asking), and
    right-click has Edit and Remove. Clear Shelf is in Settings → Advanced. */
export function ShelfView() {
  const { world, dispatch } = usePortal()
  const items = world.shelf
  const yours = world.peers.filter((p) => p.paired && p.yours === true)
  const where = names([world.me.self, ...yours.map((p) => p.name)])
  // Another tab took the screen in the middle of a change: it's here again.
  // (Only looked at here: what's being typed is the box's and the page's to
  // follow, or every letter would draw all the rows again)
  const [page, setPage] = useState<Open | null>(() => (isChanged(writing().change) ? { id: writing().change!.id } : null))
  const under = useRef<HTMLDivElement>(null)
  const field = useRef<HTMLTextAreaElement>(null)
  // Which rows say "Not saved yet"
  useSmall()

  /** The one pressed last: its text may come after another one was pressed */
  const wanted = useRef<ShelfId | null>(null)
  const openItem = (item: ShelfItem) => {
    wanted.current = item.id
    // (what was read before is asked for again: it may have been changed since)
    leaveChange()
    // It was made small in the middle of a change: that goes on (dots, if it's private)
    if (isUnsaved(item.id)) return setPage({ id: item.id, place: pickUp(item.id) })
    // A private one's text is asked for when somebody presses Reveal, and not
    // before; one that's readable in its row at the moment is so here too
    if (item.private && world.revealed?.id !== item.id) return setPage({ id: item.id })
    dispatch({
      type: 'shelfRead',
      id: item.id,
      answered: (text) => {
        if (wanted.current !== item.id) return
        openChange(item.id, { text, private: item.private, stamp: item.stamp })
        setPage({ id: item.id, shown: item.private })
      },
    })
  }

  useEffect(() => forgetRead, [])

  // The keyboard goes back to what the page was opened with, or to the text when that's gone
  const last = useRef<{ page: Open | null; removed?: boolean; place?: Place | null }>({ page })
  useEffect(() => {
    const { page: was, removed, place } = last.current
    last.current = { page }
    if (page || !was) return
    const row = was.id && !removed && under.current?.querySelector<HTMLElement>(`[data-item="${was.id}"] button`)
    if (!was.id && place && field.current) goTo(field.current, place)
    else (row || field.current)?.focus({ preventScroll: true })
  }, [page])
  const close = (removed?: boolean) => {
    // (the core's answer may come when its page has gone and another one is open: that one stays)
    if (last.current.page !== page) return
    last.current.removed = removed
    if (page?.id) leaveChange()
    setPage(null)
  }
  const small = (place: Place | null) => {
    if (last.current.page !== page) return
    last.current.place = place
    if (page?.id) putDown(place)
    setPage(null)
  }

  return (
    <>
      <div ref={under} className={n.under} inert={!!page}>
        <Pane onClose={() => dispatch({ type: 'openPanel', panel: null })} closeKey={false}>
          <Head title="Shelf" sub={yours.length ? `Kept on your computers: ${where}.` : `Kept on ${world.me.self}.`} />
          <NoteBox
            field={field}
            onOpen={(place) => {
              wanted.current = null
              setPage({ place })
            }}
          />
          {items.length > 0 && (
            <ul className={s.shelfItems} aria-label="Shelf">
              {items.map((item) => (
                <ShelfRow key={item.id} item={item} unsaved={isUnsaved(item.id)} onOpen={() => openItem(item)} />
              ))}
            </ul>
          )}
        </Pane>
      </div>
      <AnimatePresence>{page && <OpenPage key={page.id ?? 'new'} {...page} onClose={close} onSmall={small} />}</AnimatePresence>
    </>
  )
}

/** The page, with what's being written on it. One that's leaving keeps what it
    showed: by then it's kept, or gone. */
function OpenPage({ id, ...rest }: Open & { onClose: (removed?: boolean) => void; onSmall: (place: Place | null) => void }) {
  const { world, dispatch } = usePortal()
  const { shelf } = world
  const text = useWriting()
  const here = useIsPresent()
  const now = useMemo(() => pageOf(id, text, shelf), [id, text, shelf])
  const [last, setLast] = useState(now)
  if (here && last !== now) setLast(now)
  // Changed while it's open (another computer has it too): what it says now is read again
  const { item, stale } = now
  const readAgain = useEffectEvent(() => {
    if (item) dispatch({ type: 'shelfRead', id: item.id, answered: (text) => itemIsNow(item.id, { text, private: item.private, stamp: item.stamp }) })
  })
  useEffect(() => {
    if (here && stale) readAgain()
  }, [here, stale, item?.stamp])
  return <NotePage {...(here ? now : last)} {...rest} leaving={!here} />
}

/** A row (board 4): its icon, the text on one line (a private one as dots),
    then "Private · Desk PC · 2d", "This Mac · yesterday" or "Kept from
    Clipboard · 3d"; Reveal for a private one, × and Copy. × is a double press
    (Mission 10 §5: no "Removed · Undo" row that makes the list jump). Click the
    text to open it on its page; right-click for Edit and Remove. */
function ShelfRow({ item, unsaved, onOpen }: { item: ShelfItem; /** Its page was made small in the middle of a change */ unsaved: boolean; onOpen: () => void }) {
  const { world, dispatch } = usePortal()
  const { open, menu } = useContextMenu()
  const line = useId()
  const remove = () => dispatch({ type: 'shelfRemove', ids: [item.id] })
  const revealed = world.revealed?.id === item.id ? world.revealed.text : undefined
  const hidden = item.private && !revealed
  const text = item.private ? (revealed ?? '••••••••••') : (item.preview ?? '')
  const label = item.private ? 'this private item' : 'this item'
  const self = world.me.self.charAt(0).toUpperCase() + world.me.self.slice(1)
  const where = item.kept ? 'Kept from Clipboard' : item.mine ? self : item.fromName
  return (
    <li
      className={s.shelfRow}
      data-item={item.id}
      onContextMenu={(e) =>
        open(e, [
          { label: 'Edit', icon: <PencilSimpleIcon aria-hidden />, onSelect: onOpen },
          { label: 'Remove', icon: <XIcon aria-hidden />, danger: true, onSelect: remove },
        ])
      }
    >
      <span className={s.shelfIcon} aria-hidden>
        {item.private ? <LockSimpleIcon weight="light" /> : <TextAlignLeftIcon weight="light" />}
      </span>
      <div className={s.shelfText}>
        <button type="button" tabIndex={0} className={s.shelfOpen} onClick={onOpen} aria-label={`Open ${label}`} aria-describedby={hidden ? undefined : line}>
          <span id={line} className={s.shelfLine} data-secret={hidden ? '' : undefined} data-ellipsis="">
            {text}
          </span>
        </button>
        <p className={s.clipMeta}>
          {unsaved && <b className={n.unsaved}>Not saved yet</b>}
          {unsaved ? ' · ' : ''}
          {item.private ? 'Private · ' : ''}
          {where} · {ago(item.at)}
        </p>
      </div>
      <div className={s.rowKeys}>
        {hidden && <Key size="sm" icon={<EyeIcon />} aria-label={`Reveal ${label}`} title="Reveal for a few seconds" onClick={() => dispatch({ type: 'shelfReveal', id: item.id })} />}
        {item.private && !hidden && <Key size="sm" icon={<EyeSlashIcon />} aria-label={`Hide ${label}`} title="Hide it again" onClick={() => dispatch({ type: 'shelfHide' })} />}
        {/* The owner: Remove on the row itself, beside Copy. A double press (Mission 10 §5): the
            first turns × into a red "Remove" (no question mark), the second removes it */}
        <RemoveKey label={label} onRemove={remove} />
        <Key size="sm" variant="ink" row onClick={() => dispatch({ type: 'shelfCopy', id: item.id })}>
          Copy
        </Key>
      </div>
      {menu}
    </li>
  )
}

/** Clear Shelf: red, asks first, and names the devices it clears */
export function ClearShelf({ shared }: { shared: Peer[] }) {
  const { world, dispatch } = usePortal()
  const { asking, ask, keep, sure, askKey, keepKey } = useAsk()
  const where = names([world.me.self, ...shared.map((p) => p.name)])
  if (!asking)
    return (
      <Key ref={askKey} size="sm" variant="danger" onClick={ask}>
        Clear Shelf…
      </Key>
    )
  return (
    <div className={s.shelfAsk}>
      <p>Clear the Shelf on {where}?</p>
      <div className={s.rowKeys}>
        <Key ref={keepKey} size="sm" onClick={keep}>
          Keep
        </Key>
        <Key
          size="sm"
          variant="danger"
          onClick={sure(() => {
            keep()
            dispatch({ type: 'shelfRemove', ids: null })
          })}
        >
          Clear Shelf
        </Key>
      </div>
    </div>
  )
}
