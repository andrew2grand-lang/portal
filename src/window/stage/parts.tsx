import { Children, isValidElement, useContext, useEffect, useLayoutEffect, useRef, useState } from 'react'
import type { ReactNode } from 'react'
import {
  CheckIcon,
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
  ImageIcon,
  XIcon,
} from '@phosphor-icons/react'
import { FileName } from '../../components/FileName/FileName'
import { Key } from '../../components/Key/Key'
import { Spinner } from '../../components/Spinner/Spinner'
import { plural } from '../../engine/format'
import { isImageName, officeKind } from '../../engine/fileKinds'
import { composing } from '../../engine/composing'
import { usePortal } from '../../engine/context'
import type { DeviceId } from '../../engine/ids'
import type { CheckStatus, DoctorCheck, FileItem } from '../../engine/types'
import { itemSize } from '../../engine/words'
import { KeptContext } from './KeptContext'
import { Rows } from './Rows'
import s from './Stage.module.css'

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
  const kept = useContext(KeptContext)
  useEffect(() => {
    if (!onClose || kept) return
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && !e.defaultPrevented && !composing(e)) onClose()
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [onClose, kept])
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
      {/* (a panel's list can be scrolled out from under a note: window/useFreeSpot.ts) */}
      <div ref={bodyRef} className={s.paneBody} data-note-room={onClose && align === 'start' ? '' : undefined}>
        {body}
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

function itemIcon(item: Pick<FileItem, 'name' | 'kind'>) {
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
export function ItemTile({ item, preview, ext = false }: { item: FileItem; preview?: string; ext?: boolean }) {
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
        itemIcon(item)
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

/** More than this many rows are drawn as they come into view (Rows.tsx), in a box that scrolls by itself */
const LONG = 24

/** Items that stand still: what's offered, what can't go. (What's on its way: TransferItems.tsx) */
export function ItemList({ items, dim }: { items: FileItem[]; dim?: boolean }) {
  const row = (item: FileItem) => (
    <>
      <ItemTile item={item} />
      <FileName name={item.name} className={s.itemName} />
      <span className={s.itemMeta}>{itemSize(item)}</span>
    </>
  )
  if (items.length > LONG)
    return (
      <div className={s.items} data-long="" data-dim={dim ? '' : undefined}>
        <Rows items={items} label={plural(items.length, 'item')}>
          {row}
        </Rows>
      </div>
    )
  return (
    <ul className={s.items} data-dim={dim ? '' : undefined}>
      {/* (by its place: two from two folders can have one name) */}
      {items.map((item, i) => (
        <li key={i} className={s.item}>
          {row(item)}
        </li>
      ))}
    </ul>
  )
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

/** One line each (Mission 07 §4.2): "Next for Desk PC: 2 files" with ✕ */
export function NextList({ peer }: { peer?: DeviceId }) {
  const { world, dispatch } = usePortal()
  const items = world.next.filter((n) => !peer || n.peer === peer)
  if (!items.length) return null
  const nameOf = (id: DeviceId) => world.peers.find((p) => p.id === id)?.name ?? 'that computer'
  return (
    <ul className={s.nextList} aria-label="Next">
      {items.map((n) => {
        const what = n.names.length === 1 ? n.names[0] : plural(n.names.length, n.folders > 0 ? 'item' : 'file')
        return (
          <li key={n.id} className={s.nextRow}>
            <p className={s.nextText}>
              <strong>Next for {nameOf(n.peer)}:</strong> {what}
            </p>
            <Key size="sm" icon={<XIcon />} aria-label={`Don’t send ${what}`} title="Don’t send" onClick={() => dispatch({ type: 'unqueueNext', id: n.id })} />
          </li>
        )
      })}
    </ul>
  )
}
