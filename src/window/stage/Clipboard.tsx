import { ClipboardIcon, DownloadSimpleIcon, FilesIcon, ImageIcon, LockSimpleIcon, TextAlignLeftIcon, WarningIcon, XIcon } from '@phosphor-icons/react'
import { Key } from '../../components/Key/Key'
import { Switch } from '../../components/Switch/Switch'
import { usePortal } from '../../engine/context'
import { noticeWords, peerWord, syncStatus, syncTone } from '../../engine/clipboard'
import { More } from '../../components/More/More'
import type { MoreItem } from '../../components/More/More'
import { DeviceIcon } from '../PortalWindow'
import { shortcutKeys, shortcutLabel } from '../../engine/shortcut'
import { names } from '../../engine/words'
import { useSide } from '../WindowContext'
import { clock, targets } from './where'
import s from './Stage.module.css'
import { Head, Pane, Section } from './parts'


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
  if (!n) return null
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

/** Clipboard (Mission 08 §4.7, calmer): one status line; one row per paired
    computer with its own "Send my copies to <device>" switch (a computer
    that's away greys in place; rows never move); Send clipboard and its
    shortcut, or, with nowhere to send, why and Connect; what arrived
    lately; Pause and Help in the ⋯. */
export function ClipboardView() {
  const side = useSide()
  const { world, dispatch } = usePortal()
  const c = world.clipboard
  if (!c) return null
  const keys = shortcutKeys(c.shortcut, side)
  const paired = world.peers.filter((p) => p.paired)
  const { to } = targets(world)
  const paused = c.paused !== undefined
  const files = c.last?.files
  const away = paired.filter((p) => p.status !== 'connected')
  const more: MoreItem[] = [
    ...(paused
      ? [{ label: 'Resume clipboard sync', onSelect: () => dispatch({ type: 'resumeClipSync' }) }]
      : [
          { label: 'Pause for 1 hour', onSelect: () => dispatch({ type: 'pauseClipSync', minutes: 60 }) },
          { label: 'Pause until Ithmo restarts', onSelect: () => dispatch({ type: 'pauseClipSync' }) },
        ]),
    { label: 'How the clipboard works', onSelect: () => dispatch({ type: 'openPanel', panel: 'help', topic: 'Clipboard and sync' }) },
  ]
  return (
    <Pane onClose={() => dispatch({ type: 'openPanel', panel: null })} closeKey={false}>
      <div className={s.clipHead}>
        {/* The status line only when it adds something: paused, or several
            computers with some on (one switch already says it, review 08) */}
        <Head
          title="Copy here, paste there"
          sub={
            paused || (paired.length > 1 && paired.some((p) => p.clip?.mine)) ? (
              <span className={s.syncLine}>
                <span className={s.dot} data-tone={syncTone(paired, paused)} aria-hidden />
                {syncStatus(paired, paused, c.paused)}
              </span>
            ) : undefined
          }
        />
        <More label="More clipboard options" items={more} />
      </div>
      <ClipNoticeCard />
      {paired.length > 0 && (
        <ul className={s.sendRows} aria-label="Where your copies go" data-paused={paused ? '' : undefined}>
          {paired.map((p) => (
            <li key={p.id} className={s.sendRow} data-away={p.status !== 'connected' ? '' : undefined}>
              <span className={s.sendRowIcon} aria-hidden>
                <DeviceIcon device={p} />
              </span>
              {/* Its state only when it isn't connected (the header already says connected) */}
              <Switch checked={!!p.clip?.mine} onChange={(on) => dispatch({ type: 'setClipSync', id: p.id, on })} sub={p.status === 'connected' ? undefined : peerWord(p)}>
                Send my copies to {p.name}
              </Switch>
            </li>
          ))}
        </ul>
      )}
      {to.length > 0 ? (
        <div className={s.sendClip}>
          <Key size="lg" lit icon={<ClipboardIcon />} onClick={() => dispatch({ type: 'sendClipboard', ids: to.map((p) => p.id) })}>
            Send clipboard
          </Key>
          {keys.length > 0 && (
            <span className={s.caps} aria-label={`Shortcut ${shortcutLabel(c.shortcut, side)}`} role="img">
              {keys.map((k, i) => (
                <span key={i} className={s.cap} aria-hidden>
                  {k}
                </span>
              ))}
            </span>
          )}
        </div>
      ) : (
        // Nowhere to send right now: say why, with what helps (not a grey key on black)
        <div className={s.clipAway} role="status">
          <p>
            {paired.length === 0
              ? 'Pair a computer to send your clipboard to.'
              : paired.length > 1
                ? world.target.length && !away.length
                  ? 'Tick a connected computer on Send.'
                  : `${names(away.map((p) => p.name))} ${away.length > 1 ? 'aren’t' : 'isn’t'} connected.`
                : `${paired[0].name} isn’t connected.`}
          </p>
          {paired.length === 0 ? (
            <Key variant="ink" lit onClick={() => dispatch({ type: 'openPanel', panel: 'add' })}>
              Pair
            </Key>
          ) : (
            <Key variant="ink" lit onClick={() => dispatch({ type: 'retrySearch' })}>
              Connect
            </Key>
          )}
        </div>
      )}
      {/* Where Send clipboard goes, before it goes (review 05): with several, the chosen ones */}
      {to.length > 0 && paired.length > 1 && (
        <p className={s.aside}>
          To {to.length > 2 ? `${to.length} computers: ` : ''}
          {names(to.map((p) => p.name))}.
        </p>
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
      <Received />
    </Pane>
  )
}

/** Recently received: the last 5, memory only (Mission 05 §3.1) */
function Received() {
  const { world, dispatch } = usePortal()
  const items = world.clipboard?.items ?? []
  if (!items.length) return null
  return (
    <Section title="Recently received">
      <ul className={s.clips} aria-label="Recently received">
        {items.map((item) => (
          <li key={item.id} className={s.clip}>
            <span className={s.clipIcon} aria-hidden>
              {item.thumb ? (
                <img src={item.thumb} alt="" className={s.clipThumb} />
              ) : item.private ? (
                <LockSimpleIcon weight="light" />
              ) : item.kind === 'image' ? (
                <ImageIcon weight="light" />
              ) : (
                <TextAlignLeftIcon weight="light" />
              )}
            </span>
            <div className={s.clipText}>
              <p className={s.clipPreview}>
                {item.private ? (
                  <>
                    <span aria-hidden>••••••••</span>
                    <span className="sr-only">Private text</span>
                  </>
                ) : item.kind === 'image' ? (
                  'An image'
                ) : (
                  item.preview
                )}
              </p>
              <p className={s.clipMeta}>
                From {item.from} · {clock(item.at)}
                {!item.copyable && ' · too big to keep'}
              </p>
            </div>
            {/* Copy, and the rest in a ⋯ (review 08 round 2: two keys a row) */}
            {item.copyable && (
              <div className={s.clipKeys}>
                <Key size="sm" onClick={() => dispatch({ type: 'copyClip', id: item.id })}>
                  Copy
                </Key>
                <More
                  size="sm"
                  label="More for this item"
                  items={[
                    item.kind === 'image'
                      ? { label: 'Save as file', icon: <DownloadSimpleIcon aria-hidden />, onSelect: () => dispatch({ type: 'saveClipImage', id: item.id }) }
                      : { label: 'Put on Shelf', onSelect: () => dispatch({ type: 'shelfPutReceived', id: item.id }) },
                  ]}
                />
              </div>
            )}
          </li>
        ))}
      </ul>
    </Section>
  )
}
