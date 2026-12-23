/* Ready to send as a grid (Mission 10 §10, the owner's pick, ref 05 column C):
   a big "6 items" with where it goes under it, a small + for more, tiles with
   the name under each (a photo shows its own thumbnail), a × on a tile's
   corner, and Clear and "Send to Desk PC" docked below. The grid scrolls in
   the card; the header and the keys stay put. Today's list is still there,
   behind READY_LAYOUT in src/brand.ts (Idle.tsx's QueueView).
   Every tile box is reserved from the first frame: nothing resizes when a
   thumbnail arrives, or when a counted folder's size does. */
import { memo, useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react'
import type { KeyboardEvent } from 'react'
import { motion, useReducedMotionConfig } from 'motion/react'
import { ArrowUpRightIcon, DesktopIcon, FileIcon, ImageIcon, LaptopIcon, WarningIcon, XIcon } from '@phosphor-icons/react'
import { FileArt } from '../../components/FileArt/FileArt'
import { FolderArt } from '../../components/FolderArt/FolderArt'
import { Key } from '../../components/Key/Key'
import { Spinner } from '../../components/Spinner/Spinner'
import { usePortal } from '../../engine/context'
import { formatBytes, plural } from '../../engine/format'
import { isImageName } from '../../engine/fileKinds'
import type { QueuedItem } from '../../engine/types'
import { allAsleep, isLaptop } from '../deviceWords'
import { Actions } from './parts'
import { SendErrors } from './Clipboard'
import { LeftOut } from './LeftOut'
import { WaitingCard } from './WaitingCard'
import { AddMenu } from './AddMenu'
import { targets } from './where'
import {
  CELL_MIN_FALLBACK,
  LAYOUT_ANIMATE_MAX,
  columnsFor,
  focusAfterRemove,
  itemsTitle,
  moveFocus,
  readySub,
  rowCut,
  sendWords,
  splitExtension,
  tileLook,
} from './readyLogic'
import { useArrival } from './useArrival'
import { thumbs, useThumb } from './useThumb'
import s from './Stage.module.css'
import g from './ReadyGrid.module.css'

/** Tiles across, measured from the grid's own width before the first paint, and again when the window is resized */
function useColumns(ref: React.RefObject<HTMLElement | null>): number {
  // The default window's three; corrected in the layout effect, before anything is painted
  const [cols, setCols] = useState(3)
  useLayoutEffect(() => {
    const el = ref.current
    if (!el) return
    const measure = () => {
      const cell = parseFloat(getComputedStyle(el).getPropertyValue('--ready-cell-min')) || CELL_MIN_FALLBACK
      setCols(columnsFor(el.clientWidth, cell))
    }
    measure()
    const ro = new ResizeObserver(measure)
    ro.observe(el)
    return () => ro.disconnect()
  }, [ref])
  return cols
}

/** `data-more` on the scroller while there is more below (a longer fade, and a hairline over the keys) */
function useMore(ref: React.RefObject<HTMLElement | null>, deps: unknown[]) {
  useLayoutEffect(() => {
    const el = ref.current
    if (!el) return
    const run = () => el.toggleAttribute('data-more', el.scrollTop + el.clientHeight < el.scrollHeight - 2)
    run()
    const ro = new ResizeObserver(run)
    ro.observe(el)
    for (const k of el.children) ro.observe(k)
    el.addEventListener('scroll', run, { passive: true })
    return () => {
      ro.disconnect()
      el.removeEventListener('scroll', run)
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, deps)
}

/** The grid asks for a thumbnail only for tiles in (or just below) the view, and lets go when they leave */
function useThumbsInView(scroller: React.RefObject<HTMLElement | null>, paths: string): void {
  const seen = useRef(new Map<Element, string>())
  const visible = useRef(new Set<string>())
  const io = useRef<IntersectionObserver | null>(null)
  useEffect(() => {
    const root = scroller.current
    if (!root) return
    const inView = visible.current
    io.current = new IntersectionObserver(
      (entries) => {
        for (const e of entries) {
          const path = (e.target as HTMLElement).dataset.thumb
          if (!path) continue
          if (e.isIntersecting) {
            inView.add(path)
            thumbs.want(path)
          } else {
            inView.delete(path)
            thumbs.unwant(path)
          }
        }
      },
      // A row ahead, so a photo is there before it scrolls in
      { root, rootMargin: '200px 0px' },
    )
    const known = seen.current
    return () => {
      io.current?.disconnect()
      io.current = null
      for (const p of inView) thumbs.unwant(p)
      inView.clear()
      known.clear()
      // The grid is closing (sent, cleared): its pictures are let go
      thumbs.trim()
    }
  }, [scroller])
  // Watch new tiles, stop watching removed ones
  useEffect(() => {
    const root = scroller.current
    const o = io.current
    if (!root || !o) return
    const known = seen.current
    const now = new Set<Element>(root.querySelectorAll('[data-thumb]'))
    for (const el of now) {
      if (!known.has(el)) {
        known.set(el, (el as HTMLElement).dataset.thumb!)
        o.observe(el)
      }
    }
    for (const [el, path] of known) {
      if (!now.has(el)) {
        o.unobserve(el)
        known.delete(el)
        visible.current.delete(path)
        thumbs.forget(path)
      }
    }
  }, [scroller, paths])
}

/** A photo (once counted, so it is known to be a file) asks for a thumbnail; everything else keeps its icon */
function wantsThumb(item: QueuedItem): boolean {
  return item.kind === 'file' && !item.unusable && isImageName(item.name)
}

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
  tabbable: boolean
  animate: boolean
  onFocusTile: (index: number) => void
  onRemove: (path: string, index: number) => void
}

/** One tile: its box is always the same (a token), whatever it shows */
const Tile = memo(function Tile({ item, index, tabbable, animate, onFocusTile, onRemove }: TileProps) {
  const reduced = useReducedMotionConfig()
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
        tabIndex={tabbable ? 0 : -1}
        data-index={index}
        data-shows={look.shows}
        data-picture={picture ? shows : undefined}
        data-unusable={item.unusable ? '' : undefined}
        aria-label={`${item.name}, ${spoken(item)}`}
        onFocus={() => onFocusTile(index)}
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
      <button type="button" className={g.remove} tabIndex={-1} aria-label={`Remove ${item.name}`} onClick={() => onRemove(item.path, index)}>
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
  // A few tiles close a gap smoothly; with hundreds the grid just closes (no stutter)
  if (animate && !reduced) {
    return (
      <motion.li className={g.cell} layout="position" transition={{ duration: 0.24, ease: [0.16, 1, 0.3, 1] }}>
        {inner}
      </motion.li>
    )
  }
  return <li className={g.cell}>{inner}</li>
})

/** The Ready to send screen as a grid. Nobody reachable (every paired computer asleep or off):
    one row of tiles, then "+3 more", and the Waiting card in the room that frees. */
export function ReadyGrid() {
  const { world, dispatch } = usePortal()
  const items = world.queue
  const ready = items.filter((i) => !i.unusable)
  const counting = items.some((i) => i.kind === null)
  const bytes = ready.reduce((n, i) => n + (i.bytes ?? 0), 0)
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

  const scroller = useRef<HTMLDivElement>(null)
  const grid = useRef<HTMLUListElement>(null)
  const cols = useColumns(grid)
  const cut = asleep ? rowCut(items.length, cols) : { shown: items.length, more: 0 }
  const shownItems = cut.more > 0 ? items.slice(0, cut.shown) : items
  useMore(scroller, [shownItems.length, asleep, cols])
  useThumbsInView(scroller, shownItems.filter(wantsThumb).map((i) => i.path).join('\n'))

  // Arrow keys: one tile is in the tab order, the others are reached by arrows
  const [current, setCurrent] = useState(0)
  const at = Math.min(current, Math.max(shownItems.length - 1, 0))
  const pending = useRef<number | null>(null)
  const focusTile = useCallback((index: number) => {
    grid.current?.querySelector<HTMLElement>(`[data-index="${index}"]`)?.focus()
  }, [])
  useEffect(() => {
    if (pending.current === null) return
    const i = pending.current
    pending.current = null
    if (i >= 0) focusTile(i)
  }, [items.length, focusTile])
  const remove = useCallback(
    (path: string, index: number) => {
      pending.current = focusAfterRemove(index, shownItems.length)
      thumbs.forget(path)
      dispatch({ type: 'unqueue', path })
    },
    [dispatch, shownItems.length],
  )
  const onKeyDown = (e: KeyboardEvent<HTMLUListElement>) => {
    const tile = (e.target as HTMLElement).closest<HTMLElement>('[data-index]')
    if (!tile || e.target !== tile) return
    const index = Number(tile.dataset.index)
    if (e.key === 'Delete' || e.key === 'Backspace') {
      e.preventDefault()
      const item = shownItems[index]
      if (item) remove(item.path, index)
      return
    }
    const next = moveFocus(e.key, index, shownItems.length, cols)
    if (next === null) return
    e.preventDefault()
    if (next !== index) focusTile(next)
  }

  const target = words.target
  const first = to[0] ?? busy[0]
  const Computer = first && isLaptop(first) ? LaptopIcon : DesktopIcon
  const animate = shownItems.length <= LAYOUT_ANIMATE_MAX
  const notes = (
    <div className={g.notes}>
      {!asleep && <LeftOut busy={busy} away={away} />}
      {live > 0 && <p className={s.aside}>Transfers under way carry on meanwhile.</p>}
      <SendErrors />
    </div>
  )
  return (
    <div className={s.pane}>
      <div className={g.top}>
        <div className={g.titleRow}>
          <h2 className={s.title} data-big>
            {itemsTitle(ready.length)}
          </h2>
          <AddMenu />
        </div>
        <p className={g.sub}>{readySub(state)}</p>
      </div>
      <div className={g.body} data-over={world.dragOver ? '' : undefined}>
        <div ref={scroller} className={g.scroller} data-short={asleep ? '' : undefined}>
          <ul ref={grid} className={g.grid} style={{ '--cols': cols } as React.CSSProperties} aria-label="Send list" aria-describedby="ready-keys-hint" onKeyDown={onKeyDown}>
            {shownItems.map((item, i) => (
              <Tile key={item.path} item={item} index={i} tabbable={i === at} animate={animate} onFocusTile={setCurrent} onRemove={remove} />
            ))}
          </ul>
          <p id="ready-keys-hint" className="sr-only">
            Arrow keys move between items. Delete removes the one you are on.
          </p>
          {/* Nobody can take it: the card has the room under the one row; in a short window it all scrolls together */}
          {asleep && cut.more > 0 && <p className={g.more}>+{cut.more} more</p>}
          {asleep && (
            <div className={g.waitSlot}>
              <WaitingCard asleep={asleep} />
            </div>
          )}
          {asleep && notes}
        </div>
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
