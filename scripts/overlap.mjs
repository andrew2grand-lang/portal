// Mission 04 §1.5: no text overlaps or is cut off, in any state, at any size;
// and nothing leaves a hole (Mission 11 §1.7, §9).
//
// Walks every state of the real window against the mock core (the dev
// server's /?mock=…): every scenario of src/dev/scenarioList.ts and the cases
// below, light and dark, with 1 and with 6 paired devices, at the brief's five
// sizes (420×560, the smallest; 552×780, where it opens; 568×1061, tall;
// 1280×720 and 1920×1040, wide) and, in light only, at four in between, and
// asserts:
//   - no two visible pieces of text overlap (their line boxes, not their
//     elements' boxes);
//   - no text is cut off: by an ancestor that clips without scrolling, by the
//     window's edge, or by an ellipsis or line clamp that hides part of it.
//     (Text below the fold of a scrolling area isn't cut off: it scrolls.);
//   - what a key at a screen's foot says stands inside it;
//   - no hole: an empty area over a third of the card (hole.mjs), on a screen
//     that has something to fill it (MAY_BE_EMPTY lists the ones that haven't).
//     What stands in the middle, with as much room on both sides, leaves none.
//     In a wide window the card is the column in its middle, at most 720 px
//     (§9): beside it there's nothing, on purpose;
//   - nothing outside the column: words, bars and keys never stretch across a
//     monitor (the grid of what's ready to send does use the width);
//   - the card stays where it is: nothing in it can move all of it by getting the keyboard;
//   - every page goes up and down only (Mission 12 item 29): Clipboard's went sideways with the arrow
//     keys, by the glow under its lit key. What scrolls sideways on purpose says so (data-scroll-x);
//   - no note over a key (§7.2, §8.1): what failed, or a tip, floats over the
//     window's foot, and may lie over the drop area or over a list (its rows, and
//     the one closed row that opens a send's), never over any other key. On a page
//     that scrolls, what's under it must come out from under it by scrolling. A
//     note comes by itself, or stands elsewhere on another screen, so these cases
//     (NOTES) are opened anew at each size; the others have none.
//
// Left out, decided up front:
//   - aria-hidden subtrees (decoration: the glow, icons, the orb), but for the word on a computer's tile
//     (Mission 12 §12): its key says the whole to a screen reader, and whoever looks has to read it, too;
//   - visually hidden text (.sr-only and anything 1×1 with clip);
//   - invisible elements (display none, visibility hidden, opacity 0);
//   - anything mid-animation: each check waits until the text's boxes are
//     the same twice in a row, with frames drawn in between.
//
// Usage: node scripts/with-dev-server.mjs scripts/overlap.mjs [--os=mac|win]
//   [--engine=chromium|webkit|msedge|chrome] [--themes=light,dark]
//   [--part=1/4] [--only=case,case] [--sizes=552x780,…] [--shots=dir]
//   [--devices=1,6] [--jobs=4] (pages at once; 1 on a computer that's short of memory)
//   [--scale=1.25] (Windows' own scaling, 125 %: a line one pixel wide is then 0.8 px here, and every edge is rounded elsewhere)
// CI: the Mac chrome in WebKit on a macOS runner, the Windows chrome in Edge
// on a Windows runner, main and manual runs only.
// --shots: one picture per state at the default window size (552×780): the
// Mac chrome light with one device, the Windows chrome dark with six; and one
// of everything it finds wrong that isn't known yet (wrong-….jpg).
import { chromium, webkit } from 'playwright'
import { mkdirSync, readFileSync } from 'node:fs'
import { inTheMiddle, largestHole } from './hole.mjs'
import { ledger, partOf } from './known-failures.mjs'

const arg = (name, fallback) => process.argv.find((a) => a.startsWith(`--${name}=`))?.slice(name.length + 3) ?? fallback
const base = process.env.PORTAL_URL ?? 'http://localhost:5180/'
const oses = arg('os', 'mac,win').split(',')
const engine = arg('engine', 'chromium')
const only = arg('only', '')
const shots = arg('shots', '')
/** The brief's five (Mission 11 §1.7), in each theme */
const SIZES = [
  [420, 560],
  [552, 780],
  [568, 1061],
  [1280, 720],
  [1920, 1040],
]
/** In between, as before: narrow and tall, wide and short, … (in one theme: the themes change colours, not sizes) */
const BETWEEN = [
  [420, 780],
  [552, 560],
  [800, 900],
  [1280, 900],
]
/** Ready to send in a wide window (Mission 12, item 6): at the brief's own sizes, in each theme */
const WIDE_ONES = [
  [900, 640],
  [1082, 780],
  [1274, 841],
  [1440, 900],
  [1919, 1065],
]
/** The computers' tiles (Mission 12 §12): widths at which they're drawn differently. (Not from 454 to 470, where the
    clipboard switch's second line is shortened on purpose: ClipSyncSwitch.module.css) */
const TILES = [420, 430, 445, 500, 524, 552, 640, 700, 830, 899, 900, 1000].map((w) => [w, 780])
const THEMES = arg('themes', 'light,dark').split(',')
const DEVICES = arg('devices', '1,6').split(',').map(Number)
const SCALE = Number(arg('scale', '1'))
/** An empty area larger than this part of the card is a hole */
const HOLE = 1 / 3
/** A card wider than this holds one column in its middle, this wide (§9) */
const WIDE = 800
const COLUMN = 720
/** The light under a row of a list reaches this far past its words, on either side */
const ROW_LIGHT = 8

const pick = (p, name) => p.getByRole('button', { name, exact: true }).first().click()
/** The Shelf, with this typed into its box; then, its page */
const onShelf = async (p, text = '') => {
  await pick(p, 'Shelf')
  await p.waitForTimeout(400)
  await p.getByRole('textbox', { name: 'Text to keep' }).fill(text)
  await p.waitForTimeout(400)
}
const onPage = async (p, text) => {
  await onShelf(p, text)
  await pick(p, 'Open as a page')
}
/** One of the Shelf's items on its page */
const onItem = async (p, name = 'Open this item') => {
  await pick(p, 'Shelf')
  await p.waitForTimeout(400)
  await pick(p, name)
  await p.waitForTimeout(400)
}
/** …and it says that it's more than it takes */
// (78 KB of text, with three other pages beside it: on GitHub's Windows that once took over three seconds)
const tooLong = (p) => p.getByText('That’s too long for the Shelf.', { exact: true }).last().waitFor({ timeout: 10_000 })
/** …and it's sent as a file, which nobody has answered yet */
const asFile = async (p) => {
  // (with the page open, the box behind it has one too)
  await p.getByRole('button', { name: 'Send as a file', exact: true }).last().click()
  await p.getByText('It’s on its way as a file.', { exact: true }).last().waitFor({ timeout: 3000 })
}
/** Another computer writes a new text into the Shelf's first item */
const elsewhere = (p, text) =>
  p.evaluate(async (text) => {
    const { invoke } = window.__TAURI_INTERNALS__
    const { shelf } = await invoke('portal_snapshot')
    await invoke('portal_shelf_edit', { id: shelf[0].id, name: null, text, private: null, seen: null })
  }, text)
/** Something private is typed on the Shelf and not kept (Mission 12, item 27: only that would be lost), then the key that restarts Ithmo is pressed (`then`: where it is) */
const restartAsks = async (p, name, then) => {
  await onShelf(p, 'Bring the thick coats')
  await pick(p, 'Private')
  await then?.(p)
  await pick(p, name)
  await p.getByText('A restart loses the private note you typed on the Shelf.', { exact: true }).waitFor({ timeout: 3000 })
}
const SOME_LINES = 'Harbour walk, Sunday\n\nTrain at 9.12 from platform 3. Coffee first: the kiosk at the far end opens at 8.\n\n'
/** One of Help's topics with every answer in it open, down to its last one (§11.1) */
const helpOn = (topic) => async (p) => {
  await pick(p, 'Settings')
  await p.waitForTimeout(500)
  await pick(p, 'Help')
  await p.waitForTimeout(500)
  const section = p.getByRole('region', { name: topic })
  for (const question of await section.locator('button[aria-expanded]').all()) await question.click()
  await section.locator('button').last().scrollIntoViewIfNeeded()
}
/** The ⓘ beside a speed, and the report from there (§11.2) */
const speedNote = (p) => pick(p, 'About this speed')
const report = async (p) => {
  await speedNote(p)
  await pick(p, 'Report it')
}
// [name, query, optional interaction, { alone: with one other computer only }]: every state the window can be in
// (with more of them Send goes to the others, and there's no page about the one that doesn't fit)
const CASES = [
  ['searching', 'searching'],
  ['searching-long', 'searching-long'],
  ['nearby', 'nearby'],
  ['revoked', 'revoked'],
  ['pairing-incoming', 'pairing-incoming'],
  ['pairing-asking', 'nearby', async (p) => {
    await pick(p, 'Pair')
    await p.waitForTimeout(300)
  }],
  ['pairing-code', 'nearby', async (p) => {
    await pick(p, 'Pair')
    await p.waitForTimeout(1800)
  }],
  ['pairing-show', 'pairing-show'],
  ['pairing-wrong-there', 'pairing-wrong-there'],
  ['pairing-type', 'pairing-type'],
  ['pairing-wrong-here', 'pairing-wrong-here'],
  ['pairing-paired', 'pairing-paired'],
  ['pairing-locked', 'pairing-locked', async (p) => {
    await pick(p, 'Settings')
    await p.waitForTimeout(500)
    await p.getByRole('tab', { name: 'Devices' }).click()
    await p.waitForTimeout(300)
    await pick(p, 'Pair another computer')
  }],
  ['online', 'online'],
  // Nothing sent or received yet: no Recent, so the drop area has all the room (Mission 11 §9)
  ['online-nothing-yet', 'online&history=0'],
  ['online-ethernet', 'online-ethernet'],
  ['connecting', 'connecting'],
  ['offline', 'offline'],
  // Mission 12 §12: why nobody is there, in four words; one computer, several, and each another reason
  ...['asleep', 'closed', 'other_network'].map((why) => [`offline-${why}`, `offline&why=${why}`]),
  ['offline-several', 'offline&devices=3'],
  ['offline-several-closed', 'offline&devices=3&why=closed'],
  ['offline-each-another', 'offline&devices=3&why=closed,other_network,not_found'],
  ['online-some-closed', 'online&devices=4&why=closed'],
  // …and on the tiles, at every width at which they're drawn differently: two, three and five of them
  ...[2, 3, 5].map((n) => [`tiles-${n}`, `online&devices=${n}&why=closed,other_network`, null, { sizes: TILES, devices: [1] }]),
  // …also when the letters come later than the tiles, as on a slow computer: the tile stays as wide, its word doesn't
  ['tiles-late-letters', 'offline&devices=3&away=1&why=closed', async (p) => {
    const style = await p.addStyleTag({ content: '[data-state-word] { letter-spacing: -2px }' })
    for (const width of [700, 552]) {
      await p.setViewportSize({ width, height: 780 })
      await p.waitForTimeout(300)
    }
    await style.evaluate((el) => el.remove())
    await p.waitForTimeout(400)
  }, { sizes: [[552, 780]], devices: [1] }],
  ['disconnected', 'disconnected'],
  ['incompatible', 'incompatible'],
  ['incompatible-self', 'incompatible-self&update=ready'],
  ['incompatible-self-old-mac', 'incompatible-self&update=old-mac'],
  ['offer-in', 'offer-in'],
  // Mission 11 §3: one Sending screen for all of it. How it goes is said in the list of scenarios;
  // here what's on it: 427 items, one with a long name, its list opened (a page over the card in a
  // short window), the numbers at their longest, Cancel's question, and files added to it
  ['sending-many', 'sending&items=427&done=58'],
  ['sending-one', 'sending&items=1&done=4'],
  ['sending-open', 'sending', (p) => pick(p, 'Show all')],
  ['sending-many-open', 'sending&items=427&done=58', (p) => pick(p, 'Show all')],
  ['sending-longest-numbers', 'sending&items=427&done=58', (p) => p.evaluate(() => window.__mock.says({ speed: 118e6, eta: { kind: 'under_a_minute' } }))],
  ['cancel-ask', 'sending', (p) => pick(p, 'Cancel')],
  ['cancel-ask-in', 'receiving', (p) => pick(p, 'Cancel')],
  ['cancel-ask-paused', 'paused-here', (p) => pick(p, 'Cancel')],
  ['added-open', 'added&items=427', (p) => pick(p, 'Show all')],
  // Mission 12 §15: more than fifty come into one folder, and that’s said meanwhile; also before a send
  ['receiving-many', 'receiving&items=427'],
  ['ready-many', 'online&pick=60&cloud=1', async (p) => {
    await pick(p, 'Add files')
    await p.waitForTimeout(2600)
  }],
  // Mission 12 §17: what was added opens, too, on both sides; an × that’s been pressed once; and once they’re on their way
  ['added-list', 'added&added=300', (p) => pick(p, 'Show what was added')],
  ['added-in-armed', 'added-in', async (p) => {
    await pick(p, 'Show what was added')
    await p.waitForTimeout(400)
    await pick(p, 'Remove Budget 2027.xlsx')
  }],
  ['added-joined', 'added&joined=1&took=2&still=1', (p) => pick(p, 'Show what was added')],
  ['added-looking', 'looking&items=427', (p) => p.evaluate(() => window.__mock.dropFiles(['a.jpg', 'b.jpg', 'c.jpg']))],
  ['done-in', 'done-in'],
  ['done-out', 'done-out'],
  // The owner's success screen (option A): a photo (wide, upright), a PDF
  // with a long name, a Word file, a folder, three files; and sent
  ...['photo', 'portrait', 'pdf', 'word', 'folder', 'three'].map((g) => [`done-in-${g}`, `done-in&got=${g}`]),
  ['done-out-photo', 'done-out&got=photo'],
  ['done-out-three', 'done-out&got=three'],
  // Mission 11 §4: names that were taken there; what Received asks, and what was chosen
  ['done-in-taken', 'done-in&got=pdf&taken=1'],
  ['done-in-taken-three', 'done-in&got=three&taken=3'],
  ['done-many', 'done-many'],
  // Mission 12 §20: its first pictures are of a few pixels: a page stands there, not an empty light
  ['done-tiny', 'done-in&got=photo&tiny=1'],
  ['done-many-loose', 'done-many&put=loose'],
  ['done-many-stayed', 'done-many&put=together&stayed=1'],
  ['done-first', 'done-first'],
  ['done-first-photo', 'done-first&got=photo&put=numbered'],
  // More than fifty at once, and the first delivery ever: the question, and one line with the way back
  ['done-first-many', 'done-first&items=427'],
  ['done-first-many-loose', 'done-first&items=427&put=loose&clip=request'],
  ['done-first-stayed', 'done-first&put=numbered&stayed=1'],
  // …in a folder of one's own with a name in one long word, from a computer with such a name
  ['done-first-long', 'done-first&dir=Files_from_other_computers&peer=DESKTOP-4F7K2Q_Marketing_Department'],
  ['done-many-long', 'done-many&put=together&dir=Files_from_other_computers&peer=DESKTOP-4F7K2Q_Marketing_Department'],
  // …with the question about the clipboard over them, as right after pairing
  ['done-first-notice', 'done-first&clip=request'],
  ['done-many-notice', 'done-many&clip=request&put=together'],
  // The owner's History fix: a ✕ on each row, Clear all, pressed twice
  ['history', 'online', async (p) => {
    const seeAll = p.getByRole('button', { name: 'See all', exact: true })
    if (await seeAll.count()) await seeAll.first().click()
    else {
      await pick(p, 'Settings')
      await p.waitForTimeout(500)
      await pick(p, 'Advanced')
      await p.waitForTimeout(500)
      await pick(p, 'History')
    }
    await p.waitForTimeout(700)
  }],
  ['history-cleared', 'online', async (p) => {
    const seeAll = p.getByRole('button', { name: 'See all', exact: true })
    if (await seeAll.count()) await seeAll.first().click()
    else {
      await pick(p, 'Settings')
      await p.waitForTimeout(500)
      await pick(p, 'Advanced')
      await p.waitForTimeout(500)
      await pick(p, 'History')
    }
    await p.waitForTimeout(700)
    await pick(p, 'Clear all')
    await p.waitForTimeout(500) // (sooner it's the second half of a double click)
    await p.getByRole('button', { name: 'Clear all: press again', exact: true }).click()
    await p.waitForTimeout(400)
  }],
  ['failed', 'failed'],
  ['cancelled', 'cancelled'],
  ['cancelled-in', 'cancelled-in'],
  ['blocked-peer', 'blocked-peer'],
  ['declined', 'declined'],
  ['refused', 'refused'],
  ['queue', 'online', async (p) => {
    await p.locator('button[class*="drop"]').first().click()
    await p.waitForTimeout(1800)
  }],
  // The owner's Send review: photos show a picture of themselves, Office files their icons
  ['queue-mixed', 'online&pick=mixed', async (p) => {
    await p.locator('button[class*="drop"]').first().click()
    await p.waitForTimeout(4200)
  }],
  // Mission 10 §10: Ready to send as a grid (the default) and as today's list (&ready=list).
  // The mock hands back what &pick= says; the tiles are counted at 1.5 s, their pictures a moment later.
  ['ready-six', 'online&pick=mixed', async (p) => {
    await pick(p, 'Add files')
    await p.waitForTimeout(2600)
  }],
  ['ready-few', 'online&pick=few', async (p) => {
    await pick(p, 'Add files')
    await p.waitForTimeout(2600)
  }],
  ['ready-one-long-name', 'online&pick=one', async (p) => {
    await pick(p, 'Add files')
    await p.waitForTimeout(2600)
  }],
  ['ready-names', 'online&pick=names', async (p) => {
    await pick(p, 'Add files')
    await p.waitForTimeout(2800)
  }],
  ['ready-folders', 'online&pick=folders', async (p) => {
    await pick(p, 'Add files')
    await p.waitForTimeout(2600)
  }],
  ['ready-many', 'online&pick=many', async (p) => {
    await pick(p, 'Add files')
    await p.waitForTimeout(3600)
  }],
  // Mission 12, item 6: the wide window, with 1, 2, 6, 14, 60 and 548 items for 1, 2, 3 and 5 computers (with five
  // one is asleep, and it's said)
  ...['one', 2, 'mixed', 14, 60, 548].map((pick_) => [
    `wide-${pick_ === 'one' ? 1 : pick_ === 'mixed' ? 6 : pick_}`,
    `online&pick=${pick_}`,
    async (p) => {
      await pick(p, 'Add files')
      await p.waitForTimeout(2600)
    },
    { sizes: WIDE_ONES, devices: [1, 2, 3, 5] },
  ]),
  // …and Send with an ordinary long name on it, and with a very long one (the review of the whole)
  ...['one', 'mixed', 60].flatMap((pick_) =>
    ['Kitchen MacBook Air', 'The long name somebody gave the iMac in the study upstairs'].map((name) => [
      `wide-${pick_ === 'one' ? 1 : pick_ === 'mixed' ? 6 : pick_}-name-${name.length}`,
      `online&pick=${pick_}&peer=${encodeURIComponent(name)}`,
      async (p) => {
        await pick(p, 'Add files')
        await p.waitForTimeout(2600)
      },
      { sizes: WIDE_ONES, devices: [1] },
    ]),
  ),
  // Nobody reachable: one row, "+3 more", the Waiting card under it, Send greyed
  ['ready-nobody', 'offline&pick=mixed', async (p) => {
    await pick(p, 'Add files')
    await p.waitForTimeout(2600)
  }],
  // Only some away: "Old Laptop wasn't found, so it won't get these"
  ['ready-some-away', 'online&devices=4&pick=mixed', async (p) => {
    await pick(p, 'Add files')
    await p.waitForTimeout(2600)
  }],
  // The + key's menu
  ['ready-menu', 'online&pick=mixed', async (p) => {
    await pick(p, 'Add files')
    await p.waitForTimeout(2600)
    await pick(p, 'Add more')
    await p.waitForTimeout(300)
  }],
  ['ready-six-list', 'online&pick=mixed&ready=list', async (p) => {
    await pick(p, 'Add files')
    await p.waitForTimeout(2600)
  }],
  ['ready-nobody-list', 'offline&pick=mixed&ready=list', async (p) => {
    await pick(p, 'Add files')
    await p.waitForTimeout(2600)
  }],
  ['update-ready', 'online&update=ready'],
  ['update-failed', 'online&update=failed'],
  // Mission 05 §3: Clipboard and Shelf are two places, each from its key
  ['clip-sent', 'online&clip=history', async (p) => {
    await pick(p, 'Clipboard')
    await p.waitForTimeout(400)
    await pick(p, 'Send clipboard')
  }],
  ['clip-request', 'online&clip=request'],
  ['clip-sync', 'online&clip=sync'],
  ['clipboard', 'online&clip=history', (p) => pick(p, 'Clipboard')],
  ['clipboard-paused', 'online&clip=paused', (p) => pick(p, 'Clipboard')],
  // The owner's round: Change's card (someone else's greyed), Recent at 7, and after a day
  ['clipboard-change', 'online&devices=2&clip=history&theirs=1', async (p) => {
    await pick(p, 'Clipboard')
    await p.waitForTimeout(500)
    await pick(p, 'Change')
  }],
  ['clipboard-seven', 'online&clip=many', (p) => pick(p, 'Clipboard')],
  // an open row, with several lines, a picture, and a text that scrolls in it (Mission 12 item 28); and nobody there
  ...['Meeting moved', 'An image', 'Harbour walk'].map((words, i) => [`clipboard-open-${['text', 'picture', 'long'][i]}`, 'online&clip=mixed', async (p) => {
    await pick(p, 'Clipboard')
    await p.locator('[aria-label="Recent"] li').filter({ hasText: words }).first().locator('button[aria-expanded]').click()
    await p.waitForTimeout(300)
  }]),
  ['clipboard-nobody', 'offline&clip=history', (p) => pick(p, 'Clipboard')],
  ['clipboard-a-day-later', 'online&clip=old', (p) => pick(p, 'Clipboard')],
  ['shelf-someone-elses', 'online&shelf=1&theirs=1', (p) => pick(p, 'Shelf')],
  // "Is this your computer?" for a pairing from before the update
  ['owner-existing', 'online&yours=ask'],
  // Send's Recent after its newest is taken off (no backfill)
  ['recent-removed', 'online', async (p) => {
    const x = p.locator('[aria-label$="from Recent"]').first()
    if (await x.isVisible()) await x.click({ force: true })
    await p.waitForTimeout(500)
  }],
  // No computers found on Pair another computer, after 15 s
  ['none-found-add', 'online&looked=1', async (p) => {
    await pick(p, 'Settings')
    await p.waitForTimeout(500)
    await p.getByRole('tab', { name: 'Devices' }).click()
    await p.waitForTimeout(300)
    await pick(p, 'Pair another computer')
    await p.waitForTimeout(800)
  }],
  ['clipboard-sync', 'online&clip=sync', (p) => pick(p, 'Clipboard')],
  ['shelf', 'online&shelf=1', (p) => pick(p, 'Shelf')],
  ['shelf-empty', 'online', (p) => pick(p, 'Shelf')],
  ['shelf-two', 'online&shelf=1&devices=2', (p) => pick(p, 'Shelf')],
  // The owner's round: Help is in Settings
  ['help', 'online', async (p) => {
    await pick(p, 'Settings')
    await p.waitForTimeout(500)
    await pick(p, 'Help')
  }],
  ['help-getting-started', 'online', helpOn('Getting started')],
  ['help-sending', 'online', helpOn('Sending files')],
  ['help-clipboard', 'online', helpOn('Clipboard')],
  ['help-shelf', 'online', helpOn('Shelf')],
  ['help-speed', 'online', helpOn('Connection and speed')],
  ['help-privacy', 'online', helpOn('Privacy')],
  ['help-report', 'online', helpOn('Report a problem')],
  // Report a problem, over whatever is there; saved; and when it can't be
  ['report', 'sending&items=427&done=58', report],
  ['report-saved', 'sending', async (p) => {
    await report(p)
    await pick(p, 'Save report')
  }],
  ['report-fails', 'failed&report=fails', async (p) => {
    await pick(p, 'Report a problem')
    await pick(p, 'Save report')
  }],
  ['about', 'online', async (p) => {
    await pick(p, 'Settings')
    await p.waitForTimeout(500)
    await pick(p, 'About')
  }],
  ['clipboard-more', 'online', async (p) => {
    await pick(p, 'Clipboard')
    await p.waitForTimeout(400)
    await p.getByRole('button', { name: 'More clipboard options' }).click()
  }],
  ['settings', 'online&update=ready', (p) => pick(p, 'Settings')],
  // Mission 11 §12.6: where the offer would be, what the update needs
  ['settings-old-mac', 'online&update=old-mac', (p) => pick(p, 'Settings')],
  // Mission 05 §4: received files in an Ithmo folder, one for each computer
  ['settings-folders', 'online', async (p) => {
    await pick(p, 'Settings')
    await p.waitForTimeout(500)
    await p.getByRole('tab', { name: 'Received files' }).click()
    await p.waitForTimeout(300)
    await p.getByRole('radio', { name: 'Ithmo folder' }).click({ force: true })
    await p.waitForTimeout(300)
    // The box itself, pressed where it is (its input lies over the label here;
    // WebKit won't click the input under its drawn box without force)
    await p.getByRole('switch', { name: 'A folder for each computer' }).click({ force: true })
  }],
  // Mission 07 §3.2: Settings in tabs
  // Mission 08: the shortcut's row is in General (no Clipboard tab)
  ['settings-clipboard', 'online&clip=sync', async (p) => {
    await pick(p, 'Settings')
    await p.waitForTimeout(600)
    await p.getByRole('tab', { name: 'General' }).click()
  }],
  ['settings-more', 'online&devices=2', async (p) => {
    await pick(p, 'Settings')
    await p.waitForTimeout(600)
    await p.getByRole('tab', { name: 'Devices' }).click()
    await p.waitForTimeout(300)
    await p.getByRole('button', { name: /^More for / }).first().click()
  }],
  // Measured once the view it replaces has gone (CI's WebKit once caught the
  // crossfade, both headings on screen)
  ['connect', 'searching', async (p) => {
    await pick(p, 'Type its address')
    await p.getByRole('heading', { name: 'Still looking' }).waitFor({ state: 'detached', timeout: 10_000 }).catch(() => {})
  }],
  ['doctor', 'online', async (p) => {
    await pick(p, 'Settings')
    await p.waitForTimeout(500)
    await pick(p, 'Advanced')
    await p.waitForTimeout(500)
    await pick(p, 'Connection check')
  }],
  // The restyle: Settings' two pages, and the header's device menu
  ['advanced', 'online', async (p) => {
    await pick(p, 'Settings')
    await p.waitForTimeout(500)
    await pick(p, 'Advanced')
  }],
  ['settings-devices', 'online&devices=2', async (p) => {
    await pick(p, 'Settings')
    await p.waitForTimeout(600)
    await p.getByRole('tab', { name: 'Devices' }).click()
    await p.waitForTimeout(300)
    await p.getByText('Incoming files').last().scrollIntoViewIfNeeded()
  }],
  // The owner's Send review: where files go is chosen on the device panel's
  // tiles; one chosen of two, three, six (the row scrolls), none can receive
  ['send-one-chosen', 'online&devices=2', async (p) => {
    await p.getByRole('checkbox').nth(1).click()
    await p.waitForTimeout(500)
  }],
  ['send-three', 'online&devices=3'],
  ['send-six', 'online&devices=6'],
  ['send-none', 'incompatible&devices=2&away=1'],
  ['add-device', 'online', async (p) => {
    await pick(p, 'Settings')
    await p.waitForTimeout(500)
    await p.getByRole('tab', { name: 'Devices' }).click()
    await p.waitForTimeout(300)
    await pick(p, 'Pair another computer')
    // Settings fades out as this comes in: measure the screen, not the crossing
    await p.waitForTimeout(600)
  }],
  // Details: the bar at the bottom of the window (decision 474)
  ['details', 'sending', (p) => pick(p, 'Details')],
  ['many-sending', 'many-sending'],
  ['many-mixed', 'many-mixed'],
  ['many-offers', 'many-offers'],
  // Mission 11 §4.4: which items were left out, in a card
  ['done-which', 'done-in', (p) => pick(p, 'Show the 2 items left out')],
  // Mission 12 §37: what should have gone and didn’t: two by name, the rest in a card; one line with a question under it
  ['done-part-many', 'done-part&missed=12'],
  ['done-part-card', 'done-part-in&missed=60', (p) => pick(p, 'Show all 60 that didn’t come')],
  ['done-part-asks', 'done-first&missed=2'],
  ['done-part-asks-many', 'done-first&items=427&missed=2'],
  ['nothing-sent-many', 'nothing-sent&missed=12'],
  ['done-which-names', 'done-in&got=three&taken=3', (p) => pick(p, 'Show the names that were taken')],
  ['done-which-sixty', 'done-in&got=three&taken=60', (p) => pick(p, 'Show the names that were taken')],
  // Mission 11 §3.2, §9: a short window has a + beside the keys, with its menu
  ['sending-add', 'sending&devices=3', async (p) => {
    const add = p.locator('[data-add-menu] > button')
    if (await add.count()) await add.click()
  }],
  // Mission 05 §3.2: the Shelf's private text, Reveal, remove and Clear
  ['shelf-private', 'online', async (p) => {
    await pick(p, 'Shelf')
    await p.waitForTimeout(400)
    // The restyle: Private is the lock key beside the box
    await pick(p, 'Private')
    await p.getByRole('textbox', { name: 'Text to keep' }).fill('hunter2 is the password')
  }],
  ['shelf-revealed', 'online&shelf=1', async (p) => {
    await pick(p, 'Shelf')
    await p.waitForTimeout(400)
    await p.getByRole('button', { name: /^Reveal/ }).first().click()
  }],
  // Mission 08 §5.1: Remove is in the row's ⋯
  // Mission 09 §9.1: each row's × removes at once, with Undo
  ['shelf-removed-undo', 'online&shelf=1', async (p) => {
    await pick(p, 'Shelf')
    await p.waitForTimeout(400)
    await p.getByRole('button', { name: /^Remove this/ }).first().click()
  }],
  // Mission 11 §6: the box with two lines, with more than it shows and with too much; its page, empty,
  // full, private and with too much; an item on it, changed, its Remove pressed once, and a private one
  ['shelf-two-lines', 'online&shelf=1', (p) => onShelf(p, 'Bring the thick coats\nand the old map')],
  ['shelf-many-lines', 'online&shelf=1', (p) => onShelf(p, SOME_LINES.repeat(3))],
  ['shelf-too-long', 'online&shelf=1', (p) => onShelf(p, SOME_LINES.repeat(700)).then(() => tooLong(p))],
  // (a private one has no key to send it as a file)
  ['shelf-too-long-private', 'online&shelf=1', (p) => onShelf(p, SOME_LINES.repeat(700)).then(() => pick(p, 'Private')).then(() => tooLong(p))],
  ['shelf-as-a-file', 'online&shelf=1&still=1', (p) => onShelf(p, SOME_LINES.repeat(700)).then(() => asFile(p))],
  ['shelf-page', 'online&shelf=1', (p) => onPage(p)],
  ['shelf-page-full', 'online&shelf=1', (p) => onPage(p, SOME_LINES.repeat(12))],
  ['shelf-page-private', 'online&shelf=1', async (p) => {
    await onShelf(p)
    await pick(p, 'Private')
    await onPage(p, 'hunter2 is the password')
  }],
  ['shelf-page-too-long', 'online&shelf=1', (p) => onPage(p, SOME_LINES.repeat(700)).then(() => tooLong(p))],
  ['shelf-page-as-a-file', 'online&shelf=1&still=1', (p) => onPage(p, SOME_LINES.repeat(700)).then(() => asFile(p))],
  ['shelf-item', 'online&shelf=long', (p) => onItem(p)],
  // Quit, with something private typed that isn't kept
  ['quit-asks', 'online&shelf=1', async (p) => {
    await onShelf(p, 'Bring the thick coats')
    await pick(p, 'Private')
    await p.evaluate(() => window.__mock.quits())
    await p.getByRole('dialog', { name: 'Quit Ithmo?' }).waitFor({ timeout: 3000 })
  }],
  // Mission 12, item 26: something to undo and to save, on a private one with Hide beside them, and with too much
  // on it; made small like that, the rows say so
  ['shelf-item-changed', 'online&shelf=long', async (p) => {
    await onItem(p)
    await p.keyboard.type(' and the tide table')
  }],
  ['shelf-item-changed-private', 'online&shelf=1', async (p) => {
    await onItem(p, 'Open this private item')
    await p.getByRole('dialog').getByRole('button', { name: 'Reveal', exact: true }).click()
    await p.getByRole('dialog').getByRole('textbox').fill('sk_live_51H…another')
  }],
  ['shelf-item-too-long', 'online&shelf=long', async (p) => {
    await onItem(p)
    await p.getByRole('dialog').getByRole('textbox').fill(SOME_LINES.repeat(700))
    await tooLong(p)
  }],
  ['shelf-item-unsaved', 'online&shelf=long', async (p) => {
    for (const name of ['Open this item', 'Open this private item']) {
      await onItem(p, name)
      if (name.includes('private')) await p.getByRole('dialog').getByRole('button', { name: 'Reveal', exact: true }).click()
      await p.getByRole('dialog').getByRole('textbox').fill('Harbour walk, Monday')
      await p.keyboard.press('Escape')
      await p.waitForTimeout(400)
    }
    await p.getByText('Not saved yet').nth(1).waitFor({ timeout: 3000 })
  }],
  // …and somebody else has written another text meanwhile
  ['shelf-item-two-texts', 'online&shelf=long', async (p) => {
    await onItem(p)
    await p.keyboard.type(' and the tide table')
    await elsewhere(p, 'Harbour walk, Monday')
    await p.getByText('This was changed on another computer. Save keeps both.').waitFor({ timeout: 3000 })
  }],
  // A question stands above the card: in a short window it makes room for the page
  ['shelf-item-asked-above', 'online&shelf=long&clip=request', (p) => onItem(p)],
  // An update would restart over what isn't kept: asked where the key is
  ['restart-asks-settings', 'online&shelf=1&update=ready', (p) => restartAsks(p, 'Restart Ithmo to update', (p) => pick(p, 'Settings'))],
  ['restart-asks-notice', 'online&shelf=1&update=failed', (p) => restartAsks(p, 'Try again')],
  ['restart-asks-incompatible', 'incompatible-self&shelf=1&update=ready', (p) => restartAsks(p, 'Restart Ithmo to update', (p) => pick(p, 'Send')), { alone: true }],
  ['shelf-item-remove', 'online&shelf=long', async (p) => {
    await onItem(p)
    await p.getByRole('dialog').getByRole('button', { name: 'Remove this item' }).click()
  }],
  ['shelf-item-private', 'online&shelf=1', (p) => onItem(p, 'Open this private item')],
  // The menu of a right click
  ['shelf-more', 'online&shelf=1', async (p) => {
    await pick(p, 'Shelf')
    await p.waitForTimeout(400)
    await p.locator('[aria-label="Shelf"] li').first().click({ button: 'right' })
  }],
  // Mission 07 §4.3: Clear Shelf is in Settings → General
  // Mission 08: clearing is in Settings → Advanced
  ['shelf-clear', 'online&shelf=1', async (p) => {
    await pick(p, 'Settings')
    await p.waitForTimeout(500)
    await pick(p, 'Advanced')
    await p.waitForTimeout(500)
    await pick(p, 'Clear Shelf…')
  }],
  // Mission 11 §2.7
  ['asks-gone', 'asks-gone'],
  ['asks-changed', 'asks-changed'],
  ['asks-twice', 'asks-twice'],
  ['asks-twice-in', 'asks-twice-in'],
  ['waiting-there', 'waiting-there'],
  // Mission 12 §36: a cloud that hasn't answered for ten minutes: a line, and Send the rest beside Cancel
  ['from-cloud-slow', 'from-cloud&slow=1'],
  // …with a line for each under "ready to send", and a list of what didn’t come
  ['ready-cloud', 'online&pick=few&cloud=1', async (p) => {
    await pick(p, 'Add files')
    await p.waitForTimeout(2600)
  }],
  ['ready-cloud-no-room', 'online&pick=few&cloud=1&room=1', async (p) => {
    await pick(p, 'Add files')
    await p.waitForTimeout(2600)
  }],
  ['cloud-asks-many', 'cloud-asks&missed=12'],
  ['cloud-asks-card', 'cloud-asks&missed=12', (p) => pick(p, 'Show all 12')],
  ['next', 'next'],
  ['nearby-three', 'nearby&devices=3'],
]
// Every scenario the mock has, also one that gets no case of its own above
const scenarios = [...readFileSync(new URL('../src/dev/scenarioList.ts', import.meta.url), 'utf8').matchAll(/^\s+'([a-z0-9-]+)',?$/gm)].map((m) => m[1])
for (const name of scenarios) if (!CASES.some(([n]) => n === name)) CASES.push([name, name])

/** What floats over the window's foot, by where it comes: [name, query, the tip not seen yet ('': a note, which has to
    come), how]. Each opened anew at each size. */
const sendClip = async (p) => {
  await pick(p, 'Clipboard')
  await p.waitForTimeout(400)
  await pick(p, 'Send clipboard')
}
const NOTES = [
  ['tip-send', 'online', 'send'],
  // Somebody who has sent nothing yet: there's no Recent to lie over
  ['tip-send-first', 'online&history=0', 'send'],
  ['tip-clipboard', 'online&clip=history', 'clipboard', (p) => pick(p, 'Clipboard')],
  ['tip-shelf', 'online&shelf=1', 'shelf', (p) => pick(p, 'Shelf')],
  // Mission 11 §7.2: Send clipboard on a private copy (ref 05), from an app with a long name too; and its other answers
  ['note-private-copy', 'online&clip=private', '', sendClip],
  ['note-private-copy-long', 'online&clip=private&app=Visual Studio Code Insiders 2027', '', sendClip],
  ['note-files', 'online&clip=files', '', sendClip],
  ['note-nobody-there', 'online&clip=many&refuse=portal_send_clipboard:DESKTOP-4F7K2Q_Marketing_Department isn’t connected right now.', '', sendClip],
  // …the core's messages, whatever is on screen: over Recent, the grid, a send, an offer, what arrived
  ['note-private', 'online', '', (p) => p.evaluate(() => window.__mock.copyPrivate())],
  ['note-private-first', 'online&history=0', '', (p) => p.evaluate(() => window.__mock.copyPrivate())],
  ['note-private-ready', 'online&pick=mixed', '', async (p) => {
    await pick(p, 'Add files')
    await p.waitForTimeout(2200)
    await p.evaluate(() => window.__mock.copyPrivate())
  }],
  ['note-private-sending', 'sending', '', (p) => p.evaluate(() => window.__mock.copyPrivate())],
  ['note-private-sending-open', 'sending&items=427', '', async (p) => {
    await pick(p, 'Show all')
    await p.waitForTimeout(500)
    await p.evaluate(() => window.__mock.copyPrivate())
  }],
  ['note-private-receiving', 'receiving', '', (p) => p.evaluate(() => window.__mock.copyPrivate())],
  ['note-private-offer', 'offer-in', '', (p) => p.evaluate(() => window.__mock.copyPrivate())],
  ['note-private-arrived', 'done-out', '', (p) => p.evaluate(() => window.__mock.copyPrivate())],
  ['note-private-stopped', 'failed', '', (p) => p.evaluate(() => window.__mock.copyPrivate())],
  ['note-private-history', 'online', '', async (p) => {
    await pick(p, 'History')
    await p.waitForTimeout(500)
    await p.evaluate(() => window.__mock.copyPrivate())
  }],
  ['note-private-details', 'online', '', async (p) => {
    await pick(p, 'Details')
    await p.waitForTimeout(500)
    await p.evaluate(() => window.__mock.copyPrivate())
  }],
  ['note-private-pairing', 'pairing-type', '', (p) => p.evaluate(() => window.__mock.copyPrivate())],
  // Good news, in the same place (Mission 12, item 33): after a copy, on each page that has one
  ['note-copied-shelf', 'online&shelf=1', '', async (p) => {
    await pick(p, 'Shelf')
    await p.waitForTimeout(400)
    await pick(p, 'Copy')
  }],
  ['note-copied-clipboard', 'online&clip=history', '', async (p) => {
    await pick(p, 'Clipboard')
    await p.waitForTimeout(400)
    await pick(p, 'Copy')
  }],
  ['note-sent-clipboard', 'online&clip=history', '', sendClip],
  ['note-came', 'online', '', (p) => p.evaluate(() => window.__mock.copy('there'))],
  ['note-came-ready', 'online&pick=mixed', '', async (p) => {
    await pick(p, 'Add files')
    await p.waitForTimeout(2200)
    await p.evaluate(() => window.__mock.copy('there'))
  }],
  // Something arrived while other transfers have the Send page: over no key of their rows (item 10)
  ...[2, 5].map((n) => [`note-arrived-beside-${n}`, 'many-mixed&devices=6&still=1', '', async (p) => {
    await p.evaluate(async (more) => {
      const { peers, transfers } = await window.__TAURI_INTERNALS__.invoke('portal_snapshot')
      const busy = transfers.filter((t) => t.phase !== 'done').map((t) => t.peerId)
      for (const { id } of peers.filter((p) => p.paired && !busy.includes(p.id)).slice(0, more)) await window.__mock.join(id)
      await window.__mock.finish('2'.repeat(32))
    }, n - 2)
    await p.locator('[data-note="arrived"]').waitFor({ timeout: 6000 })
  }]),
  // …and with the longest names there can be, two keys, and one more that waits
  ['note-longest', 'online&note=longest,not_synced', ''],
  // What didn't work: a setting, on its page; the welcome, which has no foot
  ['note-setting', 'online&fail=portal_save_settings', '', async (p) => {
    await pick(p, 'Settings')
    await p.waitForTimeout(500)
    await p.getByRole('switch', { name: 'Show pop-ups' }).click({ force: true })
  }],
  ['note-not-sent', 'refused&pick=mixed', '', async (p) => {
    await pick(p, 'Add files')
    await p.waitForTimeout(2200)
    await p.getByRole('button', { name: /^Send to/ }).click()
  }],
]

/** Ithmo's pop-up over the desktop (Mission 11 §7.1): every message, small and open, and the longest ones,
    as wide as they get. A page of its own, as large as they need it; no card, no window: [name, query, size] */
const POPUPS = [
  ['popup', 'popup&view=popup&msg=all', [820, 2340]],
  ['popup-long', 'popup&view=popup&msg=long', [820, 980]],
]

/** What a new size closes, like the ⓘ's note: its line is another one in a short window. So these are
    opened anew at each size: [name, query, what has to be there then, steps].
    The ⓘ stands where the line ends: far left before a speed is known */
const ANEW = [
  ['speed-note', 'sending&items=427&done=58', '[data-popover="speed"]', async (p) => {
    await p.evaluate(() => window.__mock.says({ speed: 118e6, eta: { kind: 'under_a_minute' } }))
    await speedNote(p)
  }],
  ['speed-note-left', 'sending', '[data-popover="speed"]', speedNote],
]

/** Screens that may have a large empty area, and why: they have nothing that could fill it. The others
    have (§9): the send screen its drop area, a send its open list, and what's one picture and its words
    can stand in the middle. `screen` is the stage's own name for it (data-stage-view). Never when there's
    more to see than shows: a list that scrolls beside an empty area could have had it. */
const MAY_BE_EMPTY = [
  { is: ({ screen }) => ['searching', 'nearby', 'add'].includes(screen), why: 'it looks for computers: what it has found is all there is' },
  { is: ({ ready }) => ready, why: 'what’s ready to send starts at the top, as in any folder: few items, few tiles' },
  { is: ({ going }) => going, why: '§9: a send stays at the top, and its keys at the bottom; its open list is as long as what’s in it' },
  { is: ({ notHere }) => notHere, why: 'Mission 12, ref 07: what didn’t come from the cloud stands at the top like a send, and its keys at the bottom' },
  { is: ({ asks }) => asks, why: 'a question about what’s coming: as many rows as it has, and its keys at the bottom like a send’s' },
  { is: ({ screen }) => ['sessions', 'history', 'shelf', 'clipboard', 'details', 'help', 'doctor'].includes(screen), why: 'a list is as long as what’s in it' },
  { is: ({ screen }) => ['settings', 'about', 'advanced', 'connect'].includes(screen), why: 'a page of settings is as long as its rows' },
]

const launcher = engine === 'webkit' ? webkit : chromium
const channel = engine === 'msedge' || engine === 'chrome' ? engine : undefined
const browser = await launcher.launch({ channel })
console.log(`engine: ${engine} ${browser.version()}`)
if (shots) mkdirSync(shots, { recursive: true })

/** Runs in the page: every visible text run's line boxes, and what cuts them off */
function measure() {
  const hidden = (el) => {
    for (let e = el; e && e !== document.documentElement; e = e.parentElement) {
      if (e.getAttribute('aria-hidden') === 'true' || e.classList.contains('sr-only')) return true
      const cs = getComputedStyle(e)
      if (cs.display === 'none' || cs.visibility === 'hidden' || Number(cs.opacity) === 0) return true
      if (cs.position === 'absolute' && cs.clip !== 'auto' && e.offsetWidth <= 1) return true
      // A closed <details>: only its summary shows
      if (e.tagName === 'DETAILS' && !e.open && !el.closest('summary')) return true
    }
    return false
  }
  const label = (el) => {
    const t = (el.textContent ?? '').trim().replace(/\s+/g, ' ')
    return `<${el.tagName.toLowerCase()}${el.className && typeof el.className === 'string' ? ` .${el.className.split(' ')[0]}` : ''}> “${t.slice(0, 50)}”`
  }
  const runs = []
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT)
  for (let n = walker.nextNode(); n; n = walker.nextNode()) {
    if (!n.textContent?.trim()) continue
    const el = n.parentElement
    if (!el || hidden(el)) continue
    const range = document.createRange()
    range.selectNodeContents(n)
    // Inside a scrolling area only the part in view counts (the rest is
    // scrolled away, not under anything), and of one inside another (a long
    // text in Clipboard's Recent) only what both show
    let view = null
    for (let e = el; e && e !== document.body; e = e.parentElement) {
      const cs = getComputedStyle(e)
      if (['auto', 'scroll'].includes(cs.overflowY) || ['auto', 'scroll'].includes(cs.overflowX)) {
        const r = e.getBoundingClientRect()
        view = view ? { left: Math.max(view.left, r.left), top: Math.max(view.top, r.top), right: Math.min(view.right, r.right), bottom: Math.min(view.bottom, r.bottom) } : r
      }
    }
    // Text that ends in an ellipsis on purpose (Mission 07 §3.1, the device
    // panel's names) is measured as its box, which is what shows
    const box = el.closest('[data-ellipsis]')
    const raw = (box ? [box.getBoundingClientRect()] : [...range.getClientRects()]).filter((r) => r.width > 0.5 && r.height > 0.5)
    // Areas here scroll up and down, except one marked to scroll sideways on
    // purpose (the device panel's tiles): elsewhere text off a side is cut off
    const sideways = !!el.closest('[data-scroll-x]')
    const offSide = view && !sideways && raw.some((r) => r.right > view.right + 1 || r.left < view.left - 1)
    const rects = raw
      .map((r) =>
        view
          ? new DOMRect(
              Math.max(r.left, view.left),
              Math.max(r.top, view.top),
              Math.min(r.right, view.right) - Math.max(r.left, view.left),
              Math.min(r.bottom, view.bottom) - Math.max(r.top, view.top),
            )
          : r,
      )
      .filter((r) => r.width > 0.5 && r.height > 0.5)
    // Under an open menu or dialog (the chooser, ⋯): not on show, so not an overlap
    const popover = (r) => {
      const hit = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2)
      // (the bottom note, Mission 10 §2: a tip or "Not shared" floats over the window's foot by design)
      const over = hit?.closest('[role="menu"], [role="dialog"], [data-note-kind]')
      return !!over && !over.contains(el)
    }
    const shown = rects.filter((r) => !popover(r))
    // Inside an open menu or dialog: it floats over the page by design
    const floats = el.closest('[role="menu"], [role="dialog"], [data-note-kind]')
    if (shown.length || offSide) runs.push({ el, rects: shown, label: label(el), offSide, floats, note: !!el.closest('[data-note-kind]') })
  }
  const problems = []
  // Overlaps: line boxes of different text runs
  for (let i = 0; i < runs.length; i++) {
    for (let j = i + 1; j < runs.length; j++) {
      // A menu over the page's text is on top of it, not overlapping it
      // (the centre check above misses text it covers only in part)
      // a note floats over anything by design (its own words don't)
      if (runs[i].note !== runs[j].note) continue
      if (runs[i].floats !== runs[j].floats && (!runs[i].floats || !runs[j].floats)) continue
      for (const a of runs[i].rects) {
        for (const b of runs[j].rects) {
          const w = Math.min(a.right, b.right) - Math.max(a.left, b.left)
          const h = Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top)
          if (w > 2 && h > 2) {
            problems.push(`overlap: ${runs[i].label} × ${runs[j].label}`)
            break
          }
        }
      }
    }
  }
  // Out of its key: what a key at a screen's foot says stands inside it, with some space (a link there has no cap)
  for (const run of runs) {
    const key = run.el.closest('[data-main-keys] button[data-variant]')?.getBoundingClientRect()
    if (key && run.rects.some((r) => r.left < key.left + 6 || r.right > key.right - 6)) problems.push(`out of its key: ${run.label}`)
  }
  // Cut off: by a clipping (not scrolling) ancestor, the window, an ellipsis or a clamp
  const vw = document.documentElement.clientWidth
  const vh = document.documentElement.clientHeight
  for (const run of runs) {
    const cut = (why) => problems.push(`cut off (${why}): ${run.label}`)
    if (run.offSide) cut('past the side of a scrolling area')
    let scrolls = false
    for (let e = run.el; e && e !== document.body; e = e.parentElement) {
      // Mission 07 §3.1: the device panel's list of names may end in an
      // ellipsis on purpose (the full list is its title and the chooser)
      if (e.hasAttribute('data-ellipsis')) break
      const cs = getComputedStyle(e)
      const ox = cs.overflowX
      const oy = cs.overflowY
      if (oy === 'auto' || oy === 'scroll' || ox === 'auto' || ox === 'scroll') {
        scrolls = true
        break
      }
      if (cs.textOverflow === 'ellipsis' && e.scrollWidth > e.clientWidth + 1) cut('ellipsis')
      if (cs.webkitLineClamp && cs.webkitLineClamp !== 'none' && e.scrollHeight > e.clientHeight + 1) cut('line clamp')
      // A box that hides its overflow cuts text only if the box really
      // overflows and the text lies past its edge (glyphs may poke a pixel
      // or two out of a tight line height; that isn't cut).
      if (ox === 'hidden' || ox === 'clip' || oy === 'hidden' || oy === 'clip') {
        const overX = e.scrollWidth > e.clientWidth + 1
        const overY = e.scrollHeight > e.clientHeight + 1
        if (overX || overY) {
          const box = e.getBoundingClientRect()
          for (const r of run.rects) {
            const slack = Math.max(2, r.height * 0.25)
            const pastX = overX && (r.left < box.left - 1 || r.right > box.right + 1)
            const pastY = overY && (r.top < box.top - slack || r.bottom > box.bottom + slack)
            if (pastX || pastY) {
              cut(`by ${label(e)}`)
              break
            }
          }
        }
      }
    }
    if (!scrolls) {
      for (const r of run.rects) {
        const slack = Math.max(2, r.height * 0.25)
        if (r.right > vw + 1 || r.bottom > vh + slack || r.left < -1) {
          cut('by the window edge')
          break
        }
      }
    }
  }
  // A name in two parts, for the dots in its middle: a space where they meet is drawn ("Harbour atdusk.jpg")
  for (const head of document.querySelectorAll('[data-ellipsis]')) {
    const tail = head.nextElementSibling
    if (!tail || !(/\s$/.test(head.textContent) || /^\s/.test(tail.textContent))) continue
    if ([head, tail].some((e) => !/pre|break-spaces/.test(getComputedStyle(e).whiteSpace))) problems.push(`a space is lost in “${head.textContent}${tail.textContent}”`)
  }
  // A computer's tile: why it isn't there, whole, or in its shorter form (Mission 12 §12: "Ithmo is clos…")
  for (const el of document.querySelectorAll('[data-picker] [data-state-word]')) {
    const words = document.createTreeWalker(el, NodeFilter.SHOW_TEXT)
    let seen = ''
    for (let n = words.nextNode(); n; n = words.nextNode()) {
      // (the whole word is there to be measured where the shorter one shows)
      if (getComputedStyle(n.parentElement).visibility === 'hidden') continue
      seen += n.textContent
      const range = document.createRange()
      range.selectNodeContents(n)
      const over = range.getBoundingClientRect().right - el.getBoundingClientRect().right
      if (over > 0.5) problems.push(`cut off (a tile’s word): “${n.textContent}”, by ${over.toFixed(1)} px`)
    }
    if (!seen.trim()) problems.push(`a tile without its word: ${label(el)}`)
  }
  // A note over a key (Mission 11 §7.2, §8.1). It may lie over the drop area and over a list; and over what a page
  // that scrolls can bring out from under it
  const comesClear = (key, note) => {
    for (let e = key.parentElement; e && e !== document.body; e = e.parentElement) {
      if (!/auto|scroll/.test(getComputedStyle(e).overflowY)) continue
      if (key.getBoundingClientRect().bottom - (e.scrollHeight - e.clientHeight - e.scrollTop) <= note.top) return true
    }
    return false
  }
  for (const note of document.querySelectorAll('[data-note-kind]')) {
    if (hidden(note)) continue
    const n = note.getBoundingClientRect()
    // One place at every size (Mission 12, item 33): over the lower part of the card, in the middle, never in the
    // row of the window's foot. Higher only where a key right under it leaves no room there
    const c = (document.querySelector('[data-stage-card]') ?? document.querySelector('main')).getBoundingClientRect()
    const foot = document.querySelector('[data-foot]')?.getBoundingClientRect()
    const at = `${Math.round(n.top - c.top)}–${Math.round(n.bottom - c.top)} of the card’s ${Math.round(c.height)}`
    if (foot && n.bottom > foot.top) problems.push(`a note in the foot’s row: ${label(note)}`)
    if (n.top < c.top - 1 || n.bottom > c.bottom + 1 || n.left < c.left - 8 || n.right > c.right + 8) problems.push(`a note that isn’t over the card: ${label(note)}, ${at}`)
    if (Math.abs(n.left + n.right - c.left - c.right) > 4) problems.push(`a note that isn’t in the middle: ${label(note)}`)
    const kept = [...document.querySelectorAll('button, a[href], input, textarea')].some((key) => {
      const k = key.getBoundingClientRect()
      // (the pairing code is typed into a field nobody sees, over the drawn boxes)
      return !note.contains(key) && (key.matches('input') || !hidden(key)) && k.top >= n.bottom && k.top < n.bottom + 12 && k.left < n.right && k.right > n.left
    })
    if (n.top + n.bottom < c.top + c.bottom && !kept) problems.push(`a note in the card’s upper half: ${label(note)}, ${at}`)
    for (const key of document.querySelectorAll('button, a[href], input, textarea, [role="checkbox"], [role="switch"], [role="tab"]')) {
      // (a list's rows, too, but for the keys in the rows of transfers: somebody may want one of these at that moment)
      if (note.contains(key) || hidden(key) || (key.matches('li *, [data-drop], [data-list-toggle]') && !key.closest('[aria-label="Transfers"]'))) continue
      const k = key.getBoundingClientRect()
      const w = Math.min(n.right, k.right) - Math.max(n.left, k.left)
      const h = Math.min(n.bottom, k.bottom) - Math.max(n.top, k.top)
      if (w > 2 && h > 2 && !comesClear(key, n)) problems.push(`note over a key: ${label(note)} × ${key.getAttribute('aria-label') ?? label(key)}`)
    }
  }
  // A segmented control hugs its options (Mission 05 §1.7): a track stretched
  // past its last option leaves an empty, clickable-looking stretch
  for (const g of document.querySelectorAll('[role="radiogroup"]')) {
    const opts = g.querySelectorAll('[role="radio"]')
    if (!opts.length || g.closest('details:not([open])')) continue
    const track = g.getBoundingClientRect()
    if (!track.width) continue
    const last = Math.max(...[...opts].map((o) => o.getBoundingClientRect().right))
    const pad = parseFloat(getComputedStyle(g).paddingRight) || 0
    if (track.right - last - pad > 6) problems.push(`stretched control: ${g.getAttribute('aria-label') ?? 'a choice'} (${Math.round(track.right - last - pad)} px empty)`)
  }
  // The card itself never moves: what scrolls is in it. (One that's only cut off can still be moved, by
  // whatever in it gets the keyboard, and nothing moves it back)
  const card = document.querySelector('[data-stage-card]')
  if (card) {
    card.scrollTop = 9999
    const by = card.scrollTop
    card.scrollTop = 0
    if (by) problems.push(`the card moves: by ${by} px`)
  }
  // What scrolls goes up and down only (looked at by moving it, as the arrow keys do)
  for (const area of document.querySelectorAll('*')) {
    if (area.scrollWidth <= area.clientWidth || area.closest('[data-scroll-x]') || !/auto|scroll/.test(getComputedStyle(area).overflow)) continue
    const was = area.scrollLeft
    area.scrollLeft = 9999
    const by = area.scrollLeft
    area.scrollLeft = was
    if (by) problems.push(`moves sideways (by ${Math.round(by)} px): ${label(area)}`)
  }
  // A page with no text at all hasn't rendered (a reload mid-check, a crash):
  // it must never pass for want of anything to measure
  if (!runs.length && !document.querySelector('button')) problems.push('nothing on screen: the window didn’t render')
  return { problems: [...new Set(problems)], signature: runs.map((r) => r.rects.map((x) => `${x.x | 0},${x.y | 0},${x.width | 0}`).join(';')).join('|') }
}

/** Runs in the page: the card, and everything in it that can be seen: words, pictures, whatever has a
    face, an edge or a shadow of its own, and a list's rows as a whole. What's larger than a hole, and no
    key, is the ground things stand on: a frame around nothing is as empty as no frame. (The welcome has
    no card: its page.) `solid`: words, keys, fields, rows, pictures and bars; not the glow under a key,
    which reaches beyond it, nor a line around a group. */
function seenInCard(HOLE) {
  const card = document.querySelector('[data-stage-card]') ?? document.querySelector('[class*="_welcome_"]')
  if (!card) return null
  const c = card.getBoundingClientRect()
  const ground = getComputedStyle(card).backgroundColor
  const screen = [...card.querySelectorAll('[data-stage-view]')].at(-1)?.getAttribute('data-stage-view') ?? 'welcome'
  const key = (name) => [...card.querySelectorAll('button')].some((b) => b.textContent.trim() === name)
  /** A transfer that isn't over: it moves, waits for an answer, or is paused */
  const going = !!card.querySelector('[role="progressbar"]') || (screen.startsWith('session') && key('Cancel'))
  const things = []
  let more = false
  const words = (el) => (el.getAttribute('aria-label') ?? el.textContent ?? '').trim().replace(/\s+/g, ' ').slice(0, 40)
  const clear = (colour) => colour === ground || /^rgba\(.*, 0\)$|\/ 0\)$/.test(colour)
  const painted = (cs) =>
    !clear(cs.backgroundColor) ||
    cs.backgroundImage !== 'none' ||
    cs.boxShadow !== 'none' ||
    ['Top', 'Right', 'Bottom', 'Left'].some((side) => parseFloat(cs[`border${side}Width`]) > 0 && !clear(cs[`border${side}Color`]))
  const range = document.createRange()
  /** `view`: the part of the card this can be seen in (a scrolling area shows only what's in it) */
  const look = (el, view) => {
    const cs = getComputedStyle(el)
    if (cs.display === 'none' || cs.visibility === 'hidden' || Number(cs.opacity) < 0.05 || el.classList.contains('sr-only')) return
    const add = (r, solid) => {
      const [x, y] = [Math.max(r.left, view.left), Math.max(r.top, view.top)]
      const [w, h] = [Math.min(r.right, view.right) - x, Math.min(r.bottom, view.bottom) - y]
      if (w > 1 && h > 1) things.push({ x, y, w, h, solid: solid && !el.closest('ul[class*="_grid_"], [role="menu"]'), say: `<${el.tagName.toLowerCase()}> “${words(el)}”` })
    }
    const r = el.getBoundingClientRect()
    // What's as large as a hole is no thing but the ground others stand on; except the drop area (a key),
    // a page to write on (§6), a picture somebody has opened (Mission 12 item 28), and a transfer's open list, which takes the room there is however few its rows (§9)
    const fills = el.closest('button') || el.matches('textarea, img') || (going && (el.matches('ul, ol') || el.querySelector(':scope > ul, :scope > ol')))
    const isGround = el === card || (r.width * r.height > HOLE * c.width * c.height && !fills)
    const drawn = /^(svg|IMG|CANVAS|INPUT|TEXTAREA|LI)$/.test(el.tagName)
    if (!isGround && (drawn || painted(cs))) add(r, el.matches('button, input, textarea, li, img, canvas, [class*="_bar_"]'))
    if (el.tagName === 'svg') return
    // (The Shelf's box scrolls from its seventh line on, however much room there is: more of it has a page, §6)
    if (/auto|scroll/.test(cs.overflowY) && el.scrollHeight > el.clientHeight + 8 && !el.matches('textarea')) more = true
    if (cs.overflowX !== 'visible' || cs.overflowY !== 'visible')
      view = { left: Math.max(view.left, r.left), top: Math.max(view.top, r.top), right: Math.min(view.right, r.right), bottom: Math.min(view.bottom, r.bottom) }
    for (const n of el.childNodes) {
      if (n.nodeType === 1) look(n, view)
      else if (n.nodeType === 3 && n.data.trim()) {
        range.selectNodeContents(n)
        for (const line of range.getClientRects()) add(line, true)
      }
    }
  }
  look(card, c)
  return {
    card: { x: c.x, y: c.y, w: c.width, h: c.height },
    things,
    more,
    screen,
    ready: !!card.querySelector('[aria-label="Send list"]'),
    going,
    asks: key('Accept'),
    notHere: !!card.querySelector('[data-asks="cloud"]'),
    rows: card.querySelectorAll('li').length,
  }
}

/** Until the text stops moving. An empty page isn't settled: it hasn't
    rendered yet (a cold dev server takes a few seconds for the first one).
    Two looks are at least two frames apart: a slow computer that has drawn
    nothing in between would see the same thing twice, in the middle of a move:
    so nothing may be on its way either (but for what never ends, or takes long,
    like the orb and a bar). */
const settled = (page) =>
  page.evaluate(async () => {
    const frame = () => new Promise((done) => requestAnimationFrame(done))
    const moves = () =>
      document.getAnimations().some((a) => {
        const { endTime = 0, iterations } = a.effect?.getComputedTiming() ?? {}
        return a.playState === 'running' && iterations !== Infinity && endTime <= 2000
      })
    let last = null
    for (const t0 = performance.now(); performance.now() - t0 < 10_000; ) {
      const { signature } = window.__measure()
      // Never mid-crossfade: the screen going out has left (a slow CI machine
      // once measured Send and Clipboard on screen together, as in decision 467)
      if (document.querySelectorAll('[data-stage-view]').length <= 1 && signature && signature === last && !moves()) return
      last = signature
      await new Promise((done) => setTimeout(done, 100))
      await frame()
      await frame()
    }
  }).catch(() => {}) // (it reloaded, or broke: what's measured next says so)

// What fails today and is on the list (scripts/known-failures.mjs) is said and not counted
const names = [...CASES, ...NOTES, ...POPUPS, ...ANEW].map(([name]) => name)
const book = ledger('overlap', { cases: names, picked: !!only || !!arg('sizes', '') })
const mine = partOf(names, arg('part', '')).filter((name) => !only || only.split(',').includes(name))
const sizesWanted = arg('sizes', '').split(',').filter(Boolean)
const wanted = ([w, h]) => !sizesWanted.length || sizesWanted.includes(`${w}x${h}`)
/** Which states were empty for a reason that's on the MAY_BE_EMPTY list: [reason, states] */
const wereEmpty = new Map()
/** 'cut off (ellipsis): <p> “…”': the first words say which promise is broken */
const problem = (line) => {
  const [, what, text] = /^([a-z' -]+?)(?:: | (?=\())(.*)$/s.exec(line) ?? [null, 'error', line]
  return { what, text }
}
const ENGINE = engine === 'webkit' ? 'webkit' : 'chromium'
const at = (os, theme, devices, [w, h]) => ({ engine: ENGINE, os, theme, devices: `${devices} device${devices > 1 ? 's' : ''}`, size: `${w}×${h}` })

/** Opens a state at a size. still=1: simulated transfers hold where they start (they'd finish mid-check otherwise).
    `tip`: the one first-time tip that may come; the others have been seen (a tip comes and goes by the clock).
    `context`: a browser of its own for each queue, whose pages come one after the other, so that the dev server's
    files are fetched once and not for each of 500 pages; each page still starts with nothing remembered */
async function open(context, { os, query, act, devices, tip }, [width, height], errors) {
  const page = await context.newPage()
  await page.setViewportSize({ width, height })
  // (WebKit says this whenever what's measured on a change of size changes a size: it's told again a frame later)
  page.on('pageerror', (e) => !e.message.startsWith('ResizeObserver loop') && errors.push(e.message))
  await page.addInitScript(`window.__measure = ${measure.toString()}`)
  await page.addInitScript((seen) => {
    localStorage.clear()
    localStorage.setItem('ithmo.tips.seen', JSON.stringify(seen))
  }, ['send', 'clipboard', 'shelf'].filter((t) => t !== tip))
  const url = `${base}?mock=${query}&os=${os}&devices=${devices}&still=1`
  // One more try when the dev server is slow to answer (it is when other work
  // runs alongside); a second timeout is a real failure
  await page.goto(url).catch(() => page.goto(url))
  // The window, rendered (not the empty page before the app has loaded)
  const drawn = (timeout) => page.waitForFunction(() => document.body.innerText.trim().length > 0, null, { timeout }).then(() => true, () => false)
  if (!(await drawn(30_000))) {
    // One page in some thousands on GitHub's Windows: what is it waiting for? It's said, and then it's loaded once more
    const far = await page.evaluate(() => {
      const got = performance.getEntriesByType('resource')
      const asked = [...document.querySelectorAll('script[src], link[href]')].map((x) => x.src ?? x.href)
      return `${document.readyState}, ${got.length} files, the last ${got.at(-1)?.name.split('/').slice(-2).join('/')} after ${Math.round(got.at(-1)?.responseEnd ?? 0)} of ${Math.round(performance.now())} ms; in the page: ${asked.length}, root ${document.getElementById('root')?.childElementCount}`
    }).catch((e) => String(e.message).split('\n')[0])
    console.log(`(${url} hadn’t drawn anything after 30 s: ${[far, ...errors].join('; ')})`)
    // (what went wrong is said; what counts is the page that's looked at)
    errors.length = 0
    await page.goto(url)
    await drawn(60_000)
  }
  await page.waitForTimeout(400)
  if (act) {
    await settled(page)
    // A step that can't be done is a problem for this state, not the end of the run
    await act(page).catch((e) => errors.push(`couldn't get to this state: ${String(e.message ?? e).split('\n')[0]}`))
  }
  return page
}

// A page that throws (or reloads) mid-measure is a problem for this
// layout, said with the error, not the end of the whole run
const measured = (page) => page.evaluate(() => window.__measure().problems).catch((e) => [`couldn't measure: ${String(e.message ?? e).split('\n')[0]}`])

/** How a screen uses the card's room: its largest empty area, if it's a hole, and in a wide window
    what reaches furthest out of the column in the middle */
async function roomIn(page, name) {
  const seen = await page.evaluate(seenInCard, HOLE).catch(() => null)
  if (!seen) return []
  const { card, things } = seen
  const wide = card.w > WIDE
  const area = wide ? { ...card, x: card.x + (card.w - COLUMN) / 2, w: COLUMN } : card
  const problems = []
  const hole = largestHole(things, area)
  if (hole.share > HOLE && !inTheMiddle(things, area, hole)) {
    const reason = !seen.more && MAY_BE_EMPTY.find((s) => s.is(seen))?.why
    if (reason) wereEmpty.set(reason, (wereEmpty.get(reason) ?? new Set()).add(name))
    else problems.push({ what: 'hole', text: `${Math.round(hole.w)}×${Math.round(hole.h)} px with nothing in it, ${Math.round(hole.share * 100)} % of the card, at ${Math.round(hole.x)}, ${Math.round(hole.y)}${seen.more ? ', while something here scrolls' : ''}` })
  }
  if (wide) {
    const out = (t) => Math.max(area.x - t.x, t.x + t.w - area.x - area.w)
    const furthest = things.filter((t) => t.solid).reduce((a, b) => (!a || out(b) > out(a) ? b : a), null)
    if (furthest && out(furthest) > ROW_LIGHT)
      problems.push({ what: 'outside the column', text: `${furthest.say} goes from x ${Math.round(furthest.x)} to ${Math.round(furthest.x + furthest.w)}, the column in the card's middle from ${Math.round(area.x)} to ${Math.round(area.x + area.w)}` })
  }
  return problems
}

/** One state: opened once at the size Ithmo opens at, where every state is reached, then at every size */
async function run(context, [name, query, act, { sizes } = {}], os, devices) {
  const errors = []
  const page = await open(context, { os, query, act, devices }, [552, 780], errors)
  for (const size of (sizes ?? [...SIZES, ...BETWEEN]).filter(wanted)) {
    await page.setViewportSize({ width: size[0], height: size[1] })
    await settled(page)
    const room = await roomIn(page, name)
    for (const theme of sizes || SIZES.includes(size) ? THEMES : THEMES.slice(0, 1)) {
      if (theme !== THEMES[0]) {
        await page.emulateMedia({ colorScheme: theme })
        await page.waitForFunction((t) => matchMedia(`(prefers-color-scheme: ${t})`).matches, theme)
      }
      const wrong = book.run(name, at(os, theme, devices, size), [...errors.map((e) => `error: ${e}`), ...(await measured(page))].map(problem).concat(room))
      if (shots && wrong.length) await page.screenshot({ path: `${shots}/wrong-${name}-${os}-${theme}-${devices}dev-${size.join('x')}.jpg`, type: 'jpeg', quality: 80 })
      const pictured = (os === 'mac' && theme === 'light' && devices === 1) || (os === 'win' && theme === 'dark' && devices === 6)
      if (shots && size[0] === 552 && size[1] === 780 && pictured) {
        await page.screenshot({ path: `${shots}/m05-${name}-${os}-${theme}-${devices}dev.jpg`, type: 'jpeg', quality: 80 })
      }
    }
    if (THEMES.length > 1) await page.emulateMedia({ colorScheme: THEMES[0] })
  }
}

/** A note or a tip, where it comes at this size: it has to come */
async function runNote(context, [name, query, tip, act], os, size) {
  const errors = []
  const page = await open(context, { os, query, act, devices: 1, tip }, size, errors)
  const came = await page.waitForSelector('[data-note-kind]', { timeout: 8000 }).then(() => true, () => false)
  if (!came) errors.push('it never came')
  if (came) await settled(page)
  const wrong = book.run(name, at(os, THEMES[0], 1, size), [...errors.map((e) => `error: ${e}`), ...(came ? await measured(page) : [])].map(problem))
  if (shots && wrong.length) await page.screenshot({ path: `${shots}/wrong-${name}-${os}-${THEMES[0]}-1dev-${size.join('x')}.jpg`, type: 'jpeg', quality: 80 })
}

/** What closes on a new size, opened at this one */
async function runAnew(context, [name, query, there, act], os, size) {
  const errors = []
  const page = await open(context, { os, query, act, devices: 1 }, size, errors)
  await settled(page)
  if (!(await page.locator(there).count())) errors.push(`${there} isn’t there`)
  const wrong = book.run(name, at(os, THEMES[0], 1, size), [...errors.map((e) => `error: ${e}`), ...(await measured(page))].map(problem))
  if (shots && wrong.length) await page.screenshot({ path: `${shots}/wrong-${name}-${os}-${THEMES[0]}-1dev-${size.join('x')}.jpg`, type: 'jpeg', quality: 80 })
}

/** The pop-up's messages, in each theme */
async function runPopup(context, [name, query, size], os, theme) {
  const errors = []
  const page = await open(context, { os, query: `${query}&theme=${theme}`, devices: 1 }, size, errors)
  await page.waitForSelector('[data-popup]')
  await settled(page)
  const wrong = book.run(name, at(os, theme, 1, size), [...errors.map((e) => `error: ${e}`), ...(await measured(page))].map(problem))
  if (shots && wrong.length) await page.screenshot({ path: `${shots}/wrong-${name}-${os}-${theme}-1dev-${size.join('x')}.jpg`, type: 'jpeg', quality: 80 })
}

const jobs = oses.flatMap((os) => [
  ...POPUPS.filter(([name]) => mine.includes(name)).flatMap((c) => THEMES.map((theme) => [c[0], at(os, theme, 1, c[2]), (context) => runPopup(context, c, os, theme)])),
  ...CASES.filter(([name]) => mine.includes(name)).flatMap((c) => (c[3]?.devices ?? DEVICES).filter((devices) => !c[3]?.alone || devices === 1).map((devices) => [c[0], at(os, '', devices, [552, 780]), (context) => run(context, c, os, devices)])),
  ...NOTES.filter(([name]) => mine.includes(name)).flatMap((c) => SIZES.filter(wanted).map((size) => [c[0], at(os, '', 1, size), (context) => runNote(context, c, os, size)])),
  ...ANEW.filter(([name]) => mine.includes(name)).flatMap((c) => [...SIZES, ...BETWEEN].filter(wanted).map((size) => [c[0], at(os, '', 1, size), (context) => runAnew(context, c, os, size)])),
])
// A few pages at once
await Promise.all(
  Array.from({ length: Number(arg('jobs', '4')) }, async () => {
    const context = await browser.newContext({ colorScheme: THEMES[0], deviceScaleFactor: SCALE })
    for (let job = jobs.shift(); job; job = jobs.shift()) {
      const [name, where, look] = job
      // (a page that never came is that state's problem, not the end of the run)
      await look(context).catch((e) => book.run(name, where, [{ what: 'error', text: String(e.message ?? e).split('\n')[0] }]))
      for (const page of context.pages()) await page.close()
    }
    await context.close()
  }),
)
await browser.close()
// (said, so that nobody has to wonder what the list hides)
if (wereEmpty.size) console.log(`\nOver a third empty somewhere, for a reason:\n${[...wereEmpty].map(([why, states]) => `  ${why}\n    ${[...states].join(', ')}`).join('\n')}`)
process.exit(book.done() ? 1 : 0)
