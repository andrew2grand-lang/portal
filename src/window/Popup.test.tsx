/* The pop-up (Mission 11 §7.1): what's on it, small and open, drawn as the page would draw it.
   How it moves and how wide it gets with real letters is popup.mjs's; what follows what,
   popupLogic.test.ts's. */
import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, it, vi } from 'vitest'
import type { CoreMessage, CoreNewsIcon } from '../core/bridge'
import type { PopupPress } from '../core/popup'
import type { Layout } from './popupLogic'

vi.mock('@tauri-apps/api/core', () => ({ invoke: () => Promise.resolve(null) }))
const { NewsIcon } = await import('../components/NewsIcon/NewsIcon')
const { PopupShape } = await import('./PopupShape')
const { Popup } = await import('./Popup')

const LAYOUT: Layout = { small: 112, open: 418, title: [64, 64], line: 211, keysX: 274, lineFrom: 0.6, keysFrom: 0.97 }
const NOT_SHARED: CoreMessage = {
  kind: 'not_shared',
  icon: 'lock',
  title: { words: 'Not shared' },
  line: '“Tor Browser” marks copies as private',
  keys: [{ does: 'send_anyway', label: 'Send anyway', main: false }],
  close: true,
  stays: 5000,
}
const WANTS: CoreMessage = {
  kind: 'wants_to_send',
  icon: 'laptop',
  title: { name: 'Anna’s laptop', words: 'wants to send' },
  line: '3 files, 24 MB',
  keys: [{ does: 'decline', label: 'Decline', main: false }, { does: 'accept', label: 'Accept', main: true }],
  close: false,
  stays: null,
}

function draw(message: CoreMessage, open: boolean, pointer: { over?: PopupPress; down?: PopupPress } = {}, layout = LAYOUT) {
  const html = renderToStaticMarkup(
    <PopupShape message={message} layout={layout} open={open} at={open ? 1 : 0} small={layout.small} wide={layout.open} line={open ? 1 : 0} keys={open ? 1 : 0} onPress={() => {}} {...pointer} />,
  )
  const bare = html.replace(/<svg.*?<\/svg>/gs, '')
  const buttons = [...bare.matchAll(/<button\b([^>]*)>(.*?)<\/button>/gs)].map(([, attrs, inside]) => ({
    name: /aria-label="([^"]*)"/.exec(attrs)?.[1] ?? inside.replace(/<[^>]+>/g, '').trim(),
    does: /data-does="([^"]*)"/.exec(attrs)?.[1],
    main: /data-main/.test(attrs),
    hover: /data-hover/.test(attrs),
    down: /data-down/.test(attrs),
  }))
  return { html, text: bare.replace(/<[^>]+>/g, ''), buttons, keys: /<div[^>]*data-part="keys"[^>]*>/.exec(html)?.[0] ?? '' }
}

describe('the pop-up', () => {
  it('open: its title, its line, its keys, and a ×', () => {
    const { text, buttons } = draw(NOT_SHARED, true)
    expect(text).toContain('Not shared')
    expect(text).toContain('“Tor Browser” marks copies as private')
    expect(buttons.map((b) => [b.name, b.does])).toEqual([['Open Ithmo', 'card'], ['Send anyway', 'send_anyway'], ['Close', 'close']])
  })

  it('the main key is the last one and looks like it; a question has no ×', () => {
    expect(draw(WANTS, true).buttons.map((b) => [b.name, b.does, b.main])).toEqual([['Open Ithmo', 'card', false], ['Decline', 'decline', false], ['Accept', 'accept', true]])
  })

  it('small: a press opens it, and the keys nobody sees can’t be pressed or reached', () => {
    const { buttons, keys } = draw(NOT_SHARED, false)
    expect([buttons[0].name, buttons[0].does]).toEqual(['Not shared: more', 'tap'])
    expect(keys).toMatch(/\binert\b/)
    expect(draw(NOT_SHARED, true).keys).not.toMatch(/\binert\b/)
  })

  it('the pointer is where the app says it is: only the key under it looks like it, and only while it’s open', () => {
    const marked = (what: 'hover' | 'down', ...a: Parameters<typeof draw>) => draw(...a).buttons.filter((b) => b[what]).map((b) => b.does)
    expect(marked('hover', NOT_SHARED, true, { over: 'close' })).toEqual(['close'])
    expect(marked('hover', WANTS, true, { over: 'accept' })).toEqual(['accept'])
    expect(marked('hover', WANTS, true)).toEqual([])
    expect(marked('hover', WANTS, false, { over: 'accept' })).toEqual([])
    expect(marked('down', WANTS, true, { over: 'accept', down: 'accept' })).toEqual(['accept'])
  })

  it('of a title that’s too long only the name gives way, in its middle: its end and what happened stay', () => {
    const quote: CoreMessage = { ...WANTS, title: { name: 'The_Big_Kitchen_Final_Quote_2027.pdf', words: 'arrived' } }
    const cut = draw(quote, false, {}, { ...LAYOUT, name: { head: [63, 140], dots: [11, 11], letters: 99 } })
    expect(cut.html).toMatch(/<span[^>]*data-ellipsis=""[^>]*>The_Big_Kitchen_Final_Quote<\/span><span[^>]*>…<\/span><span[^>]*>_2027.pdf arrived<\/span>/)
    // …and one that fits is one piece: letters that join stay joined
    expect(draw(quote, false).html).toContain('>The_Big_Kitchen_Final_Quote_2027.pdf arrived<')
  })

  it('what’s drawn is for the eyes: a screen reader has the whole message elsewhere, once, and the keys', () => {
    const { html, keys } = draw(WANTS, true)
    for (const part of ['icon', 'words']) expect(html, part).toMatch(new RegExp(`<div[^>]*data-part="${part}"[^>]*aria-hidden="true"`))
    expect(keys).not.toContain('aria-hidden')
  })
})

describe('its page', () => {
  it('has nothing on it until there’s something to say, but the two places where it’s said are there', () => {
    const html = renderToStaticMarkup(<Popup />)
    expect(html).toMatch(/<p[^>]*role="status"[^>]*><\/p>/)
    expect(html).toMatch(/<p[^>]*role="alert"[^>]*><\/p>/)
    expect(html).not.toContain('<button')
  })
})

describe('its icons', () => {
  const icons: Record<CoreNewsIcon, true> = { lock: true, ok: true, warn: true, photo: true, file: true, folder: true, laptop: true, desktop: true }
  it('one for each the core knows, and no two the same', () => {
    const drawings = Object.keys(icons).map((icon) => renderToStaticMarkup(<NewsIcon icon={icon as CoreNewsIcon} />))
    expect(drawings.every((d) => /<svg[^>]*><\w/.test(d))).toBe(true)
    expect(new Set(drawings).size).toBe(8)
  })
})
