import type { ReactNode } from 'react'
import s from './Switch.module.css'

interface SwitchProps {
  checked: boolean
  onChange: (checked: boolean) => void
  /** What it switches, on the left */
  children: ReactNode
  /** A quieter second line under it */
  sub?: ReactNode
  disabled?: boolean
}

/** A settings row: its words on the left, a real on/off switch on the right
    (the restyle: checkboxes become switches). The whole row is the label. */
export function Switch({ checked, onChange, children, sub, disabled }: SwitchProps) {
  return (
    <label className={s.row} data-disabled={disabled ? '' : undefined}>
      <span className={s.text}>
        <span className={s.label}>{children}</span>
        {sub && <span className={s.sub}>{sub}</span>}
      </span>
      <span className={s.switch}>
        <input
          type="checkbox"
          role="switch"
          className={s.input}
          checked={checked}
          disabled={disabled}
          onChange={(e) => onChange(e.target.checked)}
        />
        <span className={s.track} aria-hidden />
      </span>
    </label>
  )
}
