/* "Restart Ithmo to update", with something private typed on the Shelf that isn't kept yet (Mission 11 §6, §13;
   Mission 12, item 27: what isn't private is there again afterwards): it's only in the window's memory, so it would
   be gone. It's asked where the key is, in its place. (A restart that waits for a transfer looks once more before it
   installs: src-tauri/src/updates.rs.) */
import { useEffect, useRef } from 'react'
import { Key } from '../components/Key/Key'
import type { KeySize } from '../components/Key/Key'
import { usePortal } from '../engine/context'
import { theNote } from '../engine/shelfNote'
import { focusNote } from './focusTitle'

export const notKept = () => `A restart loses ${theNote()} you typed on the Shelf.`

/** The two answers, the one that loses nothing last and with the keyboard on it */
export function RestartAnswers({ size = 'sm', lit, onAnswered }: { size?: KeySize; lit?: boolean; onAnswered: () => void }) {
  const { dispatch } = usePortal()
  const open = useRef<HTMLButtonElement>(null)
  useEffect(() => open.current?.focus({ preventScroll: true }), [])
  return (
    <>
      <Key
        size={size}
        variant="remove"
        onClick={() => {
          onAnswered()
          dispatch({ type: 'restartToUpdate', anyway: true })
        }}
      >
        Restart anyway
      </Key>
      <Key ref={open} size={size} variant="ink" lit={lit} onClick={() => {
          onAnswered()
          dispatch({ type: 'openPanel', panel: 'shelf' })
          focusNote()
        }}
      >
        Go back
      </Key>
    </>
  )
}
