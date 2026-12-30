/* An ⓘ next to a speed (Mission 10 §4, refs/03). It opens a small popover: the speed
   depends on your router, how far away it is and what else uses the network, and
   Ithmo sends as fast as the network allows, with a way to report one that seems
   far too slow, right here (Mission 11 §11.2). Esc or a click outside closes it. */
import { InfoIcon } from '@phosphor-icons/react'
import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { createPortal } from 'react-dom'
import { usePortal } from '../../engine/context'
import { SPEED_ASKS, SPEED_REPORT, SPEED_TITLE, notePlace, speedNote } from '../../engine/speedNote'
import type { Link } from '../../engine/types'
import s from './Stage.module.css'

/** `about`: what a report from here says, at the moment it's asked for */
export function SpeedInfo({ link, about }: { link: Link; about: () => string }) {
  const { dispatch } = usePortal()
  /** Open: the card it's drawn in. Not beside the ⓘ: there the numbers push it about as they
      change, and the area that scrolls cuts it off */
  const [card, setCard] = useState<HTMLElement | null>(null)
  const info = useRef<HTMLButtonElement>(null)
  const note = useRef<HTMLDivElement>(null)
  const close = () => setCard(null)
  useLayoutEffect(() => {
    if (!card || !info.current || !note.current) return
    const { offsetWidth: width, offsetHeight: height } = note.current
    const { x, y } = notePlace(card.getBoundingClientRect(), info.current.getBoundingClientRect(), { width, height })
    note.current.style.left = `${x}px`
    note.current.style.top = `${y}px`
    // Its words are read out, and Tab goes on to what's in it
    note.current.focus({ preventScroll: true })
  }, [card])
  useEffect(() => {
    if (!card) return
    const onDown = (e: PointerEvent) => {
      const t = e.target as Node
      if (!note.current?.contains(t) && !info.current?.contains(t)) close()
    }
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault()
        e.stopPropagation()
        close()
        info.current?.focus()
      }
    }
    window.addEventListener('pointerdown', onDown, true)
    window.addEventListener('keydown', onKey, true)
    // (in another size of window the ⓘ is somewhere else)
    window.addEventListener('resize', close)
    return () => {
      window.removeEventListener('pointerdown', onDown, true)
      window.removeEventListener('keydown', onKey, true)
      window.removeEventListener('resize', close)
    }
  }, [card])
  return (
    <span className={s.speedInfo}>
      <button
        ref={info}
        type="button"
        className={s.speedInfoBtn}
        aria-label={SPEED_TITLE}
        aria-haspopup="dialog"
        aria-expanded={card !== null}
        onClick={(e) => setCard(card ? null : e.currentTarget.closest<HTMLElement>('[data-stage-card]'))}
      >
        <InfoIcon weight="regular" aria-hidden />
      </button>
      {card &&
        createPortal(
          <div ref={note} className={s.speedPop} role="dialog" aria-label={SPEED_TITLE} tabIndex={-1} data-popover="speed">
            <p className={s.speedPopTitle}>{SPEED_TITLE}</p>
            <p className={s.speedPopText}>{speedNote(link)}</p>
            <p className={s.speedPopAsks}>
              {SPEED_ASKS}{' '}
              <button
                type="button"
                className={s.speedPopLink}
                onClick={() => {
                  close()
                  // (the keyboard comes back to the ⓘ after the sheet: this key is gone by then)
                  info.current?.focus()
                  dispatch({ type: 'openReport', about: about() })
                }}
              >
                {SPEED_REPORT}
              </button>
            </p>
          </div>,
          card,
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
