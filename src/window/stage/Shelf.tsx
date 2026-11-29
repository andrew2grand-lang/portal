import { useState } from 'react'
import { EyeIcon, EyeSlashIcon, LockSimpleIcon, QuestionIcon, XIcon } from '@phosphor-icons/react'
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
      <Key
        variant={secret ? 'ink' : 'plain'}
        icon={<LockSimpleIcon weight={secret ? 'fill' : 'regular'} />}
        aria-label="Private"
        aria-pressed={secret}
        title={secret ? 'Private: hidden until revealed, never in clipboard history' : 'Keep it private'}
        data-on={secret ? '' : undefined}
        onClick={() => setSecret((v) => !v)}
      />
      <Key variant="ink" disabled={!text.trim()} onClick={add}>
        Add
      </Key>
    </div>
  )
}

/** A row (board 06): the text (a private one as dots with its lock), where
    it came from and when, Copy; Reveal for a private one; ✕ shows on hover
    or focus, and a right-click asks the same (Mission 07 §4.3). Names given
    before Mission 07 aren't shown; the text is. */
function ShelfRow({ item }: { item: ShelfItem }) {
  const { world, dispatch } = usePortal()
  const [asking, setAsking] = useState(false)
  const revealed = world.revealed?.id === item.id ? world.revealed.text : undefined
  const hidden = item.private && !revealed
  const text = item.private ? (revealed ?? '••••••••••••') : (item.preview ?? '')
  const label = item.private ? 'this private item' : 'this item'
  return (
    <li
      className={s.shelfRow}
      onContextMenu={(e) => {
        e.preventDefault()
        setAsking(true)
      }}
    >
      <div className={s.shelfText}>
        <p className={s.shelfTitle}>
          {item.private && <LockSimpleIcon weight="bold" aria-label="Private" />}
          <span className={s.shelfLine} data-secret={hidden ? '' : undefined}>
            {text}
          </span>
        </p>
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
        <Key size="sm" className={s.shelfRemove} icon={<XIcon />} aria-label={`Remove ${label}`} title="Remove" onClick={() => setAsking(true)} />
        <Key size="sm" variant="ink" onClick={() => dispatch({ type: 'shelfCopy', id: item.id })}>
          Copy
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
