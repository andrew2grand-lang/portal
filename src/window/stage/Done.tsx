import { useEffect } from 'react'
import { motion } from 'motion/react'
import { ArrowClockwiseIcon, CheckIcon, CopyIcon, FileIcon, FolderOpenIcon, ImageIcon, InfoIcon, XIcon } from '@phosphor-icons/react'
import { FileArt } from '../../components/FileArt/FileArt'
import { FileName } from '../../components/FileName/FileName'
import { FolderArt } from '../../components/FolderArt/FolderArt'
import { AnswerKey } from '../../components/Key/AnswerKey'
import { Key } from '../../components/Key/Key'
import { formatBytes, plural } from '../../engine/format'
import { usePeer, usePortal, useReducedMotionPref } from '../../engine/context'
import type { FileItem, Session, TransferResult } from '../../engine/types'
import { isImageName, officeKind } from '../../engine/fileKinds'
import { stoppedWords } from '../../engine/report'
import { itemCount } from '../../engine/words'
import { easeOut } from '../../styles/motion'
import { useSide } from '../WindowContext'
import s from './Stage.module.css'
import { Actions, FileGlyph, Head, Pane, StateTile } from './parts'
import { useArrival } from './useArrival'
import { revealLabel, shortFolder } from './where'


/** Plain notes from the core (renames, skipped links, long paths), then
    which items they mean, one click away */
function Notes({ result, said }: { result?: TransferResult; said?: string }) {
  if (!result) return null
  const lists = [
    { key: 'skipped', label: `Show the ${plural(result.skipped, 'item')} left out`, items: result.skippedItems, total: result.skipped },
    { key: 'renamed', label: `Show the ${plural(result.renamed, 'changed name')}`, items: result.renamedItems, total: result.renamed },
  ].filter((l) => l.items.length > 0)
  // Each thing said once (review 08 round 2): a note that a "Show the…" row
  // already says goes, and so does reassurance on success
  const notes = result.notes.filter(
    (n) =>
      !(lists.some((l) => l.key === 'skipped') && /left out/.test(n)) &&
      !(lists.some((l) => l.key === 'renamed') && /names? changed/.test(n)) &&
      !/^Continued after/.test(n),
  )
  if (!notes.length && !lists.length && !said) return null
  return (
    <>
      {(notes.length > 0 || said) && (
        <ul className={s.notes}>
          {said && (
            <li role="status">
              <InfoIcon aria-hidden />
              {said}
            </li>
          )}
          {notes.map((n) => (
            <li key={n}>
              <InfoIcon aria-hidden />
              {n}
            </li>
          ))}
        </ul>
      )}
      {lists.map((l) => (
        <details key={l.key} className={s.which}>
          <summary>{l.label}</summary>
          <ul>
            {l.items.map((i) => (
              <li key={i.path}>
                <span className={s.whichPath}>{i.path}</span>
                <span className={s.whichWhy}>{i.why}</span>
              </li>
            ))}
            {l.total > l.items.length && <li className={s.whichWhy}>…and {l.total - l.items.length} more</li>}
          </ul>
        </details>
      ))}
    </>
  )
}

/** "big10g.bin", "Site photos", "3 files", "3 items": what was delivered, all of the send */
function deliveredWhat(p: Session['payload']): string {
  const count = itemCount(p)
  if (count === 1) return p.items[0].name
  // (of what went before these only the number is known)
  return p.before || p.items.some((i) => i.kind === 'folder') ? `${count} items` : `${count} files`
}

/** "PDF", "DWG", "JPG": a file's type on its card (short extensions only) */
function typeLabel(name: string): string | undefined {
  const dot = name.lastIndexOf('.')
  const ext = dot > 0 ? name.slice(dot + 1) : ''
  return ext && ext.length <= 4 ? ext.toUpperCase() : undefined
}

/** What was delivered, drawn in one piece: a page with its type's glyph and letters (PDF; Word,
    Excel and PowerPoint by their own icons), or a folder. An image's page stands in until its
    picture is ready. */
function DocCard({ item }: { item: FileItem }) {
  if (item.kind === 'folder')
    return (
      <span className={s.docCard} data-folder="">
        <FolderArt className={s.docArt} />
      </span>
    )
  const office = officeKind(item.name)
  const label = office ? undefined : typeLabel(item.name)
  return (
    <span className={s.docCard}>
      <FileArt className={s.docArt} />
      <span className={s.docSheet} data-office={office ? '' : undefined}>
        {office ? <FileGlyph item={item} /> : isImageName(item.name) ? <ImageIcon weight="light" /> : <FileIcon weight="light" />}
        {label && <span className={s.docLabel}>{label}</span>}
      </span>
    </span>
  )
}

/** The success screen's one object (the owner's option A): what went, a
    round dark tick on its corner, the soft light under it. An image is its
    own picture once the core has made it (never holding up the finish);
    its page stands there till then, and the words under it don't move when
    the one takes the other's place. Several items are the first one's card
    with cards stacked behind. */
function SuccessHero({ p, r }: { p: Session['payload']; r?: TransferResult }) {
  const { world, dispatch } = usePortal()
  const reduced = useReducedMotionPref()
  const first = p.items[0]
  const image = first?.kind === 'file' && isImageName(first.name)
  const path = image ? r?.revealPath : undefined
  useEffect(() => {
    if (path) dispatch({ type: 'preview', path })
  }, [path, dispatch])
  const picture = path ? world.previews[path] : undefined
  const { shows, onLoad, onAnimationEnd } = useArrival(picture)
  // The picture is another size than the page: the light under it and the tick on its corner go along
  const along = { layoutDependency: shows === 'page', transition: { duration: 0.2, ease: easeOut } }
  const behind = Array.from({ length: Math.min(itemCount(p) - 1, 2) }, (_, i) => <span key={i} className={s.successBehind} data-n={i + 1} />)
  return (
    <span className={s.success} data-image={image ? '' : undefined} aria-hidden>
      <motion.span className={s.successLight} layout={!reduced} {...along}>
        <span className={s.successGlow} />
      </motion.span>
      <span className={s.successFront} data-picture={picture ? shows : undefined}>
        {shows !== 'picture' && (
          <span className={s.successDrawing}>
            {behind}
            <DocCard item={first ?? { name: 'files', kind: 'folder', bytes: p.totalBytes }} />
          </span>
        )}
        {picture && (
          <span className={s.successPicture} onAnimationEnd={onAnimationEnd}>
            {behind}
            <span className={s.successPhoto}>
              <img src={picture} alt="" draggable={false} onLoad={onLoad} />
            </span>
          </span>
        )}
        <motion.span className={s.successCorner} layout={reduced ? false : 'position'} {...along}>
          <span className={s.successBadge}>
            <CheckIcon weight="bold" />
          </span>
        </motion.span>
      </span>
    </span>
  )
}

/** The moment's words: the big "Received" or "Sent", what (one line), then
    its size, who, and where it was saved */
function SuccessWords({ word, p, line }: { word: string; p: Session['payload']; line: string }) {
  const what = deliveredWhat(p)
  return (
    <div className={s.successWords}>
      <h2 className={s.title} data-big="">
        {word}
      </h2>
      {itemCount(p) === 1 ? <FileName name={what} className={s.successName} before={9} /> : <span className={s.successName}>{what}</span>}
      <p className={s.successLine}>{line}</p>
    </div>
  )
}

/** Receiver: the delivery landed (the owner's option A): the object, then
    "Received", the name and where it was saved; Show in Finder / File
    Explorer, Open (safe types only), Copy, Done. Items left out are said here. */
export function DoneInView({ session }: { session: Session }) {
  const side = useSide()
  const { world, dispatch } = usePortal()
  const from = usePeer(session.peer)
  const p = session.payload
  const r = session.result
  const where = shortFolder(r?.savedTo, side)
  const copied = world.copied?.id === session.id ? world.copied : undefined
  return (
    <Pane>
      <div className={s.moment}>
        <SuccessHero p={p} r={r} />
        <SuccessWords word="Received" p={p} line={`${formatBytes(p.totalBytes)} from ${from.name} · saved in ${where}`} />
      </div>
      <Notes result={r} said={copied?.said} />
      <Actions>
        <Key variant="ink" lit icon={<FolderOpenIcon />} onClick={() => dispatch({ type: 'reveal', path: r?.revealPath ?? r?.savedTo })}>
          {revealLabel[side]}
        </Key>
        {r?.openPath && <Key onClick={() => dispatch({ type: 'openFile', path: r.openPath! })}>Open</Key>}
        <AnswerKey done={!!copied?.fresh} said="Copied" icon={<CopyIcon />} onClick={() => dispatch({ type: 'copyReceived', id: session.id })}>
          Copy
        </AnswerKey>
        <Key onClick={() => dispatch({ type: 'dismiss', id: session.id })}>Done</Key>
      </Actions>
    </Pane>
  )
}

/** Sender: delivered (the same moment as the receiver's): the object,
    "Sent", the name, its size and to whom; Done */
export function DoneOutView({ session }: { session: Session }) {
  const { dispatch } = usePortal()
  const peer = usePeer(session.peer)
  const p = session.payload
  const r = session.result
  return (
    <Pane>
      <div className={s.moment}>
        <SuccessHero p={p} r={r} />
        <SuccessWords word="Sent" p={p} line={`${formatBytes(p.totalBytes)} to ${peer.name}`} />
      </div>
      <Notes result={r} />
      <Actions>
        <Key variant="ink" lit onClick={() => dispatch({ type: 'dismiss', id: session.id })}>
          Done
        </Key>
      </Actions>
    </Pane>
  )
}

/** Sender: the other side said no */
export function DeclinedView({ session }: { session: Session }) {
  const { world, dispatch } = usePortal()
  const peer = usePeer(session.peer)
  return (
    <Pane align="center">
      <StateTile>
        <XIcon />
      </StateTile>
      <Head title={`${peer.name} declined`} sub={`Nothing was sent. Everything is still on ${world.me.self}.`} />
      <Actions>
        <Key variant="ink" lit onClick={() => dispatch({ type: 'dismiss', id: session.id })}>
          OK
        </Key>
      </Actions>
    </Pane>
  )
}

/** Either side: the transfer stopped (cancelled, disk full, damaged). The
    sender can send the same items again without picking them again. */
export function FailedView({ session }: { session: Session }) {
  const { dispatch } = usePortal()
  const peer = usePeer(session.peer)
  const again = session.canSendAgain && session.direction === 'out'
  return (
    <Pane align="center">
      <StateTile tone={session.cancelled ? 'neutral' : 'danger'}>
        <XIcon />
      </StateTile>
      <Head
        big
        title={session.cancelledBy ? `Cancelled by ${session.cancelledBy}` : session.cancelled ? 'Cancelled' : 'Transfer stopped'}
        sub={(session.cancelledBy ? session.failure?.replace(`Cancelled by ${session.cancelledBy}. `, '') : session.failure) ?? 'Nothing was saved.'}
      />
      <Actions>
        {again && (
          <Key variant="ink" lit icon={<ArrowClockwiseIcon />} onClick={() => dispatch({ type: 'sendAgain', id: session.id })}>
            Send again
          </Key>
        )}
        <Key variant={again ? 'plain' : 'ink'} lit={!again} onClick={() => dispatch({ type: 'dismiss', id: session.id })}>
          OK
        </Key>
      </Actions>
      {/* Mission 11 §11.2. Not after a cancel: somebody wanted that */}
      {!session.cancelled && (
        <button type="button" className={s.quietLink} onClick={() => dispatch({ type: 'openReport', about: stoppedWords({ direction: session.direction, name: peer.name, failure: session.failure }) })}>
          Report a problem
        </button>
      )}
    </Pane>
  )
}
