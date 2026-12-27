import { useRef, useState } from 'react'
import { Key } from '../../components/Key/Key'
import { TOO_SOON } from '../../engine/pressing'
import { removeStep } from '../../engine/shelfRemove'
import type { RemoveState } from '../../engine/shelfRemove'
import { useDisarm } from './useDisarm'

/** A key that deletes for good, like the Shelf's Remove (Mission 12, item 41): the first press turns it into the
    solid red one, under the same words and as large as it was; the second one does it. No question mark, and no
    Undo. */
export function TwiceKey({ label, className, onSure }: { label: string; className?: string; onSure: () => void }) {
  const [state, setState] = useState<RemoveState>('idle')
  const key = useRef<HTMLButtonElement>(null)
  const since = useRef(0)
  const armed = state === 'armed'
  useDisarm(armed, key, () => setState('idle'))
  const press = () => {
    // (the second half of a double click is no second press)
    if (armed && performance.now() - since.current < TOO_SOON) return
    since.current = performance.now()
    const next = removeStep(state, 'press')
    setState(next.state)
    if (next.remove) onSure()
  }
  return (
    <Key ref={key} size="sm" variant={armed ? 'remove' : 'danger'} className={className} aria-label={armed ? `${label}: press again` : undefined} onClick={press}>
      {label}
    </Key>
  )
}
