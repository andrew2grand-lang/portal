import { Children, isValidElement, useContext, useEffect, useId, useMemo, useRef, useState } from 'react'
import type { ReactNode } from 'react'
import { motion, useMotionValueEvent, useTransform } from 'motion/react'
import {
  CheckIcon,
  FilePlusIcon,
  FolderPlusIcon,
  QuestionIcon,
  WarningIcon,
  FileCodeIcon,
  FileIcon,
  FilePdfIcon,
  FolderSimpleIcon,
  HourglassMediumIcon,
  ImageIcon,
  PauseIcon,
  XIcon,
} from '@phosphor-icons/react'
import { Key } from '../../components/Key/Key'
import { Orb } from '../../components/Orb/Orb'
import type { OrbState } from '../../components/Orb/Orb'
import { Spinner } from '../../components/Spinner/Spinner'
import { formatBytes, formatSpeed } from '../../engine/format'
import { useLive, usePortal } from '../../engine/context'
import type { CheckStatus, DoctorCheck, FileItem, Link } from '../../engine/types'
import { useSide } from '../WindowContext'
import s from './Stage.module.css'
import { SendMoreContext } from './sendMore'

/* ---- Layout -------------------------------------------------------------- */

/** "1:42" left until `at` (epoch ms), ticking each second */
function useCountdown(at: number): string {
  const [now, setNow] = useState(() => Date.now())
  useEffect(() => {
    const t = window.setInterval(() => setNow(Date.now()), 1000)
    return () => window.clearInterval(t)
  }, [])
  const left = Math.max(0, Math.ceil((at - now) / 1000))
  return `${Math.floor(left / 60)}:${String(left % 60).padStart(2, '0')}`
}

/** "The code works for 1:42 more": a quiet line under a pairing step */
export function Countdown({ at, children }: { at: number; children: (left: string) => ReactNode }) {
  return <p className={s.countdown}>{children(useCountdown(at))}</p>
}

/** "Send something else: drop it here, or Add files / Add a folder" (the
    ticked devices that aren't busy get it; the send list says who doesn't) */
export function SendMore() {
  const { world, dispatch } = usePortal()
  return (
    <div className={s.addMore} data-over={world.dragOver ? '' : undefined}>
      <span>Send something else: drop it here, or</span>
      <Key size="sm" icon={<FilePlusIcon />} onClick={() => dispatch({ type: 'pickFiles' })}>
        Add files
      </Key>
      <Key size="sm" icon={<FolderPlusIcon />} onClick={() => dispatch({ type: 'pickFiles', folders: true })}>
        Add folder
      </Key>
    </div>
  )
}

interface PaneProps {
  children: ReactNode
  onClose?: () => void
  /** false: Esc still closes, but no ✕ (the nav's places: Shelf, Clipboard) */
  closeKey?: boolean
  /** center: a short state sits in the middle of the stage, like the drop zone */
  align?: 'start' | 'center'
}

/**
 * A stage state. Content scrolls inside the fixed window; the action row is
 * docked below it so the primary action is always in view. Centred states
 * keep their actions inside the centred group.
 */
export function Pane({ children, onClose, closeKey = true, align = 'start' }: PaneProps) {
  // Esc closes a panel, like the ✕
  useEffect(() => {
    if (!onClose) return
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && !e.defaultPrevented) onClose()
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [onClose])
  const more = useContext(SendMoreContext)
  const all = Children.toArray(children)
  const docked = align === 'start' ? all.filter((c) => isValidElement(c) && c.type === Actions) : []
  // A panel keeps its heading and ✕ in place: what scrolls goes under them,
  // never beside the ✕ (Review 04)
  const top = onClose && align === 'start' ? all.filter((c) => isValidElement(c) && c.type === Head).slice(0, 1) : []
  const body = all.filter((c) => !docked.includes(c) && !top.includes(c))
  return (
    <div className={s.pane} data-closable={onClose && closeKey ? '' : undefined} data-align={align} data-top={top.length ? '' : undefined}>
      {top.length > 0 ? (
        <div className={s.paneTop}>
          {top}
          {closeKey && <Key size="sm" icon={<XIcon />} aria-label="Close" title="Close (Esc)" onClick={onClose} />}
        </div>
      ) : (
        onClose && closeKey && <Key className={s.close} size="sm" icon={<XIcon />} aria-label="Close" title="Close (Esc)" onClick={onClose} />
      )}
      <div className={s.paneBody}>
        {body}
        {more && <SendMore />}
      </div>
      {docked.length > 0 && <div className={s.paneFooter}>{docked}</div>}
    </div>
  )
}

export function Head({ title, sub, aside }: { title: ReactNode; sub?: ReactNode; aside?: ReactNode }) {
  return (
    <div className={s.head}>
      <div className={s.headText}>
        <h2 className={s.title}>{title}</h2>
        {sub && <p className={s.sub}>{sub}</p>}
      </div>
      {aside}
    </div>
  )
}

/** Large icon tile that opens a state; tone ties it to the role key that caused it */
export function StateTile({
  tone = 'neutral',
  children,
}: {
  tone?: 'neutral' | 'send' | 'land' | 'danger' | 'done'
  children: ReactNode
}) {
  return (
    <span className={s.stateTile} data-tone={tone} aria-hidden>
      {children}
    </span>
  )
}

/**
 * Pass actions primary-first. macOS puts the primary on the right,
 * Windows on the left; both right-align the group.
 */
export function Actions({
  children,
  leading,
  wide,
  kind,
}: {
  children: ReactNode
  leading?: ReactNode
  /** Big buttons that share the width (a screen's one decision) */
  wide?: boolean
  /** answer: the ✕ and ✓ of an offer, in a pill (board 03) */
  kind?: 'answer'
}) {
  const side = useSide()
  const keys = Children.toArray(children)
  return (
    <div className={s.actions} data-wide={wide ? '' : undefined} data-kind={kind}>
      {leading}
      <div className={s.keys}>{side === 'mac' ? keys.reverse() : keys}</div>
    </div>
  )
}

export function Waiting({ children }: { children: ReactNode }) {
  return (
    <p className={s.waiting}>
      <Spinner size={14} />
      {children}
    </p>
  )
}

/* ---- Items ----------------------------------------------------------------- */

function itemIcon(item: FileItem, project: boolean) {
  if (project) return <FileCodeIcon weight="light" />
  if (item.kind === 'folder') return <FolderSimpleIcon weight="light" />
  const ext = item.name.split('.').pop()?.toLowerCase()
  if (ext === 'pdf') return <FilePdfIcon weight="light" />
  if (ext && ['jpg', 'jpeg', 'png', 'heic', 'gif', 'webp'].includes(ext)) return <ImageIcon weight="light" />
  return <FileIcon weight="light" />
}

/** The small raised tile with a file or folder glyph */
export function ItemTile({ item, project = false }: { item: FileItem; project?: boolean }) {
  const ext = item.name.split('.').pop()?.toLowerCase()
  const picture = item.kind !== 'folder' && !!ext && ['jpg', 'jpeg', 'png', 'heic', 'gif', 'webp'].includes(ext)
  return (
    <span className={s.itemTile} data-kind={picture ? 'image' : 'doc'} aria-hidden>
      {itemIcon(item, project)}
    </span>
  )
}

function itemMeta(item: FileItem, stack?: string) {
  if (stack) return `${stack} · ${formatBytes(item.bytes)}`
  if (item.kind === 'folder' && item.count) return `${item.count} files · ${formatBytes(item.bytes)}`
  return formatBytes(item.bytes)
}

interface ItemListProps {
  items: FileItem[]
  stack?: string
  dim?: boolean
  /** During a transfer: index of the item in flight (-1 = all done) */
  current?: number
  /** What the item in flight is doing, for screen readers ("Receiving" on the receiving side) */
  moving?: 'Sending' | 'Receiving'
}

export function ItemList({ items, stack, dim, current, moving = 'Sending' }: ItemListProps) {
  const live = current !== undefined
  const stateOf = (i: number) => (current === -1 || (live && i < current!) ? 'done' : i === current ? 'active' : 'queued')
  return (
    <ul className={s.items} data-dim={dim ? '' : undefined}>
      {items.map((item, i) => (
        <li key={item.name} className={s.item} data-state={live ? stateOf(i) : undefined}>
          <ItemTile item={item} project={!!stack} />
          <span className={s.itemName}>{item.name}</span>
          <span className={s.itemMeta}>{itemMeta(item, stack)}</span>
          {live && (
            <span className={s.itemStatus}>
              {stateOf(i) === 'done' ? <CheckIcon weight="bold" /> : stateOf(i) === 'active' ? <Spinner size={13} /> : null}
              <span className="sr-only">{stateOf(i) === 'done' ? 'Done' : stateOf(i) === 'active' ? moving : 'Waiting'}</span>
            </span>
          )}
        </li>
      ))}
    </ul>
  )
}

/** Item list that follows the byte progress: done, in flight, queued */
export function LiveItemList({ id, items, stack, moving }: { id: string; items: FileItem[]; stack?: string; moving?: 'Sending' | 'Receiving' }) {
  const { progress } = useLive(id)
  const ends = useMemo(() => {
    const total = items.reduce((n, i) => n + i.bytes, 0) || 1
    const out: number[] = []
    for (const item of items) out.push(((out.at(-1) ?? 0) * total + item.bytes) / total)
    return out
  }, [items])
  const indexAt = (p: number) => ends.findIndex((end) => p < end - 1e-6)
  const [current, setCurrent] = useState(() => indexAt(progress.get()))
  useMotionValueEvent(progress, 'change', (p) => {
    const next = indexAt(p)
    setCurrent((prev) => (prev === next ? prev : next))
  })
  return <ItemList items={items} stack={stack} current={current} moving={moving} />
}

/* ---- Transfer progress (motion values: updates without re-rendering) ------ */

/** The transfer's ring (Mission 06, board 02): the gradient fills as it
    moves, the thinking orb at its centre (its own 64 px preset, never scaled
    up) and the percentage under it; then "382 MB of 633 MB". Still when
    paused or waiting, and under reduced motion. */
export function TransferProgress({
  id,
  total,
  stalled = false,
  paused = false,
  checking = false,
  orb,
  tone = 'send',
}: {
  /** The transfer, for its live numbers */
  id: string
  total: number
  /** How it's connected (said in the stats strip and the link chip) */
  link?: Link
  stalled?: boolean
  /** Paused (the connection dropped): what's kept, no speed or time left */
  paused?: boolean
  /** Paused, and checking what already arrived before it continues */
  checking?: boolean
  /** Who it's waiting for when nothing moves */
  peerName?: string
  /** At the ring's centre while files move (still when stalled or paused) */
  orb?: OrbState
  /** Sending leads with blue, receiving with orange */
  tone?: 'send' | 'land'
}) {
  const { progress } = useLive(id)
  const gradient = useId()
  const percent = useTransform(progress, (p) => String(Math.floor(p * 100)))
  const delivered = useTransform(progress, (p) => formatBytes(p * total))
  // Movement means work is happening: paused or waiting, everything is still
  const still = (paused && !checking) || stalled

  // Coarse value for assistive tech; the visuals update every frame
  const [announced, setAnnounced] = useState(() => Math.floor(progress.get() * 10) * 10)
  const last = useRef(announced)
  useMotionValueEvent(progress, 'change', (p) => {
    const step = Math.floor(p * 10) * 10
    if (step !== last.current) {
      last.current = step
      setAnnounced(step)
    }
  })
  const land = tone === 'land'

  return (
    <div className={s.progress} data-tone={tone}>
      <div
        className={s.ring}
        role="progressbar"
        aria-label="Transfer progress"
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={announced}
      >
        <svg className={s.ringArt} viewBox="0 0 220 220" aria-hidden>
          <defs>
            <linearGradient id={gradient} x1="0" y1="0" x2="1" y2="1">
              <stop offset="0" stopColor={land ? 'var(--ring-to)' : 'var(--ring-from)'} />
              <stop offset="0.55" stopColor="var(--ring-mid)" />
              <stop offset="1" stopColor={land ? 'var(--ring-from)' : 'var(--ring-to)'} />
            </linearGradient>
          </defs>
          <circle className={s.ringTrack} cx="110" cy="110" r="100" />
          <motion.circle className={s.ringArc} cx="110" cy="110" r="100" stroke={`url(#${gradient})`} style={{ pathLength: progress }} />
        </svg>
        <span className={s.ringCore} aria-hidden />
        <span className={s.ringMiddle}>
          {orb && !still && <Orb state={orb} size={64} tone={tone} />}
          {orb && still && (
            <span className={s.stillMark} aria-hidden>
              {paused ? <PauseIcon weight="fill" /> : <HourglassMediumIcon weight="regular" />}
            </span>
          )}
          <span className={s.percent} aria-hidden>
            <motion.span>{percent}</motion.span>
            <span className={s.percentUnit}>%</span>
          </span>
        </span>
      </div>
      <p className={s.bytes}>
        <motion.span>{delivered}</motion.span> of {formatBytes(total)}
      </p>
    </div>
  )
}

/** The black strip under the ring: Time left · Speed · Up next, today's
    values (Mission 06 §3.3) */
export function TransferStats({
  id,
  peer,
  paused = false,
  checking = false,
  stalled = false,
  link,
}: {
  id: string
  /** The device at the other end: what's next for it */
  peer: string
  paused?: boolean
  checking?: boolean
  stalled?: boolean
  link?: Link
}) {
  const { world } = usePortal()
  const { rate, eta } = useLive(id)
  // Speed and time left are already calm: the core decides (Mission 04 §1.2)
  const speed = useTransform(rate, (r) => (r > 0 ? formatSpeed(r) : '—'))
  const next = world.next.filter((n) => n.peer === peer).reduce((n, x) => n + x.names.length, 0)
  const upNext = next ? (next === 1 ? '1 item' : `${next} items`) : 'Nothing'
  return (
    <dl className={s.stats} data-on-ink="">
      <div>
        <dt>Time left</dt>
        <dd>{paused ? (checking ? 'Checking…' : 'Paused') : stalled ? '—' : <motion.span>{eta}</motion.span>}</dd>
      </div>
      <div>
        <dt>Speed</dt>
        <dd title={link ? overLinkCap[link] : undefined}>{paused ? '—' : stalled ? 'Waiting…' : <motion.span>{speed}</motion.span>}</dd>
      </div>
      <div>
        <dt>Up next</dt>
        <dd>{upNext}</dd>
      </div>
    </dl>
  )
}

/** "Over Wi-Fi", before a speed is known */
const overLinkCap: Record<Link, string> = {
  wifi: 'Over Wi-Fi',
  cable: 'Over Ethernet',
  ethernet: 'Over Ethernet',
  other: 'Over the network',
}


/* ---- Connection doctor ------------------------------------------------------ */

const statusIcon: Record<CheckStatus, ReactNode> = {
  pass: <CheckIcon weight="bold" />,
  fail: <XIcon weight="bold" />,
  likely: <WarningIcon weight="fill" />,
  unknown: <QuestionIcon weight="bold" />,
}

const statusWord: Record<CheckStatus, string> = {
  pass: 'Fine',
  fail: 'Problem',
  likely: 'Likely cause',
  unknown: 'Not sure',
}

/** The app's own fixes, handled here rather than opened as a link */
const FIX_FIREWALL = 'seamdrop:fix-firewall'

/** Each check: passed, failed, likely or unknown, with a plain fix */
export function DoctorList({ checks }: { checks: DoctorCheck[] }) {
  const { world, dispatch } = usePortal()
  const fix = world.fix
  return (
    <>
    <ol className={s.doctor}>
      {checks.map((c) => (
        <li key={c.id} className={s.blocker} data-status={c.status}>
          <span className={s.doctorIcon} aria-hidden>
            {statusIcon[c.status]}
          </span>
          <span className={s.blockerTitle}>
            <span className="sr-only">{statusWord[c.status]}: </span>
            {c.title}
          </span>
          {c.fix && <span className={s.blockerReason}>{c.fix}</span>}
          {c.action && (
            <span className={s.doctorAction}>
              {c.action.url === FIX_FIREWALL ? (
                <Key size="sm" variant="ink" disabled={fix?.busy} onClick={() => dispatch({ type: 'fixFirewall' })}>
                  {fix?.busy ? 'Waiting for Windows…' : c.action.label}
                </Key>
              ) : (
                <Key size="sm" onClick={() => dispatch({ type: 'openUrl', url: c.action!.url })}>
                  {c.action.label}
                </Key>
              )}
            </span>
          )}
        </li>
      ))}
    </ol>
    {fix?.text && (
      <p className={s.clipResult} data-tone={fix.ok ? 'ok' : 'warn'} role="status">
        {fix.text}
      </p>
    )}
    </>
  )
}

/** Six code boxes in two groups of three, split by a thin dash (Mission 06,
    board 04). `caret` marks the box being typed into. */
export function CodeBoxes({ digits, caret = -1 }: { digits: string; caret?: number }) {
  const box = (i: number) => (
    <span key={i} className={s.codeBox} data-active={i === caret ? '' : undefined}>
      {digits[i] ?? ''}
      {i === caret && <span className={s.caret} />}
    </span>
  )
  return (
    <span className={s.codeBoxes} aria-hidden>
      {[0, 1, 2].map(box)}
      <span className={s.codeDash} />
      {[3, 4, 5].map(box)}
    </span>
  )
}

/** The six-digit pairing code, shown: the same boxes, filled */
export function PairCode({ code, dim }: { code: string; dim?: boolean }) {
  const digits = code.replace(/\D/g, '')
  return (
    <p className={s.code} data-dim={dim ? '' : undefined} aria-label={`Code ${digits.split('').join(' ')}`}>
      <CodeBoxes digits={digits} />
    </p>
  )
}

/** A titled group inside a panel: a white card (Settings), or a title over
    white rows (Clipboard) */
export function Section({ title, children, rows = false }: { title: string; children: ReactNode; rows?: boolean }) {
  return (
    <section className={s.section} data-rows={rows ? '' : undefined}>
      <h3 className={s.sectionTitle}>{title}</h3>
      {children}
    </section>
  )
}

/* ---- What goes next to a busy device (Mission 05 §1.5) ------------------- */

/** "Next for Desk PC: 2 files · starts when the current transfer finishes",
    each with ✕; kept through a quit, it waits for Continue */
export function NextList({ peer }: { peer?: string }) {
  const { world, dispatch } = usePortal()
  const items = world.next.filter((n) => !peer || n.peer === peer)
  if (!items.length) return null
  const nameOf = (id: string) => world.peers.find((p) => p.id === id)?.name ?? 'that computer'
  return (
    <ul className={s.nextList} aria-label="Next">
      {items.map((n) => {
        const what =
          n.names.length <= 2 ? n.names.join(' and ') : `${n.names[0]} and ${n.names.length - 1} more`
        const when = n.held ? 'waiting for you' : n.afterPaused ? 'after the paused transfer' : 'starts when the current transfer finishes'
        return (
          <li key={n.id} className={s.nextRow}>
            <p className={s.nextText}>
              <strong>Next for {nameOf(n.peer)}:</strong> {what} · {when}
            </p>
            {n.held && (
              <Key size="sm" variant="ink" onClick={() => dispatch({ type: 'continueNext', peer: n.peer })}>
                Continue
              </Key>
            )}
            <Key size="sm" icon={<XIcon />} aria-label={`Don’t send ${what}`} title="Don’t send" onClick={() => dispatch({ type: 'unqueueNext', id: n.id })} />
          </li>
        )
      })}
    </ul>
  )
}
