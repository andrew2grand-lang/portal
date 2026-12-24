import { describe, expect, it } from 'vitest'
import { pressOnce } from './pressing'

/** Says whether the web view would still act on the key that went down here */
function windowWith() {
  const win = new EventTarget()
  pressOnce(win as unknown as Window)
  return (key: string, { repeat = false, onKey = true } = {}) => {
    const e = Object.assign(new Event('keydown', { cancelable: true }), { key, repeat })
    Object.defineProperty(e, 'target', { value: { closest: () => (onKey ? {} : null) } })
    return win.dispatchEvent(e)
  }
}

describe('a key that’s held down', () => {
  it('presses once', () => {
    const down = windowWith()
    expect([down('Enter'), down('Enter', { repeat: true }), down(' ', { repeat: true })]).toEqual([true, false, false])
  })
  it('still repeats where somebody types, and so do the arrows', () => {
    const down = windowWith()
    expect([down('Enter', { repeat: true, onKey: false }), down('ArrowDown', { repeat: true })]).toEqual([true, true])
  })
})
