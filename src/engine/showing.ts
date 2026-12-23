/* Can anybody see the window? On a Mac its web view hears it (`visibilitychange`). Windows' doesn't: closing
   or minimising the window is nothing it's told about. There the app says it (`portal:showing`, from
   src-tauri/src/window.rs). */

const hears = new Set<() => void>()

/** The app says whether somebody can see the window */
export function windowShows(on: boolean) {
  if (!on) for (const tell of hears) tell()
}

/** `tell` is called when nobody can see the window any more. Gives back what stops it */
export function onHidden(tell: () => void): () => void {
  const page = () => {
    if (document.hidden) tell()
  }
  hears.add(tell)
  document.addEventListener('visibilitychange', page)
  return () => {
    hears.delete(tell)
    document.removeEventListener('visibilitychange', page)
  }
}
