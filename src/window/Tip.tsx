/* A first-time tip (Mission 10 §2, Mission 11 §8.1, ref 13): one the first time Send, Clipboard or Shelf opens, while
   nothing else is going on. A lit edge and a lit bulb, so that it's seen; what it's about as its title. It stands
   where a note would (WindowNote.tsx: one of them at a time), never over a key. × puts it away, and so does doing
   what it says, going elsewhere, or ten seconds. What it says, and when: engine/tips.ts. */
import { useEffect, useId, useLayoutEffect, useRef, useState } from 'react'
import type { KeyboardEvent } from 'react'
import { motion } from 'motion/react'
import { LightbulbIcon, XIcon } from '@phosphor-icons/react'
import { Key } from '../components/Key/Key'
import { usePortal, useReducedMotionPref } from '../engine/context'
import { TIP_MS, didIt, loadSeen, markSeen, nextTip, tipScreen, tipsMay } from '../engine/tips'
import type { Tip as Words } from '../engine/tips'
import { viewFor } from '../engine/views'
import { floats } from '../styles/motion'
import { useClock, useFocusBack } from './floating'
import { usePageOpen } from './stage/openPage'
import { useSide } from './WindowContext'
import s from './Tip.module.css'

/** A moment after the screen has come (ms); and as long again while a menu or a small card is open */
const COMES = 700
/** Seen, once it has been there this long: somebody who only passes through gets it the next time */
const SEEN = 1000

export function useTip(): { tip: Words | null; close: () => void } {
  const { world } = usePortal()
  const side = useSide()
  const view = viewFor(world)
  const screen = tipScreen(world, view)
  // (never over a page somebody writes on)
  const page = usePageOpen()
  const may = tipsMay(world) && !page
  /** The one that's up, and when what it says was last done before it came */
  const [up, setUp] = useState<{ tip: Words; did: number } | null>(null)
  const now = useRef({ world, view })
  useEffect(() => {
    now.current = { world, view }
  })
  // Something else has the window, it's another screen's, or it has been done
  if (up && !(may && up.tip.id === screen && didIt(up.tip.id, world) <= up.did)) setUp(null)
  useEffect(() => {
    if (!screen || !may) return
    let timer = 0
    const look = () => {
      if (document.querySelector('[role="menu"], [role="dialog"]')) return void (timer = window.setTimeout(look, COMES))
      const { world, view } = now.current
      const tip = nextTip(world, view, side, loadSeen())
      if (tip) setUp({ tip, did: didIt(tip.id, world) })
    }
    timer = window.setTimeout(look, COMES)
    return () => window.clearTimeout(timer)
  }, [screen, may, side])
  const close = () => {
    if (up) markSeen(up.tip.id)
    setUp(null)
  }
  return { tip: up?.tip ?? null, close }
}

export function Tip({ tip, close, onKey, settle }: { tip: Words; close: () => void; onKey: () => void; settle: (el: HTMLElement) => void }) {
  const reduced = useReducedMotionPref()
  const id = useId()
  const card = useRef<HTMLElement>(null)
  useLayoutEffect(() => {
    if (card.current) settle(card.current)
  }, [settle])
  useEffect(() => {
    const timer = window.setTimeout(() => markSeen(tip.id), SEEN)
    return () => window.clearTimeout(timer)
  }, [tip.id])
  const { hold, letGo } = useClock(TIP_MS, close)
  const focus = useFocusBack(card)
  const onKeyDown = (e: KeyboardEvent) => {
    if (e.key !== 'Escape') return
    e.preventDefault()
    e.stopPropagation()
    close()
  }
  return (
    <motion.section
      ref={card}
      className={s.tip}
      aria-labelledby={`${id}-title`}
      data-note={`tip-${tip.id}`}
      data-note-kind="tip"
      {...floats(reduced)}
      onKeyDown={onKeyDown}
      onFocus={focus.came}
      onPointerEnter={hold}
      onPointerLeave={letGo}
    >
      {/* The light that runs round its edge once, as it comes */}
      <span className={s.edge} aria-hidden>
        <span className={s.light} />
      </span>
      <span className={s.icon} aria-hidden>
        <LightbulbIcon weight="fill" />
      </span>
      <div className={s.words} role="status">
        <p id={`${id}-title`} className={s.title} data-note-title="">
          {tip.title}
        </p>
        <p className={s.text} data-note-line="">
          {tip.text}
        </p>
      </div>
      {tip.key && (
        <div className={s.keys} data-note-keys="">
          <Key
            size="sm"
            onClick={() => {
              close()
              onKey()
            }}
          >
            {tip.key}
          </Key>
        </div>
      )}
      <button type="button" className={s.close} aria-label="Dismiss" title="Dismiss" onClick={close}>
        <XIcon aria-hidden />
      </button>
    </motion.section>
  )
}
