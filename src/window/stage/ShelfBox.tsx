/* The Shelf's small box (board 4; Mission 11 §6, ref 04). One line as before,
   with the keys beside it. From the second line on the text has the whole width
   and the keys stand in a row under it; it grows up to six lines, then it
   scrolls. The arrows open the same text as a page, at the same place in it. */
import { useEffect, useEffectEvent, useId, useLayoutEffect, useRef, useState } from 'react'
import type { CSSProperties, RefObject } from 'react'
import { ArrowsOutSimpleIcon } from '@phosphor-icons/react'
import { Key } from '../../components/Key/Key'
import { composing } from '../../engine/composing'
import { usePortal, useReducedMotionPref } from '../../engine/context'
import { AS_FILE, TOO_LONG, beginKeeping, endKeeping, enoughToMeasure, noteKept, shapeOf, tooLong, useWriting, writeNote } from '../../engine/shelfNote'
import type { Note, Place, Shape } from '../../engine/shelfNote'
import { Lock } from './ShelfParts'
import { placeOf } from './textPlace'
import { useAsFile } from './useAsFile'
import { useLate } from './useLate'
import { useMore } from './useMore'
import { useNarrow } from './useNarrow'
import { usePrivateCopy } from './usePrivateCopy'
import n from './Shelf.module.css'

interface Props {
  /** Opens the page, at the place where somebody is in the text */
  onOpen: (place: Place | null) => void
  field: RefObject<HTMLTextAreaElement | null>
}

export function NoteBox({ onOpen, field }: Props) {
  const { world, dispatch } = usePortal()
  const { note, keeping } = useWriting()
  const late = useLate(keeping.includes('note'))
  // The update that's going in ends this page: nothing more can be begun
  const installing = world.update?.state === 'installing'
  const narrow = useNarrow()
  const reduced = useReducedMotionPref()
  const why = useId()
  const long = tooLong(note.text)
  const file = useAsFile(note)
  const { box, row, shape, grows } = useShape(field, note)
  useLayoutEffect(() => {
    const el = field.current
    if (!el) return
    // The browser moves the text up while it's still a line too low for what was
    // typed; once the box has grown there's nothing to scroll. Of more than it
    // shows, the end is all the way down: WebKit stops a few pixels before it, and
    // the line that's being written would be in the fade.
    if (!shape.scrolls) el.scrollTo(0, 0)
    else if (document.activeElement === el && el.selectionEnd === el.value.length) el.scrollTo(0, el.scrollHeight)
  }, [note.text, shape, field])
  useMore(field, [note.text, shape])
  // (with less motion it doesn't grow, it's that high at once: see onTransitionEnd)
  useLayoutEffect(() => {
    if (reduced && document.activeElement === field.current) row.current?.scrollIntoView({ block: 'nearest' })
  }, [reduced, shape.lines])
  /** Somebody has been in it: the cursor is where they left it, and not where the browser puts it */
  const been = useRef(false)

  // Empty again only once the core has it: a text it refuses is still there
  const add = () => {
    if (long || !note.text.trim() || !beginKeeping()) return
    dispatch({
      type: 'shelfAdd',
      name: '',
      ...note,
      answered: (ok) => {
        endKeeping()
        if (ok) noteKept(note)
      },
    })
  }

  return (
    <div
      ref={box}
      className={n.box}
      data-tall={shape.tall ? '' : undefined}
      data-scrolls={shape.scrolls ? '' : undefined}
      data-grows={grows ? '' : undefined}
      style={{ '--lines': shape.lines, '--beside': shape.beside && `${shape.beside}px`, '--under': shape.under && `${shape.under}px` } as CSSProperties}
      onKeyDown={(e) => {
        if (e.key === 'Enter' && (e.metaKey || e.ctrlKey) && !composing(e.nativeEvent)) {
          e.preventDefault()
          add()
        }
      }}
      onMouseDown={(e) => {
        // All of the box is the place to write, the room between its keys too
        if ((e.target as Element).closest('button, textarea')) return
        e.preventDefault()
        field.current?.focus({ preventScroll: true })
      }}
      onTransitionEnd={(e) => {
        // Grown past the card's edge (a question stands above the card, or the text is very large): Add stays in view
        if (e.propertyName === 'height' && document.activeElement === field.current) row.current?.scrollIntoView({ block: 'nearest', behavior: reduced ? 'auto' : 'smooth' })
      }}
    >
      <div className={n.paper}>
        <textarea
          ref={field}
          className={n.small}
          aria-label="Text to keep"
          aria-invalid={long && !file.going}
          aria-describedby={long ? why : undefined}
          placeholder={narrow ? 'Type or paste to keep' : 'Type or paste something to keep'}
          rows={1}
          value={note.text}
          readOnly={installing}
          spellCheck={false}
          autoComplete="off"
          autoCorrect="off"
          autoCapitalize="off"
          data-secret={note.private ? '' : undefined}
          onChange={(e) => writeNote({ text: e.target.value })}
          onFocus={() => (been.current = true)}
          {...usePrivateCopy(note.private)}
        />
      </div>
      <div ref={row} className={n.row}>
        <button
          type="button"
          tabIndex={0}
          className={n.arrows}
          aria-label="Open as a page"
          title="Open as a page"
          onClick={() => onOpen(been.current ? placeOf(field.current) : null)}
        >
          <ArrowsOutSimpleIcon aria-hidden />
        </button>
        {long && (
          <p id={why} className={n.long} data-calm={file.going ? '' : undefined} role={file.going ? 'status' : 'alert'}>
            {file.going ? AS_FILE : TOO_LONG}
          </p>
        )}
        <Lock on={note.private} disabled={late} onChange={(on) => writeNote({ private: on })} />
        {/* Ready as on board 4; with nothing typed it does nothing */}
        {file.can ? (
          <Key key="file" variant="ink" size="sm" disabled={file.going || late || installing} onClick={file.send}>
            {late ? 'Sending…' : 'Send as a file'}
          </Key>
        ) : (
          <Key key="add" variant="ink" size="sm" disabled={long || late} onClick={add}>
            {late ? 'Adding…' : 'Add'}
          </Key>
        )}
      </div>
    </div>
  )
}

type Fit = Shape & {
  /** The room the keys take beside one line, and in a row under more of them (px) */
  beside?: number
  under?: number
}

/** How high the box is for what's in it. The text is measured: `field-sizing`
    would do it, but not in the WebKit of macOS 14. It's laid out in its own field,
    at one width and then the other, before anything is drawn. (A copy out of sight
    isn't the same: how many lines a text of dots has depends in WebKit on how it
    got into its field.) How many may show is the style's to say. */
function fit(box: HTMLElement, row: HTMLElement, area: HTMLTextAreaElement): Fit | null {
  const [keys, whole] = [row.querySelectorAll('button'), box.clientWidth]
  if (!whole) return null // not on screen
  const { columnGap, right } = getComputedStyle(row)
  const room = { beside: [...keys].reduce((w, k) => w + k.offsetWidth, parseFloat(columnGap) * keys.length + parseFloat(right)), under: row.offsetHeight }
  const cs = getComputedStyle(area)
  const [line, above] = [parseFloat(cs.lineHeight), parseFloat(cs.paddingTop)]
  // (a line may miss its last two pixels: there's nothing in them)
  const most = Math.floor((parseFloat(cs.maxHeight) - above) / line + 0.1)
  // More than this is never laid out twice, however long it is
  if (area.value.length > enoughToMeasure(whole, most)) return { tall: true, lines: most, scrolls: true, ...room }
  const at = area.scrollTop
  const high = (width: string) => {
    // (with animations turned off everything has a transition of a millisecond, base.css: it would still have its
    // old height when it's measured, and never get lower again)
    area.style.cssText = `width: ${width}; height: 0; overflow: hidden; transition: none`
    return area.scrollHeight - above
  }
  const shape = shapeOf(high(`calc(100% - ${room.beside}px)`), () => high('100%'), line, most)
  area.style.cssText = ''
  area.scrollTop = at
  return { ...shape, ...room }
}

function useShape(field: RefObject<HTMLTextAreaElement | null>, note: Note) {
  const box = useRef<HTMLDivElement>(null)
  const row = useRef<HTMLDivElement>(null)
  const [shape, setShape] = useState<Fit>({ tall: false, lines: 1, scrolls: false })
  const look = useEffectEvent(() => {
    const now = box.current && row.current && field.current && fit(box.current, row.current, field.current)
    if (now) setShape((was) => (JSON.stringify(was) === JSON.stringify(now) ? was : now))
  })
  useLayoutEffect(() => look(), [note.text, note.private])
  useLayoutEffect(() => {
    const ro = new ResizeObserver(() => look())
    // The row, and the keys in it: another font (the app's own, a moment after the start), a size of text, what it says
    for (const el of [box.current, row.current, ...(row.current?.querySelectorAll('button') ?? [])]) if (el) ro.observe(el)
    void document.fonts?.ready.then(() => look())
    // A higher window has room for more lines
    window.addEventListener('resize', look)
    return () => {
      ro.disconnect()
      window.removeEventListener('resize', look)
    }
  }, [])

  // A draft that was there already is there at once; only what's typed makes it grow
  const [grows, setGrows] = useState(false)
  useEffect(() => {
    const id = requestAnimationFrame(() => setGrows(true))
    return () => cancelAnimationFrame(id)
  }, [])
  return { box, row, shape, grows }
}
