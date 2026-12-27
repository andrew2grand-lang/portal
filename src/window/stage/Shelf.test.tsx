/* The Shelf's room to write (Mission 11 §6, ref 04): what stands in the small box
   and on the page in each state, drawn as the window would first draw it. How the
   box grows, and that nothing typed is lost on any way out, is
   scripts/shelf-note.mjs's; where things stand, overlap.mjs's. */
import type { ReactNode } from 'react'
import { renderToStaticMarkup } from 'react-dom/server'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { PortalContext } from '../../engine/context'
import { shelfId } from '../../engine/ids'
import { beginKeeping, fileMade, fileSent, forgetWriting, itemIsNow, openChange, pageOf, putDown, writeChange, writeNote, writing } from '../../engine/shelfNote'
import type { ShelfItem, World } from '../../engine/types'

vi.mock('@tauri-apps/api/core', () => ({ invoke: () => Promise.resolve(null) }))
const { ShelfView } = await import('./Shelf')
const { NotePage } = await import('./ShelfPage')
const { WindowContext } = await import('../WindowContext')

/** Where the box has its arrows out (Mission 12, item 26; there was a × and a Cancel): nothing is lost, nothing is asked */
const SMALL = 'Make it small'

const PLAN = shelfId('a'.repeat(32))
const SECRET = shelfId('b'.repeat(32))
const kept = (id: ShelfItem['id'], over: Partial<ShelfItem>): ShelfItem => ({ id, name: '', private: false, from: 'me', fromName: 'MacBook Air', mine: true, at: Date.now(), stamp: 1, ...over })
const shelf = [kept(PLAN, { preview: 'Harbour walk, Sunday' }), kept(SECRET, { private: true })]
const LONG = 'a'.repeat(64 * 1024 + 1)

function draw(node: ReactNode, world: Partial<World> = {}) {
  const portal = {
    world: { me: { self: 'this Mac' }, peers: [], shelf, panel: 'shelf', dev: { reducedMotion: false }, ...world } as unknown as World,
    dispatch: () => {},
    live: () => ({}) as never,
  }
  const html = renderToStaticMarkup(
    <PortalContext value={portal}>
      <WindowContext value="mac">{node}</WindowContext>
    </PortalContext>,
  ).replace(/<svg.*?<\/svg>/gs, '')
  const unescaped = (s: string) => s.replace(/&#x27;/g, "'").replace(/&amp;/g, '&')
  // (a field's text isn't a word on the screen: `fields` has it)
  const words = html.replace(/<textarea.*?<\/textarea>/gs, '')
  const text = unescaped(words.replace(/<[^>]+>/g, '\n').replace(/\n+/g, '\n'))
  const keys = [...words.matchAll(/<button\b([^>]*)>(.*?)<\/button>/gs)].map(([, attrs, inside]) => ({
    name: unescaped(/aria-label="([^"]*)"/.exec(attrs)?.[1] ?? inside.replace(/<[^>]+>/g, '').trim()),
    off: /\bdisabled\b/.test(attrs),
    on: /aria-pressed="true"/.test(attrs),
  }))
  const fields = [...html.matchAll(/<textarea\b([^>]*)>(.*?)<\/textarea>/gs)].map(([, attrs, inside]) => ({
    name: /aria-label="([^"]*)"/.exec(attrs)?.[1],
    text: unescaped(inside),
    dots: /data-secret/.test(attrs),
    wrong: /aria-invalid="true"/.test(attrs),
  }))
  return { html, text, fields, keys: keys.map((k) => k.name), off: keys.filter((k) => k.off).map((k) => k.name), on: keys.filter((k) => k.on).map((k) => k.name) }
}

beforeEach(forgetWriting)

describe('the small box', () => {
  const box = () => {
    const { keys, off, on, fields, text } = draw(<ShelfView />, { shelf: [] })
    return { keys, off, on, text, field: fields[0] }
  }
  it('has the text, and beside it the arrows (as a page), the lock and Add', () => {
    const { keys, field } = box()
    expect(field.name).toBe('Text to keep')
    expect(keys).toEqual(['Open as a page', 'Private', 'Add'])
  })
  it('has the draft that was left there, and its lock', () => {
    writeNote({ text: 'half a sentence', private: true })
    const { field, on } = box()
    expect(field).toMatchObject({ text: 'half a sentence', dots: true })
    expect(on).toEqual(['Private'])
  })
  it('says when it’s too long, before anybody presses Add', () => {
    writeNote({ text: LONG })
    const { text, keys, off, field } = box()
    expect(text).toContain('That’s too long for the Shelf.')
    expect(keys).toEqual(['Open as a page', 'Private', 'Send as a file'])
    expect(off).toEqual([])
    expect(field.wrong).toBe(true)
  })
  it('…but a private one never goes as a file', () => {
    writeNote({ text: LONG, private: true })
    const { text, keys, off } = box()
    expect(text).toContain('That’s too long for the Shelf.')
    expect(keys).toEqual(['Open as a page', 'Private', 'Add'])
    expect(off).toEqual(['Add'])
  })
  it('says that it’s on its way as a file, and doesn’t send it twice', () => {
    writeNote({ text: LONG })
    fileMade('Note.txt', LONG, 'note')
    fileSent()
    const { text, off, field } = box()
    expect(text).toContain('It’s on its way as a file.')
    expect(text).not.toContain('too long')
    expect(off).toEqual(['Send as a file'])
    expect(field.wrong).toBe(false)
    // (another text is another file)
    writeNote({ text: `${LONG}, and more` })
    expect(box().off).toEqual([])
  })
  it('while it’s being kept no key flickers, there or on its page', () => {
    writeNote({ text: 'half a sentence' })
    beginKeeping()
    // (the key says so only if it takes longer: scripts/shelf-note.mjs)
    expect(box().off).toEqual([])
    expect(draw(<NotePage {...pageOf(undefined, writing(), [])} onClose={() => {}} />).off).toEqual([])
  })
  it('says nothing about a text that fits', () => {
    writeNote({ text: LONG.slice(1) })
    const { text, off, field } = box()
    expect(text).not.toContain('too long')
    expect(off).toEqual([])
    expect(field.wrong).toBe(false)
  })
})

describe('New note, on its page', () => {
  const page = () => draw(<NotePage {...pageOf(undefined, writing(), shelf)} onClose={() => {}} />)
  it('has what the small box has, with the lock’s word, the arrows in, and Keep on Shelf', () => {
    writeNote({ text: 'half a sentence' })
    const { html, text, keys, fields } = page()
    expect(html).toMatch(/role="dialog"/)
    expect(text).toContain('New note')
    expect(fields).toMatchObject([{ name: 'Note', text: 'half a sentence', dots: false }])
    expect(text).toContain('Not private')
    expect(keys).toEqual([SMALL, 'Private', 'Keep on Shelf'])
  })
  it('nothing typed: nothing to keep', () => {
    expect(page().off).toEqual(['Keep on Shelf'])
    writeNote({ text: ' \n ' })
    expect(page().off).toEqual(['Keep on Shelf'])
  })
  it('private: dots, as in the box, and a key that shows them', () => {
    writeNote({ text: 'hunter2', private: true })
    const { text, keys, fields, on } = page()
    expect(fields[0].dots).toBe(true)
    expect(on).toEqual(['Private'])
    expect(text).toContain('\nPrivate\n')
    expect(text).not.toContain('Not private')
    expect(keys).toEqual([SMALL, 'Private', 'Reveal', 'Keep on Shelf'])
  })
  it('too long: said where it’s typed', () => {
    writeNote({ text: LONG })
    const { text, keys, off, fields } = page()
    expect(text).toContain('That’s too long for the Shelf.')
    expect(keys).toEqual([SMALL, 'Private', 'Send as a file'])
    expect(off).toEqual([])
    expect(fields[0].wrong).toBe(true)
  })
  it('too long and private: it can only be made shorter', () => {
    writeNote({ text: LONG, private: true })
    const { keys, off } = page()
    expect(keys).toEqual([SMALL, 'Private', 'Reveal', 'Keep on Shelf'])
    expect(off).toEqual(['Keep on Shelf'])
  })
})

describe('a kept item, on the same page', () => {
  const page = (id: ShelfItem['id'], shown?: boolean, items = shelf) => draw(<NotePage {...pageOf(id, writing(), items)} shown={shown} onClose={() => {}} />)
  it('can be read, copied, removed and changed', () => {
    openChange(PLAN, { text: 'Harbour walk, Sunday\n\nTake the thick coats', private: false, stamp: 1 })
    const { text, keys, off, fields } = page(PLAN)
    expect(text).toContain('Edit note')
    expect(fields).toMatchObject([{ name: 'Note', text: 'Harbour walk, Sunday\n\nTake the thick coats', dots: false }])
    // Only read: nothing to save, and nothing to undo
    expect(keys).toEqual(['Copy', 'Remove this item', SMALL, 'Private'])
    expect(off).toEqual([])
  })
  it('changed: Undo changes, and Save', () => {
    openChange(PLAN, { text: 'Harbour walk, Sunday', private: false, stamp: 1 })
    writeChange({ text: 'Harbour walk, Saturday' })
    expect(page(PLAN).keys).toEqual(['Copy', 'Remove this item', SMALL, 'Private', 'Undo changes', 'Save'])
    writeChange({ text: 'Harbour walk, Sunday', private: true })
    expect(page(PLAN).keys).toEqual(['Copy', 'Remove this item', SMALL, 'Private', 'Reveal', 'Undo changes', 'Save'])
    writeChange({ private: false })
    expect(page(PLAN).keys).toEqual(['Copy', 'Remove this item', SMALL, 'Private'])
  })
  it('Copy is for what’s kept: not while something else is on the page', () => {
    openChange(PLAN, { text: 'Harbour walk, Sunday', private: false, stamp: 1 })
    writeChange({ text: 'Harbour walk, Saturday' })
    expect(page(PLAN).off).toEqual(['Copy'])
  })
  it('an empty one can’t be saved', () => {
    openChange(PLAN, { text: 'Harbour walk, Sunday', private: false, stamp: 1 })
    writeChange({ text: '' })
    expect(page(PLAN).off).toEqual(['Copy', 'Save'])
  })
  it('a private one isn’t there until it’s revealed: only dots, and the key for it', () => {
    // (the window has just read another one)
    openChange(PLAN, { text: 'hunter2', private: true, stamp: 1 })
    const { html, text, keys, off, fields } = page(SECRET)
    expect(fields).toEqual([])
    expect(text).toContain('••••••••••')
    expect(keys).toEqual(['Copy', 'Remove this private item', SMALL, 'Reveal', 'Private'])
    // Nothing can be changed that hasn't been seen
    expect(off).toEqual(['Private'])
    expect(html).not.toContain('hunter2')
  })
  it('revealed, it’s a text like any other, and can be hidden again', () => {
    openChange(SECRET, { text: 'hunter2', private: true, stamp: 1 })
    const { keys, off, fields } = page(SECRET, true)
    expect(fields).toMatchObject([{ text: 'hunter2', dots: false }])
    expect(keys).toEqual(['Copy', 'Remove this private item', SMALL, 'Private', 'Hide'])
    expect(off).toEqual([])
  })
  it('unlocked, there’s nothing left to hide', () => {
    openChange(SECRET, { text: 'hunter2', private: true, stamp: 1 })
    writeChange({ private: false })
    const { keys, fields } = page(SECRET)
    expect(fields[0].dots).toBe(false)
    expect(keys).not.toContain('Hide')
    expect(keys).not.toContain('Reveal')
  })
  it('changed on another computer while something was typed here: it says so before anybody saves', () => {
    openChange(PLAN, { text: 'Harbour walk, Sunday', private: false, stamp: 1 })
    writeChange({ text: 'Harbour walk, Saturday' })
    itemIsNow(PLAN, { text: 'Harbour walk, Monday', private: false, stamp: 2 })
    const newer = [{ ...shelf[0], stamp: 2 }]
    const { html, text, fields, off } = page(PLAN, false, newer)
    expect(text).toContain('This was changed on another computer. Save keeps both.')
    expect(html).toMatch(/role="status"/)
    expect(fields).toMatchObject([{ text: 'Harbour walk, Saturday' }])
    expect(off).toEqual(['Copy'])
  })
  it('removed on another computer meanwhile: it says so, and what’s here can be kept again', () => {
    openChange(PLAN, { text: 'Harbour walk, Sunday', private: false, stamp: 1 })
    const { text, keys, off } = page(PLAN, false, [])
    expect(text).toContain('This isn’t on the Shelf any more.')
    expect(keys).toEqual(['Copy', 'Remove this item', SMALL, 'Private', 'Keep on Shelf'])
    expect(off).toEqual(['Copy', 'Remove this item'])
  })
})

describe('the Shelf', () => {
  it('its rows open on the page: no card among them any more', () => {
    const { keys, fields } = draw(<ShelfView />)
    expect(keys).toEqual(['Open as a page', 'Private', 'Add', 'Open this item', 'Remove this item', 'Copy', 'Open this private item', 'Reveal this private item', 'Remove this private item', 'Copy'])
    expect(fields).toHaveLength(1)
  })
  it('a screen reader hears what’s in a row, not only “Open this item”; of a private one, that it is', () => {
    const { html } = draw(<ShelfView />)
    const said = [...html.matchAll(/aria-label="(Open this [^"]*)"(?: aria-describedby="([^"]*)")?/g)].map(([, name, id]) => [name, id && new RegExp(`id="${id}"[^>]*>([^<]*)<`).exec(html)?.[1]])
    expect(said).toEqual([
      ['Open this item', 'Harbour walk, Sunday'],
      ['Open this private item', undefined],
    ])
  })
  it('a change that was left unsaved is on its page again when somebody comes back', () => {
    openChange(PLAN, { text: 'Harbour walk, Sunday', private: false, stamp: 1 })
    writeChange({ text: 'Harbour walk, Saturday' })
    const { html, text, fields } = draw(<ShelfView />)
    expect(text).toContain('Edit note')
    expect(fields.at(-1)).toMatchObject({ name: 'Note', text: 'Harbour walk, Saturday' })
    // What's under the page can't be reached
    expect(html).toMatch(/\binert=""/)
  })
  it('…but dots again, if it’s private', () => {
    openChange(SECRET, { text: 'hunter2', private: true, stamp: 1 })
    writeChange({ text: 'hunter3' })
    expect(draw(<ShelfView />).fields.at(-1)).toMatchObject({ text: 'hunter3', dots: true })
  })
  it('made small in the middle of a change: the page stays shut, and the row says that it isn’t saved', () => {
    openChange(PLAN, { text: 'Harbour walk, Sunday', private: false, stamp: 1 })
    writeChange({ text: 'Harbour walk, Saturday' })
    putDown()
    const { text } = draw(<ShelfView />)
    expect(text).not.toContain('Edit note')
    // (the row still says what's kept)
    expect(text).toMatch(/Harbour walk, Sunday\nNot saved yet\n · /)
    expect(text.match(/Not saved yet/g)).toHaveLength(1)
  })
  it('one that was only read isn’t', () => {
    openChange(PLAN, { text: 'Harbour walk, Sunday', private: false, stamp: 1 })
    const { html, text } = draw(<ShelfView />)
    expect(text).not.toContain('Edit note')
    expect(html).not.toMatch(/\binert=""/)
  })
})
