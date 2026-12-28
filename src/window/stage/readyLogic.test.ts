/* Ready to send as a grid (Mission 10 §10): the logic apart from the screen.
   Columns for a width, the header's words, the one-row cut with "+3 more",
   the arrow keys, what gets focus after a removal, and what a tile shows. */
import { describe, expect, it } from 'vitest'
import { GIVES, STRIP, columnsFor, columnsWanted, focusAfterRemove, itemsTitle, largeEnough, lineOf, moveFocus, pictureFrame, placeOf, readyNotes, readySub, rowCut, scrollFor, sendWords, splitExtension, stripFor, tileLook, tilesInView, wideGrid, wideSub, wideTitle } from './readyLogic'

describe('splitExtension: a long name keeps its ending', () => {
  // "black-noisy-backgro…" told nobody what kind of file it was (the fresh-eyes review)
  it('splits at the last dot, the dot going with the ending', () => {
    expect(splitExtension('black-noisy-background.jpg')).toEqual({ base: 'black-noisy-background', ext: '.jpg' })
    expect(splitExtension('archive.tar.gz')).toEqual({ base: 'archive.tar', ext: '.gz' })
  })
  it('leaves names with no real extension whole', () => {
    expect(splitExtension('Makefile')).toEqual({ base: 'Makefile', ext: '' })
    expect(splitExtension('.gitignore')).toEqual({ base: '.gitignore', ext: '' })
    expect(splitExtension('Notes.')).toEqual({ base: 'Notes.', ext: '' })
    expect(splitExtension('')).toEqual({ base: '', ext: '' })
  })
  it('does not treat a long run after a dot as an extension (a sentence in a name)', () => {
    expect(splitExtension('Meeting. Notes from Monday')).toEqual({ base: 'Meeting. Notes from Monday', ext: '' })
  })
  it('a folder with a dot in it is just a name, the caller passes folders whole', () => {
    expect(splitExtension('v2.1 release').ext).toBe('')
  })
})

describe('columnsFor: how many tiles fit across', () => {
  // The card's inside: the window less the stage margin, the shell and the card's padding
  const inside = (window: number) => window - 2 * 14 - 2 * 6 - 2 * 24
  it('3 across at the default window (552), 2 at the smallest (420)', () => {
    expect(columnsFor(inside(552))).toBe(3)
    expect(columnsFor(inside(420))).toBe(2)
  })
  it('more in a wider window, never fewer than 2', () => {
    expect(columnsFor(inside(800))).toBe(4)
    expect(columnsFor(inside(1280))).toBeGreaterThanOrEqual(6)
    expect(columnsFor(0)).toBe(2)
    expect(columnsFor(120)).toBe(2)
    expect(columnsFor(Number.NaN)).toBe(2)
  })
  it('follows the cell width it is given (the token)', () => {
    expect(columnsFor(464, 100)).toBe(4)
    expect(columnsFor(464, 200)).toBe(2)
  })
})

describe('the header’s words', () => {
  it('counts the items', () => {
    expect(itemsTitle(6)).toBe('6 items')
    expect(itemsTitle(1)).toBe('1 item')
    expect(itemsTitle(0)).toBe('Nothing to send')
  })
  const base = { paired: true, counting: false, bytes: 112_000_000, to: [], busy: [], away: [], asleep: false }
  it('says where it can go now: one, two, or a count', () => {
    expect(readySub({ ...base, to: ['Desk PC'] })).toBe('112 MB, ready for Desk PC')
    expect(readySub({ ...base, to: ['Desk PC', 'Studio iMac'] })).toBe('112 MB, ready for Desk PC and Studio iMac')
    expect(readySub({ ...base, to: ['Desk PC', 'Studio iMac', 'Air'] })).toBe('112 MB, ready for 3 computers')
  })
  it('says what it is waiting for when nothing can take it now', () => {
    expect(readySub({ ...base, busy: ['Desk PC'] })).toBe('112 MB, next for Desk PC')
    expect(readySub({ ...base, away: ['Robin’s MacBook Air'] })).toBe('112 MB, waiting for Robin’s MacBook Air')
    expect(readySub({ ...base, away: ['A', 'B', 'C'] })).toBe('112 MB, waiting for 3 computers')
    expect(readySub({ ...base, away: ['A'], asleep: true })).toBe('112 MB, waiting for a computer')
    expect(readySub({ ...base })).toBe('112 MB, choose a computer to send to')
    expect(readySub({ ...base, paired: false })).toBe('112 MB, pair a computer to send these')
  })
  it('only some away: the sub still says who gets them', () => {
    expect(readySub({ ...base, to: ['Desk PC'], away: ['Robin’s MacBook Air'] })).toBe('112 MB, ready for Desk PC')
  })
  it('nothing that can be sent says so, instead of "0 B, ready for…"', () => {
    expect(readySub({ ...base, usable: 0, to: ['Desk PC'] })).toBe('None of these can be sent')
    expect(readySub({ ...base, usable: 2, to: ['Desk PC'] })).toBe('112 MB, ready for Desk PC')
  })
  it('a folder still being counted has no size yet', () => {
    expect(readySub({ ...base, counting: true, to: ['Desk PC'] })).toBe('Counting what’s in it')
  })
  it('a long name is kept on one line, even beside a count', () => {
    // The header's room is one line: the longest thing it can say is a name and "ready for"
    expect(readySub({ ...base, to: ['Desk PC', 'Studio iMac'] }).length).toBeLessThan(48)
  })
})

describe('the main key’s words', () => {
  it('Send to one computer names it; several say how many', () => {
    expect(sendWords({ paired: true, to: ['Desk PC'], busy: [] })).toEqual({ verb: 'Send to', target: { text: 'Desk PC', many: false } })
    expect(sendWords({ paired: true, to: ['Desk PC', 'Air'], busy: [] })).toEqual({ verb: 'Send to', target: { text: '2 computers', many: true } })
  })
  it('a busy computer gets them next', () => {
    expect(sendWords({ paired: true, to: [], busy: ['Desk PC'] })).toEqual({ verb: 'Send next to', target: { text: 'Desk PC', many: false } })
  })
  it('nobody to send to: plain Send (it is greyed); nothing paired: Pair', () => {
    expect(sendWords({ paired: true, to: [], busy: [] })).toEqual({ verb: 'Send', target: null })
    expect(sendWords({ paired: false, to: [], busy: [] })).toEqual({ verb: 'Pair', target: null })
  })
})

describe('rowCut: nobody reachable, one row of the grid, then "+3 more"', () => {
  it('shows the first row and counts the rest', () => {
    expect(rowCut(6, 3)).toEqual({ shown: 3, more: 3 })
    expect(rowCut(5, 2)).toEqual({ shown: 2, more: 3 })
    expect(rowCut(500, 3)).toEqual({ shown: 3, more: 497 })
  })
  it('nothing is cut when it fits', () => {
    expect(rowCut(3, 3)).toEqual({ shown: 3, more: 0 })
    expect(rowCut(1, 3)).toEqual({ shown: 1, more: 0 })
    expect(rowCut(0, 3)).toEqual({ shown: 0, more: 0 })
  })
})

describe('moveFocus: arrow keys between tiles', () => {
  // 7 tiles, 3 across:   0 1 2 / 3 4 5 / 6
  it('left and right step one, and stop at the ends', () => {
    expect(moveFocus('ArrowRight', 0, 7, 3)).toBe(1)
    expect(moveFocus('ArrowLeft', 1, 7, 3)).toBe(0)
    expect(moveFocus('ArrowLeft', 0, 7, 3)).toBe(0)
    expect(moveFocus('ArrowRight', 6, 7, 3)).toBe(6)
  })
  it('up and down step a row', () => {
    expect(moveFocus('ArrowDown', 1, 7, 3)).toBe(4)
    expect(moveFocus('ArrowUp', 4, 7, 3)).toBe(1)
    expect(moveFocus('ArrowUp', 1, 7, 3)).toBe(1)
  })
  it('down from a column with nothing below goes to the last tile; on the last row it stays', () => {
    expect(moveFocus('ArrowDown', 4, 7, 3)).toBe(6)
    expect(moveFocus('ArrowDown', 6, 7, 3)).toBe(6)
    expect(moveFocus('ArrowDown', 5, 6, 3)).toBe(5)
  })
  // (the walk: End, and Delete takes it off. Add more is one step on)
  it('with Add more as the last tile End goes to the last file, and the arrow from there to Add more', () => {
    for (const centred of [0, 8]) {
      expect(moveFocus('End', 0, 8, 3, 2, centred, 7)).toBe(6)
      expect(moveFocus('End', 7, 8, 3, 2, centred, 7)).toBe(6)
      expect(moveFocus('ArrowRight', 6, 8, 3, 2, centred, 7)).toBe(7)
    }
    expect(moveFocus('End', 1, 2, 3, 2, 0, 1)).toBe(0)
  })
  it('Home and End go to the first and the last', () => {
    expect(moveFocus('Home', 4, 7, 3)).toBe(0)
    expect(moveFocus('End', 1, 7, 3)).toBe(6)
  })
  it('Page Down and Page Up go by the rows in view, in the same column, and stop at the ends', () => {
    expect(moveFocus('PageDown', 1, 100, 3, 4)).toBe(13)
    expect(moveFocus('PageUp', 13, 100, 3, 4)).toBe(1)
    // near the end: the last row, or the last tile where that row has none in this column
    expect(moveFocus('PageDown', 91, 101, 3, 4)).toBe(100)
    expect(moveFocus('PageDown', 95, 100, 3, 4)).toBe(99)
    expect(moveFocus('PageDown', 99, 100, 3, 4)).toBe(99)
    expect(moveFocus('PageUp', 4, 100, 3, 4)).toBe(1)
    // a window so small that not one row is wholly in view
    expect(moveFocus('PageDown', 0, 100, 3, 0)).toBe(3)
  })
  it('other keys are not movement', () => {
    expect(moveFocus('a', 1, 7, 3)).toBeNull()
    expect(moveFocus('Delete', 1, 7, 3)).toBeNull()
    expect(moveFocus('Tab', 1, 7, 3)).toBeNull()
  })
  it('an empty grid has nowhere to go', () => {
    expect(moveFocus('ArrowRight', 0, 0, 3)).toBeNull()
  })
})

describe('focusAfterRemove: Delete removes the focused tile, and focus stays in the grid', () => {
  it('the next tile slides into its place, so the same index; the last one goes back one', () => {
    expect(focusAfterRemove(1, 6)).toBe(1)
    expect(focusAfterRemove(5, 6)).toBe(4)
    expect(focusAfterRemove(0, 2)).toBe(0)
  })
  it('the only tile: nothing to focus', () => {
    expect(focusAfterRemove(0, 1)).toBe(-1)
  })
})

describe('tileLook: what a tile shows', () => {
  it('Office files, PDF and drawings are a page with their type on it', () => {
    expect(tileLook('Budget 2027.xlsx', 'file')).toEqual({ shows: 'page', label: 'XLS' })
    expect(tileLook('Proposal.docx', 'file')).toEqual({ shows: 'page', label: 'DOC' })
    expect(tileLook('Pitch deck.pptx', 'file')).toEqual({ shows: 'page', label: 'PPT' })
    expect(tileLook('Floor plan.dwg', 'file')).toEqual({ shows: 'page', label: 'DWG' })
    expect(tileLook('Résumé Q3.pdf', 'file')).toEqual({ shows: 'page', label: 'PDF' })
  })
  it('an image keeps its image icon (and its type) until, or without, a thumbnail', () => {
    expect(tileLook('Harbour at dusk.jpg', 'file')).toEqual({ shows: 'image', label: 'JPG' })
    expect(tileLook('IMG_2041.HEIC', 'file')).toEqual({ shows: 'image', label: 'HEIC' })
  })
  it('a folder is a folder, and says nothing else', () => {
    expect(tileLook('Site photos', 'folder')).toEqual({ shows: 'folder', label: null })
    expect(tileLook('Site photos', null)).toEqual({ shows: 'folder', label: null })
  })
  it('a file with no type, or a very long one, is a plain page', () => {
    expect(tileLook('Makefile', 'file')).toEqual({ shows: 'page', label: null })
    expect(tileLook('archive.backup2027', 'file')).toEqual({ shows: 'page', label: null })
    expect(tileLook('.gitignore', 'file')).toEqual({ shows: 'page', label: null })
  })
  it('code and text show their type, in capitals', () => {
    expect(tileLook('index.html', 'file')).toEqual({ shows: 'page', label: 'HTML' })
    expect(tileLook('notes.txt', 'file')).toEqual({ shows: 'page', label: 'TXT' })
  })
  it('a file not counted yet (kind not known) shows by its name', () => {
    expect(tileLook('Budget 2027.xlsx', null)).toEqual({ shows: 'page', label: 'XLS' })
  })
})

describe('tilesInView: only the rows in view exist, and two more on each side (Mission 11 §5.4)', () => {
  // three across, a row every 134 px, 400 px in view
  it('at the top: four rows are touched, and two more', () => {
    expect(tilesInView(5000, 3, 0, 400, 134)).toEqual({ first: 0, end: 15 })
  })
  it('in the middle', () => {
    expect(tilesInView(5000, 3, 134 * 100 + 60, 400, 134)).toEqual({ first: 98 * 3, end: 106 * 3 })
  })
  it('at the end, with a row that isn’t full', () => {
    expect(tilesInView(500, 3, 134 * 163, 536, 134)).toEqual({ first: 161 * 3, end: 500 })
  })
  it('a few items, and none', () => {
    expect(tilesInView(4, 3, 0, 400, 134)).toEqual({ first: 0, end: 4 })
    expect(tilesInView(0, 3, 0, 400, 134)).toEqual({ first: 0, end: 0 })
  })
  it('never more than a screenful and a bit, however many there are', () => {
    for (let top = 0; top < 200_000; top += 997) {
      const { first, end } = tilesInView(5000, 3, top, 400, 134)
      expect(end - first).toBeLessThanOrEqual(8 * 3)
      expect(first % 3).toBe(0)
    }
  })
})

describe('columnsWanted: how wide the tiles go in a wide window (§9)', () => {
  it('stay in the column while they all fit there', () => {
    expect([1, 5, 20].map((n) => columnsWanted(n, 12, 4, 5))).toEqual([5, 5, 5])
  })
  it('then widen as far as it takes to see them all, and no further than there is room', () => {
    expect([21, 24, 25, 40, 427].map((n) => columnsWanted(n, 12, 4, 5))).toEqual([6, 6, 7, 10, 12])
  })
  it('a window that is no wider than the column changes nothing', () => {
    expect(columnsWanted(427, 3, 4, 5)).toBe(5)
    expect(columnsWanted(9, 12, 0, 5)).toBe(9)
  })
})

describe('placeOf: every tile on whole pixels, in the middle of its column', () => {
  it('the default window: three columns of 168', () => {
    expect([0, 1, 2, 3].map((i) => placeOf(i, 3, 504, 134))).toEqual([
      { x: 0, y: 0, w: 168 },
      { x: 168, y: 0, w: 168 },
      { x: 336, y: 0, w: 168 },
      { x: 0, y: 134, w: 168 },
    ])
  })
  it('a width that doesn’t divide: whole numbers all the same, and nothing overlaps', () => {
    for (let width = 300; width < 2000; width += 7) {
      const cols = columnsFor(width)
      const row = Array.from({ length: cols }, (_, i) => placeOf(i, cols, width, 134))
      for (const { x, w } of row) expect([x % 1, w % 2]).toEqual([0, 0])
      for (let i = 1; i < cols; i++) expect(row[i].x).toBeGreaterThanOrEqual(row[i - 1].x + row[i - 1].w)
      expect(row.at(-1)!.x + row.at(-1)!.w).toBeLessThanOrEqual(width)
    }
  })
})

describe('scrollTo: the row of the current tile is wholly in view, over the fade at the foot', () => {
  const at = (index: number, top: number) => scrollFor(index, 3, { top, height: 400, pitch: 134, cell: 120, above: 12, fade: 44 })
  it('nothing moves while it’s in view', () => {
    expect(at(0, 0)).toBe(0)
    expect(at(4, 0)).toBe(0)
  })
  it('down: just as far as needed', () => {
    // the third row ends at 12 + 268 + 120; with the fade there have to be 444
    expect(at(6, 0)).toBe(44)
  })
  it('up: the first row brings the space above it along', () => {
    expect(at(0, 500)).toBe(0)
    expect(at(3, 500)).toBe(134)
  })
})

/* Mission 12 §36 */
describe('readyNotes: what will happen with them', () => {
  const file = (over: object = {}) => ({ kind: 'file' as const, ...over })
  const up = (files: number, bytes = 1_000_000, over: object = {}) => ({ place: 'icloud' as const, files, bytes, room: 90_000_000_000, ...over })
  const say = (...items: Parameters<typeof readyNotes>[0]) => readyNotes(items, 'this Mac')
  it('nothing, when all of them are here', () => {
    expect(say(file(), { kind: 'folder', count: 26 })).toEqual([])
  })
  it('counts files, in folders too', () => {
    expect(say({ kind: 'folder', count: 26, cloud: up(11) }, file({ cloud: up(1) }))).toEqual(['12 of 27 are in iCloud. They’ll be downloaded first.'])
    expect(say({ kind: 'folder', count: 27, cloud: up(27) })).toEqual(['All 27 are in iCloud. They’ll be downloaded first.'])
    expect(say(file({ cloud: up(1) }))).toEqual(['It’s in iCloud. It’ll be downloaded first.'])
    expect(say(file({ cloud: up(1) }), file())).toEqual(['1 of 2 is in iCloud. It’ll be downloaded first.'])
  })
  it('names the cloud, unless there are two', () => {
    expect(say(file({ cloud: up(1, 5, { place: 'one_drive' }) }), file())).toEqual(['1 of 2 is in OneDrive. It’ll be downloaded first.'])
    expect(say(file({ cloud: up(1, 5, { place: 'one_drive' }) }), file({ cloud: up(1) }))).toEqual(['All 2 are in the cloud. They’ll be downloaded first.'])
  })
  it('says before when there’s no room for them here', () => {
    expect(say({ kind: 'folder', count: 27, cloud: up(12, 58_800_000, { room: 20_000_000 }) })).toEqual(['12 of 27 are in iCloud, and there’s no room for them on this Mac: that takes 58.8 MB.'])
    expect(say(file({ cloud: up(1, 58_800_000, { room: null }) }))).toEqual(['It’s in iCloud. It’ll be downloaded first.'])
  })
  it('leaves out what can’t be sent', () => {
    expect(say(file({ unusable: true, cloud: up(1) }), file())).toEqual([])
  })
  // Mission 12 §15: said before, and only when the other computer has told that it does so
  describe('more than fifty loose things', () => {
    const [desk, studio, old] = [{ name: 'Desk PC', oneFolder: true }, { name: 'Studio iMac', oneFolder: true }, { name: 'MacBook Air' }]
    const loose = (n: number) => Array.from({ length: n }, () => file())
    const say = (items: Parameters<typeof readyNotes>[0], ...to: { name: string; oneFolder?: boolean }[]) => readyNotes(items, 'this Mac', to)
    it('arrive together in one folder; fifty don’t, and one folder with 500 files is one thing', () => {
      expect(say(loose(50), desk)).toEqual([])
      expect(say(loose(51), desk)).toEqual(['They’ll arrive together in one folder.'])
      expect(say([...loose(48), ...Array.from({ length: 3 }, () => ({ kind: 'folder' as const, count: 9 }))], desk)).toEqual(['They’ll arrive together in one folder.'])
      expect(say([{ kind: 'folder', count: 500 }], desk)).toEqual([])
      expect(say([...loose(50), file({ unusable: true })], desk)).toEqual([])
    })
    it('names those that do, and says nothing of one that hasn’t said so', () => {
      expect(say(loose(51), old)).toEqual([])
      expect(say(loose(51))).toEqual([])
      expect(say(loose(51), desk, studio)).toEqual(['They’ll arrive together in one folder.'])
      expect(say(loose(51), desk, old)).toEqual(['On Desk PC they’ll arrive together in one folder.'])
      expect(say(loose(51), desk, studio, old)).toEqual(['On Desk PC and Studio iMac they’ll arrive together in one folder.'])
    })
    it('comes after what the cloud needs first', () => {
      expect(say([...loose(50), file({ cloud: up(1) })], desk)).toEqual(['1 of 51 is in iCloud. It’ll be downloaded first.', 'They’ll arrive together in one folder.'])
    })
  })
})

// Mission 12, item 6 (refs 01 and 02): in a wide window everything stands together in the middle
describe('the wide window: its words', () => {
  const base = { paired: true, counting: false, bytes: 112_000_000, to: [], busy: [], away: [], asleep: false }
  it('one thing is “Ready to send”; several are counted', () => {
    expect([wideTitle(1, 1), wideTitle(6, 6), wideTitle(548, 548)]).toEqual(['Ready to send', '6 items ready to send', '548 items ready to send'])
    // (some of them can't be sent: only what goes is counted)
    expect([wideTitle(1, 3), wideTitle(0, 3), wideTitle(0, 1)]).toEqual(['1 item ready to send', 'Nothing to send', 'Nothing to send'])
  })
  it('the size and where it goes, since the title says that it’s ready', () => {
    expect(wideSub({ ...base, bytes: 18_700_000, to: ['MacBook Pro', 'Studio iMac'] })).toBe('18.7 MB to MacBook Pro and Studio iMac')
    expect(wideSub({ ...base, to: ['Desk PC', 'Studio iMac', 'Air'] })).toBe('112 MB to 3 computers')
  })
  it('anything else is said as in a smaller window', () => {
    for (const s of [{ counting: true }, { usable: 0, to: ['Desk PC'] }, { paired: false }, { busy: ['Desk PC'] }, { away: ['Desk PC'] }, {}]) expect(wideSub({ ...base, ...s })).toBe(readySub({ ...base, ...s }))
  })
  it('what else there is to know goes on in the same line (items 15 and 36 fill it)', () => {
    expect(lineOf('1.12 GB to 3 computers', [])).toBe('1.12 GB to 3 computers')
    expect(lineOf('1.12 GB to 3 computers', ['They’ll arrive together in one folder.', '12 of 27 are in iCloud.'])).toBe('1.12 GB to 3 computers. They’ll arrive together in one folder. 12 of 27 are in iCloud.')
    expect(readyNotes([], 'this Mac')).toEqual([])
  })
})

describe('the wide window: how the tiles stand', () => {
  const sizes = { cell: 190, cellHeight: 146, pitch: 170, pad: 12, side: 24, headGap: 28, keysGap: 36, keys: 43 }
  const large = { ...sizes, cell: 220, cellHeight: 168, pitch: 192 }
  // The card's inside at 1082 × 780, 1274 × 841 and 1919 × 1065, with a title and one line (63 px)
  const room = (width: number, height: number, more = 0) => ({ width, height, head: 63, notes: more })
  const [small, mid, full] = [room(1042, 524), room(1234, 585), room(1879, 810)]
  it('at most five in a row while everything fits, the dashed tile with them', () => {
    expect([2, 5, 6, 10].map((n) => wideGrid(n + 1, mid, sizes))).toEqual([
      { cols: 3, scrolls: false },
      { cols: 5, scrolls: false },
      { cols: 5, scrolls: false },
      { cols: 6, scrolls: true },
    ])
    expect(wideGrid(15, full, large)).toEqual({ cols: 5, scrolls: false })
    expect(wideGrid(10, small, sizes)).toEqual({ cols: 5, scrolls: false })
  })
  it('more than that: it scrolls, up to six in a row', () => {
    for (const [r, s] of [[small, sizes], [mid, sizes], [full, large]] as const) expect(wideGrid(61, r, s)).toMatchObject({ scrolls: true })
    expect([wideGrid(61, small, sizes).cols, wideGrid(61, mid, sizes).cols, wideGrid(549, full, large).cols]).toEqual([5, 6, 6])
  })
  it('a line more over the keys counts: what doesn’t fit scrolls, never lies over something', () => {
    const need = 63 + 28 + 2 * 170 - 24 + 36 + 43 + 24
    expect(wideGrid(7, room(1234, need), sizes).scrolls).toBe(false)
    expect(wideGrid(7, room(1234, need - 1), sizes).scrolls).toBe(true)
    expect(wideGrid(7, room(1234, need, 24), sizes).scrolls).toBe(true)
  })
  it('the narrowest wide window has four in a row', () => {
    expect(wideGrid(61, room(860, 600), sizes).cols).toBe(4)
  })
  // (the review of Mission 12: 14 items, and the third row began 8 px under the edge: nothing said that there's more)
  it('when it scrolls a strip of the next row always shows: the space over the keys and round the title gives way', () => {
    for (const { pitch, cellHeight } of [sizes, large])
      for (let view = 200; view <= 900; view++) {
        const give = stripFor(view, pitch, cellHeight)
        const strip = (view + give) % pitch
        expect(give, `${view}`).toBeLessThanOrEqual(GIVES)
        // (its picture is cut, too: whole, with only its name missing, it looked like the last row, above all in dark)
        const picture = cellHeight - 24
        expect(strip >= STRIP && strip <= picture - 20, `${view} px + ${give}: ${strip} of the next row, its picture ${picture}`).toBe(true)
      }
    expect([332, 400, 310, 292].map((view) => stripFor(view, 170, 146))).toEqual([26, 0, -38, -20])
  })
})

describe('the wide window: one picture', () => {
  it('62 % of the card’s height wide, at least 336 and at most 560, 10 : 7', () => {
    expect([480, 585, 810, 1200].map((h) => pictureFrame(h, 200))).toEqual([
      { w: 336, h: 235 },
      { w: 362, h: 253 },
      { w: 502, h: 351 },
      { w: 560, h: 392 },
    ])
  })
  it('gives way when the words under it take more lines than there’s room for', () => {
    const { w, h } = pictureFrame(480, 300)
    expect(h).toBeLessThanOrEqual(180)
    expect(Math.abs(w / h - 10 / 7)).toBeLessThan(0.02)
  })
  it('never larger than the picture allows without blur', () => {
    const frame = { w: 362, h: 253 }
    expect([largeEnough({ w: 1600, h: 900 }, frame), largeEnough({ w: 362, h: 253 }, frame)]).toEqual([true, true])
    // it fills the frame: both sides count
    expect([largeEnough({ w: 361, h: 900 }, frame), largeEnough({ w: 1600, h: 200 }, frame), largeEnough({ w: 64, h: 64 }, frame)]).toEqual([false, false, false])
    // (the review of Mission 12: on a Retina screen a picture of 480 × 340 was drawn twice as large as it is)
    const pictures = [{ w: 480, h: 340 }, { w: 724, h: 506 }]
    expect([1, 1.5, 2].map((density) => pictures.map((p) => largeEnough(p, frame, density)))).toEqual([[true, true], [false, true], [false, true]])
  })
})

describe('the wide window: a last row that isn’t full stands in the middle', () => {
  it('six and the dashed one, five across: two under the middle', () => {
    expect([5, 6].map((i) => placeOf(i, 5, 950, 170, 7))).toEqual([
      { x: 285, y: 170, w: 190 },
      { x: 475, y: 170, w: 190 },
    ])
    expect(placeOf(4, 5, 950, 170, 7)).toEqual(placeOf(4, 5, 950, 170))
  })
  it('up and down go to what’s nearest above or below, not to the same number in the row', () => {
    // 7 cells, 5 across:   0 1 2 3 4 / . 5 6 .   (the last two under 1½ and 2½)
    expect([0, 1, 2, 3, 4].map((i) => moveFocus('ArrowDown', i, 7, 5, 2, 7))).toEqual([5, 5, 5, 6, 6])
    expect([5, 6].map((i) => moveFocus('ArrowUp', i, 7, 5, 2, 7))).toEqual([1, 2])
    expect(moveFocus('ArrowRight', 4, 7, 5, 2, 7)).toBe(5)
    expect(moveFocus('ArrowDown', 6, 7, 5, 2, 7)).toBe(6)
    // (the dashed one stands there too, whether the arrows reach it or not)
    expect(moveFocus('ArrowUp', 5, 6, 5, 2, 7)).toBe(1)
  })
})
