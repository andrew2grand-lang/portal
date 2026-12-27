/* The page is loaded once, when Ithmo starts (Mission 11 §6): F5, Ctrl+R and "Reload" in the web view's
   own menu would throw away what's being typed for the Shelf, and the list of what's to be sent. */
import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { stayLoaded } from './stayLoaded'

/** A window with this in it; `key` and `menu` say whether the web view would still act on what happened there */
function windowWith({ dev = false, typed = false, selected = '' } = {}) {
  const win = Object.assign(new EventTarget(), { getSelection: () => ({ isCollapsed: !selected }) })
  stayLoaded(win as unknown as Window, { dev, typed: () => typed })
  return {
    key: (keyCode: number, over: object = {}) => win.dispatchEvent(Object.assign(new Event('keydown', { cancelable: true }), { keyCode, ctrlKey: false, metaKey: false, altKey: false, ...over })),
    menu: (inText = false) => {
      const e = new Event('contextmenu', { cancelable: true })
      Object.defineProperty(e, 'target', { value: { closest: () => (inText ? {} : null) } })
      return win.dispatchEvent(e)
    },
  }
}
const [R, F5, REFRESH] = [82, 116, 168]

describe('the page stays loaded', () => {
  it('no key loads it again, whatever the keyboard’s language: they’re known by their number', () => {
    const { key } = windowWith()
    expect([key(F5), key(F5, { ctrlKey: true }), key(F5, { shiftKey: true }), key(REFRESH), key(R, { ctrlKey: true, key: 'к' }), key(R, { metaKey: true }), key(R, { ctrlKey: true, shiftKey: true })]).toEqual(Array(7).fill(false))
  })
  it('every other key is left alone: an R, and ® with AltGr', () => {
    const { key } = windowWith()
    expect([key(R), key(R, { shiftKey: true }), key(R, { ctrlKey: true, altKey: true }), key(84, { ctrlKey: true }), key(115)]).toEqual(Array(5).fill(true))
  })
  it('nor does the web view’s own menu; it’s there where there’s something to copy or to paste into', () => {
    expect(windowWith().menu()).toBe(false)
    expect(windowWith().menu(true)).toBe(true)
    expect(windowWith({ selected: '192.168.1.20' }).menu()).toBe(true)
  })
  it('while Ithmo is being made it can be reloaded, except with something typed', () => {
    expect([windowWith({ dev: true }).key(F5), windowWith({ dev: true }).menu()]).toEqual([true, true])
    expect([windowWith({ dev: true, typed: true }).key(F5), windowWith({ dev: true, typed: true }).menu()]).toEqual([false, false])
  })
  it('in every window, before anything of it is there', () => {
    const main = readFileSync('src/main.tsx', 'utf8')
    expect(main.indexOf('stayLoaded(window')).toBeGreaterThan(0)
    expect(main.indexOf('stayLoaded(window')).toBeLessThan(main.indexOf('await import('))
  })
  it('nor does Ithmo itself while something typed would be lost', () => {
    const core = readFileSync('src/core/CoreProvider.tsx', 'utf8')
    const calls = core.split('location.reload()')
    expect(calls.length).toBe(2) // (another place that does it needs the same look first)
    expect(calls[0].slice(-400)).toContain('if (wouldBeLost()) {')
  })
})
