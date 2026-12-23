import type { MouseEvent } from 'react'

/** For a key that opens a card: it takes the focus first (a click alone doesn't give it to a
    button on a Mac), so that the card has something to give it back to when it closes */
export const opensSheet = (open: () => void) => (e: MouseEvent<HTMLElement>) => {
  e.currentTarget.focus({ preventScroll: true })
  open()
}
