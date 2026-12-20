/* An Apple-style switch: green when on, grey when off (Mission 10 §3.1). The
   clipboard switch on every tab and the per-computer choices in its popover. A
   real switch for a keyboard and a screen reader. */
import s from './SyncToggle.module.css'

export function SyncToggle({ checked, onChange, disabled, label, title }: { checked: boolean; onChange: (on: boolean) => void; disabled?: boolean; label: string; title?: string }) {
  return (
    <button type="button" role="switch" aria-checked={checked} aria-label={label} title={title} disabled={disabled} className={s.switch} onClick={() => onChange(!checked)}>
      <span className={s.thumb} aria-hidden />
    </button>
  )
}
