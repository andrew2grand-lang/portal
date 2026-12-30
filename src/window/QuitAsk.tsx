/* "Quit", beside the clock, in a Mac's menu or in its Dock, with something private typed on the Shelf that isn't kept
   yet: it's only in this window's memory, so it would be gone (what isn't private is there again after any end:
   Mission 12, item 27). The app has the window ask, as before a restart for an update (RestartAsk.tsx); here over
   whatever is there, since Quit is pressed outside of it (src-tauri/src/quit.rs). Esc and a click beside it: Ithmo
   stays, and so does the note. */
import { useEffect, useState } from 'react'
import { listen } from '@tauri-apps/api/event'
import { Key } from '../components/Key/Key'
import { Sheet } from '../components/Sheet/Sheet'
import { QUIT_EVENT, core } from '../core/bridge'
import { usePortal } from '../engine/context'
import { theNote, wouldBeLost } from '../engine/shelfNote'
import { APP_NAME } from '../platform'
import { focusNote } from './focusTitle'

export function QuitAsk() {
  const { dispatch } = usePortal()
  const [is, setIs] = useState<'asked' | 'quitting' | null>(null)
  const quit = () => {
    setIs('quitting')
    core.quit().catch((e: unknown) => {
      console.error('quit', e)
      setIs('asked')
    })
  }
  useEffect(() => {
    const off = listen(QUIT_EVENT, () => {
      // (kept or cleared at this very moment: there's nothing to ask)
      if (!wouldBeLost()) return void core.quit().catch((e: unknown) => console.error('quit', e))
      // The app hears that this window lives: from one that doesn't, the next Quit wouldn't wait
      core.writing(true).catch((e: unknown) => console.error('writing', e))
      setIs((was) => was ?? 'asked')
    })
    return () => void off.then((f) => f())
  }, [])
  if (!is) return null
  const open = () => {
    setIs(null)
    dispatch({ type: 'openPanel', panel: 'shelf' })
    focusNote()
  }
  return (
    <Sheet
      name="quit"
      title={`Quit ${APP_NAME}?`}
      sub={`That loses ${theNote()} you typed on the Shelf.`}
      onClose={() => is === 'asked' && setIs(null)}
      keys={
        <>
          <Key variant="remove" disabled={is === 'quitting'} onClick={quit}>
            {is === 'quitting' ? 'Quitting…' : 'Quit anyway'}
          </Key>
          <Key variant="ink" lit disabled={is === 'quitting'} onClick={open}>
            Go back
          </Key>
        </>
      }
    >
      {null}
    </Sheet>
  )
}
