// "How others see this Mac" (Mission 09 §2.2, ref 03): this computer's name
// and whether it shows as a laptop or a desktop, with one line saying why.
// From the welcome's Change and from Settings → General.
import { useEffect, useId, useRef, useState } from 'react'
import { DesktopIcon, LaptopIcon } from '@phosphor-icons/react'
import { Key } from '../components/Key/Key'
import { usePortal } from '../engine/context'
import { kindReasonLine } from './deviceWords'
import { useSide } from './WindowContext'
import s from './Welcome.module.css'

type Form = 'laptop' | 'desktop'

export function KindSheet({ onClose }: { onClose: () => void }) {
  const { world, dispatch } = usePortal()
  const side = useSide()
  const id = useId()
  const sheet = useRef<HTMLDivElement>(null)
  const shown = world.settings.shownAs
  const [name, setName] = useState(world.settings.deviceName)
  // Picked here: the person's own choice from now on ("You picked this")
  const [picked, setPicked] = useState<Form | null>(null)
  const form: Form = picked ?? shown.form ?? (side === 'mac' ? 'laptop' : 'desktop')
  const reason = picked ? 'picked' : shown.reason
  const self = side === 'mac' ? 'this Mac' : 'this PC'

  useEffect(() => {
    sheet.current?.querySelector<HTMLInputElement>('input')?.focus()
  }, [])
  // Esc closes the sheet only (captured first: Settings behind it stays open)
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault()
        e.stopPropagation()
        onClose()
      }
    }
    window.addEventListener('keydown', onKey, true)
    return () => window.removeEventListener('keydown', onKey, true)
  }, [onClose])

  const done = () => {
    const next = name.trim()
    const patch: { deviceName?: string; deviceKind?: Form } = {}
    // The same rule as renaming in Settings: blank keeps the old name
    if (next && next !== world.settings.deviceName) patch.deviceName = next
    if (picked) patch.deviceKind = picked
    if (patch.deviceName || patch.deviceKind) dispatch({ type: 'saveSettings', patch })
    onClose()
  }

  return (
    <div className={s.scrim} onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div ref={sheet} className={s.sheet} data-sheet="shown-as" role="dialog" aria-modal="true" aria-labelledby={`${id}-t`} aria-describedby={`${id}-d`}>
        <h2 id={`${id}-t`} className={s.sheetTitle}>
          How others see {self}
        </h2>
        <p id={`${id}-d`} className={s.sheetSub}>
          This is what your other computers will show.
        </p>
        <label className={s.label} htmlFor={`${id}-name`}>
          Name
        </label>
        <input
          id={`${id}-name`}
          className={s.field}
          value={name}
          maxLength={63}
          spellCheck={false}
          autoComplete="off"
          onChange={(e) => setName(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === 'Enter') {
              e.preventDefault()
              done()
            }
          }}
        />
        <span className={s.label} id={`${id}-as`}>
          Show it as
        </span>
        <div className={s.choices} role="radiogroup" aria-labelledby={`${id}-as`}>
          {(['laptop', 'desktop'] as const).map((f) => (
            <button
              key={f}
              type="button"
              role="radio"
              aria-checked={form === f}
              className={s.choice}
              data-on={form === f ? '' : undefined}
              onClick={() => setPicked(f)}
            >
              {f === 'laptop' ? <LaptopIcon weight="light" size={22} /> : <DesktopIcon weight="light" size={22} />}
              {f === 'laptop' ? 'Laptop' : 'Desktop'}
            </button>
          ))}
        </div>
        <p className={s.reason} aria-live="polite">
          {kindReasonLine(reason, form, side)}
        </p>
        <div className={s.sheetKeys}>
          <Key onClick={onClose}>Cancel</Key>
          <Key variant="ink" onClick={done}>
            Done
          </Key>
        </div>
      </div>
    </div>
  )
}
