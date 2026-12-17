// The tour's spotlight and tip card (Mission 09 §1.3): everything dims but one
// target, shown through a rounded cut-out with a thin blue → purple → orange
// edge; a 300 px card beside it says what to do. The target stays clickable;
// the rest of the window doesn't take clicks while the card is up.
// Keyboard: Esc = Skip tour, Return = the card's key. Focus moves to the card
// and screen readers read its title and text.
import { useCallback, useEffect, useId, useLayoutEffect, useRef, useState } from 'react'
import { Key } from '../Key/Key'
import { CARD_W, MARGIN, placeCard } from './place'
import type { Rect } from './place'
import s from './Spotlight.module.css'

/** Room around the target inside the cut-out */
const PAD = 6

export interface SpotlightProps {
  /** A selector for the target (`[data-tour="pair"]`), measured again on every resize */
  target?: string
  /** No target to point at (the menu bar or tray, outside the window): the card
      sits in this corner with a small arrow towards it */
  corner?: 'top-right' | 'bottom-right'
  step: number
  total: number
  title: string
  text: string
  keyLabel?: string
  onKey?: () => void
  onSkip: () => void
}

function measure(selector?: string): Rect | null {
  const el = selector ? document.querySelector(selector) : null
  if (!el) return null
  const r = el.getBoundingClientRect()
  // Hidden (display: none) or not laid out: nothing to point at
  if (r.width === 0 && r.height === 0) return null
  return { top: r.top - PAD, left: r.left - PAD, width: r.width + 2 * PAD, height: r.height + 2 * PAD }
}

const same = (a: Rect | null, b: Rect | null) =>
  a === b || (!!a && !!b && a.top === b.top && a.left === b.left && a.width === b.width && a.height === b.height)

export function Spotlight({ target, corner, step, total, title, text, keyLabel, onKey, onSkip }: SpotlightProps) {
  const id = useId()
  const card = useRef<HTMLDivElement>(null)
  const [hole, setHole] = useState<Rect | null>(null)
  const [view, setView] = useState({ width: window.innerWidth, height: window.innerHeight })
  const [cardH, setCardH] = useState(0)

  const remeasure = useCallback(() => {
    const next = measure(target)
    setHole((h) => (same(h, next) ? h : next))
    setView((v) => (v.width === window.innerWidth && v.height === window.innerHeight ? v : { width: window.innerWidth, height: window.innerHeight }))
    if (card.current) {
      const h = card.current.offsetHeight
      setCardH((c) => (c === h ? c : h))
    }
  }, [target])

  // Measured a frame after each step renders (the card is invisible until then)
  useLayoutEffect(() => {
    const frame = requestAnimationFrame(remeasure)
    return () => cancelAnimationFrame(frame)
  }, [remeasure, step, title, text])
  useEffect(() => {
    window.addEventListener('resize', remeasure)
    // The target can move, or go, without the window resizing (files chosen
    // on step 2 swap the drop area for the send list): look again often
    const every = window.setInterval(remeasure, 250)
    return () => {
      window.removeEventListener('resize', remeasure)
      window.clearInterval(every)
    }
  }, [remeasure])

  // Focus to the card at each step, so the keyboard and screen readers start there
  useEffect(() => {
    card.current?.focus()
  }, [step])

  useEffect(() => {
    // Captured first, so Esc skips the tour and doesn't also close a panel
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault()
        e.stopPropagation()
        onSkip()
        return
      }
      // Return is the card's key, unless a key or a field has the focus
      const focused = e.target instanceof Element && e.target.closest('button, a, input, textarea, select, [contenteditable]')
      if (e.key === 'Enter' && keyLabel && onKey && !focused) {
        e.preventDefault()
        onKey()
      }
    }
    window.addEventListener('keydown', onKeyDown, true)
    return () => window.removeEventListener('keydown', onKeyDown, true)
  }, [onSkip, onKey, keyLabel])

  // Pointing at something that isn't on screen now (the send list replaced
  // the drop area, a pairing took over): just the card, nothing dimmed or
  // blocked, so the window stays usable
  const lost = !!target && !hole
  const at = hole
    ? placeCard(hole, { width: CARD_W, height: cardH }, view)
    : corner === 'bottom-right'
      ? { top: view.height - MARGIN - cardH, left: view.width - MARGIN - Math.min(CARD_W, view.width - 2 * MARGIN), width: Math.min(CARD_W, view.width - 2 * MARGIN), side: 'above' as const }
      : { top: MARGIN + 10, left: view.width - MARGIN - Math.min(CARD_W, view.width - 2 * MARGIN), width: Math.min(CARD_W, view.width - 2 * MARGIN), side: 'below' as const }

  return (
    <div className={s.root} data-ready={cardH ? '' : undefined}>
      {hole ? (
        <>
          <div className={s.hole} style={{ top: hole.top, left: hole.left, width: hole.width, height: hole.height }} aria-hidden />
          {/* Clicks outside the cut-out go nowhere; the target itself stays live */}
          <div className={s.block} style={{ top: 0, left: 0, right: 0, height: Math.max(0, hole.top) }} />
          <div className={s.block} style={{ top: hole.top + hole.height, left: 0, right: 0, bottom: 0 }} />
          <div className={s.block} style={{ top: hole.top, left: 0, width: Math.max(0, hole.left), height: hole.height }} />
          <div className={s.block} style={{ top: hole.top, left: hole.left + hole.width, right: 0, height: hole.height }} />
        </>
      ) : lost ? null : (
        <div className={s.scrim} />
      )}
      <div
        ref={card}
        className={s.card}
        role="dialog"
        aria-labelledby={`${id}-title`}
        aria-describedby={`${id}-text`}
        tabIndex={-1}
        data-side={at.side}
        data-corner={hole ? undefined : (corner ?? 'top-right')}
        style={{ top: at.top, left: at.left, width: at.width }}
      >
        <span className={s.pill}>
          {step} of {total}
        </span>
        <h2 id={`${id}-title`} className={s.title}>
          {title}
        </h2>
        <p id={`${id}-text`} className={s.text}>
          {text}
        </p>
        <div className={s.foot}>
          <Dots step={step} total={total} />
          <button type="button" className={s.skip} onClick={onSkip}>
            Skip tour
          </button>
          {keyLabel && onKey && (
            <Key size="sm" variant="ink" onClick={onKey}>
              {keyLabel}
            </Key>
          )}
        </div>
      </div>
    </div>
  )
}

/** Progress: the current step a short gradient bar, the others dots */
export function Dots({ step, total }: { step: number; total: number }) {
  return (
    <span className={s.dots} aria-hidden>
      {Array.from({ length: total }, (_, i) => (
        <span key={i} className={s.dot} data-on={i + 1 === step ? '' : undefined} data-done={i + 1 < step ? '' : undefined} />
      ))}
    </span>
  )
}

/** Step 1 steps aside while the pairing sheet is open: a slim strip at the
    sheet's top says where the tour is, with Skip (§3.1, ref 05) */
export function TourStrip({ step, total, title, onSkip }: { step: number; total: number; title: string; onSkip: () => void }) {
  return (
    <div className={s.strip} role="status">
      <span className={s.stripText}>
        <b>
          {step} of {total}
        </b>{' '}
        · {title}
      </span>
      <Dots step={step} total={total} />
      <button type="button" className={s.skip} onClick={onSkip}>
        Skip
      </button>
    </div>
  )
}
