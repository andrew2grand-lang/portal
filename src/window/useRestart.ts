import { useState } from 'react'
import { usePortal } from '../engine/context'
import { useWriting, wouldBeLost } from '../engine/shelfNote'

/** A key that restarts Ithmo to update: `restart` for its press; when it `asks` first, RestartAsk.tsx has what
    stands in the key's place */
export function useRestart() {
  const { dispatch } = usePortal()
  const [asks, setAsks] = useState(false)
  // Kept or cleared meanwhile: there's nothing to ask any more, and the key is back
  useWriting()
  return {
    asks: asks && wouldBeLost(),
    restart: () => (wouldBeLost() ? setAsks(true) : dispatch({ type: 'restartToUpdate' })),
    answered: () => setAsks(false),
  }
}
