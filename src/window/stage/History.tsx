import { ArrowDownLeftIcon, ArrowUpRightIcon, CopyIcon, FileIcon, FolderOpenIcon, XIcon } from '@phosphor-icons/react'
import { Key } from '../../components/Key/Key'
import { usePortal } from '../../engine/context'
import { formatBytes, plural } from '../../engine/format'
import type { HistoryEntry } from '../../engine/types'
import { useSide } from '../WindowContext'
import { FileGlyph, Head, Pane } from './parts'
import { SendErrors } from './Clipboard'
import s from './Stage.module.css'

/* History (Mission 07 §4.4.2): every delivered transfer, sent and received,
   newest first, kept on this computer (names and paths, never contents).
   Send's Recent shows the newest two (board 01). */

const revealWord = { mac: 'Show in Finder', win: 'Show in File Explorer' } as const

/** "project-notes.pdf", "Site photos", "3 files" */
function what(e: HistoryEntry): string {
  if (e.items.length === 1) return e.items[0].name
  return plural(e.items.length, e.items.some((i) => i.folder) ? 'item' : 'file')
}

/** "To Desk PC · 2.4 MB" / "From Desk PC · 48 files" */
function line(e: HistoryEntry): string {
  const who = `${e.direction === 'out' ? 'To' : 'From'} ${e.peerName}`
  const many = e.items.length === 1 && e.items[0].folder
  return `${who} · ${many ? plural(e.files, 'file') : formatBytes(e.bytes)}`
}

/** "2m", "1h", "3d": how long ago, as short as board 01 has it */
function ago(at: number, now = Date.now()): string {
  const min = Math.max(0, Math.round((now - at) / 60_000))
  if (min < 1) return 'now'
  if (min < 60) return `${min}m`
  const h = Math.round(min / 60)
  if (h < 24) return `${h}h`
  const d = Math.round(h / 24)
  return d < 7 ? `${d}d` : new Date(at).toLocaleDateString(undefined, { day: 'numeric', month: 'short' })
}

function Icon({ e }: { e: HistoryEntry }) {
  // One item: its own icon, as on the send list (Word, Excel, PowerPoint,
  // PDF, image, folder); several: a plain file
  const one = e.items.length === 1 ? e.items[0] : undefined
  return (
    <span className={s.historyTile} aria-hidden>
      {one ? <FileGlyph item={{ name: one.name, kind: one.folder ? 'folder' : 'file' }} /> : <FileIcon weight="light" />}
      <span className={s.historyDir} data-dir={e.direction}>
        {e.direction === 'out' ? <ArrowUpRightIcon weight="bold" /> : <ArrowDownLeftIcon weight="bold" />}
      </span>
    </span>
  )
}

/** Send's Recent (board 01): the newest two, and See all */
export function Recent() {
  const { world, dispatch } = usePortal()
  const items = world.recent.slice(0, 2)
  // Mission 08 §6.4: History has a way in from Send even before anything moved
  if (!items.length)
    return (
      <div className={s.recentHead}>
        <span className={s.recentLabel} />
        <button type="button" className={s.seeAll} onClick={() => dispatch({ type: 'openPanel', panel: 'history' })}>
          History
        </button>
      </div>
    )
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
          <li key={e.id} className={s.recentRow}>
            <Icon e={e} />
            <div className={s.recentText}>
              <p className={s.recentName}>{what(e)}</p>
              <p className={s.recentLine}>{line(e)}</p>
            </div>
            <span className={s.recentWhen}>{ago(e.at)}</span>
          </li>
        ))}
      </ul>
    </section>
  )
}

/** History: every entry with what can be done with it now */
export function HistoryView() {
  const { world, dispatch } = usePortal()
  const side = useSide()
  const list = world.history ?? world.recent
  return (
    <Pane onClose={() => dispatch({ type: 'openPanel', panel: null })}>
      <Head
        title="History"
        sub={list.length ? 'Sent and received, newest first.' : 'Nothing in History.'}
        aside={
          // The owner's History fix: empties the list (the files stay), with Undo
          list.length > 0 ? (
            <button type="button" className={s.historyClear} onClick={() => dispatch({ type: 'historyRemove', ids: null })}>
              Clear all
            </button>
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
      <SendErrors />
      {list.length > 0 && (
        <ul className={s.historyList} aria-label="History">
          {list.map((e) => (
            <li key={e.id} className={s.historyRow} data-gone={e.available ? undefined : ''}>
              <Icon e={e} />
              <div className={s.recentText}>
                <p className={s.recentName}>{what(e)}</p>
                <p className={s.recentLine}>
                  {line(e)} · {ago(e.at)}
                </p>
              </div>
              {e.direction === 'out' ? (
                e.canSendAgain ? (
                  <Key size="sm" onClick={() => dispatch({ type: 'historySendAgain', id: e.id })}>
                    Send again
                  </Key>
                ) : (
                  <span className={s.historyGone}>{e.available ? 'Not paired' : 'Moved or deleted'}</span>
                )
              ) : e.reveal ? (
                <span className={s.historyKeys}>
                  {/* Mission 08 §6.1: the received files on the clipboard, as files */}
                  <Key size="sm" icon={<CopyIcon />} aria-label="Copy" title="Copy the files, to paste them anywhere" onClick={() => dispatch({ type: 'copyReceived', id: e.id })} />
                  <Key size="sm" icon={<FolderOpenIcon />} onClick={() => dispatch({ type: 'reveal', path: e.reveal })}>
                    {revealWord[side]}
                  </Key>
                </span>
              ) : (
                <span className={s.historyGone}>Moved or deleted</span>
              )}
              {/* Always there (hover-only keys look broken, the owner): off
                  the list only, the files stay where they are */}
              <button type="button" className={s.historyRemove} aria-label={`Remove ${what(e)} from History`} title="Remove from History" onClick={() => dispatch({ type: 'historyRemove', ids: [e.id] })}>
                <XIcon weight="bold" aria-hidden />
              </button>
            </li>
          ))}
        </ul>
      )}
    </Pane>
  )
}
