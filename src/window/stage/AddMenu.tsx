/* "Add files" and "Add folder" (Mission 10 §10, Mission 11 §5.1), one small menu behind three things:
   the "+ Add" key beside "6 items", the dashed "Add more" tile after the last item, and the + beside a
   send's keys in a short window. Dropping more anywhere in the window works as well. Esc, a click
   outside, scrolling, or choosing closes it; arrow keys move between the two; the focus goes back to
   what opened it. It lies over the window, so nothing it was opened in can cut it off. The menu's look
   is the ⋯ menu's (More). */
import { useEffect, useId, useLayoutEffect, useRef, useState } from 'react'
import type { KeyboardEvent, RefObject } from 'react'
import { createPortal } from 'react-dom'
import { FilePlusIcon, FolderPlusIcon, PlusIcon } from '@phosphor-icons/react'
import { Key } from '../../components/Key/Key'
import type { KeySize } from '../../components/Key/Key'
import { usePortal } from '../../engine/context'
import m from '../../components/More/More.module.css'
import { menuPlace } from './menuPlace'
import g from './ReadyGrid.module.css'

function Choices({ id, label, opener, align, onClose }: { id: string; label: string; opener: RefObject<HTMLElement | null>; align: 'end' | 'middle'; onClose: () => void }) {
  const { dispatch } = usePortal()
  const menu = useRef<HTMLDivElement>(null)
  const [place, setPlace] = useState({ left: 0, top: 0 })
  const close = useRef(onClose)
  useEffect(() => {
    close.current = onClose
  }, [onClose])
  useLayoutEffect(() => {
    const [el, by] = [menu.current, opener.current]
    if (!el || !by) return
    setPlace(menuPlace(by.getBoundingClientRect(), { w: el.offsetWidth, h: el.offsetHeight }, { w: window.innerWidth, h: window.innerHeight }, align))
  }, [opener, align])
  useEffect(() => {
    menu.current?.querySelector<HTMLElement>('[role="menuitem"]')?.focus({ preventScroll: true })
    const away = (e: Event) => {
      const t = e.target as Node
      if (!menu.current?.contains(t) && !opener.current?.contains(t)) close.current()
    }
    const moved = () => close.current()
    window.addEventListener('pointerdown', away)
    window.addEventListener('wheel', away, { passive: true })
    window.addEventListener('resize', moved)
    return () => {
      window.removeEventListener('pointerdown', away)
      window.removeEventListener('wheel', away)
      window.removeEventListener('resize', moved)
    }
  }, [opener])
  const back = () => {
    onClose()
    opener.current?.focus({ preventScroll: true })
  }
  const onKey = (e: KeyboardEvent) => {
    const all = [...(menu.current?.querySelectorAll<HTMLElement>('[role="menuitem"]') ?? [])]
    const at = all.indexOf(document.activeElement as HTMLElement)
    const go = (i: number) => {
      e.preventDefault()
      all[(i + all.length) % all.length]?.focus()
    }
    if (e.key === 'Escape') {
      e.preventDefault()
      e.stopPropagation()
      back()
    } else if (e.key === 'ArrowDown') go(at + 1)
    else if (e.key === 'ArrowUp') go(at - 1)
    else if (e.key === 'Home') go(0)
    else if (e.key === 'End') go(all.length - 1)
    else if (e.key === 'Tab') back()
  }
  const choose = (folders: boolean) => {
    back()
    dispatch(folders ? { type: 'pickFiles', folders: true } : { type: 'pickFiles' })
  }
  return createPortal(
    <div ref={menu} id={id} role="menu" aria-label={label} data-menu={label} data-at="" className={m.menu} style={place} onKeyDown={onKey}>
      <button type="button" role="menuitem" tabIndex={-1} className={m.item} onClick={() => choose(false)}>
        <FilePlusIcon aria-hidden />
        Add files
      </button>
      <button type="button" role="menuitem" tabIndex={-1} className={m.item} onClick={() => choose(true)}>
        <FolderPlusIcon aria-hidden />
        Add folder
      </button>
    </div>,
    document.body,
  )
}

/** Opens and closes it; `props` go on whatever opens it */
function useChoices(label: string, align: 'end' | 'middle') {
  const [open, setOpen] = useState(false)
  const opener = useRef<HTMLButtonElement>(null)
  const id = useId()
  return {
    props: { ref: opener, 'aria-haspopup': 'menu', 'aria-expanded': open, 'aria-controls': open ? id : undefined, onClick: () => setOpen((o) => !o) } as const,
    menu: open && <Choices id={id} label={label} opener={opener} align={align} onClose={() => setOpen(false)} />,
  }
}

/** The key: "+ Add", or only a + where its row has no room for the word (`word` left out) */
export function AddMenu({ label = 'Add more', word, size = 'sm', disabled }: { label?: string; word?: string; size?: KeySize; disabled?: boolean }) {
  const { props, menu } = useChoices(label, 'end')
  return (
    <span className={m.wrap} data-add-menu={size}>
      <Key size={size} icon={<PlusIcon weight="bold" />} aria-label={label} title={word ? undefined : label} disabled={disabled} {...props}>
        {word}
      </Key>
      {menu}
    </span>
  )
}

/** The dashed tile after the last item (§5.1). `current`: the arrow keys are on it (useTileKeys.ts) */
export function AddTile({ current, onFocus }: { current?: boolean; onFocus?: () => void }) {
  const { props, menu } = useChoices('Add more', 'middle')
  return (
    <>
      <button type="button" className={g.addTile} data-add-tile="" data-current={current ? '' : undefined} onFocus={onFocus} {...props}>
        <span className={g.addBox}>
          <PlusIcon aria-hidden />
        </span>
        <span className={g.name}>Add more</span>
      </button>
      {menu}
    </>
  )
}
