// Screenshots of the real window against the mock core: every scenario in
// src/dev/scenarioList.ts and every place opened by a click (Settings and
// its pages, Clipboard, Shelf, Help, Details, the ▾ menu, pairing…), on the
// Mac and the Windows window, at the default size (552 × 780) and the
// minimum (420 × 560, Mission 07 §4.1). The accept window at its own size.
// Restyle §0.6.
//
// Usage: npm run dev, then
//   npm run shots                     → docs/screens/m09/, light and dark
//   npm run shots -- --out=dir --only=online,shelf --os=mac --sizes=default --themes=dark
// (sizes: default 552 × 780, short 552 × 600 as on the owner's Send board 3, min 420 × 560, and
// tall 568 × 1061, wide 1280 × 720, full 1920 × 1040)
// (--themes: the window's appearance, light and/or dark (Mission 09 §8); the
// system's appearance is set to match, and each file name ends in its theme)
// (--scale=2: with the detail of a Mac's screen)
//
//   npm run shots -- --look --out=dir --os=mac --engine=webkit --scale=2
//   npm run shots -- --look --out=dir --os=win --engine=msedge
// --look: what somebody looks at with their own eyes (Mission 11 §1.7; LOOK, below), as contact
// sheets of 12 in dir/sheets and, at 1×, pictures of their own in dir/edges. CI makes them on
// demand (ui.yml, "Contact sheets").
//
// Uses the installed Google Chrome (no Playwright browser download) unless --engine says otherwise.
import { existsSync, mkdirSync, readFileSync } from 'node:fs'
import { chromium, webkit } from 'playwright'
import { contactSheet } from './contact-sheet.mjs'

const arg = (name, fallback) => process.argv.find((a) => a.startsWith(`--${name}=`))?.slice(name.length + 3) ?? fallback
const base = process.env.PORTAL_URL ?? 'http://localhost:5180/'
const out = arg('out', 'docs/screens/m09')
const only = arg('only', '').split(',').filter(Boolean)
const oses = arg('os', 'mac,win').split(',')
const engine = arg('engine', 'chrome')
const scale = Number(arg('scale', '1'))
const SIZES = { default: [552, 780], short: [552, 600], min: [420, 560], tall: [568, 1061], wide: [1280, 720], full: [1920, 1040] }
const sizes = arg('sizes', 'default,min').split(',')
const themes = arg('themes', 'light,dark').split(',')
mkdirSync(out, { recursive: true })

// The scenarios, as the scenario index and the overlap check list them
const scenarios = [...readFileSync('src/dev/scenarioList.ts', 'utf8').matchAll(/^\s+'([a-z0-9-]+)',?$/gm)].map((m) => m[1])

const press = (name) => async (p) => {
  await p.getByRole('button', { name, exact: typeof name === 'string' }).first().click()
  await p.waitForTimeout(600)
}
const tab = (name) => async (p) => {
  await p.getByRole('tab', { name, exact: true }).click()
  await p.waitForTimeout(400)
}
const steps =
  (...fns) =>
  async (p) => {
    for (const f of fns) await f(p)
  }

/** Types into the Shelf's box */
const write = (text) => async (p) => {
  await p.getByRole('textbox', { name: 'Text to keep' }).fill(text)
  await p.waitForTimeout(500)
}
/** …more than it takes: a picture of a text that fits would say nothing */
const tooLong = (p) => p.getByText('That’s too long for the Shelf.', { exact: true }).last().waitFor({ timeout: 3000 })
const NOTE = `Harbour walk, Sunday

Train at 9.12 from platform 3. Coffee first: the kiosk at the far end opens at 8.

Out along the sea wall to the lighthouse, about 5 km. Take the thick coats, it’s always windier than it looks.

Lunch at the café by the boatyard. They only take cards.

`

/** [name, query, interaction?, size override?] */
const cases = [
  // "refused" only shows once something is sent (Review 07 saw the idle screen)
  ...scenarios.map((sc) =>
    sc === 'refused'
      ? [sc, sc, steps(press('Add files'), async (p) => p.waitForTimeout(1200), press(/^Send( to .+)?$/), async (p) => p.waitForTimeout(900))]
      : [sc, sc],
  ),
  ['home-two', 'online&devices=2'],
  ['home-six', 'online&devices=6'],
  // Mission 09 §2: the welcome's Change sheet
  ['first-run-change', 'first-run', press('Change')],
  // Mission 09 §4: everyone asleep or off, empty and with a file waiting
  ['waiting-one', 'offline'],
  ['waiting-two', 'offline&devices=2&away=1'],
  ['waiting-ready', 'offline&devices=2&away=1', steps(press('Add files'), async (p) => p.waitForTimeout(1500))],
  // The owner's Send review: the device panel's tiles choose where files go
  ['send-one-chosen', 'online&devices=2', async (p) => {
    await p.getByRole('checkbox').nth(1).click()
    await p.waitForTimeout(500)
  }],
  ['send-three', 'online&devices=3'],
  ['send-away', 'online&devices=4'],
  ['send-none', 'incompatible&devices=2&away=1'],
  ['queue', 'online', steps(press('Add files'), async (p) => p.waitForTimeout(1800))],
  // The owner's Send review: photos show a picture of themselves, Office files their icons
  ['queue-mixed', 'online&pick=mixed', steps(press('Add files'), async (p) => p.waitForTimeout(4200))],
  // Mission 10 §10: Ready to send as a grid, and as today's list (&ready=list); `&pick=` is what the mock's file picker hands back
  ...[
    ['ready-six', 'online&pick=mixed', 3000],
    ['ready-few', 'online&pick=few', 3000],
    ['ready-one-long-name', 'online&pick=one', 3000],
    ['ready-two-computers', 'online&devices=2&pick=mixed', 3000],
    ['ready-three-computers', 'online&devices=3&pick=mixed', 3000],
    ['ready-some-away', 'online&devices=4&pick=mixed', 3000],
    ['ready-nobody', 'offline&pick=mixed', 3000],
    ['ready-many', 'online&pick=many', 4000],
    ['ready-names', 'online&pick=names', 3200],
    ['ready-folders', 'online&pick=folders', 3000],
    ['ready-list', 'online&pick=mixed&ready=list', 3000],
    ['ready-list-nobody', 'offline&pick=mixed&ready=list', 3000],
  ].map(([name, query, wait]) => [name, query, steps(press('Add files'), async (p) => p.waitForTimeout(wait))]),
  // Mission 11 §3 (ref 02): the one Sending screen with a real load, its list opened, Cancel's question
  ['sending-many', 'sending&items=427&done=58'],
  ['sending-many-open', 'sending&items=427&done=54', press('Show all')],
  ['sending-one', 'sending&items=1&done=4'],
  ['added-many', 'added&items=427&done=52'],
  ['reconnecting-many', 'reconnecting&items=427&done=57'],
  ['paused-many', 'paused-here&items=427&done=44'],
  ['cancel-ask', 'sending', press('Cancel')],
  ['settings', 'online&shelf=1', steps(press('Settings'), tab('General'))],
  ['settings-devices', 'online&devices=3', steps(press('Settings'), tab('Devices'))],
  ['settings-device-more', 'online&devices=2', steps(press('Settings'), tab('Devices'), async (p) => {
    await p.getByRole('button', { name: /^More for / }).first().click()
    await p.waitForTimeout(300)
  })],
  ['settings-received', 'online', steps(press('Settings'), tab('Received files'))],
  ['advanced', 'online', steps(press('Settings'), tab('General'), press('Advanced'))],
  ['clipboard', 'online&clip=history', press('Clipboard')],
  ['clipboard-sync', 'online&clip=sync', press('Clipboard')],
  ['clipboard-paused', 'online&clip=paused', press('Clipboard')],
  // The owner's round (boards 1–6)
  ['owner-after-pairing', 'pairing-paired&devices=2'],
  ['owner-existing', 'online&yours=ask'],
  ['clipboard-board', 'online&devices=2&clip=history&theirs=1', press('Clipboard')],
  ['clipboard-change', 'online&devices=2&clip=history&theirs=1', steps(press('Clipboard'), press('Change'))],
  ['clipboard-seven', 'online&clip=many', press('Clipboard')],
  ['clipboard-a-day-later', 'online&clip=old', press('Clipboard')],
  ['shelf-board', 'online&devices=2&shelf=1&theirs=1', press('Shelf')],
  ['history-board', 'online&devices=2', press('History')],
  // (The least room hides Send's Recent: nothing to take off there)
  ['recent-removed', 'online', async (p) => {
    const x = p.locator('[aria-label$="from Recent"]').first()
    if (await x.isVisible()) await x.click({ force: true })
    await p.waitForTimeout(500)
  }],
  ['none-found', 'searching-long'],
  ['none-found-add', 'online&devices=2&looked=1', steps(press('Settings'), tab('Devices'), press('Pair another computer'), async (p) => p.waitForTimeout(800))],
  ['settings-updates', 'online', steps(press('Settings'), tab('General'))],
  ['settings-device-whose', 'online&devices=2&theirs=1', steps(press('Settings'), tab('Devices'))],
  ['advanced-files', 'online', steps(press('Settings'), tab('General'), press('Advanced'))],
  ['shelf', 'online&shelf=1', press('Shelf')],
  ['shelf-empty', 'online', press('Shelf')],
  ['shelf-revealed', 'online&shelf=1', steps(press('Shelf'), async (p) => {
    await p.getByRole('button', { name: /^Reveal/ }).first().click()
    await p.waitForTimeout(400)
  })],
  ['help', 'online', steps(press('Settings'), tab('General'), press('Help'))],
  // Every answer of the topic people come for (Mission 11 §11.1)
  ['help-speed', 'online', steps(press('Settings'), tab('General'), press('Help'), async (p) => {
    const section = p.getByRole('region', { name: 'Connection and speed' })
    for (const question of await section.locator('button[aria-expanded]').all()) await question.click()
    await section.evaluate((el) => el.scrollIntoView({ block: 'start' }))
  })],
  ['about', 'online', steps(press('Settings'), tab('General'), press('About'))],
  // Details: the bar at the bottom of the window (decision 474)
  ['details', 'online', press('Details')],
  // Report a problem (§11.2), from the ⓘ beside a speed, and saved
  ['report', 'sending&still=1', steps(press('About this speed'), press('Seems far too slow? Report it'))],
  ['report-saved', 'sending&still=1', steps(press('About this speed'), press('Seems far too slow? Report it'), press('Save report'))],
  [
    'add',
    'online&devices=2',
    // Pairing another computer is in Settings → Devices (the owner's rule: not day to day)
    steps(press('Settings'), tab('Devices'), async (p) => {
      await p.getByRole('button', { name: /^(Add|Pair another computer)/ }).first().click()
      await p.waitForTimeout(600)
    }),
  ],
  ['doctor', 'online', steps(press('Settings'), tab('General'), press('Advanced'), press('Connection check'))],
  ['connect', 'online', steps(press('Settings'), tab('General'), press('Advanced'), press('Type its address'))],
  ['update-ready', 'online&update=ready'],
  // Mission 07: History, Send with Ithmo (staged, the chooser open), the Shelf's ✕ on hover
  // The owner's round: History is the link beside Details, at every size
  ['history', 'online', steps(press('History'))],
  ['history-clear-red', 'online', steps(press('History'), press('Clear all'))],
  // The owner's success screen (option A), received and sent
  ...['photo', 'portrait', 'pdf', 'word', 'folder', 'three'].map((g) => [`done-in-${g}`, `done-in&got=${g}`]),
  ['done-out-photo', 'done-out&got=photo'],
  ['done-in-taken', 'done-in&got=pdf&taken=1'],
  ['done-many', 'done-many'],
  ['done-many-together', 'done-many&put=together'],
  ['done-first', 'done-first'],
  ['done-out-three', 'done-out&got=three'],
  ['history-empty', 'online&history=0', steps(press('Settings'), tab('General'))],
  ['send-with', 'online&devices=3&staged=1', async (p) => p.waitForTimeout(1500)],
  ['send-with-one', 'online&staged=1', async (p) => p.waitForTimeout(1500)],
  // The owner's round (board 4): right-click a row
  ['shelf-more', 'online&shelf=1', steps(press('Shelf'), async (p) => {
    await p.locator('[aria-label="Shelf"] li').first().click({ button: 'right' })
    await p.waitForTimeout(300)
  })],
  // Mission 09 §9.1: the row's × removes at once, "Removed · Undo"
  ['shelf-removed-undo', 'online&devices=2&shelf=1&theirs=1', steps(press('Shelf'), async (p) => {
    await p.getByRole('button', { name: /^Remove this/ }).first().click()
    await p.waitForTimeout(300)
  })],
  // Mission 11 §6 (ref 04): the box that grows, and its page
  ['shelf-lines', 'online&shelf=1', steps(press('Shelf'), write(NOTE))],
  ['shelf-too-long', 'online&shelf=1', steps(press('Shelf'), write(NOTE.repeat(300)), tooLong)],
  ['shelf-as-a-file', 'online&shelf=1&still=1', steps(press('Shelf'), write(NOTE.repeat(300)), press('Send as a file'))],
  ['quit-asks', 'online&shelf=1', steps(press('Shelf'), press('Private'), write(NOTE), (p) => p.evaluate(() => window.__mock.quits()), (p) => p.waitForTimeout(400))],
  ['shelf-page', 'online&shelf=1', steps(press('Shelf'), press('Open as a page'))],
  ['shelf-page-written', 'online&shelf=1', steps(press('Shelf'), write(NOTE), press('Open as a page'))],
  ['shelf-page-private', 'online&shelf=1', steps(press('Shelf'), press('Private'), write('hunter2 is the password'), press('Open as a page'))],
  ['shelf-page-too-long', 'online&shelf=1', steps(press('Shelf'), write(NOTE.repeat(300)), press('Open as a page'), tooLong)],
  ['shelf-item', 'online&shelf=long', steps(press('Shelf'), press('Open this item'))],
  // (Mission 12, item 26: something to undo and to save; made small with that, its row says so)
  ['shelf-item-changed', 'online&shelf=long', steps(press('Shelf'), press('Open this item'), (p) => p.keyboard.type(' and the tide table'))],
  ['shelf-item-unsaved', 'online&shelf=long', steps(press('Shelf'), press('Open this item'), async (p) => {
    await p.keyboard.type(' and the tide table')
    await p.keyboard.press('Escape')
    await p.waitForTimeout(400)
  })],
  ['shelf-item-private', 'online&shelf=1', steps(press('Shelf'), press('Open this private item'))],
  ['shelf-item-two-texts', 'online&shelf=long', steps(press('Shelf'), press('Open this item'), async (p) => {
    await p.keyboard.type(' and the tide table')
    // (another computer writes a new text into the same item)
    await p.evaluate(async () => {
      const { invoke } = window.__TAURI_INTERNALS__
      const { shelf } = await invoke('portal_snapshot')
      await invoke('portal_shelf_edit', { id: shelf[0].id, name: null, text: 'Harbour walk, Monday', private: null, seen: null })
    })
    await p.getByText('This was changed on another computer.').waitFor({ timeout: 3000 })
  })],
  ['restart-asks', 'online&shelf=1&update=ready', steps(press('Shelf'), press('Private'), write(NOTE), press('Settings'), press('Restart Ithmo to update'))],
  // Mission 08 §4.7, §6.3: the Clipboard ⋯; files dropped with nothing paired
  ['clipboard-more', 'online', steps(press('Clipboard'), async (p) => {
    await p.getByRole('button', { name: 'More clipboard options' }).click()
    await p.waitForTimeout(300)
  })],
  ['drop-unpaired', 'nearby&staged=1', async (p) => p.waitForTimeout(1500)],
  ['clip-request', 'online&clip=request'],
  [
    'pairing-typing',
    'nearby',
    steps(press('Pair'), async (p) => {
      await p.waitForTimeout(1900)
      await p.getByLabel(/Code shown on/).fill('4829')
    }),
  ],
  ['accept-window', 'offer-in&view=accept', null, [440, 560]],
  // The notes at the window's foot: the three tips, and "Not shared"
  ['tip-send', 'online', async (p) => p.waitForTimeout(500)],
  ['tip-clipboard', 'online&clip=history', steps(press('Clipboard'), async (p) => p.waitForTimeout(1200))],
  ['tip-shelf', 'online&shelf=1', steps(press('Shelf'), async (p) => p.waitForTimeout(1200))],
  ['note-private', 'online', async (p) => {
    await p.evaluate(() => window.__mock.copyPrivate())
    await p.waitForTimeout(600)
  }],
  ['speed', 'sending&still=1', press('About this speed')],
  // Ithmo's pop-up over the desktop (Mission 11 §7.1, ref 11): every message, small and open; the longest
  // ones; and one where it stands, above somebody's page
  ['popup', 'popup&view=popup&msg=all', null, [820, 2100]],
  ['popup-long', 'popup&view=popup&msg=long', null, [820, 880]],
  ['popup-small', 'popup&view=popup&msg=not_shared&still=1', null, [560, 170]],
  ['popup-open', 'popup&view=popup&msg=arrived&still=1&open=1', null, [560, 170]],
]

/** The screens that fill the window: a list, a grid, a picture, a page */
const FILLING = [
  'ready-six', 'ready-many', 'sending-many', 'sending-many-open', 'added-many', 'reconnecting-many', 'paused-many', 'many-sending', 'many-mixed', 'done-in-photo', 'done-in-three', 'clipboard-seven',
  'shelf-board', 'shelf-lines', 'shelf-page-written', 'shelf-item-changed', 'shelf-item-private', 'settings', 'settings-devices', 'help', 'history-board', 'first-run', 'online',
]
/** Thin edges: a file card's, a tile's, a page's */
const EDGES = [
  'done-in-photo', 'done-in-pdf', 'done-in-folder', 'done-in-three', 'done-out-three', 'ready-six', 'ready-many', 'ready-folders',
  'shelf-board', 'shelf-lines', 'shelf-page-written', 'home-two', 'home-six', 'send-away', 'popup', 'popup-long',
]
/** The pop-up's pages are not the window's: pictures of their own, not on its sheets */
const POPUP = ['popup', 'popup-long', 'popup-small', 'popup-open']
/** What somebody looks at (--look) */
const LOOK = [
  { group: 'states', names: cases.map(([name]) => name).filter((name) => !POPUP.includes(name)), sizes: ['default'], themes: ['light', 'dark'], scale },
  { group: 'popup', names: POPUP, sizes: ['default'], themes: ['light', 'dark'], scale, alone: true },
  { group: 'filling', names: FILLING, sizes: ['min', 'tall', 'wide', 'full'], themes: ['dark'], scale },
  // A sheet is shrunk, and thin edges are the first to go: these as pictures of their own, at 1×
  { group: 'edges', names: EDGES, sizes: ['default'], themes: ['light', 'dark'], scale: 1, alone: true },
]
/** How a sheet of 12 is laid out, so that it's about as wide as high: [columns, a picture's width] */
const SHEET = { default: [4, 552], short: [4, 552], min: [6, 420], tall: [6, 568], wide: [3, 800], full: [3, 800] }
const ON_A_SHEET = 12

const look = process.argv.includes('--look')
const sets = look ? LOOK : [{ names: cases.map(([name]) => name), sizes, themes, scale }]
for (const { names = [] } of sets) for (const name of names) if (!cases.some(([n]) => n === name)) throw new Error(`no such case: ${name}`)

const browser = engine === 'webkit' ? await webkit.launch() : await chromium.launch(engine === 'chromium' ? {} : { channel: engine })
let failures = 0
let taken = 0
const jobs = []
for (const { group, names, sizes, themes, scale, alone } of sets) {
  const dir = !look ? out : alone ? `${out}/${group}` : `${out}/pictures/${group}`
  mkdirSync(dir, { recursive: true })
  for (const [name, query, act, own] of cases) {
    if (!names.includes(name) || (only.length && !only.includes(name))) continue
    for (const theme of themes)
      for (const os of oses)
        for (const size of own ? ['default'] : sizes)
          jobs.push({ name, query, act, own, os, size, theme, scale, group: alone ? '' : group, file: `${dir}/${name}-${os}-${own ? own.join('x') : size}-${theme}.png` })
  }
}
// Several pages at once (one at a time took a minute and a half per ten)
async function shoot({ name, query, act, own, os, size, theme, scale, file }) {
  const [width, height] = own ?? SIZES[size]
  const page = await browser.newPage({ viewport: { width, height }, deviceScaleFactor: scale, colorScheme: theme })
  // A tip comes by the clock, so it would be in some pictures and not in others: it has its own
  if (!name.startsWith('tip-')) await page.addInitScript(() => localStorage.setItem('ithmo.tips.seen', '["send","clipboard","shelf"]'))
  const errors = []
  page.on('pageerror', (e) => errors.push(e.message))
  page.on('console', (m) => m.type() === 'error' && errors.push(m.text()))
  await page.goto(`${base}?mock=${query}&os=${os}&theme=${theme}`, { timeout: 90_000 })
  await page.locator('main').waitFor({ timeout: 60_000 })
  await page.waitForTimeout(1300)
  if (act) await act(page).catch((e) => errors.push(`couldn't: ${String(e.message).split('\n')[0]}`))
  // The pointer off the window, so no hover state from the last click shows
  // (Review 07 read a hovered tab as selected)
  await page.mouse.move(0, height - 1)
  await page.waitForTimeout(150)
  await page.screenshot({ path: file })
  taken++
  if (errors.length) {
    failures++
    console.log(`✗ ${file}: ${errors.join(' | ')}`)
  }
  await page.close()
}
// (the sheets need the jobs again, so the queue is a copy)
const queue = [...jobs]
await Promise.all(
  Array.from({ length: Number(arg('jobs', '6')) }, async () => {
    while (queue.length) {
      const job = queue.shift()
      await shoot(job).catch((e) => (failures++, console.log(`✗ ${job.file}: ${String(e.message).split('\n')[0]}`)))
    }
  }),
)
// The sheets: one kind of picture each (a size, a theme), 12 at a time
let sheets = 0
if (look) {
  mkdirSync(`${out}/sheets`, { recursive: true })
  const kinds = new Map()
  for (const job of jobs.filter((j) => j.group && existsSync(j.file))) {
    const kind = [job.group, job.os, SIZES[job.size].join('x'), job.theme].join('-')
    kinds.set(kind, [...(kinds.get(kind) ?? []), job])
  }
  for (const [kind, all] of kinds) {
    const [cols, width] = SHEET[all[0].size]
    const count = Math.ceil(all.length / ON_A_SHEET)
    for (let i = 0; i < count; i++) {
      await contactSheet(browser, `${out}/sheets/${kind}-${String(i + 1).padStart(2, '0')}.png`, {
        pics: all.slice(i * ON_A_SHEET, (i + 1) * ON_A_SHEET).map(({ file, name, own, size }) => ({ file, name, wide: (own ?? SIZES[size])[0] })),
        cols,
        width,
        scale,
        title: `${kind.replaceAll('-', ' · ')} · ${engine} · ${i + 1} of ${count}`,
      })
      sheets++
    }
  }
}
await browser.close()
console.log(`${taken} screenshots in ${out}${sheets ? `, on ${sheets} sheets` : ''}${failures ? `, ${failures} with errors` : ''}`)
process.exit(failures ? 1 : 0)
