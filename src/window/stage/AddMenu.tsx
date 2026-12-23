/* A + key (Mission 10 §10): it opens a small menu, Add files and Add folder.
   Ready to send has it small beside its heading, a send in a short window
   beside its keys. Dropping more anywhere in the window still works. Esc,
   a click outside, or choosing closes it; arrow keys move between the two;
   focus goes back to the key. The menu's look is the ⋯ menu's (More). */
import { useEffect, useId, useRef, useState } from 'react'
import type { KeyboardEvent } from 'react'
import { FilePlusIcon, FolderPlusIcon, PlusIcon } from '@phosphor-icons/react'
import { Key } from '../../components/Key/Key'
import type { KeySize } from '../../components/Key/Key'
import { usePortal } from '../../engine/context'
import m from '../../components/More/More.module.css'

export function AddMenu({ label = 'Add more', size = 'sm', disabled }: { label?: string; size?: KeySize; disabled?: boolean }) {
  const { dispatch } = usePortal()
  const [open, setOpen] = useState(false)
  const wrap = useRef<HTMLSpanElement>(null)
  const menu = useRef<HTMLDivElement>(null)
  const id = useId()
  const keyEl = () => wrap.current?.querySelector<HTMLElement>('button[aria-haspopup]')
  useEffect(() => {
    if (!open) return
    menu.current?.querySelector<HTMLElement>('[role="menuitem"]')?.focus()
    const onDown = (e: PointerEvent) => {
      if (!wrap.current?.contains(e.target as Node)) setOpen(false)
    }
    window.addEventListener('pointerdown', onDown)
    return () => window.removeEventListener('pointerdown', onDown)
  }, [open])
  const close = () => {
    setOpen(false)
    keyEl()?.focus()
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
  const choose = (folders: boolean) => {
    close()
    dispatch(folders ? { type: 'pickFiles', folders: true } : { type: 'pickFiles' })
  }
  return (
    <span ref={wrap} className={m.wrap} data-add-menu={size}>
      <Key
        size={size}
        icon={<PlusIcon weight="bold" />}
        aria-label={label}
        title={label}
        disabled={disabled}
        aria-haspopup="menu"
        aria-expanded={open}
        aria-controls={open ? id : undefined}
        onClick={() => setOpen((o) => !o)}
      />
      {open && (
        <div ref={menu} id={id} role="menu" aria-label={label} data-menu={label} className={m.menu} onKeyDown={onKey}>
          <button type="button" role="menuitem" className={m.item} onClick={() => choose(false)}>
            <FilePlusIcon aria-hidden />
            Add files
          </button>
          <button type="button" role="menuitem" className={m.item} onClick={() => choose(true)}>
            <FolderPlusIcon aria-hidden />
            Add folder
          </button>
        </div>
      )}
    </span>
  )
}
