/* Room to write (Mission 11 §6, ref 04): a page as big as the Shelf's card, for a
   new note and for a kept item, to read, copy or change it.
   Nothing typed is lost on the way out. A new note is the small box's own draft,
   so however the page goes, the text is in the box. A change to a kept item is
   asked about ("Leave without saving?"), and if something else takes the screen
   it's here again the next time the Shelf opens (engine/shelfNote.ts).
   A private one is dots, as in the box and in its row, until somebody presses
   Reveal; until then a kept one's text isn't even in the window. */
import { useEffect, useId, useLayoutEffect, useRef, useState } from 'react'
import type { ReactNode } from 'react'
import { flushSync } from 'react-dom'
import { motion } from 'motion/react'
import { EyeIcon, EyeSlashIcon, XIcon } from '@phosphor-icons/react'
import { Key } from '../../components/Key/Key'
import { composing } from '../../engine/composing'
import { usePortal } from '../../engine/context'
import { TOO_SOON } from '../../engine/pressing'
import { AS_FILE, TOO_LONG, beginKeeping, changeSaved, edits, endKeeping, noteKept, openChange, tooLong, useWriting, writeChange, writeNote, writing } from '../../engine/shelfNote'
import type { Note, PageOf } from '../../engine/shelfNote'
import type { ShelfEdited } from '../../engine/types'
import { onHidden } from '../../engine/showing'
import { useSide } from '../WindowContext'
import { Lock, RemoveKey } from './ShelfParts'
import { useAsFile } from './useAsFile'
import { useLate } from './useLate'
import { useNarrow } from './useNarrow'
import { usePrivateCopy } from './usePrivateCopy'
import s from './Stage.module.css'
import n from './Shelf.module.css'

interface Props extends PageOf {
  /** A private one that's readable in its row at the moment is here too */
  shown?: boolean
  /** Where the cursor was in the small box (null: at the end) */
  caret?: number | null
  /** It fades out, and takes nothing any more */
  leaving?: boolean
  /** Kept or left, or (`removed`) there's nothing to go back to */
  onClose: (removed?: boolean) => void
}

export function NotePage({ id, item, note, changed, apart, shown: readable = false, caret = null, leaving = false, onClose }: Props) {
  const { world, dispatch } = usePortal()
  const side = useSide()
  const narrow = useNarrow()
  const title = useId()
  const why = useId()
  const [shown, setShown] = useState(readable)
  const [asking, setAsking] = useState(false)
  const field = useRef<HTMLTextAreaElement>(null)
  const revealKey = useRef<HTMLButtonElement>(null)
  const stayKey = useRef<HTMLButtonElement>(null)
  const since = useRef(0)

  /** The text is the one that was typed here just now */
  const typed = useRef(false)
  const write = (patch: Partial<Note>) => {
    typed.current = true
    setAsking(false)
    if (id) writeChange(patch)
    else writeNote(patch)
  }

  /* ---- Out ---- */
  const leave = () => {
    if (!changed) return onClose()
    since.current = performance.now()
    setAsking(true)
  }
  const stay = () => {
    setAsking(false)
    field.current?.focus({ preventScroll: true })
  }
  // Esc: the same as Cancel, and as the key that keeps it when it's asked. On the
  // document, so that the Shelf under it, which listens on the window, hears that
  // it was meant for the page.
  const esc = useRef(leave)
  useEffect(() => {
    esc.current = asking ? stay : leave
  })
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== 'Escape' || e.defaultPrevented || composing(e)) return
      e.preventDefault()
      esc.current()
    }
    // A private text doesn't stay readable in a window that was closed. (At once:
    // a page nobody sees may be put to sleep before it's drawn again)
    const stop = onHidden(() => flushSync(() => setShown(false)))
    document.addEventListener('keydown', onKey)
    return () => {
      document.removeEventListener('keydown', onKey)
      stop()
    }
  }, [])
  useEffect(() => {
    if (asking) stayKey.current?.focus()
  }, [asking])

  /* ---- Keep it ---- */
  const long = !!note && tooLong(note.text)
  const file = useAsFile(note, id)
  const gone = !!id && !item
  const ready = !!note?.text.trim() && !long
  const late = useLate(useWriting().keeping.includes(id ?? 'note'))
  const keep = () => {
    if (!note || !ready) return
    // Nothing to save: it was only read
    if (item && !changed) return onClose()
    if (!beginKeeping(id)) return
    // What the core refuses stays here, and so does what was typed on meanwhile
    const answered = (said: ShelfEdited | null) => {
      endKeeping(id)
      if (said !== 'saved' && said !== 'beside') return
      if (id) changeSaved(note, id, said)
      else noteKept(note)
      if (id ? !writing().change : !writing().note.text) onClose()
    }
    const { change } = writing()
    if (item && change) dispatch({ type: 'shelfEdit', id: item.id, ...edits(change), answered })
    else dispatch({ type: 'shelfAdd', name: '', ...note, answered: (ok) => answered(ok ? 'saved' : null) })
  }

  // Kept by the page that was here before this one (another tab, and back, before the core had answered)
  const had = useRef(false)
  useEffect(() => {
    if (note) had.current = true
    else if (had.current && item && !item.private && !leaving) onClose()
  })

  // It went as a file and has arrived: there's nothing left on it
  const went = useRef(false)
  useEffect(() => {
    if (file.going) went.current = true
    else if (note?.text) went.current = false
    else if (went.current && !id && !leaving) onClose()
  })

  /* ---- A private one ---- */
  const alive = useRef(false)
  useEffect(() => {
    alive.current = true
    return () => {
      alive.current = false
    }
  }, [])
  const reveal = () => {
    if (note) return setShown(true)
    if (!item) return
    dispatch({
      type: 'shelfRead',
      id: item.id,
      answered: (text) => {
        if (!alive.current) return
        openChange(item.id, { text, private: item.private, stamp: item.stamp })
        setShown(true)
      },
    })
  }

  // To the text as soon as there is one; before that to the key that brings it
  const there = !!note
  useEffect(() => {
    const el = field.current
    if (!el) return revealKey.current?.focus({ preventScroll: true })
    // A new note goes on where the small box was; a kept one is read from its top
    const end = el.value.length
    const at = id ? end : (caret ?? end)
    el.setSelectionRange(at, at)
    // (without preventScroll the browser brings the cursor's line into view itself)
    el.focus({ preventScroll: at === end })
    if (at === end) el.scrollTop = id ? 0 : el.scrollHeight
  }, [there]) // eslint-disable-line react-hooks/exhaustive-deps
  // Writing at the end, the end is in view: WebKit doesn't follow to a new line that's still empty.
  // (A text that comes from another computer moves nobody away from where they read)
  useLayoutEffect(() => {
    const el = field.current
    if (!typed.current) return
    typed.current = false
    if (el && document.activeElement === el && el.selectionEnd === el.value.length) el.scrollTo(0, el.scrollHeight)
  }, [note?.text])

  const copies = usePrivateCopy(!!note?.private)
  const secret = !!note?.private && !shown
  const label = item?.private ? 'this private item' : 'this item'
  const says = long
    ? file.going
      ? AS_FILE
      : TOO_LONG
    : gone
      ? 'This isn’t on the Shelf any more.'
      : apart
        ? 'This was changed on another computer. Save keeps both.'
        : null
  const calm = (!long || file.going) && !gone
  const main = item ? 'Save' : 'Keep on Shelf'
  return (
    <motion.div
      className={n.page}
      role="dialog"
      data-needs-room=""
      aria-labelledby={title}
      inert={leaving}
      initial={{ opacity: 0, y: 12 }}
      animate={{ opacity: 1, y: 0 }}
      exit={{ opacity: 0, y: 12 }}
      transition={{ duration: 0.2 }}
      onKeyDown={(e) => {
        if (e.key === 'Enter' && (e.metaKey || e.ctrlKey) && !composing(e.nativeEvent)) {
          e.preventDefault()
          keep()
        }
      }}
    >
      <div className={n.head}>
        <h2 id={title} className={s.title}>
          {id ? 'Edit note' : 'New note'}
        </h2>
        {id && (
          <>
            {/* What's kept, with its private marks: what's only typed here isn't that yet */}
            <Key size="sm" disabled={!item || changed} title={changed ? 'Save it first' : undefined} onClick={() => dispatch({ type: 'shelfCopy', id })}>
              Copy
            </Key>
            <RemoveKey
              word
              label={label}
              disabled={!item}
              onRemove={() => {
                dispatch({ type: 'shelfRemove', ids: [id] })
                onClose(true)
              }}
            />
          </>
        )}
        <Key size="sm" icon={<XIcon />} aria-label="Close" title="Close (Esc)" onClick={leave} />
      </div>

      <div className={n.field}>
        {note ? (
          <textarea
            ref={field}
            className={n.text}
            aria-label="Note"
            aria-invalid={long && !file.going}
            aria-describedby={says ? why : undefined}
            placeholder={id ? undefined : 'Type or paste something to keep'}
            value={note.text}
            readOnly={world.update?.state === 'installing'}
            spellCheck={false}
            autoComplete="off"
            autoCorrect="off"
            autoCapitalize="off"
            data-secret={secret ? '' : undefined}
            onChange={(e) => write({ text: e.target.value })}
            onFocus={() => setAsking(false)}
            {...copies}
          />
        ) : (
          <div className={n.hidden}>
            <p aria-hidden>••••••••••</p>
            <Key ref={revealKey} size="sm" icon={<EyeIcon />} disabled={gone} onClick={reveal}>
              Reveal
            </Key>
          </div>
        )}
        {says && (
          <p id={why} className={n.says} data-calm={calm ? '' : undefined} role={calm ? 'status' : 'alert'}>
            {says}
          </p>
        )}
      </div>

      <div className={n.foot} data-main-keys="">
        {asking ? (
          <Foot
            left={
              <p className={n.question} role="alert">
                Leave without saving?
              </p>
            }
          >
            <Key key="leave" onClick={() => performance.now() - since.current > TOO_SOON && onClose()}>
              Leave
            </Key>
            <Key key="stay" ref={stayKey} variant="ink" lit onClick={stay}>
              Keep editing
            </Key>
          </Foot>
        ) : (
          <Foot
            left={
              <>
                {/* Nothing can be changed that hasn't been seen */}
                <Lock on={note ? note.private : true} disabled={!note || (!id && late)} onChange={(on) => write({ private: on })} />
                {/* (its name for a screen reader is the key's, with on or off) */}
                <span className={n.word} aria-hidden>
                  {!note || note.private ? 'Private' : 'Not private'}
                </span>
                {note?.private && (
                  <Key size="sm" icon={shown ? <EyeSlashIcon /> : <EyeIcon />} aria-label={shown ? 'Hide' : 'Reveal'} title={shown ? 'Hide it again' : undefined} onClick={() => setShown(!shown)}>
                    {narrow ? undefined : shown ? 'Hide' : 'Reveal'}
                  </Key>
                )}
              </>
            }
          >
            <Key key="cancel" onClick={leave}>
              Cancel
            </Key>
            {file.can ? (
              <Key key="file" variant="ink" lit disabled={file.going || late} onClick={file.send}>
                {late ? 'Sending…' : 'Send as a file'}
              </Key>
            ) : (
              <Key key="main" variant="ink" lit disabled={!ready || late} title={side === 'mac' ? `${main} (⌘Return)` : `${main} (Ctrl+Enter)`} onClick={keep}>
                {late ? (item ? 'Saving…' : 'Keeping…') : main}
              </Key>
            )}
          </Foot>
        )}
      </div>
    </motion.div>
  )
}

/** What the page is, or asks, and the two keys that decide: they stand where they are, whichever it is */
function Foot({ left, children }: { left: ReactNode; children: ReactNode }) {
  return (
    <>
      <div className={n.about}>{left}</div>
      <div className={n.keys}>{children}</div>
    </>
  )
}
