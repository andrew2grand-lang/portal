import { useEffect, useRef, useState } from 'react'
import { EyeIcon, EyeSlashIcon, LockSimpleIcon, LockSimpleOpenIcon, PencilSimpleIcon, QuestionIcon, XIcon } from '@phosphor-icons/react'
import { More } from '../../components/More/More'
import { Key } from '../../components/Key/Key'
import { usePortal } from '../../engine/context'
import type { Peer, ShelfItem } from '../../engine/types'
import { names } from '../../engine/words'
import { clock } from './where'
import s from './Stage.module.css'
import { Head, Pane } from './parts'

/** The Shelf (board 06, Mission 07 §4.3): things you keep, deliberately,
    on the devices you share it with. Nothing lands here by itself. One text
    box, the lock and Add; rows with Copy, and ✕ on hover or focus (or a
    right-click); no names, no Share buttons: pairing shares it, and each
    computer's switch is in Settings → Devices. Clear Shelf is in Settings. */
export function ShelfView() {
  const { world, dispatch } = usePortal()
  const items = world.shelf
  const paired = world.peers.filter((p) => p.paired)
  const shared = paired.filter((p) => p.shelf?.mine && p.shelf?.theirs)
  return (
    <Pane onClose={() => dispatch({ type: 'openPanel', panel: null })} closeKey={false}>
      <Head title="Shelf" sub="Text you keep, on your computers." />
      <AddBar />
      {world.shelfUndoUntil && (
        <div className={s.undoBar} role="status">
          <p>Removed.</p>
          <Key size="sm" onClick={() => dispatch({ type: 'shelfUndo' })}>
            Undo
          </Key>
        </div>
      )}
      {items.length > 0 && (
        <ul className={s.shelfItems} aria-label="Shelf">
          {items.map((item) => (
            <ShelfRow key={item.id} item={item} />
          ))}
        </ul>
      )}
      <ShelfSharing paired={paired} shared={shared} />
      <div className={s.shelfFoot}>
        <button type="button" className={s.helpLink} onClick={() => dispatch({ type: 'openPanel', panel: 'help', topic: 'The Shelf' })}>
          <QuestionIcon aria-hidden /> How the Shelf works
        </button>
      </div>
    </Pane>
  )
}

/** Where the Shelf goes, in words only (its Share keys are hidden): who has
    it, who is away (they get it when they're back), who hasn't said yes */
function ShelfSharing({ paired, shared }: { paired: Peer[]; shared: Peer[] }) {
  const away = shared.filter((p) => p.status !== 'connected')
  const waiting = paired.filter((p) => p.shelf?.mine && !p.shelf.theirs)
  return (
    <div className={s.shelfSharing}>
      <p className={s.shelfShared}>
        {shared.length ? `Shared with ${names(shared.map((p) => p.name))}.` : 'Only on this computer.'}
        {away.length > 0 && ` ${names(away.map((p) => p.name))} ${away.length > 1 ? 'are' : 'is'} away and ${away.length > 1 ? 'get' : 'gets'} these when back.`}
      </p>
      {waiting.map((p) => (
        <p key={p.id} className={s.shelfShared}>
          {p.name} has Shelf sharing off.
        </p>
      ))}
    </div>
  )
}

/** The sunken text box, the lock (Private, as a toggle), Add. ⌘/Ctrl +
    Return adds, as before. */
function AddBar() {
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
        placeholder="Paste or type text to keep…"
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
      {/* Its word on it, and an open lock when off (review 08: an icon alone
          didn't say what it does or whether it's on) */}
      <Key
        variant={secret ? 'ink' : 'plain'}
        icon={secret ? <LockSimpleIcon weight="fill" /> : <LockSimpleOpenIcon />}
        aria-pressed={secret}
        title={secret ? 'Private: hidden until revealed, never in clipboard history' : 'Keep it private'}
        data-on={secret ? '' : undefined}
        onClick={() => setSecret((v) => !v)}
      >
        Private
      </Key>
      <Key variant="ink" disabled={!text.trim()} onClick={add}>
        Add
      </Key>
    </div>
  )
}

/** A row (board 06, Mission 08 §5.1): the text (a line or two; a private
    one as dots with its lock), where it came from and when; Reveal and Copy
    side by side; Edit and Remove in the ⋯ (right-click opens it too). It
    looks finished without hovering. A click on the text opens the edit card. */
function ShelfRow({ item }: { item: ShelfItem }) {
  const { world, dispatch } = usePortal()
  const [asking, setAsking] = useState(false)
  const [editing, setEditing] = useState(false)
  const revealed = world.revealed?.id === item.id ? world.revealed.text : undefined
  const hidden = item.private && !revealed
  const text = item.private ? (revealed ?? '••••••••••••') : (item.preview ?? '')
  const label = item.private ? 'this private item' : 'this item'
  if (editing) return <ShelfEditCard item={item} onClose={() => setEditing(false)} />
  return (
    <li
      className={s.shelfRow}
      onContextMenu={(e) => {
        e.preventDefault()
        setEditing(true)
      }}
    >
      <div className={s.shelfText}>
        <button type="button" className={s.shelfOpen} onClick={() => setEditing(true)} aria-label={`Open ${label}`}>
          <span className={s.shelfTitle}>
            {item.private && <LockSimpleIcon weight="bold" aria-label="Private" />}
            <span className={s.shelfLine} data-secret={hidden ? '' : undefined}>
              {text}
            </span>
          </span>
        </button>
        <p className={s.clipMeta}>
          {item.mine ? world.me.self.charAt(0).toUpperCase() + world.me.self.slice(1) : item.fromName} · {clock(item.at)}
        </p>
        {asking && (
          <div className={s.shelfAsk}>
            <p>Remove {label} from the Shelf on your devices?</p>
            <div className={s.rowKeys} data-start="">
              <Key size="sm" onClick={() => setAsking(false)}>
                Keep
              </Key>
              <Key
                size="sm"
                variant="danger"
                onClick={() => {
                  setAsking(false)
                  dispatch({ type: 'shelfRemove', ids: [item.id] })
                }}
              >
                Remove
              </Key>
            </div>
          </div>
        )}
      </div>
      <div className={s.rowKeys}>
        {hidden && (
          <Key size="sm" icon={<EyeIcon />} aria-label={`Reveal ${label}`} title="Reveal for a few seconds" onClick={() => dispatch({ type: 'shelfReveal', id: item.id })} />
        )}
        {item.private && !hidden && (
          <Key size="sm" icon={<EyeSlashIcon />} aria-label={`Hide ${label}`} title="Hide it again" onClick={() => dispatch({ type: 'shelfHide' })} />
        )}
        <Key size="sm" variant="ink" onClick={() => dispatch({ type: 'shelfCopy', id: item.id })}>
          Copy
        </Key>
        <More
          size="sm"
          label={`More for ${label}`}
          items={[
            { label: 'Edit', icon: <PencilSimpleIcon aria-hidden />, onSelect: () => setEditing(true) },
            { label: 'Remove', icon: <XIcon aria-hidden />, danger: true, onSelect: () => setAsking(true) },
          ]}
        />
      </div>
    </li>
  )
}

/** The edit card (Mission 08 §5.2): the whole text to change, its lock, Save
    or Cancel. Edits reach the computers it's shared with. A private item's
    text is fetched from the core when the card opens. */
function ShelfEditCard({ item, onClose }: { item: ShelfItem; onClose: () => void }) {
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
  const shared = world.peers.filter((p) => p.paired && p.shelf?.mine && p.shelf.theirs)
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
      <p className={s.shelfEditWhere}>{shared.length ? `Saves here and on ${shared.length === 1 ? shared[0].name : `${shared.length} computers`}` : 'Saves on this computer'}</p>
      <div className={s.shelfEditFoot}>
        <button type="button" className={s.lockToggle} aria-pressed={locked} onClick={() => setLocked((v) => !v)}>
          {locked ? <LockSimpleIcon weight="bold" aria-hidden /> : <LockSimpleOpenIcon aria-hidden />} {locked ? 'Private' : 'Not private'}
        </button>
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
