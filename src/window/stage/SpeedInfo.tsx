/* An ⓘ next to a speed (Mission 10 §4, refs/03). It opens a small popover: the speed
   depends on your router, how far away it is and what else uses the network, and
   Ithmo sends as fast as the network allows, with a way to report one that seems
   far too slow (Help → Report a problem; the topic is named in Help.tsx). Esc or a click outside closes it. */
import { InfoIcon } from '@phosphor-icons/react'
import { useEffect, useRef, useState } from 'react'
import { usePortal } from '../../engine/context'
import { SPEED_REPORT, SPEED_TITLE, speedNote } from '../../engine/speedNote'
import type { Link } from '../../engine/types'
import s from './Stage.module.css'

export function SpeedInfo({ link }: { link: Link }) {
  const { dispatch } = usePortal()
  const [open, setOpen] = useState(false)
  const box = useRef<HTMLSpanElement>(null)
  useEffect(() => {
    if (!open) return
    const onDown = (e: PointerEvent) => {
      if (!box.current?.contains(e.target as Node)) setOpen(false)
    }
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault()
        e.stopPropagation()
        setOpen(false)
      }
    }
    window.addEventListener('pointerdown', onDown, true)
    window.addEventListener('keydown', onKey, true)
    return () => {
      window.removeEventListener('pointerdown', onDown, true)
      window.removeEventListener('keydown', onKey, true)
    }
  }, [open])
  return (
    <span ref={box} className={s.speedInfo}>
      <button type="button" className={s.speedInfoBtn} aria-label={SPEED_TITLE} aria-haspopup="dialog" aria-expanded={open} onClick={() => setOpen((o) => !o)}>
        <InfoIcon weight="regular" aria-hidden />
      </button>
      {open && (
        // spans: this sits inside a paragraph (the stats line)
        <span className={s.speedPop} role="dialog" aria-label={SPEED_TITLE} data-popover="speed">
          <span className={s.speedPopTitle}>{SPEED_TITLE}</span>
          <span className={s.speedPopText}>{speedNote(link)}</span>
          <button
            type="button"
            className={s.speedPopLink}
            onClick={() => {
              setOpen(false)
              dispatch({ type: 'openPanel', panel: 'help', topic: 'Report a problem' })
            }}
          >
            {SPEED_REPORT}
          </button>
        </span>
      )}
    </span>
  )
}

/** Its place and its look, where the same line isn't the one that's seen (Meter.tsx) */
export function SpeedInfoPicture() {
  return (
    <span className={s.speedInfo} aria-hidden>
      <span className={s.speedInfoBtn}>
        <InfoIcon weight="regular" />
      </span>
    </span>
  )
}
