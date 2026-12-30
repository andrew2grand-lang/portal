import { formatBytes, plural } from '../../engine/format'
import { ArrowUpRightIcon, CodeBlockIcon, FileIcon, FilePlusIcon, FolderIcon, FolderPlusIcon, XIcon } from '@phosphor-icons/react'
import { FileName } from '../../components/FileName/FileName'
import { Key } from '../../components/Key/Key'
import { Spinner } from '../../components/Spinner/Spinner'
import { usePortal } from '../../engine/context'
import type { Peer, QueuedItem } from '../../engine/types'
import { names } from '../../engine/words'
import { allAsleep, statusSentences, versionAdvice, waitingLine } from '../deviceWords'
import { Actions, Head, ItemTile, NextList, Pane, StateTile } from './parts'
import { Recent } from './History'
import { shownTargets, targets } from './where'
import { canGet, sendListTitle, underWay } from '../../engine/views'
import s from './Stage.module.css'
import { WaitingCard } from './WaitingCard'
import { LeftOut } from './LeftOut'
import { ReadyGrid } from './ReadyGrid'
import { readyNotes } from './readyLogic'
import { readyLayout } from '../../brand'
import { useRecentRows } from './useRecentRows'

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
  // (each reason's own words, as on the card for when it's all of them: Mission 12 §12)
  const away = paired.filter((p) => p.status === 'unreachable')
  if (away.length) return waitingLine(away)
  const left = paired.filter((p) => p.status === 'revoked')
  if (left.length) return `${statusSentences(left)}.`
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
  const [rows, screen] = useRecentRows()
  const project = world.mode === 'project'
  if (project) return <ComingSoonView />
  // Mission 10 §10: a grid of tiles, or today's list (src/brand.ts READY_LAYOUT)
  if (world.queue.length > 0) return readyLayout === 'list' ? <QueueView /> : <ReadyGrid />
  const paired = world.peers.filter((p) => p.paired)
  const { to, busy, away } = shownTargets(world)
  const chosen = [...to, ...busy]
  // Nothing paired is connected: nothing can receive (board 4)
  const none = !paired.some((p) => p.status === 'connected')
  // (one that has just come back can be pressed for, before anything shows it as there)
  const nobody = !paired.some(canGet)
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
  // Mission 09 §4: no paired computer is there: a card, not a grey sentence
  const asleep = allAsleep(world)
  const line = asleep ? null : why ?? (chosen.length > 1 ? names(chosen.map((p) => p.name)) : chosen.length ? 'Drop files or folders anywhere in this window.' : null)

  return (
    <div ref={screen} className={s.idle}>
      <Head title={title} sub={line ? <span data-why={why ? '' : undefined}>{line}</span> : undefined} />
      {asleep && <WaitingCard asleep={asleep} />}
      <button
        type="button"
        className={s.drop}
        data-drop=""
        hidden={!!asleep}
        disabled={nobody}
        data-grey={none && !nobody ? '' : undefined}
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
          <span className={s.dropTitle} data-drop-words="">Drop or click to choose</span>
        </span>
      </button>
      {/* Mission 07 §4.2: what waits for a busy computer, one line each */}
      <NextList />
      <div className={s.idleKeys} data-main-keys="">
        {/* Everyone asleep: files can still be lined up for when one wakes (Mission 09 §4) */}
        <Key size="lg" variant="ink" lit icon={<FileIcon />} grey={none && !asleep} disabled={nobody && !asleep} onClick={() => dispatch({ type: 'pickFiles' })}>
          Add files
        </Key>
        <Key size="lg" icon={<FolderIcon />} grey={none && !asleep} disabled={nobody && !asleep} onClick={() => dispatch({ type: 'pickFiles', folders: true })}>
          Add folder
        </Key>
      </div>
      {/* Board 01, Mission 07 §4.4.2: the newest two, See all opens History.
          The first thing a short window lets go of. */}
      {world.recent.length > 0 && (
        <div className={s.idleRecent}>
          <Recent rows={rows} />
        </div>
      )}
    </div>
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
  const { to, busy, away } = shownTargets(world)
  const takes = targets(world)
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
  const live = world.sessions.filter(underWay).length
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
      {/* What will happen with them (Mission 12), as over the grid */}
      {readyNotes(items, world.me.self, [...to, ...busy]).map((note) => (
        <p key={note} className={s.sub}>
          {note}
        </p>
      ))}
      {/* Mission 09 §4: a card per file, its type on the left, its size under its name */}
      <ul className={s.queueItems} aria-label="Send list">
        {items.map((item) => (
          <li key={item.path} className={s.queueItem} data-state={item.unusable ? 'queued' : undefined}>
            <ItemTile item={{ name: item.name, kind: item.kind ?? 'file', bytes: item.bytes ?? 0, count: item.count }} preview={item.preview} ext />
            <span className={s.queueText}>
              <FileName name={item.name} className={s.itemName} title={item.path} />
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
      {/* Mission 09 §4: nobody is there: the card says it (and fills the room) */}
      {asleepNow ? <WaitingCard asleep={asleepNow} /> : <LeftOut busy={busy} away={away} />}
      {live > 0 && <p className={s.aside}>Transfers under way carry on meanwhile.</p>}
      <Actions>
        {paired.length ? (
          <Key variant="ink" lit icon={<ArrowUpRightIcon />} grey={!to.length && !busy.length} disabled={!ready.length || counting || (!takes.to.length && !takes.busy.length)} onClick={() => dispatch({ type: 'sendQueue' })}>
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
