/* Is a page open over the screen that somebody writes on (the Shelf's, ShelfPage.tsx)? A first-time tip never comes
   over it, and one that's up goes (Mission 12, item 40). */
import { useSyncExternalStore } from 'react'

let open = 0
const listeners = new Set<() => void>()
const change = (by: number) => {
  open += by
  for (const tell of listeners) tell()
}

/** For the page's own effect: it's open from now until what this gives back is called */
export function pageOpens(): () => void {
  change(1)
  return () => change(-1)
}

const subscribe = (tell: () => void) => {
  listeners.add(tell)
  return () => void listeners.delete(tell)
}
const isOpen = () => open > 0
export const usePageOpen = (): boolean => useSyncExternalStore(subscribe, isOpen, isOpen)
