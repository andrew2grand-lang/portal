import { afterEach, expect, it, vi } from 'vitest'
import { inPage } from './inpage.mjs'

afterEach(() => vi.unstubAllGlobals())

/** An element, as far as a press needs one */
const element = (name, more) => ({
  tagName: 'BUTTON',
  className: '',
  textContent: name,
  isConnected: true,
  getBoundingClientRect: () => ({ width: 40, height: 20 }),
  checkVisibility: () => true,
  closest: () => null,
  ...more,
})

/** A page with this key, which the walk has just found: what a press on it sends out is told by hand */
function page(key) {
  const listens = {}
  vi.stubGlobal('window', { addEventListener: (type, fn) => (listens[type] = fn), fetch() {} })
  vi.stubGlobal('getComputedStyle', () => ({ opacity: '1', pointerEvents: 'auto' }))
  inPage()
  const { __e2e } = window
  __e2e.found = [key]
  __e2e.forget()
  return { hears: (type, ...way) => listens[type]({ type, composedPath: () => way }), missed: () => __e2e.missed(0) }
}
const list = element('the whole row')

it('a press that begins and ends on the key has reached it', () => {
  const key = element('Private')
  const { hears, missed } = page(key)
  const icon = element('')
  hears('pointerdown', icon, key, list)
  hears('click', icon, key, list)
  expect(missed()).toBe(null)
})

it('the key may draw its icon anew, or go, once it’s pressed', () => {
  const key = element('Private', { isConnected: false })
  const { hears, missed } = page(key)
  hears('pointerdown', element('the old icon'), key, list)
  expect(missed()).toBe(null)
})

it('a switch is pressed on what’s drawn for it', () => {
  const row = element('Sound')
  const key = element('Sound', { labels: [row], getBoundingClientRect: () => ({ width: 1, height: 1 }) })
  const { hears, missed } = page(key)
  hears('pointerdown', row, list)
  hears('click', row, list)
  expect(missed()).toBe(null)
})

it('says what got the press when the key had moved on: before the mouse went down, or before it came up', () => {
  const key = element('About this speed')
  const digits = element('20.7 of 70.0 MB', { tagName: 'SPAN' })
  const before = page(key)
  before.hears('pointerdown', digits, list)
  before.hears('click', digits, list)
  expect(before.missed()).toContain('20.7 of 70.0 MB')
  const between = page(key)
  between.hears('pointerdown', key, list)
  between.hears('click', list)
  expect(between.missed()).toContain('the whole row')
})

it('a key that’s still there and wasn’t clicked wasn’t pressed', () => {
  const key = element('About this speed')
  const { hears, missed } = page(key)
  hears('pointerdown', key, list)
  expect(missed()).toBe('nothing')
})

it('only the last press counts', () => {
  const key = element('Done')
  const { hears, missed } = page(key)
  hears('pointerdown', list)
  hears('click', list)
  hears('pointerdown', key, list)
  hears('click', key, list)
  expect(missed()).toBe(null)
})
