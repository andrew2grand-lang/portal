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

it('reads a file’s name as one word, although it stands in two pieces', () => {
  const { __e2e } = (page(element('Send')), window)
  const piece = (words, more) => ({ innerText: words, textContent: words, ...more })
  const name = (head, tail) => piece(head, { nextElementSibling: piece(tail) })
  const [shown, twice, hidden, alone] = [name('film of all ', 'that.mov'), name('Costs $& more ', '.pdf'), name('not on ', 'screen.txt'), piece('no pieces')]
  vi.stubGlobal('document', { body: { innerText: 'Sending\nfilm of all \nthat.mov\n70 MB\nCosts $& more \n.pdf\nno pieces\nDone' }, querySelectorAll: () => [shown, twice, hidden, alone] })
  expect(__e2e.text()).toBe('Sending\nfilm of all that.mov\n70 MB\nCosts $& more .pdf\nno pieces\nDone')
})

/** The screen with this heading, and nothing else: its keys are inside the parts of the page (by
    selector) that are named with them */
function screen(title, ...keys) {
  const { __e2e } = (page(element('Send')), window)
  const heading = element(title, { tagName: 'H2', closest: (within) => (within.includes('[data-stage-view]') ? view : null) })
  const view = { querySelector: () => null, querySelectorAll: () => [heading] }
  const drawn = keys.map(([name, ...inside]) => {
    const key = element(name, {
      getAttribute: (what) => (what === 'aria-label' ? name : null),
      getBoundingClientRect: () => ({ left: 0, top: 0, width: 40, height: 20 }),
      contains: (other) => other === key,
      parentElement: null,
    })
    key.closest = (part) => (part === '[data-stage-view]' ? view : inside.includes(part) ? element(part, { querySelector: () => element(part) }) : part.startsWith('button') ? key : null)
    return key
  })
  let at = 0
  vi.stubGlobal('innerWidth', 500)
  vi.stubGlobal('innerHeight', 500)
  vi.stubGlobal('document', {
    getElementById: () => null,
    querySelector: () => view,
    // (what's asked for by its role is a dialog or a menu that's open)
    querySelectorAll: (what) => (what === '[data-stage-view]' ? [view] : what === 'h2' ? [heading] : what.startsWith('button') ? drawn : []),
    elementFromPoint: () => drawn[at++],
  })
  return __e2e.keys().map(({ place, name }) => `${place} · ${name}`)
}

// (the first walk on a Mac: in full screen nothing that was on the send list was found)
it('the send list has one name, in a wide window too', () => {
  expect(screen('Ready to send', ['Clear'])).toEqual(['1 item · Clear'])
  expect(screen('5 items ready to send', ['Clear'], ['Remove plan.pdf', '[aria-label="Send list"]'])).toEqual(['5 items · Clear', '5 items, the list · Remove plan.pdf'])
})

it('two keys that do the same are two all the same: the picture and the name of what came, + Add and the tile after the last one', () => {
  expect(screen('Received', ['Open plan.pdf', '[data-hero]'], ['Open plan.pdf'], ['Done'])).toEqual(['Received, the picture · Open plan.pdf', 'Received · Open plan.pdf', 'Received · Done'])
  expect(screen('2 items', ['Add more'], ['Remove plan.pdf', '[aria-label="Send list"]'], ['Add more', '[aria-label="Send list"]'])).toEqual(['2 items · Add more', '2 items, the list · Remove plan.pdf', '2 items, the list · Add more'])
})

it('reads a line in one piece, without what there’s no room for, and the whole path behind its short folder', () => {
  const { __e2e } = (page(element('Send')), window)
  const words = (text, more) => ({ nodeType: 1, tagName: 'SPAN', childNodes: [{ nodeType: 3, data: text }], checkVisibility: () => true, ...more })
  const folder = words('ithmo/Arrivals', { title: '/tmp/ithmo/Arrivals' })
  const line = (...pieces) => element(pieces.map((n) => n.childNodes[0].data).join(''), { childNodes: pieces, querySelector: () => folder })
  const [saved, other] = [line(words('700 B from Studio', { checkVisibility: () => false }), words(' · ', { checkVisibility: () => false }), words('saved in '), folder), line(words('Received'))]
  vi.stubGlobal('Node', { TEXT_NODE: 3 })
  vi.stubGlobal('document', { querySelectorAll: () => [other, saved] })
  expect(__e2e.line('saved in')).toEqual({ says: 'saved in ithmo/Arrivals', path: '/tmp/ithmo/Arrivals' })
  expect(__e2e.line('They go to')).toBe(null)
})

it('on a Mac the mouse is told where it is on the screen, too: that’s how the grid knows it moved', () => {
  const heard = []
  const key = element('Remove plan.pdf', { dispatchEvent: (e) => heard.push(e) })
  page(key)
  Object.assign(window, { screenX: 100, screenY: 40 })
  vi.stubGlobal('document', { elementFromPoint: () => key })
  for (const kind of ['PointerEvent', 'MouseEvent']) vi.stubGlobal(kind, class { constructor(type, more) { Object.assign(this, { type, ...more }) } })
  window.__e2e.move(20, 30)
  window.__e2e.press(20, 30)
  expect(heard.map((e) => e.type)).toEqual(['pointermove', 'pointermove', 'pointerdown', 'mousedown', 'pointerup', 'mouseup', 'click'])
  expect(new Set(heard.map((e) => `${e.clientX},${e.clientY} ${e.screenX},${e.screenY}`))).toEqual(new Set(['20,30 120,70']))
})

it('a note’s keys are that note’s; its × is the same one on every note', () => {
  const note = '[data-note-kind="note"]'
  expect(screen('Send to Studio', ['Try again', note], ['Dismiss', note], ['Add files'])).toEqual(['Note “[data-note-kind="note"]” · Try again', 'Note · Dismiss', 'Send to Studio · Add files'])
  // (a first-time tip stands where a note would, and isn't one)
  const tip = '[data-note-kind="tip"]'
  expect(screen('Send to Studio', ['Choose computers', tip], ['Dismiss', tip])).toEqual(['Tip “[data-note-kind="tip"]” · Choose computers', 'Tip · Dismiss'])
})

it('reads the pop-up on its own page: its words, its keys and where it stands; the one that only fades away doesn’t count', () => {
  const { __e2e } = (page(element('Send')), window)
  const at = (left, top, width, height) => ({ getBoundingClientRect: () => ({ left, top, width, height }) })
  const piece = (text) => ({ textContent: text })
  const keys = [
    { dataset: { does: 'copy' }, textContent: 'Copy', getAttribute: () => null, ...at(300, 70, 50, 30) },
    { dataset: { does: 'close' }, textContent: '', getAttribute: () => 'Close', ...at(360, 70, 24, 24) },
  ]
  const pop = {
    ...at(100, 56, 360, 54),
    inert: false,
    hasAttribute: () => true,
    style: { getPropertyValue: () => '1' },
    querySelectorAll: (what) => (what.includes('[data-does]') ? keys : what.includes('"title"') ? [piece('3 photos arrived')] : what.includes('"line"') ? [piece('From Studio · in Arrivals')] : []),
  }
  vi.stubGlobal('document', { documentElement: { dataset: { theme: 'dark' } }, querySelectorAll: () => [{ ...pop, inert: true }, pop] })
  expect(__e2e.pop()).toEqual({
    title: '3 photos arrived',
    line: 'From Studio · in Arrivals',
    open: true,
    there: 1,
    grown: 1,
    dark: true,
    box: { x: 100, y: 56, w: 360, h: 54 },
    keys: [
      { does: 'copy', name: 'Copy', x: 300, y: 70, w: 50, h: 30 },
      { does: 'close', name: 'Close', x: 360, y: 70, w: 24, h: 24 },
    ],
  })
  vi.stubGlobal('document', { querySelectorAll: () => [] })
  expect(__e2e.pop()).toBe(null)
})
