import { useCallback, useState } from 'react'
import type { MouseEvent as ReactMouseEvent } from 'react'
import { ContextMenu } from './ContextMenu'
import type { MoreItem } from './More'

/** A right-click menu for a row: `open` on its contextmenu, `menu` rendered once */
export function useContextMenu() {
  const [shown, setShown] = useState<{ at: { x: number; y: number }; items: MoreItem[] } | null>(null)
  const close = useCallback(() => setShown(null), [])
  const open = useCallback((e: ReactMouseEvent, items: MoreItem[]) => {
    e.preventDefault()
    setShown({ at: { x: e.clientX, y: e.clientY }, items })
  }, [])
  const menu = shown ? <ContextMenu at={shown.at} items={shown.items} onClose={close} /> : null
  return { open, menu }
}
