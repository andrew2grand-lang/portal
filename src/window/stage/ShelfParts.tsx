/* What the Shelf's rows, its small box and its page share: the lock, and × that
   asks for a second press (what was added to a send has the same, Mission 12 §17). */
import { useRef, useState } from 'react'
import { BookmarkSimpleIcon, LockSimpleIcon, LockSimpleOpenIcon, XIcon } from '@phosphor-icons/react'
import { Key } from '../../components/Key/Key'
import { removeStep } from '../../engine/shelfRemove'
import type { RemoveEvent, RemoveState } from '../../engine/shelfRemove'
import { TOO_SOON } from '../../engine/pressing'
import { useDisarm } from './useDisarm'
import n from './Shelf.module.css'

/** Private, on or off: the lock key (board 4), dark with a closed lock when on.
    (`tabIndex`, here and on the Shelf's other plain buttons: Safari and
    Playwright's WebKit leave a button without one out of Tab's way, unless the
    Mac is set to stop at everything. Ithmo's own window stops at every button.) */
export function Lock({ on, disabled, onChange }: { on: boolean; disabled?: boolean; onChange: (on: boolean) => void }) {
  return (
    <button
      type="button"
      tabIndex={0}
      className={n.lock}
      aria-label="Private"
      aria-pressed={on}
      disabled={disabled}
      title={on ? 'Private: hidden until revealed, never in clipboard history' : 'Keep it private'}
      onClick={() => onChange(!on)}
    >
      {on ? <LockSimpleIcon weight="fill" aria-hidden /> : <LockSimpleOpenIcon aria-hidden />}
    </button>
  )
}

/** × that becomes a red "Remove" on the first press and removes on the second.
    Pressing anywhere else, Esc, or about 3 s turns it back. The row keeps its
    height; the key grows to the left, so only the end of a long line is cut
    shorter (Mission 10 §5). `word`: on the item's page, where × is what closes
    it, the key says Remove from the start, and turns red. `keeps`: Clipboard's
    bookmark (Mission 12, item 28), which is the same key before that: outlined it
    puts the thing on the Shelf (`onKeep`), and filled it's there already. */
export function RemoveKey({ label, title = 'Remove from the Shelf', word, disabled, onRemove, keeps }: { label: string; title?: string; word?: boolean; disabled?: boolean; onRemove: () => void; keeps?: { kept: boolean; onKeep: () => void } }) {
  const [state, setState] = useState<RemoveState>('idle')
  const key = useRef<HTMLSpanElement>(null)
  const since = useRef(0)
  const kept = useRef(0)
  const step = (event: RemoveEvent) => {
    // (the second half of a double click was meant for the outline)
    if (keeps && state === 'idle' && event === 'press') {
      if (performance.now() - kept.current < TOO_SOON) return
      if (!keeps.kept) {
        kept.current = performance.now()
        return keeps.onKeep()
      }
    }
    // A double click is one press too many: it's removed on all computers, and there's no Undo
    if (state === 'armed' && performance.now() - since.current < TOO_SOON) return
    since.current = performance.now()
    const next = removeStep(state, event)
    setState(next.state)
    if (next.remove) onRemove()
  }
  const armed = state === 'armed'
  useDisarm(armed, key, () => setState('idle'))
  return (
    <span ref={key} className={n.remove} data-armed={armed ? '' : undefined}>
      {word ? (
        <Key
          size="sm"
          variant={armed ? 'remove' : 'danger'}
          disabled={disabled}
          aria-label={armed ? `Remove ${label}: press again` : `Remove ${label}`}
          title={armed ? undefined : title}
          onClick={() => step('press')}
        >
          Remove
        </Key>
      ) : armed ? (
        <Key size="sm" variant="remove" icon={<XIcon weight="bold" />} aria-label={`Remove ${label}: press again`} onClick={() => step('press')}>
          Remove
        </Key>
      ) : keeps ? (
        <Key
          size="sm"
          icon={<BookmarkSimpleIcon weight={keeps.kept ? 'fill' : 'regular'} />}
          aria-label={keeps.kept ? 'On the Shelf' : 'Keep on Shelf'}
          aria-pressed={keeps.kept}
          title={keeps.kept ? 'On the Shelf. Press to remove it' : 'Keep on Shelf'}
          onClick={() => step('press')}
        />
      ) : (
        <Key size="sm" icon={<XIcon />} aria-label={`Remove ${label}`} title={title} onClick={() => step('press')} />
      )}
    </span>
  )
}
