/* Received and Sent (Mission 11 §4): what stands on them and what they say, drawn as the page would
   first draw them. What the keys do is received.mjs's; where things stand, overlap.mjs's. */
import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, it, vi } from 'vitest'
import { PortalContext } from '../../engine/context'
import type { PutAway, Session, TransferResult, World } from '../../engine/types'

vi.mock('@tauri-apps/api/core', () => ({ invoke: () => Promise.resolve(null) }))
const { DoneInView, DoneOutView } = await import('./Done')
const { WindowContext } = await import('../WindowContext')

const result = (over: Partial<TransferResult> = {}): TransferResult => ({
  savedTo: '/Users/sam/Downloads',
  revealPath: '/Users/sam/Downloads/plan.pdf',
  files: 1,
  renamed: 0,
  skipped: 0,
  longPaths: 0,
  keptBytes: 0,
  skippedItems: [],
  renamedItems: [],
  taken: 0,
  takenNames: [],
  notes: [],
  ...over,
})
const file = (name: string) => ({ name, kind: 'file' as const, bytes: 1_000_000 })
const files = (n: number) => Array.from({ length: n }, (_, i) => file(`IMG_${1400 + i}.jpg`))
const ask = (over: Partial<PutAway> = {}): PutAway => ({ many: true, chosen: 'loose', answered: false, folder: 'From Desk PC, 22 Dec', loose: 'Downloads', moving: false, ...over })

interface Case {
  items?: ReturnType<typeof files>
  result?: Partial<TransferResult>
  putAway?: PutAway
  out?: boolean
  world?: Partial<World>
  settings?: Record<string, unknown>
  side?: 'mac' | 'win'
}

function draw({ items = [file('plan.pdf')], result: r, putAway, out, world, settings, side = 'mac' }: Case = {}) {
  const session = {
    id: 't1', peer: 'b', direction: out ? 'out' : 'in', phase: 'done', autoAccepted: false,
    payload: { items, totalBytes: items.length * 1_000_000 }, result: result(r), putAway,
  } as unknown as Session
  const portal = {
    world: {
      me: { self: 'this Mac' }, peers: [{ id: 'b', name: 'Desk PC', os: 'Windows', short: 'PC', kind: 'pc', paired: true }], sessions: [session], previews: {},
      settings: { receiveDir: '/Users/sam/Downloads', receiveMode: 'loose', many: 'ask', ...settings }, dev: { reducedMotion: false }, ...world,
    } as unknown as World,
    dispatch: () => {},
    live: () => undefined,
  }
  const View = out ? DoneOutView : DoneInView
  const html = renderToStaticMarkup(
    <PortalContext value={portal as never}>
      <WindowContext value={side}>
        <View session={session} />
      </WindowContext>
    </PortalContext>,
  )
  const bare = html.replace(/<svg.*?<\/svg>/gs, '')
  const text = bare.replace(/(<span[^>]*data-ellipsis="">[^<]*)<\/span><span[^>]*>/g, '$1').replace(/<\/?(b|span)\b[^>]*>/g, '').replace(/<[^>]+>/g, '\n').replace(/\n+/g, '\n')
  // (a key that answers in place holds both of its words: AnswerKey)
  const keys = [...bare.matchAll(/<button\b([^>]*)>(.*?)<\/button>/gs)].map(([, attrs, inside]) => /aria-label="([^"]*)"/.exec(attrs)?.[1] ?? inside.replace(/<[^>]+>/g, '').trim().replace('CopyCopied', 'Copy'))
  return { html, text, keys }
}

describe('Received', () => {
  it('has three keys: Done, Copy, and Show in Finder or File Explorer', () => {
    expect(draw().keys).toEqual(['Done', 'Copy', 'Show in Finder'])
    expect(draw({ side: 'win' }).keys).toEqual(['Done', 'Copy', 'Show in File Explorer'])
  })
  it('its picture and its name open a file that’s safe to open, and only stand there otherwise', () => {
    const { keys, html } = draw({ result: { openPath: '/Users/sam/Downloads/plan.pdf' } })
    // (the name too: the picture isn't drawn where there's no room for it)
    expect(keys).toEqual(['Open plan.pdf', 'Open plan.pdf', 'Done', 'Copy', 'Show in Finder'])
    expect(html).toContain('title="Open"')
    expect(html, 'the whole name is there under the pointer').toContain('title="plan.pdf"')
    expect(draw({ items: [file('setup.exe')] }).keys).not.toContain('Open setup.exe')
  })
  it('says what one is saved as when its name was taken', () => {
    const { text } = draw({ items: [file('3gb.bin')], result: { taken: 1, takenNames: [{ name: '3gb.bin', savedAs: '3gb (2).bin' }] } })
    expect(text).toContain('Saved as “3gb (2).bin”: there was already one with that name.')
  })
  it('…and only counts them when there were several', () => {
    const takenNames = ['a', 'b', 'c'].map((n) => ({ name: `${n}.jpg`, savedAs: `${n} (2).jpg` }))
    const { text, keys } = draw({ items: files(3), result: { taken: 3, takenNames } })
    expect(text).toMatch(/3 names were taken\s+Show/)
    expect(keys).toContain('Show the names that were taken')
    expect(text).not.toContain('a (2).jpg')
  })
  it('says each thing once: what a list names isn’t a sentence too', () => {
    const { text, keys } = draw({
      result: {
        skipped: 2, skippedItems: [{ path: 'a', why: 'a link' }, { path: 'b', why: 'a link' }], renamed: 1, renamedItems: [{ path: 'c?', why: 'saved as c_' }],
        notes: ['2 items left out on Desk PC: 2 links.', '1 name changed on Windows.', 'Continued after the connection dropped: …', 'Notes.app is for a Mac, so it was saved as an archive (Notes.app.tar).'],
      },
    })
    expect(keys).toEqual(expect.arrayContaining(['Show the 2 items left out', 'Show the 1 changed name']))
    expect(text).toContain('Notes.app is for a Mac')
    expect(text).not.toMatch(/left out on|name changed on|Continued/)
  })
})

describe('more than fifty at once', () => {
  const many = (over: Partial<Case> = {}) => draw({ items: files(427), putAway: ask(), ...over })
  it('asks, with one chosen already and nothing in the way of Done', () => {
    const { text, html, keys } = many()
    expect(text).toContain('That’s a lot at once. Where do you want them?')
    expect(text).toMatch(/Leave them loose.*Side by side in Downloads/s)
    expect(text).toMatch(/Keep them together.*In “From Desk PC, 22 Dec”/s)
    expect(html).toMatch(/aria-checked="true" aria-label="Leave them loose"/)
    expect(text).toContain('Do this whenever more than 50 arrive')
    expect(html).not.toMatch(/type="checkbox"[^>]*checked/)
    expect(keys).toEqual(['Leave them loose', 'Keep them together', 'Done', 'Copy', 'Show in Finder'])
  })
  it('names the whole folder once they’re in it', () => {
    const at = '/Users/sam/Downloads/From Desk PC, 22 Dec'
    const { text, html } = many({ putAway: ask({ chosen: 'together' }), result: { savedTo: at }, settings: { many: 'folder' } })
    expect(text).toContain('427 MB from Desk PC · saved in Downloads/From Desk PC, 22 Dec')
    expect(html).toMatch(/aria-checked="true" aria-label="Keep them together"/)
    expect(html).toMatch(/type="checkbox"[^>]*checked/)
  })
  it('ticks “every time” only while Settings says what’s chosen here', () => {
    // (another big delivery is on screen too, and its box was ticked with the other picture)
    expect(many({ settings: { many: 'folder' } }).html).not.toMatch(/type="checkbox"[^>]*checked/)
    expect(many({ settings: { many: 'loose' } }).html).toMatch(/type="checkbox"[^>]*checked/)
  })
  it('says what stayed behind where the question was', () => {
    const { text } = many({ putAway: ask({ chosen: 'together', note: '2 files stayed in Downloads.' }) })
    expect(text).toContain('2 files stayed in Downloads.')
    expect(text).not.toContain('That’s a lot at once')
  })
})

describe('the first delivery ever', () => {
  const first = (over: Partial<Case> = {}) => draw({ putAway: ask({ many: false }), ...over })
  it('asks where files go from now on, with the real path of what’s chosen', () => {
    const { text, keys } = first()
    expect(text).toContain('Where should files go from now on?')
    expect(keys.slice(0, 3)).toEqual(['Downloads', 'Ithmo folder', 'New folder each time'])
    expect(text).toContain('They go to sam/Downloads. You can change it in Settings.')
  })
  it('calls the first way what the receive folder is called', () => {
    expect(first({ putAway: ask({ many: false, loose: 'From the Mac' }) }).keys[0]).toBe('From the Mac')
  })
  it('says what didn’t go along on a line of its own: the question is about all that follow', () => {
    const { text } = first({ putAway: ask({ many: false, chosen: 'numbered', answered: true, note: 'It couldn’t be moved. It’s where it was.' }) })
    expect(text).toContain('Where should files go from now on?')
    expect(text).toContain('It couldn’t be moved. It’s where it was.')
  })
  it('follows what’s pressed', () => {
    const app = first({ putAway: ask({ many: false, chosen: 'app_folder' }), settings: { receiveMode: 'app_folder', receiveDir: '/Users/sam/Downloads/Ithmo' } })
    expect(app.text).toContain('They go to Downloads/Ithmo. You can change it in Settings.')
    const each = first({ putAway: ask({ many: false, chosen: 'numbered' }), settings: { receiveMode: 'numbered' } })
    expect(each.text).toContain('They go to a new folder in sam/Downloads. You can change it in Settings.')
  })
})

describe('Sent', () => {
  it('has the same lines about what was left out, and one key', () => {
    const { text, keys } = draw({ out: true, result: { skipped: 1, skippedItems: [{ path: 'a', why: 'a link' }] } })
    expect(text).toContain('Sent')
    expect(text).toContain('1.0 MB to Desk PC')
    expect(keys).toEqual(['Show the 1 item left out', 'Done'])
  })
})
