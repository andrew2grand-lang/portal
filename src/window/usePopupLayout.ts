import { useLayoutEffect, useRef, useState } from 'react'
import { letters } from '../components/FileName/splitName'
import type { CoreMessage } from '../core/bridge'
import { fitLine, layout, lineRoom, sizesFrom, wholeTitle } from './popupLogic'
import type { Layout } from './popupLogic'

export interface Drawn {
  id: number
  message: CoreMessage
  layout: Layout
}

/** How long its letters may keep it waiting (ms). They come with the app, so they're there in a few */
const LETTERS = 400

/** Measures a message before anything of it is drawn. Gives back the ruler's place, and what can be
    drawn: nothing at first, and the one before until the next one is measured. Measured again when
    its words turn out to be of another width after all (letters that came late, another screen) */
export function usePopupLayout(id: number, message: CoreMessage) {
  const ruler = useRef<HTMLDivElement>(null)
  const [drawn, setDrawn] = useState<Drawn | null>(null)
  useLayoutEffect(() => {
    const el = ruler.current
    if (!el) return
    let over = false
    const part = (name: string) => el.querySelector(`[data-ruler='${name}']`)
    const width = (name: string) => part(name)?.getBoundingClientRect().width ?? 0
    const measure = () => {
      if (over || !el.isConnected) return
      const css = getComputedStyle(el)
      const sizes = sizesFrom((token) => css.getPropertyValue(`--${token}`))
      const name = part('head') && { letters: reaches(part('head')!, sizes.maxOpen), dots: width('dots'), rest: width('rest') }
      const [whole, keys] = [width('line'), width('keys')]
      const measured = measures(part('line'))
      const says = fitLine(message.line, message.names ?? [], (words) => (words === message.line ? whole : measured(words)), lineRoom(keys, sizes))
      const shortened = says !== message.line
      const next = { ...layout({ title: width('title'), line: shortened ? measured(says) : whole, keys, name: name ?? undefined }, sizes), ...(shortened && { says }) }
      setDrawn((now) => (now?.id === id && now.message === message && JSON.stringify(now.layout) === JSON.stringify(next) ? now : { id, message, layout: next }))
    }
    const watch = new ResizeObserver(measure)
    const start = () => {
      measure()
      if (!over) for (const part of el.children) watch.observe(part)
    }
    const late = missingLetters(el, message)
    if (late) void late.then(start)
    else start()
    return () => {
      over = true
      watch.disconnect()
    }
  }, [id, message])
  return [ruler, drawn] as const
}

/** How wide any words are in this one's letters (px), a pixel more than less: a browser would cut them for a fraction */
function measures(el: Element | null): (words: string) => number {
  const pen = document.createElement('canvas').getContext('2d')
  if (!el || !pen) return () => 0
  const { fontStyle, fontWeight, fontSize, fontFamily } = getComputedStyle(el)
  pen.font = `${fontStyle} ${fontWeight} ${fontSize} ${fontFamily}`
  return (words) => Math.ceil(pen.measureText(words).width) + 1
}

/** How far each letter of a name reaches (px), up to the one that's too far for any pop-up */
function reaches(el: Element, far: number): number[] {
  const text = el.firstChild
  if (!text) return []
  const range = document.createRange()
  range.setStart(text, 0)
  const all: number[] = []
  let end = 0
  for (const letter of letters(text.textContent ?? '')) {
    range.setEnd(text, (end += letter.length))
    all.push(range.getBoundingClientRect().width)
    if (all[all.length - 1] > far) break
  }
  return all
}

const font = (el: Element) => `600 12px ${getComputedStyle(el).fontFamily}`

/** Fetches the app's letters before there's anything to write with them: a browser waits until then,
    and the first message would have to wait for them */
export const fetchLetters = () => void document.fonts.load(font(document.body)).catch(() => {})

/** The app's own letters for these words, if they aren't there yet */
function missingLetters(el: Element, message: CoreMessage): Promise<unknown> | null {
  const text = [wholeTitle(message), message.line, ...message.keys.map((k) => k.label)].join(' ')
  try {
    if (document.fonts.check(font(el), text)) return null
    const late = new Promise((done) => setTimeout(done, LETTERS))
    return Promise.race([document.fonts.load(font(el), text).catch(() => {}), late])
  } catch {
    return null
  }
}
