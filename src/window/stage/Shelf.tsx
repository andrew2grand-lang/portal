import { useState } from 'react'
import { EyeIcon, LockSimpleIcon, QuestionIcon, XIcon } from '@phosphor-icons/react'
import { Key } from '../../components/Key/Key'
import { usePortal } from '../../engine/context'
import type { Peer, ShelfItem } from '../../engine/types'
import { names } from '../../engine/words'
import { clock } from './where'
import s from './Stage.module.css'
import { Head, Pane } from './parts'

/** The Shelf (Mission 06, board 05): "Shelf", where it's kept, the black
    bar to add to it, then the rows, each with Copy. Nothing lands here by
    itself (Mission 05 §3.2). The name field and the Share buttons are
    hidden, their data kept (the owner cut them; Mission 07 removes them):
    sharing is still switched in Settings → Paired devices. */
export function ShelfView() {
  const { world, dispatch } = usePortal()
  const items = world.shelf
  const paired = world.peers.filter((p) => p.paired)
  const asking = paired.filter((p) => p.shelf && !p.shelf.answered)
  const shared = paired.filter((p) => p.shelf?.mine && p.shelf?.theirs)
  return (
    <Pane onClose={() => dispatch({ type: 'openPanel', panel: null })} closeKey={false}>
      <Head
        title="Shelf"
        aside={
          <span className={s.headAside} title={shared.length ? `Shared with ${names(shared.map((p) => p.name))}.` : 'Share it from Settings → Paired devices.'}>
            {shared.length ? 'On your devices' : 'On this computer'}
          </span>
        }
      />
      {asking.map((p) => (
        <ShareAsk key={p.id} peer={p} />
      ))}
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
      <div className={s.shelfFoot}>
        {items.length > 0 && <ClearShelf shared={shared} />}
        <button type="button" className={s.helpLink} onClick={() => dispatch({ type: 'openPanel', panel: 'help', topic: 'The Shelf' })}>
          <QuestionIcon aria-hidden /> How the Shelf works
        </button>
      </div>
    </Pane>
  )
}

/** The black bar: the text, the lock (today's Private, as a toggle), and the
    yellow Add. ⌘/Ctrl + Return adds, as before. */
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
    <div className={s.shelfBar} data-on-ink="">
      <textarea
        className={s.shelfBox}
        aria-label="Text to keep"
        placeholder="Paste or type to keep…"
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
      <button
        type="button"
        className={s.lock}
        aria-label="Private"
        aria-pressed={secret}
        title={secret ? 'Private: hidden until revealed, never in clipboard history' : 'Keep it private'}
        onClick={() => setSecret((v) => !v)}
      >
        <LockSimpleIcon weight={secret ? 'fill' : 'regular'} aria-hidden />
      </button>
      <button type="button" className={s.add} disabled={!text.trim()} onClick={add}>
        Add
      </button>
    </div>
  )
}

/** "Share the Shelf with Desk PC?" asked once per paired device */
function ShareAsk({ peer }: { peer: Peer }) {
  const { dispatch } = usePortal()
  const theirs = peer.shelf?.theirs
  return (
    <div className={s.shareAsk}>
      <p>
        <strong>Share the Shelf with {peer.name}?</strong>
        {theirs ? ` ${peer.name} said yes.` : ''}
      </p>
      <div className={s.rowKeys}>
        <Key size="sm" onClick={() => dispatch({ type: 'setShelfShare', id: peer.id, on: false })}>
          Not now
        </Key>
        <Key size="sm" variant="ink" onClick={() => dispatch({ type: 'setShelfShare', id: peer.id, on: true })}>
          Share
        </Key>
      </div>
    </div>
  )
}

/** A row: the text (a private one as dots, with its lock), where it came
    from and when, then Copy; Reveal and Remove quieter beside it */
function ShelfRow({ item }: { item: ShelfItem }) {
  const { world, dispatch } = usePortal()
  const [asking, setAsking] = useState(false)
  const revealed = world.revealed?.id === item.id ? world.revealed.text : undefined
  const hidden = item.private && !revealed
  const text = item.private ? (revealed ?? '••••••••••••') : (item.preview ?? '')
  const label = item.name || (item.private ? 'this private item' : 'this item')
  return (
    <li className={s.shelfRow}>
      <div className={s.shelfText}>
        <p className={s.shelfTitle}>
          {item.private && <LockSimpleIcon weight="bold" aria-label="Private" />}
          {/* A name given before the field was hidden still shows */}
          {item.name ? item.name : <span className={s.shelfLine} data-secret={hidden ? '' : undefined}>{text}</span>}
        </p>
        {item.name && (
          <p className={s.shelfBody} data-secret={hidden ? '' : undefined}>
            {text}
          </p>
        )}
        <p className={s.clipMeta}>
          {item.mine ? 'This computer' : item.fromName} · {clock(item.at)}
        </p>
        {asking && (
          <div className={s.shelfAsk}>
            <p>Remove {item.name ? `‘${item.name}’` : label} from the Shelf on your devices?</p>
            <div className={s.rowKeys}>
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
          <button type="button" className={s.iconKey} aria-label={`Reveal ${label}`} title="Reveal for a few seconds" onClick={() => dispatch({ type: 'shelfReveal', id: item.id })}>
            <EyeIcon aria-hidden />
          </button>
        )}
        <button type="button" className={s.iconKey} aria-label={`Remove ${label}`} title="Remove" onClick={() => setAsking(true)}>
          <XIcon aria-hidden />
        </button>
        <Key size="sm" variant="ink" onClick={() => dispatch({ type: 'shelfCopy', id: item.id })}>
          Copy
        </Key>
      </div>
    </li>
  )
}

/** Clear Shelf: red, asks first, and names the devices it clears */
function ClearShelf({ shared }: { shared: Peer[] }) {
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
