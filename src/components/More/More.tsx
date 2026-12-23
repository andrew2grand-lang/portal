/* A ⋯ key with a small menu (Mission 08 §4.7 and §5.1): what's used now and
   then, tucked away. Esc, a click outside, or choosing closes it; arrow keys
   move between items; focus goes back to the key. */
import { useEffect, useId, useRef, useState } from 'react'
import type { KeyboardEvent, ReactNode } from 'react'
import { DotsThreeIcon } from '@phosphor-icons/react'
import s from './More.module.css'

export interface MoreItem {
  label: string
  onSelect: () => void
  /** Drawn as a warning (Remove) */
  danger?: boolean
  icon?: ReactNode
}

export function More({ label, items, size = 'md' }: { label: string; items: MoreItem[]; size?: 'sm' | 'md' }) {
  const [open, setOpen] = useState(false)
  const key = useRef<HTMLButtonElement>(null)
  const menu = useRef<HTMLDivElement>(null)
  const id = useId()
  useEffect(() => {
    if (!open) return
    menu.current?.querySelector<HTMLElement>('[role="menuitem"]')?.focus()
    const onDown = (e: PointerEvent) => {
      const t = e.target as Node
      if (!menu.current?.contains(t) && !key.current?.contains(t)) setOpen(false)
    }
    window.addEventListener('pointerdown', onDown)
    return () => window.removeEventListener('pointerdown', onDown)
  }, [open])
  const close = () => {
    setOpen(false)
    key.current?.focus()
  }
  const onKey = (e: KeyboardEvent) => {
    const all = [...(menu.current?.querySelectorAll<HTMLElement>('[role="menuitem"]') ?? [])]
    const at = all.indexOf(document.activeElement as HTMLElement)
    if (e.key === 'Escape') {
      e.preventDefault()
      e.stopPropagation()
      close()
    } else if (e.key === 'ArrowDown') {
      e.preventDefault()
      all[(at + 1) % all.length]?.focus()
    } else if (e.key === 'ArrowUp') {
      e.preventDefault()
      all[(at - 1 + all.length) % all.length]?.focus()
    }
  }
  return (
    <span className={s.wrap}>
      <button
        ref={key}
        type="button"
        className={s.key}
        data-size={size}
        aria-label={label}
        title={label}
        aria-haspopup="menu"
        aria-expanded={open}
        aria-controls={open ? id : undefined}
        onClick={() => setOpen((o) => !o)}
      >
        <DotsThreeIcon weight="bold" aria-hidden />
      </button>
      {open && (
        <div ref={menu} id={id} role="menu" aria-label={label} data-menu={label} className={s.menu} onKeyDown={onKey}>
          {items.map((item) => (
            <button
              key={item.label}
              type="button"
              role="menuitem"
              className={s.item}
              data-danger={item.danger ? '' : undefined}
              onClick={() => {
                close()
                item.onSelect()
              }}
            >
              {item.icon}
              {item.label}
            </button>
          ))}
        </div>
      )}
    </span>
  )
}
