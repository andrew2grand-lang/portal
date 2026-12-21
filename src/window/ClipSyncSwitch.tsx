/* The clipboard switch at the right end of Send · Clipboard · Shelf, on every
   tab (Mission 10 §3.1; refs/02). "Clipboard sync" with who it goes to under it,
   and an Apple-style switch: green when on, grey when off. The switch is the
   master on/off and changes nobody's own choice; the label block opens the same
   per-computer choice as Clipboard → Change ("maybe someone wants it with just one
   device"). A real switch with a label for a keyboard and a screen reader, and
   the second line is a button. */
import { CaretDownIcon, ClipboardIcon } from '@phosphor-icons/react'
import { useState } from 'react'
import { SyncToggle } from '../components/SyncToggle/SyncToggle'
import { usePortal } from '../engine/context'
import { syncSwitch } from '../engine/clipboard'
import { ShareCard } from './stage/Clipboard'
import s from './ClipSyncSwitch.module.css'

export function ClipSyncSwitch() {
  const { world, dispatch } = usePortal()
  const [open, setOpen] = useState(false)
  const c = world.clipboard
  const paired = world.peers.filter((p) => p.paired)
  const st = syncSwitch(paired, c?.paused !== undefined, c?.paused)
  if (!st.show) return null
  const toggle = () => {
    if (st.on) {
      dispatch({ type: 'pauseClipSync' }) // off: the pause with no end; nobody's choice changes
      setOpen(false)
    } else {
      dispatch({ type: 'resumeClipSync' })
      // on with nobody chosen: ask who
      if (!paired.some((p) => p.yours === true && p.clip?.mine)) setOpen(true)
    }
  }
  return (
    <div className={s.sync} data-on={st.on ? '' : undefined}>
      <button
        type="button"
        className={s.who}
        aria-haspopup="dialog"
        aria-expanded={open}
        onClick={() => setOpen((o) => !o)}
      >
        <span className={s.label}>
          <span className={s.labelLong}>Clipboard sync</span>
          <span className={s.labelShort}>Clipboard</span>
        </span>
        <span className={s.sub}>
          <span className={s.subText}>{st.sub}</span>
          <CaretDownIcon weight="bold" aria-hidden />
        </span>
      </button>
      {/* The minimum window has no room for the words: the clipboard mark says what the switch is */}
      <ClipboardIcon className={s.mark} aria-hidden />
      <SyncToggle checked={st.on} onChange={toggle} label="Clipboard sync" title="Clipboard sync" />
      {open && <ShareCard placement="right" onClose={() => setOpen(false)} />}
    </div>
  )
}
