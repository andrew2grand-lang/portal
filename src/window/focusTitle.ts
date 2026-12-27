/** Focuses it as soon as it can be: a page that comes back is out of reach for its first frames. Somebody who has gone
    somewhere else by then stays there */
function focusOnce(find: () => HTMLElement | null | undefined, then?: (el: HTMLElement) => void, tries = 40) {
  const el = find()
  // (drawn at all: what isn't has no place)
  if (el?.getClientRects().length && !el.closest('[inert]')) {
    el.focus({ preventScroll: true })
    then?.(el)
  } else if (tries > 0) requestAnimationFrame(() => (document.activeElement === document.body || tries === 40 ? focusOnce(find, then, tries - 1) : undefined))
}

/** The keyboard goes to the title of the screen that's there now: what had it has gone, and nothing on this screen was
    chosen yet. (Return does nothing there; Tab goes on from it) */
export function focusTitle() {
  focusOnce(() => {
    // (Settings and its pages have theirs over the stage)
    const title = [...document.querySelectorAll('[data-stage-view]')].at(-1)?.querySelector<HTMLElement>('h2') ?? document.querySelector<HTMLElement>('main h2, h2')
    if (title) title.tabIndex = -1
    return title
  })
}

/** …back to what had it before; nothing had, or that's gone: to the title */
export const focusAgain = (el: Element | null) => (el?.isConnected && el !== document.body ? focusOnce(() => el as HTMLElement) : focusTitle())

/** …to the note that's typed on the Shelf, in its box or on its page: its end */
export function focusNote() {
  focusOnce(
    () => document.querySelector<HTMLTextAreaElement>('[role="dialog"]:not([inert]) textarea') ?? document.querySelector<HTMLTextAreaElement>('[data-stage-view="shelf"] textarea'),
    (el) => el instanceof HTMLTextAreaElement && el.setSelectionRange(el.value.length, el.value.length),
  )
}
