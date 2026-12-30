import { useEffect, useId, useLayoutEffect, useRef, useState } from 'react'
import { ClipboardIcon, FilesIcon, ImageIcon, TextAlignLeftIcon } from '@phosphor-icons/react'
import { Key } from '../../components/Key/Key'
import { SyncToggle } from '../../components/SyncToggle/SyncToggle'
import { usePortal } from '../../engine/context'
import { clipStatus, nowhereToSend } from '../../engine/clipboard'
import { clipTargets, shownClipTargets } from '../../engine/views'
import { More } from '../../components/More/More'
import type { MoreItem } from '../../components/More/More'
import type { ClipId } from '../../engine/ids'
import type { ClipItem, ClipWhole } from '../../engine/types'
import { DeviceIcon } from '../PortalWindow'
import { ago } from './where'
import s from './Stage.module.css'
import { Head, Pane } from './parts'
import { RemoveKey } from './ShelfParts'


/** Clipboard: right now (the owner's round, boards 2 and 3). It happens by
    itself between your own computers, with a short history. The headline
    and its ⋯ (pause), one status line ("Sharing with Desk PC · Change"),
    Send clipboard, always there, and Recent: what was copied
    here or arrived, the last 7, each for a day. Which computers share it is
    in Change's small card; someone else's is greyed there. */
export function ClipboardView() {
  const { world, dispatch } = usePortal()
  const [changing, setChanging] = useState(false)
  const c = world.clipboard
  if (!c) return null
  const paused = c.paused !== undefined
  const more: MoreItem[] = paused
    ? [{ label: 'Turn clipboard sync on', onSelect: () => dispatch({ type: 'resumeClipSync' }) }]
    : // "until Ithmo restarts" is the switch's Off now (Mission 10 §3.1); a timed pause stays
      [{ label: 'Pause for 1 hour', onSelect: () => dispatch({ type: 'pauseClipSync', minutes: 60 }) }]
  return (
    <Pane onClose={() => dispatch({ type: 'openPanel', panel: null })} closeKey={false}>
      <div className={s.clipHead}>
        <Head title="Copy here, paste there" sub={<SharingLine onChange={() => setChanging((o) => !o)} open={changing} />} />
        <More label="More clipboard options" items={more} />
        {changing && <ShareCard onClose={() => setChanging(false)} />}
      </div>
      <SendClipboard />
      {c.shortcutError && (
        <p className={s.clipResult} data-tone="warn">
          The shortcut isn’t working.{' '}
          <button type="button" className={s.syncChange} onClick={() => dispatch({ type: 'openPanel', panel: 'settings', topic: 'general' })}>
            Change it
          </button>
        </p>
      )}
      <ClipRecent />
    </Pane>
  )
}

/** Never gone (Mission 12, item 18): it's the only way for what was copied while Ithmo was closed, and it
    doesn't wait for a transfer. With nobody there it's grey, and says why. */
function SendClipboard() {
  const { world, dispatch } = usePortal()
  const { to } = clipTargets(world)
  // (what's said and drawn: `shownTargets`)
  const shown = shownClipTargets(world)
  const why = useId()
  const nobody = shown.to.length === 0
  return (
    <div className={s.sendClip}>
      <Key
        size="lg"
        variant="ink"
        lit
        icon={<ClipboardIcon />}
        className={s.sendClipKey}
        disabled={to.length === 0}
        grey={nobody}
        aria-describedby={nobody ? why : undefined}
        onClick={() => dispatch({ type: 'sendClipboard', ids: to.map((p) => p.id) })}
      >
        Send clipboard
      </Key>
      {/* (one line, always there: nothing moves when a computer comes or goes) */}
      <p id={why} className={s.clipNote}>
        {nobody ? nowhereToSend(shown.away) : 'Copied files go with Send clipboard.'}
      </p>
    </div>
  )
}

/** One line, the dot centred on it: who the clipboard goes to by itself,
    and Change */
function SharingLine({ onChange, open }: { onChange: () => void; open: boolean }) {
  const { world } = usePortal()
  const c = world.clipboard
  const { tone, words } = clipStatus(
    world.peers.filter((p) => p.paired),
    c?.paused !== undefined,
    c?.paused || undefined,
  )
  return (
    <span className={s.syncLine}>
      <span className={s.dot} data-tone={tone} aria-hidden />
      <span className={s.syncWords}>{words}</span>
      <span aria-hidden> · </span>
      <button type="button" className={s.syncChange} aria-expanded={open} aria-haspopup="dialog" onClick={onChange}>
        Change
      </button>
    </span>
  )
}

/** "Share my clipboard with": a switch per paired computer. Someone else's
    is greyed: its clipboard goes only by hand (Send clipboard). Esc or a
    click outside closes it. */
export function ShareCard({ onClose, placement }: { onClose: () => void; placement?: 'right' }) {
  const { world, dispatch } = usePortal()
  const card = useRef<HTMLDivElement>(null)
  const paired = world.peers.filter((p) => p.paired)
  // (once: the news that comes while it's open mustn't pull the keyboard back)
  useEffect(() => card.current?.querySelector<HTMLElement>('[role="switch"]:not(:disabled)')?.focus({ preventScroll: true }), [])
  useEffect(() => {
    const onDown = (e: PointerEvent) => {
      const t = e.target as Element
      if (!card.current?.contains(t) && !t.closest?.('[aria-haspopup="dialog"]')) onClose()
    }
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault()
        onClose()
      }
    }
    window.addEventListener('pointerdown', onDown)
    window.addEventListener('keydown', onKey, true)
    return () => {
      window.removeEventListener('pointerdown', onDown)
      window.removeEventListener('keydown', onKey, true)
    }
  }, [onClose])
  return (
    <div ref={card} className={s.shareCard} data-placement={placement} role="dialog" aria-label="Share your clipboard with" data-popover="share-clipboard">
      <p className={s.shareCardTitle}>Share your clipboard with</p>
      <ul className={s.shareRows}>
        {paired.map((p) => {
          const theirs = p.yours !== true
          return (
            <li key={p.id} className={s.shareRow} data-off={theirs ? '' : undefined}>
              <span className={s.shareTile} aria-hidden>
                <DeviceIcon device={p} />
              </span>
              <span className={s.shareWho}>
                <span className={s.shareName}>{p.name}</span>
                <span className={s.shareTheirs}>{theirs ? 'Someone else’s: send by hand only' : 'Your computer'}</span>
              </span>
              <SyncToggle
                label={`Share your clipboard with ${p.name}`}
                checked={!theirs && !!p.clip?.mine}
                disabled={theirs}
                onChange={(on) => dispatch({ type: 'setClipSync', id: p.id, on })}
              />
            </li>
          )
        })}
      </ul>
    </div>
  )
}

/** "“Meeting notes”" → "Meeting notes": the row is the text itself */
function plain(preview: string): string {
  return preview.replace(/^“(.*)”$/s, '$1')
}

/** Recent: what was copied here or arrived, the last 7, each for a day,
    kept on this computer only (never a private copy). Each row: its text on
    one line, where it's from and when, the bookmark and Copy. A press on the row
    opens it where it stands, one at a time, and closes it (Mission 12, item 28,
    ref 05): all of the text, or the picture. */
function ClipRecent() {
  const { world, dispatch } = usePortal()
  const items = world.clipboard?.items ?? []
  const list = useRef<HTMLUListElement>(null)
  const [open, setOpen] = useState<{ id: ClipId; whole: ClipWhole } | null>(null)
  /** The one pressed last: what it holds may come after another one was pressed */
  const wanted = useRef<ClipId | null>(null)
  const press = (id: ClipId) => {
    const closes = wanted.current === id
    wanted.current = closes ? null : id
    if (closes) return setOpen(null)
    dispatch({ type: 'clipRead', id, answered: (whole) => wanted.current === id && setOpen({ id, whole }) })
  }
  // A long text takes half of the card at most, and scrolls in it. What was opened comes into view
  useLayoutEffect(() => {
    const [ul, card] = [list.current, list.current?.closest<HTMLElement>('[data-stage-card]')]
    if (!open || !ul || !card) return
    const half = () => ul.style.setProperty('--clip-whole-max', `${Math.round(card.clientHeight / 2)}px`)
    half()
    ul.querySelector('[data-open]')?.scrollIntoView({ block: 'nearest' })
    const sees = new ResizeObserver(half)
    sees.observe(card)
    return () => sees.disconnect()
  }, [open])
  if (!items.length) return null
  return (
    <section className={s.clipRecent} aria-label="Recent">
      <h3 className={s.recentLabel}>Recent</h3>
      <ul ref={list} className={s.clips}>
        {items.map((item) => (
          <ClipRow key={item.id} item={item} whole={open?.id === item.id ? open.whole : undefined} onPress={() => press(item.id)} />
        ))}
      </ul>
    </section>
  )
}

function ClipRow({ item, whole, onPress }: { item: ClipItem; whole?: ClipWhole; onPress: () => void }) {
  const { world, dispatch } = usePortal()
  const [all, line] = [useId(), useId()]
  const picture = item.kind === 'image'
  const title = picture ? 'An image' : plain(item.preview)
  // What's private never opens here (and is never in Recent)
  const opens = item.copyable && !item.private
  const from = item.fromId === world.me.id ? world.me.self : item.from
  return (
    <li
      className={s.clip}
      data-item={item.id}
      data-opens={opens ? '' : undefined}
      data-open={whole ? '' : undefined}
      // A press anywhere on the row, but not on its keys, and not to mark some of the words (`detail`: with
      // the mouse; Enter and Space on the row's key count, whatever is marked)
      onClick={(e) => {
        if (!opens || (e.target as Element).closest('[data-clip-keys]') || (e.detail > 0 && !getSelection()?.isCollapsed)) return
        onPress()
      }}
    >
      {/* One key as large as the row, under its other keys and what's open (named as on the Shelf: what it is, and then its words) */}
      {opens && <button type="button" tabIndex={0} className={s.clipOpen} aria-label="Open this item" aria-describedby={whole ? undefined : line} aria-expanded={!!whole} aria-controls={whole ? all : undefined} />}
      <span className={s.clipIcon} data-picture={item.thumb ? '' : undefined} aria-hidden>
        {item.thumb ? (
          <img src={item.thumb} alt="" className={s.clipThumb} />
        ) : picture ? (
          <ImageIcon weight="light" />
        ) : item.kind === 'files' ? (
          <FilesIcon weight="light" />
        ) : (
          <TextAlignLeftIcon weight="light" />
        )}
      </span>
      <div className={s.clipText}>
        {typeof whole?.text === 'string' ? (
          <>
            <WholeText id={all} text={whole.text} />
            {whole.more && <p className={s.clipMore}>This is the beginning. Copy gives all of it.</p>}
          </>
        ) : (
          // One line, cut with … (board 2); Copy gives it whole
          <p id={line} className={s.clipPreview} data-ellipsis="">
            {title}
          </p>
        )}
        <p className={s.clipMeta}>
          From {from} · {ago(item.at)}
        </p>
      </div>
      {item.copyable && (
        <div className={s.clipKeys} data-clip-keys="">
          {/* Only text goes on the Shelf */}
          {!picture && (
            <span className={s.clipKeep} data-kept={item.shelfId ? '' : undefined}>
              <RemoveKey
                label="this from the Shelf"
                keeps={{ kept: !!item.shelfId, onKeep: () => dispatch({ type: 'shelfPutReceived', id: item.id }) }}
                onRemove={() => item.shelfId && dispatch({ type: 'shelfRemove', ids: [item.shelfId] })}
              />
            </span>
          )}
          <Key size="sm" variant="ink" row onClick={() => dispatch({ type: 'copyClip', id: item.id })}>
            Copy
          </Key>
        </div>
      )}
      {whole?.picture && (
        // (its height is known once it's there: then all of it comes into view)
        <img id={all} src={whole.picture} alt="The picture that was copied" className={s.clipPicture} onLoad={(e) => e.currentTarget.closest('li')?.scrollIntoView({ block: 'nearest' })} />
      )}
    </li>
  )
}

/** All of a text, with its line breaks. (One that scrolls can be scrolled with the keyboard, too) */
function WholeText({ id, text }: { id: string; text: string }) {
  const box = useRef<HTMLDivElement>(null)
  const [scrolls, setScrolls] = useState(false)
  useEffect(() => setScrolls(!!box.current && box.current.scrollHeight > box.current.clientHeight + 1), [text])
  return (
    <div ref={box} id={id} className={s.clipWhole} tabIndex={scrolls ? 0 : undefined}>
      {text}
    </div>
  )
}
