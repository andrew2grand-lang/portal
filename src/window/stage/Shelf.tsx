import { useEffect, useRef, useState, useSyncExternalStore } from 'react'
import { EyeIcon, EyeSlashIcon, LockSimpleIcon, LockSimpleOpenIcon, PencilSimpleIcon, TextAlignLeftIcon, XIcon } from '@phosphor-icons/react'
import { useContextMenu } from '../../components/More/useContextMenu'
import { Key } from '../../components/Key/Key'
import { usePortal } from '../../engine/context'
import { REMOVE_ARMED_MS, removeStep } from '../../engine/shelfRemove'
import type { RemoveEvent, RemoveState } from '../../engine/shelfRemove'
import type { Peer, ShelfItem } from '../../engine/types'
import { names } from '../../engine/words'
import { ago } from './where'
import s from './Stage.module.css'
import { Head, Pane } from './parts'

/** The Shelf (the owner's round, board 4): kept on purpose, on your own
    computers only (the ones marked "It's mine"). One text box with the lock
    and Add; rows with Copy (a private one as dots, with Reveal). Click an
    item to edit it; its × removes it (after asking), and right-click has
    Edit and Remove. Clear Shelf is in Settings → Advanced. */
export function ShelfView() {
  const { world, dispatch } = usePortal()
  const items = world.shelf
  const yours = world.peers.filter((p) => p.paired && p.yours === true)
  const where = names([world.me.self, ...yours.map((p) => p.name)])
  return (
    <Pane onClose={() => dispatch({ type: 'openPanel', panel: null })} closeKey={false}>
      <Head title="Shelf" sub={yours.length ? `Kept on your computers: ${where}.` : `Kept on ${world.me.self}.`} />
      <AddBar />
      {items.length > 0 && (
        <ul className={s.shelfItems} aria-label="Shelf">
          {items.map((item) => (
            <ShelfRow key={item.id} item={item} />
          ))}
        </ul>
      )}
    </Pane>
  )
}

/** The sunken text box, the lock (private, on or off) and Add. ⌘/Ctrl +
    Return adds, as before. */
function AddBar() {
  const narrow = useNarrow()
  const { dispatch } = usePortal()
  const [text, setText] = useState('')
  const [secret, setSecret] = useState(false)
  const add = () => {
    if (!text.trim()) return
    dispatch({ type: 'shelfAdd', name: '', text, private: secret })
    setText('')
    setSecret(false)
  }
  return (
    <div className={s.shelfAdd}>
      <textarea
        className={s.sendTextBox}
        aria-label="Text to keep"
        placeholder={narrow ? 'Type or paste to keep' : 'Type or paste something to keep'}
        rows={1}
        value={text}
        spellCheck={false}
        autoComplete="off"
        autoCorrect="off"
        autoCapitalize="off"
        data-secret={secret ? '' : undefined}
        onChange={(e) => setText(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === 'Enter' && (e.metaKey || e.ctrlKey)) {
            e.preventDefault()
            add()
          }
        }}
      />
      <PrivateToggle on={secret} onChange={setSecret} />
      {/* Ready as on board 4; with nothing typed it does nothing */}
      <Key variant="ink" size="sm" onClick={add}>
        Add
      </Key>
    </div>
  )
}

/** Private, on or off: the lock key (board 4), dark with a closed lock when
    on; the same in the edit card */
function PrivateToggle({ on, onChange }: { on: boolean; onChange: (on: boolean) => void }) {
  return (
    <button
      type="button"
      className={s.lockToggle}
      aria-label="Private"
      aria-pressed={on}
      title={on ? 'Private: hidden until revealed, never in clipboard history' : 'Keep it private'}
      onClick={() => onChange(!on)}
    >
      {on ? <LockSimpleIcon weight="fill" aria-hidden /> : <LockSimpleOpenIcon aria-hidden />}
    </button>
  )
}

/** A row (board 4): its icon, the text on one line (a private one as dots),
    then "Private · Desk PC · 2d", "This Mac · yesterday" or "Kept from
    Clipboard · 3d"; Reveal for a private one, × and Copy. × is a double press
    (Mission 10 §5: no "Removed · Undo" row that makes the list jump). Click the
    text to edit it; right-click for Edit and Remove. */
function ShelfRow({ item }: { item: ShelfItem }) {
  const { world, dispatch } = usePortal()
  const { open, menu } = useContextMenu()
  const [editing, setEditing] = useState(false)
  const remove = () => dispatch({ type: 'shelfRemove', ids: [item.id] })
  const revealed = world.revealed?.id === item.id ? world.revealed.text : undefined
  const hidden = item.private && !revealed
  const text = item.private ? (revealed ?? '••••••••••') : (item.preview ?? '')
  const label = item.private ? 'this private item' : 'this item'
  const self = world.me.self.charAt(0).toUpperCase() + world.me.self.slice(1)
  const where = item.kept ? 'Kept from Clipboard' : item.mine ? self : item.fromName
  if (editing)
    return (
      <ShelfEditCard
        item={item}
        onClose={() => setEditing(false)}
        onRemove={() => {
          setEditing(false)
          remove()
        }}
      />
    )
  return (
    <li
      className={s.shelfRow}
      onContextMenu={(e) =>
        open(e, [
          { label: 'Edit', icon: <PencilSimpleIcon aria-hidden />, onSelect: () => setEditing(true) },
          { label: 'Remove', icon: <XIcon aria-hidden />, danger: true, onSelect: remove },
        ])
      }
    >
      <span className={s.shelfIcon} aria-hidden>
        {item.private ? <LockSimpleIcon weight="light" /> : <TextAlignLeftIcon weight="light" />}
      </span>
      <div className={s.shelfText}>
        <button type="button" className={s.shelfOpen} onClick={() => setEditing(true)} aria-label={`Open ${label}`}>
          <span className={s.shelfLine} data-secret={hidden ? '' : undefined} data-ellipsis="">
            {text}
          </span>
        </button>
        <p className={s.clipMeta}>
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

/** × that becomes a red "Remove" on the first press and removes on the second.
    Pressing anywhere else, Esc, or about 3 s turns it back. The row keeps its
    height; the key grows to the left, so only the end of a long line is cut
    shorter (Mission 10 §5). */
function RemoveKey({ label, onRemove }: { label: string; onRemove: () => void }) {
  const [state, setState] = useState<RemoveState>('idle')
  const key = useRef<HTMLSpanElement>(null)
  const step = (event: RemoveEvent) => {
    const next = removeStep(state, event)
    setState(next.state)
    if (next.remove) onRemove()
  }
  useEffect(() => {
    if (state !== 'armed') return
    const timer = window.setTimeout(() => setState('idle'), REMOVE_ARMED_MS)
    const onDown = (e: PointerEvent) => {
      if (!key.current?.contains(e.target as Node)) setState('idle')
    }
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault()
        e.stopPropagation()
        setState('idle')
      }
    }
    window.addEventListener('pointerdown', onDown, true)
    window.addEventListener('keydown', onKey, true)
    return () => {
      window.clearTimeout(timer)
      window.removeEventListener('pointerdown', onDown, true)
      window.removeEventListener('keydown', onKey, true)
    }
  }, [state])
  return (
    <span ref={key} className={s.removeKey} data-armed={state === 'armed' ? '' : undefined}>
      {state === 'armed' ? (
        <Key size="sm" variant="remove" icon={<XIcon weight="bold" />} aria-label={`Remove ${label}: press again`} onClick={() => step('press')}>
          Remove
        </Key>
      ) : (
        <Key size="sm" icon={<XIcon />} aria-label={`Remove ${label}`} title="Remove from the Shelf" onClick={() => step('press')} />
      )}
    </span>
  )
}

/** The edit card (Mission 08 §5.2): the whole text to change, its lock, Save
    or Cancel. Edits reach the computers it's shared with. A private item's
    text is fetched from the core when the card opens. */
function ShelfEditCard({ item, onClose, onRemove }: { item: ShelfItem; onClose: () => void; onRemove: () => void }) {
  const { world, dispatch } = usePortal()
  const [text, setText] = useState<string | null>(null)
  const [locked, setLocked] = useState(item.private)
  const field = useRef<HTMLTextAreaElement>(null)
  const card = useRef<HTMLLIElement>(null)
  // The whole text, from the core (Reveal's way), kept here while editing
  useEffect(() => {
    dispatch({ type: 'shelfReveal', id: item.id })
  }, [dispatch, item.id])
  const fetched = world.revealed?.id === item.id ? world.revealed.text : undefined
  if (text === null && fetched !== undefined) setText(fetched)
  // Once the text is in: the whole card in view (Save and Cancel too, at the
  // smallest window), and the cursor in the text
  const ready = text !== null
  useEffect(() => {
    if (!ready) return
    card.current?.scrollIntoView({ block: 'nearest' })
    field.current?.focus({ preventScroll: true })
  }, [ready])
  const close = () => {
    dispatch({ type: 'shelfHide' })
    onClose()
  }
  const save = () => {
    if (text === null || !text.trim()) return
    dispatch({ type: 'shelfEdit', id: item.id, text, private: locked })
    close()
  }
  return (
    <li ref={card} className={s.shelfEdit} role="group" aria-label="Edit on the Shelf">
      <textarea
        ref={field}
        className={s.shelfEditText}
        value={text ?? ''}
        disabled={text === null}
        rows={4}
        aria-label="Text"
        onChange={(e) => setText(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === 'Escape') {
            e.stopPropagation()
            close()
          } else if (e.key === 'Enter' && (e.metaKey || e.ctrlKey)) save()
        }}
      />
      <div className={s.shelfEditFoot}>
        <PrivateToggle on={locked} onChange={setLocked} />
        <Key
          size="sm"
          variant="danger"
          className={s.shelfEditRemove}
          onClick={() => {
            close()
            onRemove()
          }}
        >
          Remove
        </Key>
        <Key size="sm" onClick={close}>
          Cancel
        </Key>
        <Key size="sm" variant="ink" disabled={!text?.trim()} onClick={save}>
          Save
        </Key>
      </div>
    </li>
  )
}

/** Clear Shelf: red, asks first, and names the devices it clears */
export function ClearShelf({ shared }: { shared: Peer[] }) {
  const { world, dispatch } = usePortal()
  const [asking, setAsking] = useState(false)
  const where = names([world.me.self, ...shared.map((p) => p.name)])
  if (!asking)
    return (
      <Key size="sm" variant="danger" onClick={() => setAsking(true)}>
        Clear Shelf…
      </Key>
    )
  return (
    <div className={s.shelfAsk}>
      <p>Clear the Shelf on {where}?</p>
      <div className={s.rowKeys}>
        <Key size="sm" onClick={() => setAsking(false)}>
          Keep
        </Key>
        <Key
          size="sm"
          variant="danger"
          onClick={() => {
            setAsking(false)
            dispatch({ type: 'shelfRemove', ids: null })
          }}
        >
          Clear Shelf
        </Key>
      </div>
    </div>
  )
}

/** A window under 460 px wide (the boards' narrow layouts): the Shelf's
    hint is shortened there, as a textarea's hint can't end in … */
const NARROW = '(max-width: 459.98px)'
function useNarrow() {
  return useSyncExternalStore(
    (on) => {
      const mq = window.matchMedia(NARROW)
      mq.addEventListener('change', on)
      return () => mq.removeEventListener('change', on)
    },
    () => window.matchMedia(NARROW).matches,
  )
}
