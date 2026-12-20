import { Children, isValidElement, useContext, useEffect, useId, useLayoutEffect, useRef, useState } from 'react'
import type { ReactNode } from 'react'
import { motion, useMotionValueEvent, useTransform } from 'motion/react'
import {
  CheckIcon,
  FilePlusIcon,
  FolderPlusIcon,
  QuestionIcon,
  WarningIcon,
  FileCodeIcon,
  FileTextIcon,
  FileDocIcon,
  FileIcon,
  FilePdfIcon,
  FilePptIcon,
  FileXlsIcon,
  FolderSimpleIcon,
  HourglassMediumIcon,
  ImageIcon,
  PauseIcon,
  XIcon,
} from '@phosphor-icons/react'
import { Key } from '../../components/Key/Key'
import { Orb } from '../../components/Orb/Orb'
import { orbSpeed } from '../../components/Orb/speed'
import type { OrbState } from '../../components/Orb/Orb'
import { Spinner } from '../../components/Spinner/Spinner'
import { formatBytes, formatSpeed, ofTotal, plural } from '../../engine/format'
import { SpeedInfo } from './SpeedInfo'
import { isImageName, officeKind } from '../../engine/fileKinds'
import { useLive, usePortal } from '../../engine/context'
import type { CheckStatus, DoctorCheck, FileItem, Link } from '../../engine/types'
import s from './Stage.module.css'
import { useCurrentItem } from './useTransfer'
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
  /** center: a short state sits in the middle of the card (board 08) */
  align?: 'start' | 'center'
  /** false: Esc still closes, but no ✕ (the Places switch, or Settings'
      Done and Back, take you out) */
  closeKey?: boolean
}

/**
 * Keeps a pane honest about what's out of view (Review 07): `data-more` on the
 * body while there's more below (a longer fade and a line over the keys say
 * so), and whether a centred state's keys must dock under the body because
 * the group no longer fits. Docking has some slack, so it never flickers.
 */
function useFit(center: boolean) {
  const pane = useRef<HTMLDivElement>(null)
  const body = useRef<HTMLDivElement>(null)
  const foot = useRef<HTMLDivElement>(null)
  const [dock, setDock] = useState(false)
  useLayoutEffect(() => {
    const b = body.current
    const p = pane.current
    if (!b || !p) return
    const run = () => {
      b.toggleAttribute('data-more', b.scrollTop + b.clientHeight < b.scrollHeight - 2)
      if (!center) return
      const kids = [...b.children].filter((k) => (k as HTMLElement).offsetParent !== null)
      if (!kids.length) return
      const cs = getComputedStyle(b)
      const natural =
        kids[kids.length - 1].getBoundingClientRect().bottom -
        kids[0].getBoundingClientRect().top +
        parseFloat(cs.paddingTop) +
        parseFloat(cs.paddingBottom)
      const keys = foot.current?.offsetHeight ?? 0
      if (!dock && natural > b.clientHeight + 1) setDock(true)
      // Docked, the keys need their own height back in the group, plus slack
      else if (dock && natural + keys + 12 <= b.clientHeight + keys) setDock(false)
    }
    run()
    const ro = new ResizeObserver(run)
    ro.observe(p)
    for (const k of b.children) ro.observe(k)
    const mo = new MutationObserver(() => {
      for (const k of b.children) ro.observe(k)
      run()
    })
    mo.observe(b, { childList: true })
    b.addEventListener('scroll', run, { passive: true })
    return () => {
      ro.disconnect()
      mo.disconnect()
      b.removeEventListener('scroll', run)
    }
  }, [center, dock])
  return { pane, body, foot, dock }
}

/**
 * A stage state. Content scrolls inside the fixed window; the action row is
 * docked below it so the primary action is always in view. Centred states
 * keep their actions inside the centred group while it fits, and dock them
 * when it doesn't.
 */
export function Pane({ children, onClose, align = 'start', closeKey = true }: PaneProps) {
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
  const { pane, body: bodyRef, foot, dock } = useFit(align === 'center')
  const all = Children.toArray(children)
  const docked = align === 'start' || dock ? all.filter((c) => isValidElement(c) && c.type === Actions) : []
  // A panel keeps its heading and ✕ in place: what scrolls goes under them,
  // never beside the ✕ (Review 04)
  const showClose = !!onClose && closeKey
  const top = onClose && align === 'start' ? all.filter((c) => isValidElement(c) && c.type === Head).slice(0, 1) : []
  const body = all.filter((c) => !docked.includes(c) && !top.includes(c))
  return (
    <div ref={pane} className={s.pane} data-closable={showClose ? '' : undefined} data-align={align} data-top={top.length ? '' : undefined}>
      {top.length > 0 ? (
        <div className={s.paneTop}>
          {top}
          {showClose && <Key size="sm" icon={<XIcon />} aria-label="Close" title="Close (Esc)" onClick={onClose} />}
        </div>
      ) : (
        showClose && <Key className={s.close} size="sm" icon={<XIcon />} aria-label="Close" title="Close (Esc)" onClick={onClose} />
      )}
      <div ref={bodyRef} className={s.paneBody}>
        {body}
        {more && <SendMore />}
      </div>
      {docked.length > 0 && (
        <div ref={foot} className={s.paneFooter} data-main-keys="">
          {docked}
        </div>
      )}
    </div>
  )
}

/** A screen's headline (26 px) and its one line. `big`: a centred state's
    short title, as on board 08 ("Disconnected", 30 px) */
export function Head({ title, sub, aside, big = false }: { title: ReactNode; sub?: ReactNode; aside?: ReactNode; big?: boolean }) {
  return (
    <div className={s.head}>
      <div className={s.headText}>
        <h2 className={s.title} data-big={big ? '' : undefined}>
          {title}
        </h2>
        {sub && <p className={s.sub}>{sub}</p>}
      </div>
      {aside}
    </div>
  )
}

/** A centred state's icon tile: a white keycap (board 08). Done is the big
    navy tick with the backlight under it; danger draws its icon in red. */
export function StateTile({
  tone = 'neutral',
  children,
}: {
  tone?: 'neutral' | 'done' | 'send' | 'land' | 'danger'
  children: ReactNode
}) {
  const done = tone === 'done' || tone === 'send' || tone === 'land'
  return (
    <span className={s.stateTile} data-tone={done ? 'done' : tone} aria-hidden>
      {done && <span className={s.stateGlow} />}
      <span className={s.stateFace}>{children}</span>
    </span>
  )
}

/**
 * Pass actions primary-first. The main action sits on the right, as on the
 * boards (both systems); docked at the foot of a card the keys are large
 * and share the row.
 */
export function Actions({ children, leading, footnote }: { children: ReactNode; leading?: ReactNode; footnote?: ReactNode }) {
  const keys = Children.toArray(children)
  return (
    <div className={s.actions} data-footnote={footnote ? '' : undefined}>
      {leading}
      <div className={s.keys}>{keys.reverse()}</div>
      {footnote && <p className={s.footnote}>{footnote}</p>}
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

/** Black on the white tile: a folder, a PDF, an image, Word, Excel and
    PowerPoint (the owner's Send review), else a plain file */
const OFFICE_ICON = { word: FileDocIcon, excel: FileXlsIcon, powerpoint: FilePptIcon }

function itemIcon(item: Pick<FileItem, 'name' | 'kind'>, project = false) {
  if (project) return <FileCodeIcon weight="light" />
  if (item.kind === 'folder') return <FolderSimpleIcon weight="light" />
  if (item.name.toLowerCase().endsWith('.pdf')) return <FilePdfIcon weight="light" />
  if (isImageName(item.name)) return <ImageIcon weight="light" />
  const office = officeKind(item.name)
  if (office) {
    const Office = OFFICE_ICON[office]
    return <Office weight="light" />
  }
  return <FileIcon weight="light" />
}

/** A file's black glyph by its kind (History's rows use it too) */
export function FileGlyph({ item }: { item: Pick<FileItem, 'name' | 'kind'> }) {
  return itemIcon(item)
}

/** The small raised tile with a file or folder glyph; an image on the send
    list shows a small picture of itself once the core has made one */
export function ItemTile({ item, project = false, preview, ext = false }: { item: FileItem; project?: boolean; preview?: string; ext?: boolean }) {
  // The send list (Mission 09 §4): a file of another type shows a code or
  // text glyph and its extension ("HTML"); folders, PDFs, images and Office
  // files keep their own icons, images their picture
  const label = ext && !preview ? extLabel(item) : null
  return (
    <span className={s.itemTile} data-preview={preview ? '' : undefined} data-ext={label ? '' : undefined} aria-hidden>
      {preview ? (
        <img src={preview} alt="" className={s.itemPreview} draggable={false} />
      ) : label ? (
        <>
          {CODE_EXT.test(item.name) ? <FileCodeIcon weight="light" /> : <FileTextIcon weight="light" />}
          <span className={s.extLabel}>{label}</span>
        </>
      ) : (
        itemIcon(item, project)
      )}
    </span>
  )
}

/** Files that are code (the glyph `< >`) */
const CODE_EXT = /\.(html?|css|js|mjs|cjs|ts|tsx|jsx|json|xml|ya?ml|toml|py|rb|go|rs|java|kt|swift|c|cc|cpp|h|hpp|cs|php|sh|zsh|bat|ps1|sql|md)$/i

/** The extension a type tile shows, for files that have no icon of their own */
function extLabel(item: Pick<FileItem, 'name' | 'kind'>): string | null {
  if (item.kind === 'folder') return null
  const name = item.name.toLowerCase()
  if (name.endsWith('.pdf') || isImageName(name) || officeKind(name)) return null
  const dot = name.lastIndexOf('.')
  if (dot <= 0 || dot === name.length - 1) return null
  const e = name.slice(dot + 1)
  return e.length <= 4 ? e.toUpperCase() : null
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
  /** Paused: the item in flight stands still (Mission 08 §2.2) */
  still?: boolean
}

export function ItemList({ items, stack, dim, current, moving = 'Sending', still = false }: ItemListProps) {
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
              {stateOf(i) === 'done' ? <CheckIcon weight="bold" /> : stateOf(i) === 'active' ? still ? <PauseIcon weight="fill" /> : <Spinner size={13} /> : null}
              <span className="sr-only">{stateOf(i) === 'done' ? 'Done' : stateOf(i) === 'active' ? moving : 'Waiting'}</span>
            </span>
          )}
        </li>
      ))}
    </ul>
  )
}

/** Item list that follows the byte progress: done, in flight, queued */
export function LiveItemList({
  id,
  items,
  stack,
  moving,
  still,
}: {
  id: string
  items: FileItem[]
  stack?: string
  moving?: 'Sending' | 'Receiving'
  still?: boolean
}) {
  const current = useCurrentItem(id, items)
  return <ItemList items={items} stack={stack} current={current} moving={moving} still={still} />
}

/* ---- Transfer progress (motion values: updates without re-rendering) ------ */

/**
 * The transfer ring (board 03): the gradient arc fills with progress, the
 * real thinking orb inside it while files move (a still mark when nothing
 * does), the percentage under the orb.
 */
export function TransferRing({
  id,
  orb,
  paused = false,
  checking = false,
  stalled = false,
  small = false,
}: {
  id: string
  /** The orb's mood while files move */
  orb: OrbState
  /** Paused (the connection dropped, or the app closed): still */
  paused?: boolean
  /** Paused, and checking what already arrived before it continues */
  checking?: boolean
  /** Nothing has moved for 2 s */
  stalled?: boolean
  /** Paused and stopped screens: a smaller ring under their words */
  small?: boolean
}) {
  const { progress } = useLive(id)
  const gradient = `ring${useId().replace(/[^a-zA-Z0-9]/g, '')}`
  const percent = useTransform(progress, (p) => String(Math.floor(p * 100)))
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

  return (
    <div
      className={s.ring}
      data-small={small ? '' : undefined}
      role="progressbar"
      aria-label="Transfer progress"
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={announced}
    >
      <svg className={s.ringArt} viewBox="0 0 208 208" aria-hidden>
        <defs>
          <linearGradient id={gradient} x1="0" y1="0" x2="1" y2="1">
            <stop offset="0" stopColor="var(--ring-from)" />
            <stop offset="0.55" stopColor="var(--ring-mid)" />
            <stop offset="1" stopColor="var(--ring-to)" />
          </linearGradient>
        </defs>
        <circle className={s.ringTrack} cx="104" cy="104" r="92" />
        <motion.circle className={s.ringArc} cx="104" cy="104" r="92" stroke={`url(#${gradient})`} style={{ pathLength: progress }} />
      </svg>
      <span className={s.ringGlow} aria-hidden />
      <span className={s.ringCore} aria-hidden>
        {still ? (
          <span className={s.stillMark}>{paused ? <PauseIcon weight="fill" /> : <HourglassMediumIcon weight="regular" />}</span>
        ) : (
          <Orb state={orb} size={small ? 32 : 64} />
        )}
        <span className={s.percent}>
          <motion.span>{percent}</motion.span>
          <span className={s.percentUnit}>%</span>
        </span>
      </span>
    </div>
  )
}

/** "About 2 minutes" → "About 2 minutes left"; other words as they are */
const leftWords = (eta: string) => (/^About |^A few seconds/.test(eta) ? `${eta} left` : eta)

/**
 * The transfer's meter (Mission 08 §4.1: the old transfer layout in the new
 * style): the big percentage with the thinking orb beside it, the gradient
 * bar, and one stats line ("5.9 of 10 GB · 12 MB/s · About 2 minutes left").
 * Until the first bytes move it says "Sending…" or "Receiving…", never
 * "0 %" (§4.2). Paused or stalled: the orb stands still.
 */
export function TransferMeter({
  id,
  total,
  out,
  orb,
  paused = false,
  checking = false,
  stalled = false,
  peerName,
  link,
}: {
  id: string
  total: number
  out: boolean
  orb: OrbState
  paused?: boolean
  checking?: boolean
  stalled?: boolean
  peerName?: string
  link: Link
}) {
  const { progress, rate, eta } = useLive(id)
  const percent = useTransform(progress, (p) => String(Math.floor(p * 100)))
  const [started, setStarted] = useState(() => progress.get() > 0)
  // Coarse value for assistive tech; the visuals update every frame
  const [announced, setAnnounced] = useState(() => Math.floor(progress.get() * 10) * 10)
  const last = useRef(announced)
  useMotionValueEvent(progress, 'change', (p) => {
    if (p > 0 && !started) setStarted(true)
    const step = Math.floor(p * 10) * 10
    if (step !== last.current) {
      last.current = step
      setAnnounced(step)
    }
  })
  // The orb keeps pace with the transfer (Mission 08 §4.4)
  const [pace, setPace] = useState(() => orbSpeed(rate.get()))
  useMotionValueEvent(rate, 'change', (r) => {
    const next = orbSpeed(r)
    if (next !== pace) setPace(next)
  })
  const still = (paused && !checking) || stalled
  const waiting = paused ? (checking ? 'Checking what already arrived…' : 'Paused') : stalled ? `Waiting for ${peerName ?? 'the other computer'}…` : null
  const line = useTransform(() => {
    const done = ofTotal(progress.get() * total, total)
    if (waiting) return `${done} · ${waiting}`
    const r = rate.get()
    const speed = r > 0 ? formatSpeed(r) : overLinkCap[link]
    const left = leftWords(eta.get())
    return [done, speed, left].filter(Boolean).join(' · ')
  })
  return (
    <div
      className={s.meter}
      role="progressbar"
      aria-label={out ? 'Sending' : 'Receiving'}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={announced}
    >
      <div className={s.meterTop}>
        {started || paused ? (
          <span className={s.bigPercent}>
            <motion.span>{percent}</motion.span>
            <span className={s.bigUnit}>%</span>
          </span>
        ) : (
          <span className={s.bigWord}>{out ? 'Sending…' : 'Receiving…'}</span>
        )}
        <span className={s.meterOrb} aria-hidden>
          {still ? (
            <span className={s.stillMark} data-small="">
              {paused ? <PauseIcon weight="fill" /> : <HourglassMediumIcon weight="regular" />}
            </span>
          ) : (
            <Orb state={orb} size={64} speed={pace} />
          )}
        </span>
      </div>
      <div className={s.bar} aria-hidden>
        <motion.span className={s.barFill} style={{ scaleX: progress }} data-still={still ? '' : undefined} />
      </div>
      {/* Paused or checking: the title already says so; no line repeating it
          (the owner's rule: no busier than beta.1) */}
      {!paused && (
        <p className={s.statsLine}>
          <motion.span>{line}</motion.span>
          {/* Mission 10 §4: what the speed depends on, and a way to report a bad one */}
          {!waiting && <SpeedInfo link={link} />}
        </p>
      )}
    </div>
  )
}

/** Time left · Speed · Up next, in a sunken strip (board 03). Paused or
    waiting: what it's waiting for, never a number draining away. */
export function TransferStats({
  id,
  link,
  stalled = false,
  paused = false,
  checking = false,
  peerName,
  upNext,
}: {
  id: string
  link: Link
  stalled?: boolean
  paused?: boolean
  checking?: boolean
  /** Who it's waiting for when nothing moves */
  peerName?: string
  /** "2 files": what follows the item in flight (none: no column) */
  upNext?: string
}) {
  const { rate, eta } = useLive(id)
  // Speed and time left are already calm: the core decides (Mission 04 §1.2)
  const speed = useTransform(rate, (r) => (r > 0 ? `${formatSpeed(r)}` : overLinkCap[link]))
  const left = paused ? (checking ? 'Checking…' : 'Paused') : stalled ? (peerName ? `Waiting for ${peerName}…` : 'Waiting…') : null
  return (
    <dl className={s.stats}>
      <div className={s.stat}>
        <dt>Time left</dt>
        <dd>{left ?? <motion.span>{eta}</motion.span>}</dd>
      </div>
      {!left && (
        <div className={s.stat}>
          <dt>Speed</dt>
          <dd>
            <motion.span>{speed}</motion.span>
            <SpeedInfo link={link} />
          </dd>
        </div>
      )}
      {upNext && (
        <div className={s.stat}>
          <dt>Up next</dt>
          <dd>{upNext}</dd>
        </div>
      )}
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
const FIX_FIREWALL = 'ithmo:fix-firewall'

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

/** Six code boxes pressed into the card, 3 + 3 (board 05). Typing: the
    next box is white with a dark outline and a caret. */
export function CodeBoxes({ digits, caret, wrong, dim }: { digits: string; caret?: boolean; wrong?: boolean; dim?: boolean }) {
  const at = Math.min(digits.length, 5)
  return (
    <span className={s.codeBoxes} data-dim={dim ? '' : undefined} data-wrong={wrong ? '' : undefined} aria-hidden>
      {[0, 1, 2, 3, 4, 5].map((i) => (
        <span key={i} style={{ display: 'contents' }}>
          {i === 3 && <span className={s.codeDash} />}
          <span className={s.codeBox} data-active={caret && i === at && digits.length < 6 ? '' : undefined}>
            {digits[i] ?? (caret && i === at && digits.length < 6 ? <span className={s.caret} /> : null)}
          </span>
        </span>
      ))}
    </span>
  )
}

/** The six-digit pairing code to type on the other computer: the same boxes, filled */
export function PairCode({ code, dim }: { code: string; dim?: boolean }) {
  const digits = code.replace(/\D/g, '')
  return (
    <p className={s.code} aria-label={`Code ${digits.split('').join(' ')}`}>
      <CodeBoxes digits={digits} dim={dim} />
    </p>
  )
}

/** A group of rows under a small label (board 07): settings, the clipboard's lists */
export function Section({ title, aside, children }: { title: string; aside?: ReactNode; children: ReactNode }) {
  return (
    <section className={s.section}>
      <h3 className={s.sectionTitle}>
        <span>{title}</span>
        {aside && <span className={s.sectionAside}>{aside}</span>}
      </h3>
      {children}
    </section>
  )
}

/* ---- What goes next to a busy device (Mission 05 §1.5) ------------------- */

/** One line each (Mission 07 §4.2): "Next for Desk PC: 2 files" with ✕;
    kept through a quit, it waits for Continue */
export function NextList({ peer }: { peer?: string }) {
  const { world, dispatch } = usePortal()
  const items = world.next.filter((n) => !peer || n.peer === peer)
  if (!items.length) return null
  const nameOf = (id: string) => world.peers.find((p) => p.id === id)?.name ?? 'that computer'
  return (
    <ul className={s.nextList} aria-label="Next">
      {items.map((n) => {
        const what = n.names.length === 1 ? n.names[0] : plural(n.names.length, n.folders > 0 ? 'item' : 'file')
        return (
          <li key={n.id} className={s.nextRow}>
            <p className={s.nextText}>
              <strong>Next for {nameOf(n.peer)}:</strong> {what}
              {n.held && ' · waiting for you'}
            </p>
            {n.held && (
              <Key size="sm" variant="ink" onClick={() => dispatch({ type: 'continueNext', peer: n.peer })}>
                Resume
              </Key>
            )}
            <Key size="sm" icon={<XIcon />} aria-label={`Don’t send ${what}`} title="Don’t send" onClick={() => dispatch({ type: 'unqueueNext', id: n.id })} />
          </li>
        )
      })}
    </ul>
  )
}
