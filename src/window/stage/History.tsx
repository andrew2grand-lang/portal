import { ArrowDownLeftIcon, ArrowUpRightIcon, FileIcon, XIcon } from '@phosphor-icons/react'
import { Key } from '../../components/Key/Key'
import { useContextMenu } from '../../components/More/useContextMenu'
import { usePortal } from '../../engine/context'
import { formatBytes, plural } from '../../engine/format'
import type { HistoryEntry } from '../../engine/types'
import { FileGlyph, Head, Pane } from './parts'
import { ago } from './where'
import s from './Stage.module.css'

/* History (Mission 07 §4.4.2; the owner's board 5): every delivered
   transfer, sent and received, newest first, kept on this computer (names
   and paths, never contents). Send's Recent shows the newest two. */

/** "project-notes.pdf", "Site photos", "3 files" */
function what(e: HistoryEntry): string {
  if (e.items.length === 1) return e.items[0].name
  return plural(e.items.length, e.items.some((i) => i.folder) ? 'item' : 'file')
}

/** "To Desk PC · 2.4 MB" / "From Desk PC · 48 files" / "To Desk PC · 25 of 27 files" */
function line(e: HistoryEntry): string {
  const who = `${e.direction === 'out' ? 'To' : 'From'} ${e.peerName}`
  if (e.missed) return `${who} · ${e.files} of ${plural(e.files + e.missed, 'file')}`
  const many = e.items.length === 1 && e.items[0].folder
  return `${who} · ${many ? plural(e.files, 'file') : formatBytes(e.bytes)}`
}

/** Its kind's icon (one item: Word, PDF, image, folder…; several: a file);
    on Send's Recent, which way it went too */
function Icon({ e, way = false }: { e: HistoryEntry; way?: boolean }) {
  const one = e.items.length === 1 ? e.items[0] : undefined
  return (
    <span className={s.historyTile} aria-hidden>
      {one ? <FileGlyph item={{ name: one.name, kind: one.folder ? 'folder' : 'file' }} /> : <FileIcon weight="light" />}
      {way && (
        <span className={s.historyDir} data-dir={e.direction}>
          {e.direction === 'out' ? <ArrowUpRightIcon weight="bold" /> : <ArrowDownLeftIcon weight="bold" />}
        </span>
      )}
    </span>
  )
}

/** The row's age, which turns into a small plain × on hover or keyboard
    focus (the owner: no circle, minimal) */
function AgeOrRemove({ at, label, onRemove }: { at: number; label: string; onRemove: () => void }) {
  return (
    <span className={s.rowEnd}>
      <span className={s.rowAge}>{ago(at)}</span>
      <button type="button" className={s.rowRemove} aria-label={label} title={label} onClick={onRemove}>
        <XIcon weight="bold" aria-hidden />
      </button>
    </span>
  )
}

/** Send's Recent (board 01): the newest two, or as many as a tall window has room for (`rows`), and
    See all. × or right-click takes that one off the home screen only (the others stay, and it stays
    in History), and never brings an older one back in its place. Nothing to show: no section. */
export function Recent({ rows = 2 }: { rows?: number }) {
  const { world, dispatch } = usePortal()
  const { open, menu } = useContextMenu()
  const items = world.recent.slice(0, rows)
  if (!items.length) return null
  // Only this one goes; nothing older than the oldest row showing slides up into its place
  const oldest = Math.min(...items.map((i) => i.at))
  const hide = (e: HistoryEntry) => dispatch({ type: 'recentRemove', id: e.id, oldest })
  return (
    <section className={s.recent} aria-label="Recent">
      <div className={s.recentHead}>
        <h3 className={s.recentLabel}>Recent</h3>
        <button type="button" className={s.seeAll} onClick={() => dispatch({ type: 'openPanel', panel: 'history' })}>
          See all
        </button>
      </div>
      <ul className={s.recentList}>
        {items.map((e) => (
          <li key={e.id} className={s.recentRow} data-removable="" onContextMenu={(ev) => open(ev, [{ label: 'Remove', onSelect: () => hide(e) }])}>
            <Icon e={e} way />
            <div className={s.recentText}>
              <p className={s.recentName}>{what(e)}</p>
              <p className={s.recentLine}>{line(e)}</p>
            </div>
            <AgeOrRemove at={e.at} label={`Remove ${what(e)} from Recent`} onRemove={() => hide(e)} />
          </li>
        ))}
      </ul>
      {menu}
    </section>
  )
}

/** History (board 5): plain rows, the newest first. The age turns into a
    small × on hover or focus, right-click has "Remove from history"; only
    the list changes, the files stay. Clear all (Undo for a few seconds). */
export function HistoryView() {
  const { world, dispatch } = usePortal()
  const { open, menu } = useContextMenu()
  const list = world.history
  const remove = (e: HistoryEntry) => dispatch({ type: 'historyRemove', ids: [e.id] })
  return (
    <Pane onClose={() => dispatch({ type: 'openPanel', panel: null })}>
      <Head
        title="History"
        sub={list === undefined ? undefined : list.length ? 'Sent and received, newest first.' : 'Nothing in History.'}
        aside={
          list?.length ? (
            <Key size="sm" variant="danger" className={s.historyClear} onClick={() => dispatch({ type: 'historyRemove', ids: null })}>
              Clear all
            </Key>
          ) : undefined
        }
      />
      {world.historyUndoUntil && (
        <div className={s.undoBar} role="status">
          <p>Cleared.</p>
          <Key size="sm" onClick={() => dispatch({ type: 'historyUndo' })}>
            Undo
          </Key>
        </div>
      )}
      {list && list.length > 0 && (
        <ul className={s.historyList} aria-label="History">
          {list.map((e) => (
            <li key={e.id} className={s.historyRow} data-removable="" onContextMenu={(ev) => open(ev, [{ label: 'Remove from history', onSelect: () => remove(e) }])}>
              <Icon e={e} />
              <div className={s.recentText}>
                <p className={s.historyName}>{what(e)}</p>
                <p className={s.recentLine}>{line(e)}</p>
              </div>
              <AgeOrRemove at={e.at} label={`Remove ${what(e)} from history`} onRemove={() => remove(e)} />
            </li>
          ))}
        </ul>
      )}
      {menu}
    </Pane>
  )
}
