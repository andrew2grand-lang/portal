import { formatBytes, plural } from '../../engine/format'
import { ArrowUpRightIcon, CheckIcon, CodeBlockIcon, FileIcon, FilePlusIcon, FolderIcon, FolderPlusIcon, PlusIcon, XIcon } from '@phosphor-icons/react'
import { DeviceIcon } from '../PortalWindow'
import { Key } from '../../components/Key/Key'
import { Spinner } from '../../components/Spinner/Spinner'
import { usePortal } from '../../engine/context'
import type { Peer, QueuedItem } from '../../engine/types'
import { names } from '../../engine/words'
import { Actions, Head, ItemTile, NextList, Pane, StateTile } from './parts'
import { SendErrors } from './Clipboard'
import { Recent } from './History'
import { targets } from './where'
import { sendListTitle } from '../../engine/views'
import s from './Stage.module.css'

/** Mission 08 §4.6: where files go, said and chosen on Send itself ("Send to"
    with a chip per paired computer), not behind the header's Change ▾.
    Only a connected computer can be ticked (§1.9); one that's connecting is
    grey with "Connecting…". At least one stays ticked. With one paired
    computer there's nothing to choose: it's the target. */
export function SendTo() {
  const { world, dispatch } = usePortal()
  const paired = world.peers.filter((p) => p.paired)
  if (paired.length < 2) return null
  const connected = paired.filter((p) => p.status === 'connected')
  const toggle = (p: Peer) => {
    // Only a connected computer can be ticked or unticked
    if (p.status !== 'connected') return
    const on = world.target.includes(p.id)
    const next = on ? world.target.filter((t) => t !== p.id) : [...world.target, p.id]
    if (next.length) dispatch({ type: 'setTarget', ids: next })
  }
  const allOn = connected.length > 0 && connected.every((p) => world.target.includes(p.id))
  const statusWord = (p: Peer) =>
    p.status === 'connected' ? null : p.status === 'connecting' ? 'Connecting…' : p.status === 'disconnected' ? 'Disconnected' : 'Away'
  return (
    <div className={s.sendTo} role="group" aria-label="Send to">
      <div className={s.sendToHead}>
        <span className={s.sendToLabel}>Send to</span>
        <span className={s.sendToFrom}>from {world.me.self}</span>
        {!allOn && connected.length > 1 && (
          <button
            type="button"
            className={s.sendToAll}
            onClick={() => dispatch({ type: 'setTarget', ids: [...new Set([...world.target.filter((id) => paired.some((p) => p.id === id)), ...connected.map((p) => p.id)])] })}
          >
            Select all
          </button>
        )}
        <button type="button" className={s.sendToAll} onClick={() => dispatch({ type: 'openPanel', panel: 'add' })}>
          <PlusIcon weight="bold" aria-hidden /> Pair another
        </button>
      </div>
      <div className={s.sendToChips}>
        {paired.map((p) => {
          // Ticked only when it will get them: a ticked computer that's away
          // keeps its place and is ticked again when it's back (review 08)
          const on = world.target.includes(p.id) && p.status === 'connected'
          const word = statusWord(p)
          return (
            <button
              key={p.id}
              type="button"
              role="checkbox"
              aria-checked={on}
              aria-disabled={p.status !== 'connected'}
              aria-label={word ? `${p.name}, ${word}` : p.name}
              className={s.sendChip}
              data-on={on ? '' : undefined}
              data-away={p.status !== 'connected' ? '' : undefined}
              onClick={() => toggle(p)}
            >
              <span className={s.sendChipTick} aria-hidden>
                {on && <CheckIcon weight="bold" />}
              </span>
              <span className={s.sendChipIcon} aria-hidden>
                <DeviceIcon device={p} />
              </span>
              <span className={s.sendChipName}>{p.name}</span>
              {word && <span className={s.sendChipStatus}>{word}</span>}
            </button>
          )
        })}
      </div>
    </div>
  )
}

/** Send (board 01): "Send to Desk PC", one line, the drop well (the whole
    window still takes drops), then Add files and Add folder; with several
    paired computers, "Send to" chips choose where (Mission 08 §4.6). */
export function IdleView() {
  const { world, dispatch } = usePortal()
  const project = world.mode === 'project'
  if (project) return <ComingSoonView />
  if (world.queue.length > 0) return <QueueView />
  const { to, busy, away } = targets(world)
  // Only what will get them counts (an away computer gets nothing, review 08)
  const chosen = to.length || busy.length ? [...to, ...busy] : away
  // A computer's name stays on one line ("MacBook / Pro" read as two, Review 07)
  const who = chosen.length > 2 ? `${chosen.length} computers` : names(chosen.map((p) => p.name.replace(/ /g, '\u00a0')))
  const are = (ps: Peer[]) => (ps.length > 1 ? 'are' : 'is')
  // Only when it prevents a mistake: nothing chosen can take them now
  const why = to.length
    ? away.length
      ? `${names(away.map((p) => p.name))} ${away.length > 1 ? 'aren’t' : 'isn’t'} connected and won’t get them.`
      : null
    : away.length
      ? `${names(away.map((p) => p.name))} ${away.length > 1 ? 'aren’t' : 'isn’t'} connected.`
      : busy.length
        ? `${names(busy.map((p) => p.name))} ${are(busy)} busy: these go next.`
        : null

  return (
    <div className={s.idle}>
      <Head title={who ? `Send to ${who}` : 'Send files'} sub={<span data-why={why ? '' : undefined}>{why ?? 'Drop files or folders anywhere in this window.'}</span>} />
      <SendTo />
      <button type="button" className={s.drop} data-over={world.dragOver ? '' : undefined} onClick={() => dispatch({ type: 'pickFiles' })}>
        {/* Mission 08 §4.5: the circles centre on the tile, the words sit below them */}
        <span className={s.dropStack}>
          <span className={s.dropTarget} aria-hidden>
            <span className={s.rings}>
              <span />
              <span />
            </span>
            <span className={s.dropTile}>
              <span className={s.dropGlow} />
              <span className={s.dropFace}>
                <FileIcon weight="regular" />
              </span>
            </span>
          </span>
          <span className={s.dropTitle}>Drop files here</span>
        </span>
      </button>
      {/* Mission 07 §4.2: what waits for a busy computer, one line each */}
      <NextList />
      <SendErrors />
      <div className={s.idleKeys}>
        <Key size="lg" variant="ink" lit icon={<FileIcon />} onClick={() => dispatch({ type: 'pickFiles' })}>
          Add files
        </Key>
        <Key size="lg" icon={<FolderIcon />} onClick={() => dispatch({ type: 'pickFiles', folders: true })}>
          Add folder
        </Key>
      </div>
      {/* Board 01, Mission 07 §4.4.2: the newest two, See all opens History */}
      <Recent />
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
  const unusable = items.filter((i) => i.unusable)
  const counting = items.some((i) => i.kind === null)
  const files = ready.reduce((n, i) => n + (i.kind === 'folder' ? (i.count ?? 0) : 1), 0)
  const bytes = ready.reduce((n, i) => n + (i.bytes ?? 0), 0)
  const { to, busy, away } = targets(world)
  const dest = to.length
    ? `to ${names(to.map((p) => p.name))}`
    : busy.length
      ? `next for ${names(busy.map((p) => p.name))}`
      : away.length
        ? 'no ticked computer can take them right now'
        : 'tick a computer to send to'
  const pairedAny = world.peers.some((p) => p.paired)
  // With nothing paired the title says what to do; the line says only what's there
  const sized = `${plural(files, 'file')} · ${formatBytes(bytes)}`
  const summary0 = counting ? `Counting what’s in it · ${dest}` : `${sized} · ${dest}`
  // With chips (two or more paired) they say where; the line says only what
  const chips = world.peers.filter((p) => p.paired).length > 1
  const summary = pairedAny && !chips ? summary0 : counting ? 'Counting what’s in it' : sized
  const live = world.sessions.filter((x) => x.phase === 'transfer' || x.phase === 'paused' || x.phase === 'offer').length
  const paired = world.peers.filter((p) => p.paired)
  // Mission 08 §4.11 and §6.3: what's staged, plainly, and where it goes
  const queueTitle = !paired.length
    ? 'Pair a computer to send these'
    : to.length && !counting
      ? `Ready to send ${plural(ready.length, 'item')} to ${to.length > 2 ? `${to.length} computers` : names(to.map((p) => p.name))}`
      : sendListTitle(world)
  return (
    <Pane>
      <Head title={queueTitle} sub={summary} />
      <SendTo />
      <ul className={s.items} aria-label="Send list">
        {items.map((item) => (
          <li key={item.path} className={s.item} data-state={item.unusable ? 'queued' : undefined}>
            <ItemTile item={{ name: item.name, kind: item.kind ?? 'file', bytes: item.bytes ?? 0, count: item.count }} />
            <span className={s.itemName} title={item.path}>
              {item.name}
            </span>
            <span className={s.itemMeta} data-busy={item.kind === null ? '' : undefined}>
              {item.kind === null && <Spinner size={11} />}
              {queuedMeta(item)}
            </span>
            <Key size="sm" className={s.unqueue} icon={<XIcon />} aria-label={`Remove ${item.name}`} onClick={() => dispatch({ type: 'unqueue', path: item.path })} />
          </li>
        ))}
      </ul>
      <div className={s.addMore} data-over={world.dragOver ? '' : undefined}>
        <span>Drop more here, or</span>
        <Key size="sm" icon={<FilePlusIcon />} onClick={() => dispatch({ type: 'pickFiles' })}>
          Add files
        </Key>
        <Key size="sm" icon={<FolderPlusIcon />} onClick={() => dispatch({ type: 'pickFiles', folders: true })}>
          Add folder
        </Key>
      </div>
      {unusable.length > 0 && (
        <p className={s.aside}>
          {names(unusable.map((i) => i.name))} can’t be sent (a link, or unreadable).
        </p>
      )}
      <LeftOut busy={busy} away={away} />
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
