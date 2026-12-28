/* Received and Sent (Mission 11 §4): what stands on them and what they say, drawn as the page would
   first draw them. What the keys do is received.mjs's; where things stand, overlap.mjs's. */
import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, it, vi } from 'vitest'
import { PortalContext } from '../../engine/context'
import type { Missed, PutAway, Session, TransferResult, World } from '../../engine/types'

vi.mock('@tauri-apps/api/core', () => ({ invoke: () => Promise.resolve(null) }))
const { DoneInView, DoneOutView, FailedView } = await import('./Done')
const { WindowContext } = await import('../WindowContext')

const result = (over: Partial<TransferResult> = {}): TransferResult => ({
  savedTo: '/Users/sam/Downloads',
  revealPath: '/Users/sam/Downloads/plan.pdf',
  files: 1,
  bytes: 1_000_000,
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
const ask = (over: Partial<PutAway> = {}): PutAway => ({ many: true, chosen: 'loose', answered: false, ticked: false, folder: 'From Desk PC, 22 Dec', loose: 'Downloads', moving: false, ...over })

interface Case {
  items?: ReturnType<typeof files>
  result?: Partial<TransferResult>
  putAway?: PutAway
  missed?: Missed
  failure?: string
  out?: boolean
  world?: Partial<World>
  settings?: Record<string, unknown>
  side?: 'mac' | 'win'
}

function draw({ items = [file('plan.pdf')], result: r, putAway, missed, failure, out, world, settings, side = 'mac' }: Case = {}) {
  const session = {
    id: 't1', peer: 'b', direction: out ? 'out' : 'in', phase: failure ? 'failed' : 'done', autoAccepted: false, missed, failure, canSendAgain: out && !!failure,
    payload: { items, totalBytes: items.length * 1_000_000 }, result: failure ? undefined : result(r), putAway,
  } as unknown as Session
  const portal = {
    world: {
      me: { self: 'this Mac' }, peers: [{ id: 'b', name: 'Desk PC', os: 'Windows', short: 'PC', kind: 'pc', paired: true }], sessions: [session], previews: {},
      settings: { receiveDir: '/Users/sam/Downloads', receiveMode: 'loose', receiveChosen: false, many: 'folder', ...settings }, dev: { reducedMotion: false }, ...world,
    } as unknown as World,
    dispatch: () => {},
    live: () => undefined,
  }
  const View = failure ? FailedView : out ? DoneOutView : DoneInView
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

/* Mission 12 §20 */
describe('what stands there', () => {
  const pictures = [{ name: 'icon.png', kind: 'file' as const, bytes: 90 }, { name: 'IMG_2042.jpg', kind: 'file' as const, bytes: 3_000_000 }]
  const at = '/Users/sam/Downloads/IMG_2042.jpg'
  const shown = (over: Partial<TransferResult>) => draw({ items: pictures, result: { firstPath: at, ...over }, world: { previews: { [at]: 'data:image/png;base64,AA' } } }).html
  it('is the one the core names, not the smallest that landed first', () => {
    expect(shown({ cover: 'IMG_2042.jpg', picture: true })).toContain('data:image/png;base64,AA')
  })
  it('is a drawing while nobody knows yet, or for good if they’re all of a few pixels', () => {
    const html = shown({ cover: 'icon.png', picture: false })
    expect(html).not.toContain('data:image/png;base64,AA')
    expect(html).toContain('PNG')
  })
})

describe('more than fifty at once', () => {
  const many = (over: Partial<Case> = {}) => draw({ items: files(427), putAway: ask(), ...over })
  // Mission 12 §15 (instead of loose first, and asking: Mission 11 §4.5)
  it('they’re in one folder by themselves, and the way back is there', () => {
    const at = '/Users/sam/Downloads/From Desk PC, 22 Dec'
    const { text, html, keys } = many({ putAway: ask({ chosen: 'together' }), result: { savedTo: at } })
    expect(text).toContain('That’s a lot at once, so they’re in one folder.')
    expect(text).toContain('427 MB from Desk PC · saved in Downloads/From Desk PC, 22 Dec')
    expect(text).toMatch(/Leave them loose.*Side by side in Downloads/s)
    expect(text).toMatch(/Keep them together.*In “From Desk PC, 22 Dec”/s)
    expect(html).toMatch(/aria-checked="true" aria-label="Keep them together"/)
    expect(keys).toEqual(['Leave them loose', 'Keep them together', 'Done', 'Copy', 'Show in Finder'])
  })
  it('with Loose in Settings they’re loose, and the other way is offered all the same', () => {
    const { text, html } = many({ settings: { many: 'loose' } })
    expect(text).toContain('That’s a lot at once. Where do you want them?')
    expect(html).toMatch(/aria-checked="true" aria-label="Leave them loose"/)
  })
  it('offers “every time” only once something else is chosen than Settings says, and ticked only when it was ticked here', () => {
    const box = (over: Partial<Case>) => {
      const { html } = many(over)
      return [/data-offered="true"/.test(html), /type="checkbox"[^>]*checked/.test(html)]
    }
    expect(box({ putAway: ask({ chosen: 'together' }) })).toEqual([false, false])
    expect(box({ putAway: ask({ chosen: 'loose', answered: true }) })).toEqual([true, false])
    expect(box({ putAway: ask({ chosen: 'loose', answered: true, ticked: true }), settings: { many: 'loose' } })).toEqual([true, true])
    // (another big delivery is on screen too, and the box was ticked there)
    expect(box({ putAway: ask({ chosen: 'loose', answered: true }), settings: { many: 'loose' } })).toEqual([false, false])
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
    // (fixed names, and the bar under them says which folder it is: Mission 12 §16)
    expect(keys.slice(0, 4)).toEqual(['Loose', 'Ithmo folder', 'New folder each time', 'Choose a folder…'])
    expect(text.replace(/\n/g, '')).toContain('Files go to Downloads')
  })
  it('calls the three ways the same whatever the folder is, and names it once, without a file in it', () => {
    const { text, keys } = first({ putAway: ask({ many: false, loose: 'New arrivals' }), settings: { receiveDir: '/Users/sam/Desktop/New arrivals', receiveChosen: true } })
    expect(keys.slice(0, 4)).toEqual(['Loose', 'Ithmo folder', 'New folder each time', 'Change…'])
    const plain = text.replace(/\n/g, '')
    expect(plain).toContain('Files go to Desktop/New arrivals')
    expect(plain.split('New arrivals')).toHaveLength(2)
    expect(plain).not.toMatch(/photo\.jpg/)
  })
  it('says what didn’t go along on a line of its own: the question is about all that follow', () => {
    const { text } = first({ putAway: ask({ many: false, chosen: 'numbered', answered: true, note: 'It couldn’t be moved. It’s where it was.' }) })
    expect(text).toContain('Where should files go from now on?')
    expect(text).toContain('It couldn’t be moved. It’s where it was.')
  })
  it('and so many at once: whichever picture is chosen, a line of its own says where these are', () => {
    for (const [together, says, key] of [[true, 'That’s a lot at once, so they’re in one folder.', 'Leave them loose'], [false, 'They’re loose in Downloads.', 'Keep them together']] as const) {
      const { html, text, keys } = first({ items: files(427), putAway: ask({ many: false, chosen: 'app_folder', answered: true, together }), settings: { receiveMode: 'app_folder', receiveDir: '/Users/sam/Downloads/Ithmo' } })
      expect(html).toMatch(/aria-checked="true" aria-label="Ithmo folder"/)
      expect(text).toContain(says)
      expect(keys).toContain(key)
    }
  })
  it('follows what’s pressed', () => {
    const app = first({ putAway: ask({ many: false, chosen: 'app_folder' }), settings: { receiveMode: 'app_folder', receiveDir: '/Users/sam/Downloads/Ithmo' } })
    expect(app.text.replace(/\n/g, '')).toContain('Files go to Downloads/Ithmo')
    const each = first({ putAway: ask({ many: false, chosen: 'numbered' }), settings: { receiveMode: 'numbered' } })
    expect(each.text.replace(/\n/g, '')).toContain('Files go to DownloadsA new folder in it each time')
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

/* Mission 12 §37 */
describe('a part of it went', () => {
  it('of none it isn’t said how many: an empty folder went, and the one file didn’t', () => {
    const none: Missed = { files: 1, of: 1, items: [{ path: 'plan.pdf', why: 'It was moved or deleted.' }] }
    for (const out of [true, false]) {
      const { text } = draw({ out, missed: none, result: { files: 0, bytes: 0 } })
      expect(text).not.toContain('0 of 1')
      expect(text).toContain('plan.pdf')
    }
  })
  const two = { files: 2, of: 27, items: [{ path: 'Trip/IMG_04.jpg', why: 'Another app has it open.' }, { path: 'Trip/IMG_12.jpg', why: 'It was moved or deleted.' }] }
  const trip = [{ ...file('Trip'), kind: 'folder' as const }] as unknown as ReturnType<typeof files>
  it('counts, and names what’s missing with the reason, before Done', () => {
    const { text, keys } = draw({ out: true, items: trip, missed: two, result: { files: 25, bytes: 56_100_000 } })
    expect(text).toMatch(/Sent 25 of 27\s+Trip\s+56.1 MB to Desk PC\s+IMG_04.jpg\s+Another app has it open.\s+IMG_12.jpg\s+It was moved or deleted.\s+Done/)
    expect(keys).toEqual(['Done'])
  })
  it('says the same on the other computer', () => {
    const { text } = draw({ items: trip, missed: two, result: { files: 25, bytes: 56_100_000 } })
    expect(text).toMatch(/Received 25 of 27\s+Trip\s+56.1 MB from Desk PC · saved in/)
    expect(text).toMatch(/IMG_04.jpg\s+Another app has it open./)
  })
  it('names two, and the rest in a card', () => {
    const items = Array.from({ length: 12 }, (_, i) => ({ path: `Trip/IMG_${10 + i}.jpg`, why: 'It couldn’t be read.' }))
    const { text, keys } = draw({ out: true, items: trip, missed: { files: 12, of: 27, items }, result: { files: 15 } })
    expect(text).toContain('IMG_11.jpg')
    expect(text).not.toContain('IMG_12.jpg')
    expect(keys).toEqual(['Show all 12 that didn’t go', 'Done'])
  })
  it('with a question under it, it’s the first one with its reason in one line, and a key', () => {
    const { text, keys } = draw({ items: trip, missed: two, result: { files: 25 }, putAway: ask({ many: false }) })
    expect(text.replace(/\s+/g, ' ')).toMatch(/IMG_ ?04 ?\.jpg and 1 more .+ Show/)
    expect(text, 'its reason').toContain(two.items[0].why)
    expect(keys).toContain('Show the 2 files that didn’t come')
    expect(text).not.toContain('IMG_12')
  })
})

describe('nothing of it went', () => {
  const none = { files: 1, of: 1, items: [{ path: 'Getting started.pdf', why: 'OneDrive isn’t running on this PC.' }] }
  it('is never called Sent: the reason, what to do, and Try again', () => {
    const { text, html, keys } = draw({ out: true, side: 'win', missed: none, failure: 'OneDrive isn’t running on this PC. Open it, then try again.' })
    expect(text).toMatch(/Nothing was sent\s+OneDrive isn’t running on this PC. Open it, then try again.\s+Getting started.pdf/)
    expect(text).not.toMatch(/stopped|\bSent\b/)
    expect(html, 'no tick').not.toContain('successBadge')
    expect(keys.slice(0, 2)).toEqual(['OK', 'Try again'])
  })
  it('and on the other computer nothing arrived', () => {
    const { text, keys } = draw({ missed: { ...none, items: [{ path: 'Getting started.pdf', why: 'OneDrive isn’t running on Desk PC.' }] }, failure: 'OneDrive isn’t running on Desk PC.' })
    expect(text).toMatch(/Nothing arrived\s+OneDrive isn’t running on Desk PC\.\s+Getting started.pdf/)
    expect(keys[0]).toBe('OK')
    expect(keys).not.toContain('Try again')
  })
  it('gives each its own reason when there are several', () => {
    const items = [{ path: 'a.pdf', why: 'Another app has it open.' }, { path: 'b.pdf', why: 'It was moved or deleted.' }]
    const { text } = draw({ out: true, missed: { files: 2, of: 2, items }, failure: 'None of the 2 files could be read.' })
    expect(text).toMatch(/a\.pdf\s+Another app has it open\.\s+b\.pdf\s+It was moved or deleted\./)
  })
})
