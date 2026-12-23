/* The page of Ithmo's own pop-up (Mission 11 §7.1, ref 11): what Ithmo says while its window isn't
   in front, small and low in the middle of the screen, and open when somebody points at it. The app
   (src-tauri/src/popup) decides everything about it: when it comes, opens, gets small and goes, and
   what a key does. This only draws it, moves it, and says what was pressed. No core, no window
   around it; its window is see-through and never has the keyboard. */
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react'
import { listen } from '@tauri-apps/api/event'
import { animate, useMotionValue, useReducedMotion, useTransform } from 'motion/react'
import type { MotionValue, Transition } from 'motion/react'
import { POPUP_EVENT, popup } from '../core/popup'
import type { PopupEvent, PopupPointer, PopupPress } from '../core/popup'
import { pop } from '../styles/motion'
import { EMPTY, onePress, spoken, step, urgent } from './popupLogic'
import type { Happens, Stage } from './popupLogic'
import { PopupRuler, PopupShape } from './PopupShape'
import { fetchLetters, usePopupLayout } from './usePopupLayout'
import s from './Popup.module.css'

/** How long a key looks pressed when the app says it was (ms) */
const PRESSED = 140
/** How long it waits for the app to have put the window there before it moves (ms) */
const ANSWER = 200
/** A window nobody sees draws no frames, so nothing on it ever ends: then it's gone after this (ms) */
const UNSEEN = 600

export function Popup() {
  const [stage, setStage] = useState<Stage>(EMPTY)
  const now = useRef<Stage>(EMPTY)
  const tell = useCallback((what: Happens) => {
    const next = step(now.current, what)
    now.current = next.stage
    setStage(next.stage)
    for (const id of next.gone) quietly(popup.gone(id))
  }, [])

  const [over, setOver] = useState<PopupPress | null>(null)
  const [down, setDown] = useState<PopupPress | null>(null)
  const [counts] = useState(onePress)
  const press = useCallback((id: number, does: PopupPress) => counts(id, performance.now()) && quietly(popup.press(id, does)), [counts])
  const point = useCallback((what: PopupPointer) => {
    const key = what.x === null ? null : document.elementFromPoint(what.x, what.y)?.closest<HTMLElement>('[data-does]')
    const does = (key?.dataset.does ?? null) as PopupPress | null
    if (what.type === 'point') return setOver(does)
    if (!key) return
    setDown(does)
    window.setTimeout(() => setDown(null), PRESSED)
    // A real click, so that it does what one does
    key.click()
  }, [])

  useEffect(() => {
    let over = false
    let heard = false
    let stop = () => {}
    const hear = ({ payload }: { payload: PopupEvent }) => {
      if (over) return
      if (payload.type === 'point' || payload.type === 'press') return point(payload)
      heard ||= payload.type === 'show'
      tell(payload)
    }
    const start = async () => {
      // Listening first: nothing is said in between that nobody hears
      const unlisten = await listen<PopupEvent>(POPUP_EVENT, hear)
      if (over) return unlisten()
      stop = unlisten
      const first = await popup.ready()
      // An event that came meanwhile is newer than the answer
      if (first && !heard && !over) tell(first)
    }
    fetchLetters()
    quietly(start())
    return () => {
      over = true
      stop()
    }
  }, [tell, point])

  const { on, leaving } = stage
  useAppearance(on?.dark)
  // Said when it's there, not before: a screen reader may not listen to a window that isn't
  const [came, setCame] = useState(0)
  const says = on && !leaving && came === on.turn ? spoken(on.message) : ''
  const alert = !!on && urgent(on.message.kind)
  return (
    <main className={s.page} data-popup-page="" data-leaving={leaving ? '' : undefined} onContextMenu={(e) => e.preventDefault()}>
      <p className="sr-only" role="status">
        {alert ? '' : says}
      </p>
      <p className="sr-only" role="alert">
        {alert ? says : ''}
      </p>
      {on && <Pop key={on.turn} shown={on} leaving={leaving} over={over} down={down} onPress={press} onCame={setCame} onOut={() => tell({ type: 'out' })} />}
    </main>
  )
}

interface PopProps {
  shown: NonNullable<Stage['on']>
  leaving: boolean
  over: PopupPress | null
  down: PopupPress | null
  onPress(id: number, does: PopupPress): void
  onCame(turn: number): void
  onOut(): void
}

/** One pop-up, from the moment it comes up until it has gone down */
function Pop({ shown: { id, message, open, turn }, leaving, over, down, onPress, onCame, onOut }: PopProps) {
  const reduced = !!useReducedMotion()
  const [ruler, drawn] = usePopupLayout(id, message)

  // The app hears how wide it is before anything of it moves, and again when other words change that
  const [ready, setReady] = useState(false)
  const said = useRef('')
  useEffect(() => {
    if (!drawn) return
    const { small, open } = drawn.layout
    const widths = [drawn.id, small, open].join()
    if (said.current === widths) return
    said.current = widths
    void soon(popup.size(drawn.id, small, open)).then(() => setReady(true))
  }, [drawn])

  /* It comes up, and goes back down */
  const here = useMotionValue(0)
  useEffect(() => {
    if (!ready || leaving) return
    animate(here, 1, reduced ? pop.fade : pop.in)
    onCame(turn)
  }, [ready, leaving, reduced, here, onCame, turn])
  const out = useRef(onOut)
  useEffect(() => {
    out.current = onOut
  })
  useEffect(() => {
    if (!leaving) return
    // Nobody has seen it yet
    if (here.get() === 0) return out.current()
    const goes = animate(here, 0, { ...(reduced ? pop.fade : pop.out), onComplete: () => out.current() })
    const unseen = window.setTimeout(() => out.current(), UNSEEN)
    return () => {
      goes.stop()
      window.clearTimeout(unseen)
    }
  }, [leaving, reduced, here])
  const y = useTransform(here, (v) => pop.below * (1 - v))
  const scale = useTransform(here, (v) => pop.smaller + (1 - pop.smaller) * v)

  /* It opens, and gets small again. Its line and its keys show once the shape has passed them */
  const at = useMotionValue(open ? 1 : 0)
  // Turned round at speed the spring can swing past its end: never smaller than small, nor larger than open
  const between = useTransform(at, (v) => Math.min(1, Math.max(0, v)))
  const [line, fadeLine] = useFade(open, pop.show, pop.hideLine)
  const [keys, fadeKeys] = useFade(open, pop.show, pop.hideKeys)
  const { lineFrom = 1, keysFrom = 1 } = drawn?.layout ?? {}
  useEffect(() => {
    if (reduced) return
    if (ready) animate(at, open ? 1 : 0, pop.open)
    else at.jump(open ? 1 : 0)
    const look = () => {
      fadeLine(open && at.get() >= lineFrom)
      fadeKeys(open && at.get() >= keysFrom)
    }
    look()
    return at.on('change', look)
  }, [open, ready, reduced, at, fadeLine, fadeKeys, lineFrom, keysFrom])

  /* As wide as its words, also when those change */
  const small = useMotionValue(0)
  const wide = useMotionValue(0)
  useLayoutEffect(() => {
    if (!drawn) return
    for (const [width, to] of [[small, drawn.layout.small], [wide, drawn.layout.open]] as const) {
      if (ready && !reduced) animate(width, to, pop.glide)
      else width.jump(to)
    }
  }, [drawn, ready, reduced, small, wide])

  /* With reduced motion nothing grows: the open one fades in over the small one, and out again */
  const [card, fadeCard] = useFade(open, pop.fade, pop.fade)
  useEffect(() => {
    if (reduced) fadeCard(open)
  }, [open, reduced, fadeCard])
  const cardShows = useTransform(() => here.get() * card.get())
  // (once it's covered it isn't there: two shadows on top of each other are darker than one)
  const pillShows = useTransform(() => (card.get() < 1 ? here.get() : 0))

  const all = drawn && { message: drawn.message, layout: drawn.layout, small, wide, over, down, onPress: (does: PopupPress) => onPress(drawn.id, does) }
  return (
    <>
      <PopupRuler ref={ruler} message={message} />
      {all && !reduced && <PopupShape {...all} open={open} at={between} line={line} keys={keys} style={{ y, scale, opacity: here }} />}
      {all && reduced && (
        <>
          <PopupShape {...all} open={false} at={0} line={0} keys={0} away={open} style={{ opacity: pillShows }} />
          <PopupShape {...all} open={open} at={1} line={1} keys={1} away={!open} style={{ opacity: cardShows }} />
        </>
      )}
    </>
  )
}

/** Something that shows or doesn't, and fades between the two from wherever it is */
function useFade(shows: boolean, comes: Transition, goes: Transition): [MotionValue<number>, (shows: boolean) => void] {
  const value = useMotionValue(shows ? 1 : 0)
  const to = useRef(shows)
  const fade = useCallback(
    (shows: boolean) => {
      if (to.current === shows) return
      to.current = shows
      animate(value, shows ? 1 : 0, shows ? comes : goes)
    },
    [value, comes, goes],
  )
  return [value, fade]
}

/** Drawn as Ithmo's Appearance says, or as the computer is when it follows that */
function useAppearance(dark: boolean | null | undefined) {
  useLayoutEffect(() => {
    if (dark === undefined) return
    const computer = window.matchMedia('(prefers-color-scheme: dark)')
    const put = () => {
      document.documentElement.dataset.theme = (dark ?? computer.matches) ? 'dark' : 'light'
    }
    put()
    if (dark !== null) return
    computer.addEventListener('change', put)
    return () => computer.removeEventListener('change', put)
  }, [dark])
}

/** Its answer, or this much later: a pop-up that isn't answered still comes */
const soon = (answer: Promise<unknown>) => Promise.race([answer.catch(() => {}), new Promise((late) => window.setTimeout(late, ANSWER))])
/** There's nobody to tell when it doesn't work: the app has its own clock */
const quietly = (call: Promise<unknown>) => void call.catch((e: unknown) => console.warn('pop-up:', e))
