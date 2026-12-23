import { useEffect, useRef, useState } from 'react'
import { BookmarkSimpleIcon, ClipboardIcon, FilesIcon, ImageIcon, TextAlignLeftIcon, WarningIcon, XIcon } from '@phosphor-icons/react'
import { Key } from '../../components/Key/Key'
import { SyncToggle } from '../../components/SyncToggle/SyncToggle'
import { usePortal } from '../../engine/context'
import { clipStatus, noticeWords } from '../../engine/clipboard'
import { More } from '../../components/More/More'
import type { MoreItem } from '../../components/More/More'
import type { DeviceId } from '../../engine/ids'
import { DeviceIcon } from '../PortalWindow'
import { names } from '../../engine/words'
import { ago, targets } from './where'
import s from './Stage.module.css'
import { Head, Pane } from './parts'


/** What the last Send clipboard said (the provider clears it after a few seconds) */
export function ClipResult() {
  const { world } = usePortal()
  const last = world.clipboard?.last
  if (!last) return null
  return (
    <p className={s.clipResult} data-tone={last.ok ? 'ok' : 'warn'} role="status">
      {last.text}
    </p>
  )
}

/** Sends that didn't start, per device, until dismissed */
export function SendErrors() {
  const { world, dispatch } = usePortal()
  if (!world.sendErrors.length) return null
  return (
    <div className={s.sendErrors} role="status">
      <div>
        {world.sendErrors.map((e) => (
          <p key={e}>{e}</p>
        ))}
      </div>
      <Key size="sm" icon={<XIcon />} aria-label="OK" title="OK" onClick={() => dispatch({ type: 'dismissErrors' })} />
    </div>
  )
}

/** A copy that wasn't synced, said once, with what to do (Mission 05 §3.1) */
export function ClipNoticeCard() {
  const { world, dispatch } = usePortal()
  const n = world.clipboard?.notice
  // "Not shared" is the bottom pop-up, not this card (Mission 10 §3.2)
  if (!n || n.kind === 'private') return null
  const w = noticeWords(n.kind)
  return (
    <div className={s.clipNotice} role="status">
      <WarningIcon weight="fill" className={s.clipNoticeIcon} aria-hidden />
      <p className={s.clipNoticeText}>{w.text}</p>
      {n.kind === 'tooBig' && (
        <Key size="sm" variant="ink" onClick={() => dispatch({ type: 'sendClipboard', ids: targets(world).to.map((p) => p.id) })}>
          Send as file
        </Key>
      )}
      <Key size="sm" icon={<XIcon />} aria-label="Dismiss" title="Dismiss" onClick={() => dispatch({ type: 'dismissClipNotice' })} />
    </div>
  )
}

/** Clipboard: right now (the owner's round, boards 2 and 3). It happens by
    itself between your own computers, with a short history. The headline
    and its ⋯ (pause), one status line ("Sharing with Desk PC · Change"),
    Send clipboard while it can go somewhere, and Recent: what was copied
    here or arrived, the last 7, each for a day. Which computers share it is
    in Change's small card; someone else's is greyed there. */
export function ClipboardView() {
  const { world, dispatch } = usePortal()
  const [changing, setChanging] = useState(false)
  const c = world.clipboard
  if (!c) return null
  const { to } = targets(world)
  const paused = c.paused !== undefined
  const files = c.last?.files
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
      <ClipNoticeCard />
      {/* Only while it can go somewhere: a connected computer it's sent to */}
      {to.length > 0 && (
        <Key size="lg" variant="ink" lit icon={<ClipboardIcon />} className={s.sendClipKey} onClick={() => dispatch({ type: 'sendClipboard', ids: to.map((p) => p.id) })}>
          Send clipboard
        </Key>
      )}
      {/* Files copied in Finder or Explorer: a real button (Mission 05 §3.1) */}
      {files && files.length > 0 && to.length > 0 && (
        <Key icon={<FilesIcon />} onClick={() => dispatch({ type: 'sendPaths', paths: files })}>
          Send {files.length === 1 ? '1 file' : `${files.length} files`} to {to.length > 2 ? `${to.length} computers` : names(to.map((p) => p.name))}
        </Key>
      )}
      {c.shortcutError && (
        <p className={s.clipResult} data-tone="warn">
          The shortcut isn’t working. Change it in Settings.
        </p>
      )}
      <ClipRecent />
    </Pane>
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
  useEffect(() => {
    card.current?.querySelector<HTMLElement>('input:not(:disabled)')?.focus()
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
    one line, where it's from and when, Copy; on hover or focus, Keep on
    Shelf (text only). */
function ClipRecent() {
  const { world, dispatch } = usePortal()
  const items = world.clipboard?.items ?? []
  if (!items.length) return null
  const fromWord = (fromId: DeviceId | undefined, from: string) => (fromId === world.me.id ? world.me.self : from)
  return (
    <section className={s.clipRecent} aria-label="Recent">
      <h3 className={s.recentLabel}>Recent</h3>
      <ul className={s.clips}>
        {items.map((item) => (
          <li key={item.id} className={s.clip}>
            <span className={s.clipIcon} aria-hidden>
              {item.thumb ? (
                <img src={item.thumb} alt="" className={s.clipThumb} />
              ) : item.kind === 'image' ? (
                <ImageIcon weight="light" />
              ) : item.kind === 'files' ? (
                <FilesIcon weight="light" />
              ) : (
                <TextAlignLeftIcon weight="light" />
              )}
            </span>
            <div className={s.clipText}>
              {/* One line, cut with … (board 2); Copy gives it whole */}
              <p className={s.clipPreview} data-ellipsis="">
                {item.kind === 'image' ? 'An image' : plain(item.preview)}
              </p>
              <p className={s.clipMeta}>
                From {fromWord(item.fromId, item.from)} · {ago(item.at)}
              </p>
            </div>
            {item.copyable && (
              <div className={s.clipKeys}>
                {item.kind !== 'image' && (
                  <Key
                    size="sm"
                    className={s.clipKeep}
                    icon={<BookmarkSimpleIcon />}
                    aria-label="Keep on Shelf"
                    title="Keep on Shelf"
                    onClick={() => dispatch({ type: 'shelfPutReceived', id: item.id })}
                  />
                )}
                <Key size="sm" variant="ink" row onClick={() => dispatch({ type: 'copyClip', id: item.id })}>
                  Copy
                </Key>
              </div>
            )}
          </li>
        ))}
      </ul>
    </section>
  )
}
