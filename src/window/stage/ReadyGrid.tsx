/* Ready to send as a grid (Mission 10 §10, Mission 11 §5, ref 07): a big "6 items" with where it goes
   under it, "+ Add" beside it, tiles with the name under each (a photo shows its own thumbnail), a × on a
   tile's corner, a dashed "Add more" after the last, and Clear and "Send to Desk PC" docked below. The
   grid scrolls in the card; the header and the keys stay put. Today's list is still there, behind
   READY_LAYOUT in src/brand.ts (Idle.tsx's QueueView).
   Every tile box is reserved from the first frame: nothing resizes when a thumbnail arrives, or when a
   counted folder's size does. Only the tiles in view exist, so 5,000 items open as fast as five. The
   keyboard is useTileKeys.ts's. */
import { memo, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import type { CSSProperties, ReactNode } from 'react'
import { ArrowUpRightIcon, DesktopIcon, FileIcon, ImageIcon, LaptopIcon, WarningIcon, XIcon } from '@phosphor-icons/react'
import { FileArt } from '../../components/FileArt/FileArt'
import { FolderArt } from '../../components/FolderArt/FolderArt'
import { Key } from '../../components/Key/Key'
import { Spinner } from '../../components/Spinner/Spinner'
import { usePortal, useReducedMotionPref } from '../../engine/context'
import { formatBytes, plural } from '../../engine/format'
import { isImageName } from '../../engine/fileKinds'
import type { QueuedItem } from '../../engine/types'
import { allAsleep, isLaptop } from '../deviceWords'
import { Actions } from './parts'
import { LeftOut } from './LeftOut'
import { WaitingCard } from './WaitingCard'
import { AddMenu, AddTile } from './AddMenu'
import { targets } from './where'
import { CELL_MIN_FALLBACK, columnsFor, columnsWanted, itemsTitle, placeOf, readyNotes, readySub, rowCut, scrollFor, sendWords, splitExtension, tileLook, tilesInView } from './readyLogic'
import { useArrival } from './useArrival'
import { useMore } from './useMore'
import { thumbs, useThumb } from './useThumb'
import { useTileKeys } from './useTileKeys'
import s from './Stage.module.css'
import g from './ReadyGrid.module.css'

/** How the grid is laid out, and which row is the first in view: measured before the first paint, and
    again when the window or the scrolling changes it */
interface View {
  cols: number
  width: number
  /** As many as would fit from one edge of the card to the other, and in the column of a wide window */
  most: number
  column: number
  height: number
  /** The first row in view, or partly */
  row: number
  /** From one row to the next, and a cell's own height */
  pitch: number
  cell: number
}
/** The default window's, until it's measured */
const FIRST: View = { cols: 3, width: 504, most: 3, column: 5, height: 400, row: 0, pitch: 134, cell: 120 }

function useView() {
  const scroller = useRef<HTMLDivElement>(null)
  const grid = useRef<HTMLUListElement>(null)
  const [view, setView] = useState(FIRST)
  const look = useCallback(() => {
    const [el, ul] = [scroller.current, grid.current]
    if (!el || !ul) return
    const cs = getComputedStyle(ul)
    const px = (name: string, or: number) => parseFloat(cs.getPropertyValue(name)) || or
    const cell = px('--ready-cell-h', FIRST.cell)
    const pitch = cell + px('--ready-row-gap', FIRST.pitch - FIRST.cell)
    const least = px('--ready-cell-min', CELL_MIN_FALLBACK)
    const now: View = {
      cols: columnsFor(ul.clientWidth, least),
      width: ul.clientWidth,
      most: columnsFor(el.clientWidth - 2 * px('--stage-pad', 24), least),
      column: columnsFor(px('--column', 720), least),
      height: el.clientHeight,
      row: Math.max(0, Math.floor((el.scrollTop - ul.offsetTop) / pitch)),
      pitch,
      cell,
    }
    setView((v) => ((Object.keys(now) as (keyof View)[]).every((k) => v[k] === now[k]) ? v : now))
  }, [])
  useLayoutEffect(() => {
    const [el, ul] = [scroller.current, grid.current]
    if (!el || !ul) return
    look()
    const ro = new ResizeObserver(look)
    ro.observe(el)
    ro.observe(ul)
    return () => ro.disconnect()
  }, [look])
  return { scroller, grid, view, look }
}

/** One that has to stand elsewhere now slides there, on from wherever it is at the moment */
function slide(el: HTMLElement, dx: number, dy: number) {
  const now = new DOMMatrixReadOnly(getComputedStyle(el).transform)
  for (const a of el.getAnimations()) a.cancel()
  el.animate([{ transform: `translate(${dx + now.m41}px, ${dy + now.m42}px)` }, { transform: 'none' }], { duration: 240, easing: 'cubic-bezier(0.16, 1, 0.3, 1)' })
}

/** A photo asks for a thumbnail, by its name, before anything is counted; everything else keeps its
    icon (and so does a folder called "x.jpg": it has none) */
function wantsThumb(item: QueuedItem): boolean {
  return item.kind !== 'folder' && !item.unusable && isImageName(item.name)
}

/** Why it can't go: the core found nothing there that it can read */
const CANT_READ = 'Ithmo can’t read this one. It may have been moved or deleted, or it isn’t a file or a folder.'

/** "212 files · 611 MB" for a screen reader; "Can’t be sent", "Counting…" */
function spoken(item: QueuedItem): string {
  if (item.unusable) return 'can’t be sent'
  if (item.kind === null) return 'counting'
  const size = formatBytes(item.bytes ?? 0)
  return item.kind === 'folder' ? `${plural(item.count ?? 0, 'file')}, ${size}` : size
}

interface TileProps {
  item: QueuedItem
  index: number
  count: number
  /** Its cell */
  x: number
  y: number
  w: number
  /** Where the arrow keys are: this one is in the tab order */
  current: boolean
  /** …and it shows */
  ring: boolean
  onTile: (index: number) => void
  onRemove: (index: number, byKey: boolean) => void
}

/** One tile: its box is always the same (a token), whatever it shows */
const Tile = memo(function Tile({ item, index, count, x, y, w, current, ring, onTile, onRemove }: TileProps) {
  const look = tileLook(item.name, item.kind)
  const wantsPicture = wantsThumb(item)
  const url = useThumb(item.path)
  const picture = wantsPicture && typeof url === 'string' ? url : null
  const { shows, ...arrival } = useArrival(picture)
  const counting = item.kind === null
  const body = (
    <>
      <div
        className={g.tile}
        role="group"
        tabIndex={current ? 0 : -1}
        data-index={index}
        data-current={current && ring ? '' : undefined}
        data-shows={look.shows}
        data-picture={picture ? shows : undefined}
        data-unusable={item.unusable ? '' : undefined}
        aria-label={`${item.name}, ${spoken(item)}`}
        title={item.unusable ? CANT_READ : undefined}
        onFocus={() => onTile(index)}
        onClick={() => onTile(index)}
      >
        {/* A photo's page stands there until its picture covers it */}
        {shows === 'picture' ? null : look.shows === 'folder' ? (
          <span className={g.holder} aria-hidden>
            <FolderArt className={g.folder} />
            <span className={g.count} data-busy={counting ? '' : undefined}>
              {counting ? (
                <>
                  <Spinner size={11} />
                  Counting…
                </>
              ) : (
                plural(item.count ?? 0, 'file')
              )}
            </span>
          </span>
        ) : (
          <span className={g.page} aria-hidden>
            <FileArt className={g.pageArt} />
            <span className={g.sheet}>
              {look.shows === 'image' ? (
                <ImageIcon weight="light" className={g.pagePicture} />
              ) : (
                <>
                  <i className={g.line} />
                  <i className={g.line} />
                </>
              )}
              {look.label ? <b className={g.type}>{look.label}</b> : look.shows === 'page' && <FileIcon weight="light" className={g.pageIcon} />}
            </span>
          </span>
        )}
        {picture && <img className={g.photo} src={picture} alt="" decoding="async" draggable={false} {...arrival} />}
        {item.unusable && (
          <span className={g.unusable} aria-hidden>
            <WarningIcon weight="fill" />
            Can’t be sent
          </span>
        )}
      </div>
      <button type="button" className={g.remove} tabIndex={-1} aria-label={`Remove ${item.name}`} onClick={() => onRemove(index, false)}>
        <XIcon weight="bold" aria-hidden />
      </button>
    </>
  )
  // a folder is a name, whole: a dot in it isn't an ending
  const nameParts = item.kind === 'folder' ? { base: item.name, ext: '' } : splitExtension(item.name)
  const inner = (
    <>
      <div className={g.tileWrap} data-thumb={wantsPicture ? item.path : undefined}>
        {body}
      </div>
      {/* A long name ends in "…" on purpose, before its ending (".jpg"); the full path is its title */}
      <span className={g.name} title={item.path}>
        {/* the part that gives way is the one marked as ending in "…" on purpose */}
        <span className={g.nameBase} data-ellipsis="">{nameParts.base}</span>
        {nameParts.ext && <span className={g.nameExt}>{nameParts.ext}</span>}
      </span>
    </>
  )
  return (
    <li className={g.cell} data-cell={index} style={{ left: x, top: y, width: w }} aria-setsize={count} aria-posinset={index + 1}>
      {inner}
    </li>
  )
})

/** The tiles that exist: those in view, two rows more on each side (Mission 11 §5.4), and the one the
    keyboard is on, so that it keeps the focus. Then the dashed one that adds more. */
function Tiles({ items, one, children }: { items: QueuedItem[]; /** Only the first row: nobody can take them */ one: boolean; children?: (more: number) => ReactNode }) {
  const { dispatch } = usePortal()
  const reduced = useReducedMotionPref()
  const { scroller, grid, view, look } = useView()
  const { cols, width, height, row, pitch, cell, most, column } = view
  const cut = one ? rowCut(items.length, cols) : { shown: items.length, more: 0 }
  const count = cut.shown
  const cells = count + (one ? 0 : 1)
  // In a wide window the tiles may take more than the column; once they do they keep it, so that taking
  // one off never moves all the others to another place
  const wanted = one ? column : columnsWanted(cells, most, Math.floor((height - 40) / pitch), column)
  const [widest, setWidest] = useState(0)
  if (wanted > widest) setWidest(wanted)
  const across = Math.max(wanted, Math.min(widest, most))
  const [said, setSaid] = useState('')

  const bring = useCallback(
    (index: number) => {
      const [el, ul] = [scroller.current, grid.current]
      if (!el || !ul) return
      const fade = parseFloat(getComputedStyle(el).getPropertyValue('--fade')) || 0
      const row = Math.floor(index / cols)
      el.scrollTop = row === 0 ? 0 : scrollFor(index, cols, { top: el.scrollTop, height: el.clientHeight, pitch, cell, above: ul.offsetTop, fade })
      look()
    },
    [cols, pitch, cell, look, scroller, grid],
  )
  /** The place that's free: what comes after it slides */
  const free = useRef<number | null>(null)
  const { at, ring, keys, onTile, onLeave, removed } = useTileKeys({
    count,
    cols,
    rows: Math.floor((height - 40) / pitch),
    grid,
    bring,
    onRemove: useCallback(
      (index: number) => {
        const item = items[index]
        if (!item) return
        free.current = index
        thumbs.forget(item.path)
        setSaid(`${item.name} is off the list. ${items.length > 1 ? `${plural(items.length - 1, 'item')} left.` : 'Nothing is left.'}`)
        dispatch({ type: 'unqueue', path: item.path })
      },
      [items, dispatch],
    ),
  })
  useLayoutEffect(() => {
    const from = free.current
    free.current = null
    if (from === null || reduced) return
    for (const el of grid.current?.querySelectorAll<HTMLElement>('[data-cell]') ?? []) {
      const i = Number(el.dataset.cell)
      if (i < from) continue
      const [was, is] = [placeOf(i + 1, cols, width, pitch), placeOf(i, cols, width, pitch)]
      slide(el, was.x - is.x, was.y - is.y)
    }
    // (only when one is gone: another width is no reason to slide)
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [items.length])

  const { first, end } = tilesInView(count, cols, row * pitch, height, pitch)
  const shown = Array.from({ length: Math.max(0, end - first) }, (_, i) => first + i)
  if (ring && count && (at < first || at >= end)) shown.push(at)
  useMore(scroller, [cells, cols, one])

  // What's in view gets its picture first, then the rows beside it
  const wants = shown.map((i) => items[i]).filter(wantsThumb).map((i) => i.path)
  const inView = new Set(items.slice(row * cols, row * cols + (Math.ceil(height / pitch) + 1) * cols).map((i) => i.path))
  const order = [...wants.filter((p) => inView.has(p)), ...wants.filter((p) => !inView.has(p))].join('\n')
  useEffect(() => thumbs.show(order ? order.split('\n') : []), [order])
  useEffect(
    () => () => {
      // The grid is closing (sent, cleared): its pictures are let go
      thumbs.show([])
      thumbs.trim()
    },
    [],
  )

  const add = placeOf(count, cols, width, pitch)
  return (
    <div
      ref={scroller}
      className={g.scroller}
      data-short={one ? '' : undefined}
      style={across > column ? { '--ready-w': across === most ? '100%' : `calc(${across} * var(--ready-cell-min))` } as CSSProperties : undefined}
      onScroll={look}
    >
      <ul
        ref={grid}
        className={g.grid}
        data-keys={keys ? '' : undefined}
        style={{ height: Math.ceil(cells / cols) * pitch - (pitch - cell) }}
        aria-label="Send list"
        aria-describedby="ready-keys-hint"
        onBlur={(e) => onLeave(e.relatedTarget)}
      >
        {shown.map((i) => {
          const { x, y, w } = placeOf(i, cols, width, pitch)
          return <Tile key={items[i].path} item={items[i]} index={i} count={count} x={x} y={y} w={w} current={i === at} ring={ring} onTile={onTile} onRemove={removed} />
        })}
        {!one && (
          <li key="add" className={g.cell} data-cell={count} style={{ left: add.x, top: add.y, width: add.w }}>
            <AddTile />
          </li>
        )}
      </ul>
      <p id="ready-keys-hint" className="sr-only">
        Arrow keys move between items. Delete removes the one you are on.
      </p>
      <p className="sr-only" role="status">
        {said}
      </p>
      {children?.(cut.more)}
    </div>
  )
}

/** The Ready to send screen as a grid. Nobody reachable (every paired computer asleep or off):
    one row of tiles, then "+3 more", and the Waiting card in the room that frees. */
export function ReadyGrid() {
  const { world, dispatch } = usePortal()
  const items = world.queue
  const { ready, counting, bytes } = useMemo(() => {
    const ready = items.filter((i) => !i.unusable)
    return { ready, counting: items.some((i) => i.kind === null), bytes: ready.reduce((n, i) => n + (i.bytes ?? 0), 0) }
  }, [items])
  const { to, busy, away } = targets(world)
  const paired = world.peers.filter((p) => p.paired)
  const asleep = allAsleep(world)
  const live = world.sessions.filter((x) => x.phase === 'transfer' || x.phase === 'paused' || x.phase === 'offer').length
  const state = {
    paired: paired.length > 0,
    counting,
    bytes,
    to: to.map((p) => p.name),
    busy: busy.map((p) => p.name),
    away: away.map((p) => p.name),
    asleep: !!asleep,
    usable: ready.length,
  }
  const words = sendWords(state)
  const target = words.target
  const first = to[0] ?? busy[0]
  const Computer = first && isLaptop(first) ? LaptopIcon : DesktopIcon
  const notes = (
    <div className={g.notes}>
      {!asleep && <LeftOut busy={busy} away={away} />}
      {live > 0 && <p className={s.aside}>Transfers under way carry on meanwhile.</p>}
    </div>
  )
  return (
    <div className={s.pane}>
      <div className={g.top}>
        <div className={g.titleRow}>
          <h2 className={s.title} data-big>
            {itemsTitle(ready.length)}
          </h2>
          <AddMenu word="Add" size="md" />
        </div>
        <p className={g.sub}>{readySub(state)}</p>
        {/* What will happen with them (Mission 12) */}
        {readyNotes(items, world.me.self).map((note) => (
          <p key={note} className={g.sub}>
            {note}
          </p>
        ))}
      </div>
      <div className={g.body} data-over={world.dragOver ? '' : undefined}>
        <Tiles items={items} one={!!asleep}>
          {/* Nobody can take it: the card has the room under the one row; in a short window it all scrolls together */}
          {(more) =>
            asleep && (
              <>
                {more > 0 && <p className={g.more}>+{more} more</p>}
                <div className={g.waitSlot}>
                  <WaitingCard asleep={asleep} />
                </div>
                {notes}
              </>
            )
          }
        </Tiles>
        {!asleep && notes}
      </div>
      <div className={`${s.paneFooter} ${g.foot}`} data-main-keys="">
        <Actions>
          {paired.length ? (
            <Key variant="ink" lit disabled={!ready.length || counting || (!to.length && !busy.length)} onClick={() => dispatch({ type: 'sendQueue' })}>
              <span className={g.sendTo}>
                <ArrowUpRightIcon aria-hidden className={g.sendArrow} />
                {words.verb}
                {target &&
                  (target.many ? (
                    <> {target.text}</>
                  ) : (
                    <>
                      <Computer weight="regular" aria-hidden className={g.sendIcon} />
                      {target.text}
                    </>
                  ))}
              </span>
            </Key>
          ) : (
            // Nothing paired yet: the files wait here while you pair
            <Key variant="ink" lit onClick={() => dispatch({ type: 'openPanel', panel: 'add' })}>
              Pair
            </Key>
          )}
          <Key onClick={() => dispatch({ type: 'clearQueue' })}>Clear</Key>
        </Actions>
      </div>
    </div>
  )
}
