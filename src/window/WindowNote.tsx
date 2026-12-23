/* What failed or needs a decision, in a note over the window's foot (Mission 11 §7.2, ref 05): what happened, one
   or two lines about it, at most two keys and a ×. One at a time; the next waits, and is counted. With a key on it
   it stays until it's dealt with or closed; without, for eight seconds. It never takes the focus and never lies over
   a main key (useFreeSpot.ts). What it says: engine/noteWords.ts, and the core (core/messages.ts). */
import { useCallback, useEffect, useId, useLayoutEffect, useRef } from 'react'
import type { FocusEvent, KeyboardEvent, RefObject } from 'react'
import { AnimatePresence, motion } from 'motion/react'
import { CheckCircleIcon, DesktopIcon, FileIcon, FolderSimpleIcon, ImageIcon, LaptopIcon, LockSimpleIcon, WarningIcon, XIcon } from '@phosphor-icons/react'
import { FileName } from '../components/FileName/FileName'
import { Key } from '../components/Key/Key'
import { usePortal, useReducedMotionPref } from '../engine/context'
import { noteShown, waiting } from '../engine/notes'
import type { Note, NoteIcon } from '../engine/types'
import { stageKey } from '../engine/views'
import { floats } from '../styles/motion'
import { useFreeSpot } from './useFreeSpot'
import s from './WindowNote.module.css'

/** One that only says something goes by itself after this long (ms); at least this long after the pointer left it */
const STAYS = 8000
const AFTER_POINTER = 2000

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

export function WindowNote() {
  const { world } = usePortal()
  const note = noteShown(world.notes, world)
  const host = useRef<HTMLDivElement>(null)
  const { seat, hidden, settle } = useFreeSpot(host, note?.id ?? null, stageKey(world))
  return (
    <div ref={host} className={s.host}>
      {/* The one that's there has gone before the next comes: never two, and none slides */}
      <AnimatePresence mode="wait" initial={false}>
        {note && !hidden && <Card key={`${note.id}-${seat}`} note={note} more={waiting(world.notes, world)} settle={settle} />}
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
  const { hold, letGo } = useClock(note.keys.length === 0, close)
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

/** Its time, when it has one (`runs`). It stands still while the pointer is on it, also when the pointer was there
    before: somebody has just pressed its key, and reads what came of it */
function useClock(runs: boolean, over: () => void) {
  const end = useRef(over)
  useEffect(() => {
    end.current = over
  })
  const [timer, until, on] = [useRef(0), useRef(0), useRef(false)]
  const go = useCallback(() => {
    window.clearTimeout(timer.current)
    if (!on.current) timer.current = window.setTimeout(() => end.current(), Math.max(0, until.current - Date.now()))
  }, [timer, until, on])
  useEffect(() => {
    if (!runs) return
    until.current = Date.now() + STAYS
    go()
    return () => window.clearTimeout(timer.current)
  }, [runs, go, timer, until])
  return {
    hold: () => {
      on.current = true
      window.clearTimeout(timer.current)
    },
    letGo: () => {
      on.current = false
      until.current = Math.max(until.current, Date.now() + AFTER_POINTER)
      if (runs) go()
    },
  }
}

/** When it goes while the focus is in it, the focus goes back to where it came from */
function useFocusBack(card: RefObject<HTMLElement | null>) {
  const before = useRef<Element | null>(null)
  useLayoutEffect(() => {
    const el = card.current
    return () => {
      if (el?.contains(document.activeElement)) (before.current as HTMLElement | null)?.focus?.({ preventScroll: true })
    }
  }, [card])
  return {
    came: (e: FocusEvent) => {
      if (e.relatedTarget && !e.currentTarget.contains(e.relatedTarget)) before.current = e.relatedTarget
    },
  }
}
