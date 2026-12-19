import { formatBytes, plural } from '../../engine/format'
import { APP_NAME } from '../../platform'
import { ArrowUpRightIcon, CodeBlockIcon, FileIcon, FilePlusIcon, FolderIcon, FolderPlusIcon, XIcon } from '@phosphor-icons/react'
import { Key } from '../../components/Key/Key'
import { Spinner } from '../../components/Spinner/Spinner'
import { usePortal } from '../../engine/context'
import type { Peer, QueuedItem } from '../../engine/types'
import { names } from '../../engine/words'
import { allAsleep, versionAdvice } from '../deviceWords'
import { Actions, Head, ItemTile, NextList, Pane, StateTile } from './parts'
import { SendErrors } from './Clipboard'
import { Recent } from './History'
import { targets } from './where'
import { sendListTitle } from '../../engine/views'
import s from './Stage.module.css'
import { WaitingCard } from './WaitingCard'

/** Why nothing can receive, in one line, naming what to do (board 4):
    an update first (a person can act on it), then connecting, then away,
    then switched off here. */
export function nothingWhy(paired: Peer[]): string {
  // The owner's words, on each side: the one behind updates itself
  const newer = paired.filter((p) => p.status === 'incompatible' && p.outdated === 'self')
  if (newer.length) return versionAdvice(newer.map((p) => p.name), 'self')
  const behind = paired.filter((p) => p.status === 'incompatible' && p.outdated !== 'neither')
  if (behind.length) return versionAdvice(behind.map((p) => p.name), 'peer')
  const neither = paired.filter((p) => p.status === 'incompatible')
  if (neither.length) return versionAdvice(neither.map((p) => p.name), 'neither')
  const connecting = paired.filter((p) => p.status === 'connecting')
  if (connecting.length) return `Connecting to ${names(connecting.map((p) => p.name))}…`
  const away = paired.filter((p) => p.status !== 'disconnected')
  if (away.length) return `Open ${APP_NAME} on ${names(away.map((p) => p.name))} to send there.`
  return `Connect to ${names(paired.map((p) => p.name))} in Settings → Devices to send there.`
}

/** Send (the owner's Send review, boards 1 to 5): the headline says where
    ("Send to Desk PC", or "Send to 2 computers" with their names under it);
    the computers themselves are chosen in the device panel above. Then the
    drop area (the whole window still takes drops), Add files and Add folder,
    and Recent. Nothing that can receive: the headline says so, one line
    says why, and the tile and keys are greyed. A short window drops Recent
    first, then the line under the headline, then shrinks the drop area. */
export function IdleView() {
  const { world, dispatch } = usePortal()
  const project = world.mode === 'project'
  if (project) return <ComingSoonView />
  if (world.queue.length > 0) return <QueueView />
  const paired = world.peers.filter((p) => p.paired)
  const { to, busy, away } = targets(world)
  const chosen = [...to, ...busy]
  // Nothing paired is connected: nothing can receive (board 4)
  const none = !paired.some((p) => p.status === 'connected')
  // A computer's name stays on one line ("MacBook / Pro" read as two, Review 07)
  const one = (p: Peer) => p.name.replace(/ /g, '\u00a0')
  const title = none
    ? 'No computer to send to'
    : chosen.length === 0
      ? 'Choose where to send'
      : chosen.length === 1
        ? `Send to ${one(chosen[0])}`
        : `Send to ${chosen.length} computers`
  // One line: why, when something's wrong (it stays in a short window);
  // else the names (several) or how to send (one)
  const why = none
    ? nothingWhy(paired)
    : chosen.length === 0 && away.length
      ? `${names(away.map((p) => p.name))} ${away.length > 1 ? 'aren’t' : 'isn’t'} connected.`
      : busy.length && !to.length
        ? `${names(busy.map((p) => p.name))} ${busy.length > 1 ? 'are' : 'is'} busy: these go next.`
        : null
  // Mission 09 §4: every paired computer asleep or off: a card, not a grey sentence
  const asleep = allAsleep(world)
  const line = asleep ? null : why ?? (chosen.length > 1 ? names(chosen.map((p) => p.name)) : chosen.length ? 'Drop files or folders anywhere in this window.' : null)

  return (
    <div className={s.idle}>
      <Head title={title} sub={line ? <span data-why={why ? '' : undefined}>{line}</span> : undefined} />
      {asleep && <WaitingCard asleep={asleep} />}
      <button
        type="button"
        className={s.drop}
        hidden={!!asleep}
        data-tour="drop"
        disabled={none}
        data-over={world.dragOver && !none ? '' : undefined}
        onClick={() => dispatch({ type: 'pickFiles' })}
      >
        {/* The tile and its words are one group; both rings are centred on it */}
        <span className={s.dropStack}>
          <span className={s.rings} aria-hidden>
            <span />
            <span />
          </span>
          <span className={s.dropTile} aria-hidden>
            <span className={s.dropGlow} />
            <span className={s.dropFace}>
              <FileIcon weight="regular" />
            </span>
          </span>
          {/* Mission 09 §3.2: clicking the tile opens the file picker too */}
          <span className={s.dropTitle}>Drop or click to choose</span>
        </span>
      </button>
      {/* Mission 07 §4.2: what waits for a busy computer, one line each */}
      <NextList />
      <SendErrors />
      <div className={s.idleKeys}>
        {/* Everyone asleep: files can still be lined up for when one wakes (Mission 09 §4) */}
        <Key size="lg" variant="ink" lit icon={<FileIcon />} disabled={none && !asleep} onClick={() => dispatch({ type: 'pickFiles' })}>
          Add files
        </Key>
        <Key size="lg" icon={<FolderIcon />} disabled={none && !asleep} onClick={() => dispatch({ type: 'pickFiles', folders: true })}>
          Add folder
        </Key>
      </div>
      {/* Board 01, Mission 07 §4.4.2: the newest two, See all opens History.
          The first thing a short window lets go of. */}
      {world.recent.length > 0 && (
        <div className={s.idleRecent}>
          <Recent />
        </div>
      )}
    </div>
  )
}

/** Who doesn't get the files on the list, and what to do about it:
    "Desk PC is busy with another transfer…", "Old Laptop is asleep, off or
    out of reach…", "Kitchen Mac mini is still connecting…" */
function LeftOut({ busy, away }: { busy: Peer[]; away: Peer[] }) {
  const connecting = away.filter((p) => p.status === 'connecting')
  const off = away.filter((p) => p.status === 'disconnected' || p.status === 'incompatible')
  const gone = away.filter((p) => !connecting.includes(p) && !off.includes(p))
  const are = (ps: Peer[]) => (ps.length > 1 ? 'are' : 'is')
  const lines = [
    busy.length > 0 && `${names(busy.map((p) => p.name))} ${are(busy)} busy: these go next.`,
    gone.length > 0 && `${names(gone.map((p) => p.name))} ${are(gone)} asleep or off, so ${gone.length > 1 ? 'they won’t' : 'it won’t'} get these.`,
    connecting.length > 0 && `${names(connecting.map((p) => p.name))} ${are(connecting)} still connecting.`,
    off.length > 0 && `${names(off.map((p) => p.name))} ${are(off)} not connected, so ${off.length > 1 ? 'they won’t' : 'it won’t'} get these.`,
  ].filter(Boolean)
  if (!lines.length) return null
  return (
    <>
      {lines.map((l) => (
        <p key={l as string} className={s.aside}>
          {l}
        </p>
      ))}
    </>
  )
}

/** "212 files · 611 MB", "18.7 MB", "Counting…", "Can’t be sent" (why: under the list) */
function queuedMeta(item: QueuedItem) {
  if (item.unusable) return 'Can’t be sent'
  if (item.kind === null) return 'Counting…'
  const size = formatBytes(item.bytes ?? 0)
  return item.kind === 'folder' ? `${plural(item.count ?? 0, 'file')} · ${size}` : size
}

/** The send list: what's been collected, until Send sends it all (one
    transfer per ticked device) */
function QueueView() {
  const { world, dispatch } = usePortal()
  const items = world.queue
  const ready = items.filter((i) => !i.unusable)
  const counting = items.some((i) => i.kind === null)
  const files = ready.reduce((n, i) => n + (i.kind === 'folder' ? (i.count ?? 0) : 1), 0)
  const bytes = ready.reduce((n, i) => n + (i.bytes ?? 0), 0)
  const { to, busy, away } = targets(world)
  const dest = to.length
    ? `to ${names(to.map((p) => p.name))}`
    : busy.length
      ? `next for ${names(busy.map((p) => p.name))}`
      : away.length
        ? 'no chosen computer can take them right now'
        : 'choose a computer to send to'
  const pairedAny = world.peers.some((p) => p.paired)
  // With nothing paired the title says what to do; the line says only what's there
  const sized = `${plural(files, 'file')} · ${formatBytes(bytes)}`
  const summary0 = counting ? `Counting what’s in it · ${dest}` : `${sized} · ${dest}`
  // With several paired, the device panel's tiles say where; the line says only what
  const picker = world.peers.filter((p) => p.paired).length > 1
  // Where is said once: in the title when it can go now (review 08 round 2)
  // Everyone asleep (Mission 09 §4): why Send is greyed, at every size
  const summary = allAsleep(world)
    ? `${sized} · waiting for a computer`
    : pairedAny && !picker && !to.length
      ? summary0
      : counting
        ? 'Counting what’s in it'
        : sized
  const live = world.sessions.filter((x) => x.phase === 'transfer' || x.phase === 'paused' || x.phase === 'offer').length
  const paired = world.peers.filter((p) => p.paired)
  const asleepNow = allAsleep(world)
  // Mission 08 §4.11 and §6.3: what's staged, plainly, and where it goes
  const queueTitle = !paired.length
    ? 'Pair a computer to send these'
    : to.length && !counting
      ? `Ready to send ${plural(ready.length, 'item')} to ${to.length > 2 ? `${to.length} computers` : names(to.map((p) => p.name))}`
      : sendListTitle(world)
  return (
    <Pane>
      <Head title={queueTitle} sub={summary} />
      {/* Mission 09 §4: a card per file, its type on the left, its size under its name */}
      <ul className={s.queueItems} aria-label="Send list">
        {items.map((item) => (
          <li key={item.path} className={s.queueItem} data-state={item.unusable ? 'queued' : undefined}>
            <ItemTile item={{ name: item.name, kind: item.kind ?? 'file', bytes: item.bytes ?? 0, count: item.count }} preview={item.preview} ext />
            <span className={s.queueText}>
              <span className={s.itemName} title={item.path}>
                {item.name}
              </span>
              <span className={s.itemMeta} data-busy={item.kind === null ? '' : undefined}>
                {item.kind === null && <Spinner size={11} />}
                {queuedMeta(item)}
              </span>
            </span>
            <Key size="sm" className={s.unqueue} icon={<XIcon />} aria-label={`Remove ${item.name}`} onClick={() => dispatch({ type: 'unqueue', path: item.path })} />
          </li>
        ))}
      </ul>
      <div className={s.addMore} data-queue="" data-over={world.dragOver ? '' : undefined}>
        <span data-ellipsis="">Drop more here, or</span>
        <Key size="sm" icon={<FilePlusIcon />} onClick={() => dispatch({ type: 'pickFiles' })}>
          Add files
        </Key>
        <Key size="sm" icon={<FolderPlusIcon />} onClick={() => dispatch({ type: 'pickFiles', folders: true })}>
          Add folder
        </Key>
      </div>
      {/* Each row already says "Can't be sent"; Help says why (review 08 round 2) */}
      {/* Mission 09 §4: everyone asleep or off: the card says it (and fills the room) */}
      {asleepNow ? <WaitingCard asleep={asleepNow} /> : <LeftOut busy={busy} away={away} />}
      {live > 0 && <p className={s.aside}>Transfers under way carry on meanwhile.</p>}
      <SendErrors />
      <Actions>
        {paired.length ? (
          <Key variant="ink" lit icon={<ArrowUpRightIcon />} disabled={!ready.length || counting || (!to.length && !busy.length)} onClick={() => dispatch({ type: 'sendQueue' })}>
            {to.length || !busy.length ? 'Send' : 'Send next'}
          </Key>
        ) : (
          // Nothing paired yet: the files wait here while you pair (§6.3)
          <Key variant="ink" lit onClick={() => dispatch({ type: 'openPanel', panel: 'add' })}>
            Pair
          </Key>
        )}
        <Key onClick={() => dispatch({ type: 'clearQueue' })}>Clear</Key>
      </Actions>
    </Pane>
  )
}

/** Project Send isn't part of this release: say so calmly, never fake it
    (behind a developer setting, Mission 04 §5) */
function ComingSoonView() {
  return (
    <Pane align="center">
      <StateTile>
        <CodeBlockIcon weight="light" />
      </StateTile>
      <Head
        title="Project Send is coming soon"
        sub="Files work today."
      />
    </Pane>
  )
}
