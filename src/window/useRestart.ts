import { useState } from 'react'
import { usePortal } from '../engine/context'
import { isWriting } from '../engine/shelfNote'

/** A key that restarts Ithmo to update: `restart` for its press; when it `asks` first, RestartAsk.tsx has what
    stands in the key's place */
export function useRestart() {
  const { dispatch } = usePortal()
  const [asks, setAsks] = useState(false)
  return {
    asks,
    restart: () => (isWriting() ? setAsks(true) : dispatch({ type: 'restartToUpdate' })),
    answered: () => setAsks(false),
  }
}
