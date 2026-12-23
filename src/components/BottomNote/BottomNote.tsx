/* One small pop-up at the bottom of the window (Mission 10 §2 and §3.2): a
   first-time tip, or "Not shared" when a private app's copy wasn't sent. It
   dims nothing, blocks nothing and never takes the keyboard. At most one at a
   time: the newest replaces the one showing. It closes on ×, on any action
   in the window, or after its time. The same look for both (refs/03). */
import { LightbulbIcon, LockSimpleIcon, XIcon } from '@phosphor-icons/react'
import { AnimatePresence, motion, useReducedMotionConfig } from 'motion/react'
import { createContext, useCallback, useContext, useEffect, useMemo, useState } from 'react'
import type { ReactNode } from 'react'
import { easeOut } from '../../styles/motion'
import s from './BottomNote.module.css'

export interface NoteSpec {
  /** Replaces the note showing with this key too (the same tip again) */
  key: string
  /** The icon and what counts as "a tip" when a screen changes */
  kind: 'tip' | 'private'
  title: string
  text: string
  /** How long it stays when nobody acts (ms) */
  ms: number
}

interface Notes {
  show(note: NoteSpec): void
  dismiss(key: string): void
  /** Takes any note of this kind away (a tip when something else takes the window) */
  dismissKind(kind: NoteSpec['kind']): void
}

const none: Notes = { show() {}, dismiss() {}, dismissKind() {} }
const NotesContext = createContext<Notes>(none)
export const useNotes = () => useContext(NotesContext)

/** How soon after it appears an action may close it: the click that led here
    must not (ms) */
const GRACE = 600

export function NotesProvider({ children }: { children: ReactNode }) {
  const [note, setNote] = useState<NoteSpec | null>(null)
  const show = useCallback((n: NoteSpec) => setNote(n), [])
  const dismiss = useCallback((key: string) => setNote((cur) => (cur?.key === key ? null : cur)), [])
  const dismissKind = useCallback((kind: NoteSpec['kind']) => setNote((cur) => (cur?.kind === kind ? null : cur)), [])
  const api = useMemo(() => ({ show, dismiss, dismissKind }), [show, dismiss, dismissKind])
  return (
    <NotesContext value={api}>
      {children}
      <BottomNote note={note} onClose={() => setNote(null)} />
    </NotesContext>
  )
}

function BottomNote({ note, onClose }: { note: NoteSpec | null; onClose: () => void }) {
  const reduced = useReducedMotionConfig()
  // Its own time, and any action in the window (never while it is the
  // click that opened it)
  useEffect(() => {
    if (!note) return
    const timer = window.setTimeout(onClose, note.ms)
    const armed = window.setTimeout(() => {
      window.addEventListener('pointerdown', onClose, true)
      window.addEventListener('keydown', onClose, true)
    }, GRACE)
    return () => {
      window.clearTimeout(timer)
      window.clearTimeout(armed)
      window.removeEventListener('pointerdown', onClose, true)
      window.removeEventListener('keydown', onClose, true)
    }
  }, [note, onClose])
  return (
    <div className={s.host}>
      <AnimatePresence initial={false}>
        {note && (
          <motion.div
            key={note.key}
            className={s.note}
            role="status"
            aria-live="polite"
            data-note-kind={note.kind}
            data-note={note.key}
            initial={reduced ? { opacity: 0 } : { opacity: 0, y: 10 }}
            animate={{ opacity: 1, y: 0 }}
            exit={reduced ? { opacity: 0 } : { opacity: 0, y: 6 }}
            transition={{ duration: reduced ? 0.15 : 0.32, ease: easeOut }}
          >
            <span className={s.icon} aria-hidden>
              {note.kind === 'private' ? <LockSimpleIcon /> : <LightbulbIcon />}
            </span>
            <p className={s.words}>
              <span className={s.title}>{note.title}</span>
              <span className={s.text}>{note.text}</span>
            </p>
            <button type="button" className={s.close} aria-label="Dismiss" onClick={onClose}>
              <XIcon weight="bold" aria-hidden />
            </button>
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  )
}
