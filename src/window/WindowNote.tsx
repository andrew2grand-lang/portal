/* Every message of the window's (Mission 11 §7.2, ref 05; Mission 12, item 33): what failed or needs a decision, and
   good news. What happened, one or two lines about it, at most two keys and a ×. One at a time; the next waits, and is
   counted. With a key on it it stays until it's dealt with or closed; without, for some seconds. It stands over the
   lower part of the card, in the middle, at every size, never in the foot's row. It never takes the focus and never lies over
   a main key (useFreeSpot.ts). What it says: engine/noteWords.ts, and the core (core/messages.ts).
   A first-time tip (Tip.tsx) stands in the same place, when there's nothing to say. */
import { useId, useLayoutEffect, useRef } from 'react'
import type { KeyboardEvent } from 'react'
import { AnimatePresence, motion } from 'motion/react'
import { CheckCircleIcon, DesktopIcon, FileIcon, FolderSimpleIcon, ImageIcon, LaptopIcon, LockSimpleIcon, WarningIcon, XIcon } from '@phosphor-icons/react'
import { FileName } from '../components/FileName/FileName'
import { Key } from '../components/Key/Key'
import { usePortal, useReducedMotionPref } from '../engine/context'
import { noteShown, waiting } from '../engine/notes'
import type { Note, NoteIcon } from '../engine/types'
import { stageKey } from '../engine/views'
import { floats } from '../styles/motion'
import { useClock, useFocusBack } from './floating'
import { Tip, useTip } from './Tip'
import { useFreeSpot } from './useFreeSpot'
import s from './WindowNote.module.css'

/** One that only says something goes by itself after this long (ms); good news a little sooner */
const STAYS = 8000
const GOOD_STAYS = 6000

const ICONS: Record<NoteIcon, typeof XIcon> = {
  lock: LockSimpleIcon,
  ok: CheckCircleIcon,
  warn: WarningIcon,
  photo: ImageIcon,
  file: FileIcon,
  folder: FolderSimpleIcon,
  laptop: LaptopIcon,
  desktop: DesktopIcon,
}

/** `onChoose`: opens the choice of computers for the clipboard */
export function WindowNote({ onChoose }: { onChoose?: () => void }) {
  const { world } = usePortal()
  const note = noteShown(world.notes, world)
  const host = useRef<HTMLDivElement>(null)
  const { tip, close } = useTip()
  const { seat, hidden, settle } = useFreeSpot(host, note?.id ?? tip?.id ?? null, stageKey(world), !note && tip?.id === 'send')
  return (
    <div ref={host} className={s.host}>
      {/* The one that's there has gone before the next comes: never two, and none slides */}
      <AnimatePresence mode="wait" initial={false}>
        {note && !hidden && <Card key={`${note.id}-${seat}`} note={note} more={waiting(world.notes, world)} settle={settle} />}
        {!note && tip && !hidden && <Tip key={`${tip.id}-${seat}`} tip={tip} close={close} onKey={() => onChoose?.()} settle={settle} />}
      </AnimatePresence>
    </div>
  )
}

function Card({ note, more, settle }: { note: Note; more: number; settle: (el: HTMLElement) => void }) {
  const { dispatch } = usePortal()
  const reduced = useReducedMotionPref()
  const id = useId()
  const card = useRef<HTMLElement>(null)
  useLayoutEffect(() => {
    if (card.current) settle(card.current)
  }, [settle])
  const close = () => dispatch({ type: 'noteClose', id: note.id })
  const { hold, letGo } = useClock(note.keys.length > 0 ? null : note.kind === 'said' ? GOOD_STAYS : STAYS, close)
  const focus = useFocusBack(card)
  // Esc closes it only when the focus is in it: anywhere else it means something else
  const onKeyDown = (e: KeyboardEvent) => {
    if (e.key !== 'Escape') return
    e.preventDefault()
    e.stopPropagation()
    close()
  }
  const Icon = ICONS[note.icon]
  const { name, words } = note.title
  return (
    <motion.section
      ref={card}
      className={s.note}
      aria-labelledby={`${id}-title`}
      data-note={note.kind}
      data-note-kind="note"
      {...floats(reduced)}
      onKeyDown={onKeyDown}
      onFocus={focus.came}
      onPointerEnter={hold}
      onPointerLeave={letGo}
    >
      <span className={s.icon} data-icon={note.icon} aria-hidden>
        <Icon weight={note.icon === 'ok' ? 'fill' : 'regular'} />
      </span>
      <div className={s.words} role={note.failed ? 'alert' : 'status'}>
        <p id={`${id}-title`} className={s.title} data-named={name ? '' : undefined} data-note-title="">
          {name ? (
            <>
              <FileName name={name} /> <span>{words}</span>
            </>
          ) : (
            words
          )}
        </p>
        {note.line && (
          <p className={s.line} data-note-line="">
            {note.line}
          </p>
        )}
      </div>
      {(note.keys.length > 0 || more > 0) && (
        <div className={s.foot}>
          {note.keys.length > 0 && (
            <div className={s.keys} data-note-keys="">
              {note.keys.map((k, i) => (
                // (while the answer is on its way another press does nothing: the key keeps the focus)
                <Key key={k.label} size="sm" variant={k.main ? 'ink' : 'plain'} aria-disabled={note.busy || undefined} onClick={() => dispatch({ type: 'noteKey', id: note.id, key: i })}>
                  {k.label}
                </Key>
              ))}
            </div>
          )}
          {more > 0 && (
            <span className={s.more} data-note-more="">
              {more} more
            </span>
          )}
        </div>
      )}
      {/* (drawn in the corner; by Tab after the keys) */}
      <button type="button" className={s.close} aria-label="Dismiss" title="Dismiss" onClick={close}>
        <XIcon aria-hidden />
      </button>
    </motion.section>
  )
}
