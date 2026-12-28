/* The one Sending screen (Mission 11 §2.8, §3): what stands on it in each state,
   drawn as the page would first draw it. What moves is frames.mjs's; where it
   stands, overlap.mjs's. */
import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, it, vi } from 'vitest'
import { newNumbers } from '../../core/numbers'
import { PortalContext } from '../../engine/context'
import type { FileItem, Peer, Session, World } from '../../engine/types'

vi.mock('@tauri-apps/api/core', () => ({ invoke: () => Promise.resolve(null) }))
const { SessionView } = await import('./Stage')
const { TransferList } = await import('./TransferList')
const { WindowContext } = await import('../WindowContext')

const photo = (i: number): FileItem => ({ name: `IMG_${1400 + i}.HEIC`, kind: 'file', bytes: 1_000_000 })
const peer = (id: string, name: string) => ({ id, name, os: 'Windows', short: 'PC', self: 'this PC', kind: 'pc', paired: true, status: 'connected', link: 'wifi', incoming: 'ask' }) as unknown as Peer
const session = (over: Partial<Session> = {}, items: FileItem[] = Array.from({ length: 427 }, (_, i) => photo(i)), before?: number) =>
  ({ id: 't1', peer: 'b', direction: 'out', phase: 'transfer', shown: 'moving', autoAccepted: false, linkAtEnd: 'wifi', payload: { items, totalBytes: items.reduce((n, i) => n + i.bytes, 0) + (before ?? 0) * 1_000_000, before: before && { items: before, bytes: before * 1_000_000 } }, ...over }) as unknown as Session

/** What the screen says, with this much there (in items of 1 MB) */
function draw(sessions: Session[], there = 100, world: Partial<World> = {}) {
  const live = newNumbers()
  live.total.set(sessions[0].payload.totalBytes)
  live.bytes.set(there * 1_000_000)
  live.rate.set(12e6)
  live.eta.set('About 4 min left')
  const portal = {
    world: { me: { self: 'this Mac' }, peers: [peer('b', 'Desk PC'), peer('c', 'Laptop')], sessions, next: [], queue: [], target: ['b'], settings: { receiveDir: '' }, dev: { reducedMotion: false }, dragOver: false, previews: {}, ...world } as unknown as World,
    dispatch: () => {},
    live: () => live,
  }
  const html = renderToStaticMarkup(
    <PortalContext value={portal}>
      <WindowContext value="mac">{sessions.length > 1 ? <TransferList sessions={sessions} /> : <SessionView session={sessions[0]} />}</WindowContext>
    </PortalContext>,
  )
  // (a name is in two pieces, its end stays: FileName)
  const whole = html.replace(/<svg.*?<\/svg>/gs, '').replace(/(<span[^>]*data-ellipsis="">[^<]*)<\/span><span[^>]*>/g, '$1')
  const text = whole.replace(/<[^>]+>/g, '\n').replace(/&#x27;/g, "'").replace(/\n+/g, '\n')
  const keys = [...html.matchAll(/<button\b([^>]*)>(.*?)<\/button>/gs)].map(([, attrs, inside]) => ({
    name: /aria-label="([^"]*)"/.exec(attrs)?.[1] ?? inside.replace(/<svg.*?<\/svg>/gs, '').replace(/<[^>]+>/g, '').trim(),
    off: /\bdisabled\b/.test(attrs),
  }))
  return { html, text, keys: keys.map((k) => k.name), off: keys.filter((k) => k.off).map((k) => k.name) }
}

describe('a send on its way', () => {
  it('says who, what, how far, the item in flight and how many are done', () => {
    const { text, keys } = draw([session()])
    expect(text).toContain('Sending to Desk PC')
    expect(text).toContain('IMG_1400.HEIC and 426 more')
    expect(text).toContain('100 of 427 MB')
    expect(text).toContain('12 MB/s · About 4 min left')
    expect(text).toContain('IMG_1500.HEIC')
    expect(text).toContain('100 of 427 done')
    expect(keys.filter((k) => k !== 'About sending speed')).toEqual(expect.arrayContaining(['Show all', 'Files', 'Folder', 'Cancel', 'Pause']))
  })
  it('says while they come that more than fifty go into one folder (Mission 12 §15)', () => {
    expect(draw([session({ direction: 'in', oneFolder: true })]).text).toContain('427 items, together in one folder')
    expect(draw([session({ direction: 'in' })]).text).not.toContain('one folder')
  })
  it('keeps its list closed: none of its 427 rows is there', () => {
    expect(draw([session()]).html).not.toContain('aria-posinset')
  })
  it('one item is just its row, with its size', () => {
    const { text, keys } = draw([session({}, [{ name: 'Holiday.mov', kind: 'file', bytes: 3_200_000_000 }])], 0)
    expect(text).toContain('3.20 GB')
    expect(text).not.toContain('done')
    expect(keys).not.toContain('Show all')
  })
  it('its number is there from the first moment, dim until something has moved: the orb never has to make room', () => {
    const digits = (html: string) => /<span class="[^"]*digits[^"]*"([^>]*)>/.exec(html)?.[1] ?? 'none'
    expect(draw([session()], 0).text).toMatch(/\n0\n%\n/)
    expect(digits(draw([session()], 0).html)).not.toContain('data-some')
    expect(digits(draw([session()], 1).html)).toContain('data-some')
  })
  it('only the bar is a progress bar: what’s in one is decoration to a screen reader, and the ⓘ is a key', () => {
    const { html } = draw([session()])
    const bars = [...html.matchAll(/<div[^>]*role="progressbar"[^>]*>(.*?)<\/div>/gs)]
    expect(bars).toHaveLength(1)
    expect(bars[0][0]).toMatch(/aria-label="Sending to Desk PC"/)
    expect(bars[0][0]).toMatch(/aria-valuenow="20"/)
    expect(bars[0][0]).not.toMatch(/aria-hidden/)
    expect(bars[0][1]).not.toMatch(/<button|<p\b/)
  })
  it('after a crash it doesn’t claim to know how far it got', () => {
    const { html, text } = draw([session({ percentKnown: false, phase: 'paused', shown: 'reconnecting' })], 0)
    expect(html).toMatch(/digits[^>]*data-unknown/)
    expect(html).not.toMatch(/aria-valuenow/)
    expect(text).toContain('427 MB')
    expect(text).not.toContain('0 of 427 MB')
  })
})

describe('its keys', () => {
  const main = (over: Partial<Session>) => {
    const { keys, off } = draw([session(over)])
    return { keys: keys.filter((k) => ['Cancel', 'Pause', 'Resume', 'Send again', 'Files'].includes(k)), off }
  }
  it.each(['moving', 'waiting', 'reconnecting', 'looking', 'asleep', 'closed', 'offline'] as const)('%s: Cancel and Pause, and more can be added', (shown) => {
    expect(main({ shown, phase: shown === 'moving' || shown === 'waiting' ? 'transfer' : 'paused' }).keys).toEqual(['Files', 'Cancel', 'Pause'])
  })
  // Mission 12 §5. It stands beside the orb; the two that are always there stay where they are
  it('“Try again now” while nobody answers, greyed while it’s being tried', () => {
    const again = (over: Partial<Session>) => {
      const { keys, off } = draw([session(over)])
      return [keys.filter((k) => ['Try again now', 'Cancel', 'Pause', 'Resume'].includes(k)), off]
    }
    for (const shown of ['reconnecting', 'looking', 'asleep', 'closed'] as const) expect(again({ phase: 'paused', shown }), shown).toEqual([['Try again now', 'Cancel', 'Pause'], []])
    expect(again({ phase: 'paused', shown: 'reconnecting', trying: true })[1]).toEqual(['Try again now'])
    expect(again({ shown: 'moving' })[0]).toEqual(['Cancel', 'Pause'])
    expect(again({ phase: 'paused', shown: 'offline' })[0]).toEqual(['Cancel', 'Pause'])
    expect(again({ phase: 'paused', shown: 'paused_here' })[0]).toEqual(['Cancel', 'Resume'])
  })
  // Mission 11 §3.7 was found in the list of several: a transfer you paused could only be cancelled
  it('paused by you: Resume, and more can be added', () => {
    expect(main({ phase: 'paused', shown: 'paused_here' }).keys).toEqual(['Files', 'Cancel', 'Resume'])
    expect(main({ phase: 'paused', shown: 'paused_both' }).keys).toEqual(['Files', 'Cancel', 'Resume'])
  })
  it('paused there: only Cancel, and nothing to add here', () => {
    expect(main({ phase: 'paused', shown: 'paused_there' }).keys).toEqual(['Cancel'])
  })
  it('one that asks: the key that answers', () => {
    expect(main({ phase: 'paused', shown: 'asks', asks: { why: 'gone', name: 'a.mov', more: 0 } }).keys).toEqual(['Files', 'Cancel', 'Send again'])
    expect(main({ phase: 'paused', shown: 'asks', asks: { why: 'twice' } }).keys).toEqual(['Files', 'Cancel', 'Resume'])
  })
  it('not answered yet: Pause is there and waits, so nothing moves when the answer comes', () => {
    const { keys, off } = main({ phase: 'offer', shown: undefined, unanswered: true })
    expect(keys).toEqual(['Files', 'Cancel', 'Pause'])
    expect(off).toEqual(['Pause'])
  })
  it('already over, its bar still filling: they stay where they are, and do nothing', () => {
    expect(main({ held: true, shown: undefined }).off).toEqual(expect.arrayContaining(['Files', 'Folder', 'Cancel', 'Pause']))
  })
  it('receiving: the same keys, and nothing to add', () => {
    expect(main({ direction: 'in' }).keys).toEqual(['Cancel', 'Pause'])
  })
})

describe('files added to it (§3.2; Mission 12 §17)', () => {
  const plain = (text: string) => text.replace(/\n/g, '')
  const thing = (id: number, name: string, over: object = {}) => ({ id, name, kind: 'file' as const, bytes: 1_000_000, ...over })
  const three = [thing(1, 'a.jpg'), thing(2, 'b.jpg'), thing(3, 'c.jpg')]
  const added = (over: Partial<NonNullable<Session['added']>> = {}) => ({ items: 3, asks: false, things: three, joined: [], ...over })
  it('have a line of their own, which opens, with × to take them off', () => {
    const { text, keys } = draw([session({ added: added() })])
    expect(plain(text)).toContain('3 more items added. They go next.')
    expect(keys).toEqual(expect.arrayContaining(['Show what was added', 'Remove the 3 added items']))
    expect(text).not.toContain('b.jpg')
  })
  it('one is one', () => {
    expect(plain(draw([session({ added: added({ items: 1, things: [three[0]] }) })]).text)).toContain('1 more item added. It goes next.')
  })
  it('somebody else’s computer still asks', () => {
    expect(plain(draw([session({ added: added({ asks: true }) })]).text)).toContain('3 more items added. Desk PC will be asked.')
  })
  it('the receiving side can open it and take them off, too', () => {
    const { text, keys } = draw([session({ direction: 'in', added: added() })])
    expect(plain(text)).toContain('3 more items added. They come next.')
    expect(keys).toEqual(expect.arrayContaining(['Show what was added', 'Remove the 3 added items']))
  })
  it('…but not what an older version on the other side only counts', () => {
    const { text, keys } = draw([session({ direction: 'in', added: added({ things: [] }) })])
    expect(plain(text)).toContain('3 more items added. They come next.')
    expect(keys.filter((k) => /added/.test(k))).toEqual([])
  })
  // The film is 427 MB, and they're a part of the send by now
  const on = (there: number, over: Partial<Session> = {}) => {
    const joined = three.map((t, i) => ({ ...t, ends: (428 + i) * 1_000_000 }))
    return draw([session({ added: added({ items: 0, things: [], joined }), ...over }, [...Array.from({ length: 427 }, (_, i) => photo(i)), ...three])], there)
  }
  it('they stay on the line until the last one is through', () => {
    expect(plain(on(427).text)).toContain('3 added items are on their way.')
    expect(plain(on(429).text)).toContain('1 added item is on its way.')
    expect(on(430).keys.filter((k) => /added/.test(k))).toEqual([])
  })
  it('the sender reads who took some off, as long as it goes', () => {
    expect(plain(draw([session({ added: added(), takenOff: 1 })]).text)).toContain('They go next. Desk PC took 1 off.')
    const all = draw([session({ takenOff: 3 })])
    expect(plain(all.text)).toContain('Desk PC took 3 added items off.')
    expect(all.keys.filter((k) => /added/.test(k))).toEqual([])
  })
  it('that followed as a transfer of their own count on from what went before', () => {
    const { text } = draw([session({}, [photo(500), photo(501)], 427)], 428)
    expect(text).toContain('428 of 429 done')
    expect(text).toContain('428 of 429 MB')
    expect(text).toContain('IMG_1901.HEIC')
  })
})

describe('several at once (§3.7)', () => {
  const two = (over: Partial<Session>) => [session(), session({ id: 't2' as Session['id'], peer: 'c' as Session['peer'], ...over })]
  it('each has Pause and ×, by name', () => {
    expect(draw(two({ direction: 'in' })).keys).toEqual(['Pause sending to Desk PC', 'Cancel sending to Desk PC', 'Pause receiving from Laptop', 'Cancel receiving from Laptop', 'Files', 'Folder'])
  })
  it('one you paused can be resumed', () => {
    const { text, keys } = draw(two({ phase: 'paused', shown: 'paused_here' }))
    expect(keys).toContain('Resume sending to Laptop')
    expect(text).toContain('1 moving · 1 paused')
    expect(text).toContain('Sending to Laptop: paused')
    expect(text).toContain('% · paused by you')
  })
  it('one that’s paused there can only be cancelled', () => {
    const { keys, text } = draw(two({ phase: 'paused', shown: 'paused_there' }))
    expect(keys.filter((k) => k.endsWith('Laptop'))).toEqual(['Cancel sending to Laptop'])
    expect(text).toContain('paused by Laptop')
  })
  it('the numbers are one line', () => {
    expect(draw(two({})).text).toContain('23% · About 4 min left')
  })
  it('nothing on its way out: nothing to add to', () => {
    expect(draw([session({ direction: 'in' }), session({ id: 't2' as Session['id'], direction: 'in', peer: 'c' as Session['peer'] })]).keys).not.toContain('Files')
  })
})

/* Mission 12 §36, ref 07 */
describe('files from the cloud come first', () => {
  const folder: FileItem[] = [{ name: 'Client photos', kind: 'folder', bytes: 58_800_000, count: 27 }]
  const cloud = (over: object = {}) => ({ place: 'icloud', files: 3, of: 27, bytes: 6_500_000, total: 58_800_000, added: false, over: false, ...over }) as Session['fromCloud']
  const plain = (text: string) => text.replace(/\n/g, ' ').replace(/ +/g, ' ')
  it('a step of its own: which of the two, how many of how many, and one key', () => {
    const { text, html, keys } = draw([session({ fromCloud: cloud() }, folder)], 6.5)
    expect(plain(text)).toMatch(/Downloading from iCloud First onto this Mac, then to Desk PC by itself\./)
    expect(html).toMatch(/<li[^>]*aria-current="step"[^>]*>.*?Download.*?<\/li>/s)
    expect(plain(text)).toContain('3 of 27 files · 6.5 of 58.8 MB')
    expect(plain(text)).toContain('Client photos 24 still in iCloud')
    expect(text).not.toMatch(/MB\/s|left/)
    expect(html).toMatch(/role="progressbar" aria-label="Downloading from iCloud"/)
    expect(keys).toEqual(['Cancel'])
  })
  it('that takes long: it says so, and the rest can go without it, if there is one', () => {
    const { text, keys } = draw([session({ fromCloud: cloud({ slow: true, rest: 5 }) }, folder)], 6.5)
    expect(plain(text)).toContain('iCloud is taking its time.')
    expect(keys).toEqual(['Cancel', 'Send the rest'])
    expect(draw([session({ fromCloud: cloud({ slow: true, rest: 0 }) }, folder)], 6.5).keys).toEqual(['Cancel'])
  })
  it('then the send, on the same screen, with the first step behind it', () => {
    const { text, html, keys } = draw([session({ fromCloud: cloud({ files: 27, over: true }) }, folder)], 6)
    expect(text).toContain('Sending to Desk PC')
    expect(html).toMatch(/<li[^>]*aria-current="step"[^>]*>.*?Send.*?<\/li>/s)
    expect(keys).toContain('Pause')
  })
  it('a send without any has no steps', () => {
    expect(draw([session()]).html).not.toContain('aria-current')
  })
  it('the other computer: nothing is counted, what comes is named, and one key', () => {
    const { text, html, keys } = draw([session({ direction: 'in', fromCloud: cloud() }, folder)], 0)
    expect(plain(text)).toContain('Receiving from Desk PC It’s getting the files from iCloud first. They come by themselves.')
    expect(plain(text)).toContain('Client photos · 27 files · 58.8 MB')
    expect(html).toMatch(/digits[^>]*data-unknown/)
    expect(html).not.toMatch(/aria-valuenow/)
    expect(keys).toEqual(['Cancel'])
  })
  const asks = { why: 'cloud', place: 'icloud', files: 1, rest: 26, items: [{ path: 'Client photos/IMG_2042.heic', why: 'iCloud didn’t answer. Is this Mac online?' }] } as Session['asks']
  it('one that doesn’t come: the reason, Send the rest and Try again, and Cancel is still there', () => {
    const { text, keys } = draw([session({ phase: 'paused', shown: 'asks', asks }, folder)], 0)
    expect(plain(text)).toMatch(/1 file didn’t come from iCloud The other 26 are ready to go to Desk PC\. IMG_2042\.heic iCloud didn’t answer\. Is this Mac online\?/)
    expect(keys).toEqual(['Cancel', 'Send the rest', 'Try again'])
  })
  it('several, and one that’s left', () => {
    const more = { ...asks, files: 26, rest: 1 } as Session['asks']
    expect(plain(draw([session({ phase: 'paused', shown: 'asks', asks: more }, folder)], 0).text)).toContain('26 files didn’t come from iCloud The other one is ready to go to Desk PC.')
  })
  it('in the list of several it has both keys, too', () => {
    const { keys } = draw([session({ phase: 'paused', shown: 'asks', asks }, folder), session({ id: 't2' as Session['id'], peer: 'c' as Session['peer'] })])
    expect(keys.slice(0, 3)).toEqual(['Send the rest', 'Try again', 'Cancel sending to Desk PC'])
  })
})
