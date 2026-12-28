import { useEffect, useRef, useState } from 'react'
import type { ReactNode } from 'react'
import { motion } from 'motion/react'
import { ArrowClockwiseIcon, CheckIcon, CopyIcon, FileIcon, FolderOpenIcon, ImageIcon, WarningIcon, XIcon } from '@phosphor-icons/react'
import { FileArt } from '../../components/FileArt/FileArt'
import { FileName } from '../../components/FileName/FileName'
import { FolderArt } from '../../components/FolderArt/FolderArt'
import { AnswerKey } from '../../components/Key/AnswerKey'
import { Key } from '../../components/Key/Key'
import { opensSheet } from '../../components/Sheet/opensSheet'
import { formatBytes } from '../../engine/format'
import { usePeer, usePortal, useReducedMotionPref } from '../../engine/context'
import type { FileItem, Missed, Session, TransferResult } from '../../engine/types'
import { isImageName, officeKind } from '../../engine/fileKinds'
import { stoppedWords } from '../../engine/report'
import { itemCount } from '../../engine/words'
import { easeOut } from '../../styles/motion'
import { SHORT_CARD, useShort } from '../useShort'
import { useSide } from '../WindowContext'
import { DoneNotes } from './DoneNotes'
import { MissedList } from './Missed'
import s from './Stage.module.css'
import { WhereAsk } from './WhereAsk'
import { Actions, FileGlyph, Head, Pane, StateTile } from './parts'
import { useArrival } from './useArrival'
import { inFull, only, useRoom } from './useRoom'
import { revealLabel, shortFolder } from './where'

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

/** Its sizes: as large as fits over the words, or none at all. With a question under them,
    or what didn't go (`asks`), everything moves closer before it goes (`snug`), and once more after (`close`), and at
    last the choice is small rows (`tight`); those at once in a short window (Mission 11 §9). */
const SIZES = ['large', 'small', 'compact', 'smallest', 'none']
const SIZES_ASKED = ['large', 'small', 'compact', 'smallest', 'snug', 'none', 'close', 'tight']
const SHORT_ASKED = ['tight']
const theBody = (hero: HTMLElement) => hero.parentElement ?? hero
const nothingScrolls = (hero: HTMLElement) => theBody(hero).scrollHeight <= theBody(hero).clientHeight + 1
const everythingBeside = (hero: HTMLElement) => [theBody(hero), ...[...theBody(hero).children].filter((x) => x !== hero)]

/** The success screen's one object (the owner's option A): what went, a
    round dark tick on its corner, the soft light under it. An image is its
    own picture once the core has made it (never holding up the finish);
    its page stands there till then, and the words under it don't move when
    the one takes the other's place. Several items are the first one's card
    with cards stacked behind. Pressed, it opens (`open`: one safe file). */
function SuccessHero({ p, r, open, asks }: { p: Session['payload']; r?: TransferResult; open?: () => void; asks?: boolean }) {
  const { world, dispatch } = usePortal()
  const reduced = useReducedMotionPref()
  const short = useShort(SHORT_CARD)
  const hero = useRef<HTMLDivElement>(null)
  useRoom(hero, !asks ? SIZES : short ? SHORT_ASKED : SIZES_ASKED, nothingScrolls, everythingBeside, theBody)
  // The one that both computers show; its picture once it's known to be more than a few pixels (Mission 12 §20)
  const first = p.items.find((i) => i.name === r?.cover) ?? p.items[0]
  const image = first?.kind === 'file' && isImageName(first.name)
  const path = image && r?.picture ? r.firstPath : undefined
  // Moved to another folder since, it's still the same picture
  const [from, setFrom] = useState(path)
  if (path !== from && !(from && world.previews[from])) setFrom(path)
  useEffect(() => {
    if (from) dispatch({ type: 'preview', path: from })
  }, [from, dispatch])
  const picture = from ? world.previews[from] : undefined
  const { shows, onLoad, onAnimationEnd } = useArrival(picture)
  // The picture is another size than the page: the light under it and the tick on its corner go along
  const along = { layoutDependency: shows === 'page', transition: { duration: 0.2, ease: easeOut } }
  const behind = Array.from({ length: Math.min(itemCount(p) - 1, 2) }, (_, i) => <span key={i} className={s.successBehind} data-n={i + 1} />)
  const drawn = (
    <>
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
    </>
  )
  return (
    <div ref={hero} className={s.hero} data-hero="">
      {open ? (
        <button type="button" className={s.success} data-image={image ? '' : undefined} title="Open" aria-label={`Open ${first?.name ?? 'it'}`} onClick={open}>
          {drawn}
        </button>
      ) : (
        <span className={s.success} data-image={image ? '' : undefined} aria-hidden>
          {drawn}
        </span>
      )}
    </div>
  )
}

/** The moment's words: the big "Received" or "Sent", what (one line), then
    its size, who, and where it was saved. The name opens the file as its picture
    does: that isn't drawn where there's no room for it. */
function SuccessWords({ word, p, open, children }: { word: string; p: Session['payload']; open?: () => void; children: ReactNode }) {
  const what = deliveredWhat(p)
  const name = itemCount(p) === 1 ? <FileName name={what} className={s.successName} before={9} /> : <span className={s.successName}>{what}</span>
  return (
    <div className={s.successWords}>
      <h2 className={s.title} data-big="">
        {word}
      </h2>
      {open ? (
        <button type="button" className={s.successOpen} aria-label={`Open ${what}`} onClick={open}>
          {name}
        </button>
      ) : (
        name
      )}
      {children}
    </div>
  )
}

/** What there is of it: all, or only what went (Mission 12 §37) */
const bytesOf = ({ payload, result, missed }: Session) => (missed && result ? result.bytes : payload.totalBytes)

/** "Sent", or "Sent 25 of 27". (An empty folder went, and the only file didn't: no "Sent 0 of 1") */
const counted = (word: string, missed?: Missed) => (missed && missed.of > missed.files ? `${word} ${missed.of - missed.files} of ${missed.of}` : word)

/** "1.2 GB from Desk PC · saved in sam/Downloads". With a question under it it's one line
    whatever is chosen: only its words change, and nothing moves under the pointer. Where they're
    saved comes first: without room for both it's only that. */
function SavedLine({ session }: { session: Session }) {
  const side = useSide()
  const line = useRef<HTMLParagraphElement>(null)
  useRoom(line, ['all', 'where'], inFull, only)
  const { name } = usePeer(session.peer)
  const ask = session.putAway
  const at = session.result?.savedTo
  const from = `${formatBytes(bytesOf(session))} from ${name}`
  if (!ask)
    return (
      <p className={s.successLine}>
        {from} · saved in <span title={at}>{shortFolder(at, side)}</span>
      </p>
    )
  return (
    <p ref={line} className={s.successLine} data-asks={ask.many ? 'many' : 'first'}>
      <span className={s.lineFrom} data-ellipsis="">
        {from}
      </span>
      <span className={s.lineDot}> · </span>
      <span className={s.lineSaved}>saved in </span>
      <FileName name={shortFolder(at, side)} title={at} before={8} className={s.linePath} />
    </p>
  )
}

const oneRow = (key: HTMLElement) => {
  const row = key.parentElement
  return !row || (row.lastElementChild as HTMLElement).offsetTop === (row.firstElementChild as HTMLElement).offsetTop
}
const theRow = (key: HTMLElement) => (key.parentElement ? [key.parentElement] : [])

/** "Show in Finder", or only "Show" where that would take a second row of keys */
function ShowKey({ path }: { path?: string }) {
  const side = useSide()
  const { dispatch } = usePortal()
  const key = useRef<HTMLButtonElement>(null)
  useRoom(key, ['long', 'short'], oneRow, theRow)
  return (
    <Key ref={key} variant="ink" lit icon={<FolderOpenIcon />} aria-label={revealLabel[side]} onClick={() => dispatch({ type: 'reveal', path })}>
      <span className={s.showLong}>{revealLabel[side]}</span>
      <span className={s.showShort}>Show</span>
    </Key>
  )
}

/** Receiver: the delivery landed: the object, which opens it (safe types
    only), "Received", the name and where it was saved, what there is to say
    or to ask about it; Done, Copy, Show in Finder / File Explorer (Mission 11 §4). */
export function DoneInView({ session }: { session: Session }) {
  const { world, dispatch } = usePortal()
  const p = session.payload
  const r = session.result
  const ask = session.putAway
  const copied = world.copied?.id === session.id ? world.copied : undefined
  const path = r?.openPath
  const open = path ? () => dispatch({ type: 'openFile', path }) : undefined
  return (
    <Pane>
      <SuccessHero key={session.id} p={p} r={r} open={open} asks={!!ask || !!session.missed} />
      <SuccessWords word={counted('Received', session.missed)} p={p} open={open}>
        <SavedLine session={session} />
      </SuccessWords>
      {session.missed && <MissedList missed={session.missed} came line={!!ask} />}
      <DoneNotes result={r} said={copied?.said} />
      {ask && <WhereAsk id={session.id} ask={ask} what={deliveredWhat(p)} />}
      <Actions>
        <ShowKey path={r?.revealPath ?? r?.savedTo} />
        <AnswerKey done={!!copied?.fresh} said="Copied" icon={<CopyIcon />} onClick={() => dispatch({ type: 'copyReceived', id: session.id })}>
          Copy
        </AnswerKey>
        {/* (Done without choosing is an answer too: it isn't asked again) */}
        <Key onClick={() => dispatch({ type: 'dismiss', id: session.id, asked: ask && !ask.many && !ask.answered })}>Done</Key>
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
      <SuccessHero key={session.id} p={p} r={r} asks={!!session.missed} />
      <SuccessWords word={counted('Sent', session.missed)} p={p}>
        <p className={s.successLine}>
          {formatBytes(bytesOf(session))} to {peer.name}
        </p>
      </SuccessWords>
      {session.missed && <MissedList missed={session.missed} came={false} />}
      <DoneNotes result={r} />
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

/** Either side: the transfer stopped (cancelled, disk full, damaged), or none of it went
    (Mission 12 §37). The sender can send the same items again without picking them again. */
export function FailedView({ session }: { session: Session }) {
  const { dispatch } = usePortal()
  const peer = usePeer(session.peer)
  const out = session.direction === 'out'
  const again = session.canSendAgain && out
  const none = session.missed
  return (
    <Pane align="center">
      <StateTile tone={session.cancelled ? 'neutral' : 'danger'}>
        {none ? <WarningIcon /> : <XIcon />}
      </StateTile>
      <Head
        big
        title={none ? (out ? 'Nothing was sent' : 'Nothing arrived') : session.cancelledBy ? `Cancelled by ${session.cancelledBy}` : session.cancelled ? 'Cancelled' : 'Transfer stopped'}
        sub={(session.cancelledBy ? session.failure?.replace(`Cancelled by ${session.cancelledBy}. `, '') : session.failure) ?? 'Nothing was saved.'}
      />
      {none && <MissedList missed={none} came={!out} said />}
      <Actions>
        {again && (
          <Key variant="ink" lit icon={<ArrowClockwiseIcon />} onClick={() => dispatch({ type: 'sendAgain', id: session.id })}>
            {none ? 'Try again' : 'Send again'}
          </Key>
        )}
        <Key variant={again ? 'plain' : 'ink'} lit={!again} onClick={() => dispatch({ type: 'dismiss', id: session.id })}>
          OK
        </Key>
      </Actions>
      {/* Mission 11 §11.2. Not after a cancel: somebody wanted that */}
      {!session.cancelled && (
        <button type="button" className={s.quietLink} onClick={opensSheet(() => dispatch({ type: 'openReport', about: stoppedWords({ direction: session.direction, name: peer.name, failure: session.failure }) }))}>
          Report a problem
        </button>
      )}
    </Pane>
  )
}
