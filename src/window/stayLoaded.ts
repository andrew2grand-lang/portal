/* A web view can load its page again: with F5, Ctrl+R, a keyboard's own Refresh key, and "Reload" in its
   menu. For Ithmo that means nothing, and it costs what's only in the page's memory: what's being typed for
   the Shelf (it may be private, so it's stored nowhere) and the list of what's to be sent. */

/** By their number: with another alphabet on the keyboard Ctrl+R still reloads, but its letter isn't an R */
const [R, F5, REFRESH] = [82, 116, 168]

/** (AltGr is Ctrl and Alt: with R it writes ® on some keyboards) */
const reloads = (e: KeyboardEvent) => e.keyCode === F5 || e.keyCode === REFRESH || (e.keyCode === R && (e.ctrlKey || e.metaKey) && !e.altKey)

/** `dev`: while Ithmo is being made the page may be reloaded, unless something is `typed` */
export function stayLoaded(win: Window, { dev, typed }: { dev: boolean; typed: () => boolean }) {
  const free = () => dev && !typed()
  win.addEventListener(
    'keydown',
    (e) => {
      if (reloads(e) && !free()) e.preventDefault()
    },
    true,
  )
  win.addEventListener('contextmenu', (e) => {
    // Where there's something to copy, or to paste into, the menu is of use
    const inText = !!(e.target as Element | null)?.closest?.('input, textarea')
    const selected = win.getSelection()?.isCollapsed === false
    if (!inText && !selected && !free()) e.preventDefault()
  })
}
