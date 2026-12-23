import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { BLINK, OPENS, watchPresses, whileWorking } from './working'

/** As much of a key as it needs (there's no browser in these tests) */
class El {
  marks = new Map<string, string>()
  key: El | null
  constructor(key?: El | null) {
    this.key = key === undefined ? this : key
  }
  closest = () => this.key
  hasAttribute = (n: string) => this.marks.has(n)
  getAttribute = (n: string) => this.marks.get(n) ?? null
  setAttribute = (n: string, v: string) => void this.marks.set(n, v)
  removeAttribute = (n: string) => void this.marks.delete(n)
  toggleAttribute = (n: string, on: boolean) => (on ? this.setAttribute(n, '') : this.removeAttribute(n))
}
let click: (e: { target: El }) => void = () => {}
let stop = () => {}
let at: { a: El; in: El; b: El; p: El }
beforeEach(() => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'performance'] })
  vi.stubGlobal('window', globalThis)
  const a = new El()
  at = { a, in: new El(a), b: new El(), p: new El(null) }
  stop = watchPresses({ addEventListener: (_: string, f: never) => (click = f), removeEventListener: () => {} } as unknown as Document)
})
afterEach(() => {
  stop()
  vi.unstubAllGlobals()
  vi.useRealTimers()
})
const el = (id: keyof typeof at) => ({ click: () => click({ target: at[id] }), hasAttribute: at[id].hasAttribute })
const works = (id: keyof typeof at) => at[id].hasAttribute('data-working') && at[id].getAttribute('aria-busy') === 'true'
const later = () => {
  let done = () => {}
  let failed: (why: unknown) => void = () => {}
  const answer = new Promise<void>((yes, no) => {
    done = yes
    failed = no
  })
  return { answer, done, failed }
}

describe('a key whose answer takes a moment (Mission 11 §13.2)', () => {
  it('shows it after a blink, and stops when the answer is there', async () => {
    const a = later()
    el('in').click()
    whileWorking(a.answer)
    expect(works('a')).toBe(false)
    vi.advanceTimersByTime(BLINK)
    expect(works('a')).toBe(true)
    expect(works('b')).toBe(false)
    a.done()
    await a.answer
    await Promise.resolve()
    expect(el('a').hasAttribute('data-working') || el('a').hasAttribute('aria-busy')).toBe(false)
  })

  it('shows nothing when the answer comes at once, as it nearly always does', async () => {
    el('a').click()
    whileWorking(Promise.resolve())
    await Promise.resolve()
    await Promise.resolve()
    vi.advanceTimersByTime(1000)
    expect(works('a')).toBe(false)
  })

  it('stops for a refusal too, and two answers for one key are both waited for', async () => {
    const [one, two] = [later(), later()]
    el('b').click()
    whileWorking(one.answer)
    whileWorking(two.answer)
    vi.advanceTimersByTime(BLINK)
    one.failed('no')
    await one.answer.catch(() => {})
    await Promise.resolve()
    expect(works('b')).toBe(true)
    two.done()
    await two.answer
    await Promise.resolve()
    expect(works('b')).toBe(false)
  })

  it('a window of the system’s: until it’s surely there, not until somebody closes it', async () => {
    const picker = later()
    el('a').click()
    void whileWorking(picker.answer, OPENS)
    vi.advanceTimersByTime(BLINK + OPENS - 1)
    expect(works('a')).toBe(true)
    vi.advanceTimersByTime(1)
    expect(works('a')).toBe(false)
    picker.done()
    await picker.answer
    await Promise.resolve()
    expect(works('a')).toBe(false)
  })

  it('what the window asks by itself marks no key', () => {
    el('a').click()
    vi.advanceTimersByTime(500)
    whileWorking(later().answer)
    el('p').click()
    whileWorking(later().answer)
    vi.advanceTimersByTime(500)
    expect(works('a')).toBe(false)
  })
})
