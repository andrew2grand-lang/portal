/* A key whose answer takes a moment says so (Mission 11 §13.2: every key shows something within a tenth of a
   second). The core answers in a few milliseconds nearly always, and then nothing is to be seen; but a busy drive,
   a large picture on the clipboard or a computer that has just woken can take longer, and a key that does nothing
   gets pressed again. The key that was pressed is marked from the outside, so no key has to think of it:
   `data-working` (base.css draws it) and `aria-busy`. */

/** Sooner than this nobody sees that it took anything (ms) */
export const BLINK = 70
/** A call this soon after a press came from it (ms) */
const FROM_IT = 60

const KEY = 'button, a[href], [role="switch"], [role="radio"], [role="checkbox"], [role="menuitem"]'
let last: { key: Element; at: number } | null = null

/** Remembers which key was pressed last, by pointer or keyboard */
export function watchPresses(root: Document = document): () => void {
  const pressed = (e: Event) => {
    const key = (e.target as Element | null)?.closest?.(KEY)
    last = key ? { key, at: performance.now() } : null
  }
  root.addEventListener('click', pressed, true)
  return () => root.removeEventListener('click', pressed, true)
}

const waiting = new WeakMap<Element, number>()

/** The answer to what a key asked: if it takes longer than a blink, the key shows that it's at work, for `most` ms.
    Gives the answer back */
export function whileWorking<T>(answer: Promise<T>, most?: number): Promise<T> {
  const key = last && performance.now() - last.at < FROM_IT ? last.key : null
  if (!key) return answer
  const more = (n: number) => {
    const now = (waiting.get(key) ?? 0) + n
    waiting.set(key, now)
    key.toggleAttribute('data-working', now > 0)
    if (now > 0) key.setAttribute('aria-busy', 'true')
    else key.removeAttribute('aria-busy')
  }
  let shown = false
  let end = 0
  const over = () => {
    window.clearTimeout(timer)
    window.clearTimeout(end)
    if (shown) more(-1)
    shown = false
  }
  const timer = window.setTimeout(() => {
    shown = true
    more(1)
    if (most) end = window.setTimeout(over, most)
  }, BLINK)
  answer.then(over, over)
  return answer
}

/** A window of the system's (its file picker, Finder, a browser): once it's there it speaks for itself, and its
    answer can take minutes */
export const OPENS = 3000
