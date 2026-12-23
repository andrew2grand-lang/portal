import type { Theme } from '../engine/types'

/** The theme the page starts in, before the app has loaded: the one its window is drawn in. The
    shell builds the window in the saved appearance (or the computer's), so what the browser says
    about the computer is already the right answer. The corner notice's window is built without
    one; its address says it when Ithmo doesn't follow the computer (`src-tauri/src/overlay.rs`). */
export function startTheme(search: string, darkComputer: boolean): Theme {
  const q = new URLSearchParams(search)
  const told = q.get('view') === 'overlay' ? q.get('theme') : null
  if (told === 'dark' || told === 'light') return told
  return darkComputer ? 'dark' : 'light'
}
