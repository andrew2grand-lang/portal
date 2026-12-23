import { useLayoutEffect, useRef, useState } from 'react'
import type { CoreMessage } from '../core/bridge'
import { layout, sizesFrom, wholeTitle } from './popupLogic'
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
    const width = (part: string) => el.querySelector(`[data-ruler='${part}']`)?.getBoundingClientRect().width ?? 0
    const measure = () => {
      if (over || !el.isConnected) return
      const css = getComputedStyle(el)
      const next = layout({ title: width('title'), line: width('line'), keys: width('keys') }, sizesFrom((token) => css.getPropertyValue(`--${token}`)))
      setDrawn((now) => (now?.id === id && now.message === message && JSON.stringify(now.layout) === JSON.stringify(next) ? now : { id, message, layout: next }))
    }
    const watch = new ResizeObserver(measure)
    const start = () => {
      measure()
      if (!over) for (const part of el.children) watch.observe(part)
    }
    const letters = missingLetters(el, message)
    if (letters) void letters.then(start)
    else start()
    return () => {
      over = true
      watch.disconnect()
    }
  }, [id, message])
  return [ruler, drawn] as const
}

/** The app's own letters for these words, if they aren't there yet */
function missingLetters(el: Element, message: CoreMessage): Promise<unknown> | null {
  const text = [wholeTitle(message), message.line, ...message.keys.map((k) => k.label)].join(' ')
  const font = `600 12px ${getComputedStyle(el).fontFamily}`
  try {
    if (document.fonts.check(font, text)) return null
    const late = new Promise((done) => setTimeout(done, LETTERS))
    return Promise.race([document.fonts.load(font, text).catch(() => {}), late])
  } catch {
    return null
  }
}
