/* A card over the window with something to read or to fill in (Mission 09 §2.2, Mission 11 §4.4):
   the rest is dimmed behind it. Esc and a click beside it close it, and the focus goes back to
   where it was. */
import { useEffect, useId, useRef } from 'react'
import type { ReactNode } from 'react'
import { createPortal } from 'react-dom'
import { composing } from '../../engine/composing'
import s from './Sheet.module.css'

interface SheetProps {
  title: ReactNode
  /** The line under the title */
  sub?: ReactNode
  /** What it is, for the look checks (`data-sheet`) */
  name: string
  onClose: () => void
  children: ReactNode
  /** Its keys, the main one last */
  keys: ReactNode
}

export function Sheet({ title, sub, name, onClose, children, keys }: SheetProps) {
  const id = useId()
  const sheet = useRef<HTMLDivElement>(null)
  const close = useRef(onClose)
  useEffect(() => {
    close.current = onClose
  }, [onClose])
  useEffect(() => {
    const before = document.activeElement as HTMLElement | null
    // Nothing behind it can be reached, by Tab or by a screen reader
    const behind = document.getElementById('root')
    behind?.toggleAttribute('inert', true)
    const first = sheet.current?.querySelector<HTMLElement>('input, [data-sheet-keys] button:last-child')
    first?.focus({ preventScroll: true })
    // (captured first: a panel behind it stays open)
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== 'Escape' || composing(e)) return
      e.preventDefault()
      e.stopPropagation()
      close.current()
    }
    window.addEventListener('keydown', onKey, true)
    return () => {
      window.removeEventListener('keydown', onKey, true)
      behind?.toggleAttribute('inert', false)
      before?.focus?.({ preventScroll: true })
    }
  }, [])
  // Over the window, whatever it was opened in
  return createPortal(
    <div className={s.scrim} onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div ref={sheet} className={s.sheet} data-sheet={name} role="dialog" aria-modal="true" aria-labelledby={`${id}-t`} aria-describedby={sub ? `${id}-d` : undefined}>
        <h2 id={`${id}-t`} className={s.title}>
          {title}
        </h2>
        {sub && (
          <p id={`${id}-d`} className={s.sub}>
            {sub}
          </p>
        )}
        {children}
        <div className={s.keys} data-sheet-keys="">
          {keys}
        </div>
      </div>
    </div>,
    document.body,
  )
}
