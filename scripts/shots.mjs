// Screenshots of the real window against the mock core: every scenario in
// src/dev/scenarioList.ts and every place opened by a click (Settings and
// its pages, Clipboard, Shelf, Help, Details, the ▾ menu, pairing…), on the
// Mac and the Windows window, at the default size (552 × 780) and the
// minimum (300 × 360, mini mode). The accept window at its own size.
// Restyle §0.6.
//
// Usage: npm run dev, then
//   npm run shots                     → docs/screens/restyle/
//   npm run shots -- --out=dir --only=online,shelf --os=mac --sizes=default --scheme=dark
// (--scheme sets the system's light or dark appearance: the old look follows it;
// the restyle is light only)
// Uses the installed Google Chrome (no Playwright browser download).
import { mkdirSync, readFileSync } from 'node:fs'
import { chromium } from 'playwright'

const arg = (name, fallback) => process.argv.find((a) => a.startsWith(`--${name}=`))?.slice(name.length + 3) ?? fallback
const base = process.env.PORTAL_URL ?? 'http://localhost:5180/'
const out = arg('out', 'docs/screens/restyle')
const only = arg('only', '').split(',').filter(Boolean)
const oses = arg('os', 'mac,win').split(',')
const SIZES = { default: [552, 780], min: [300, 360] }
const sizes = arg('sizes', 'default,min').split(',')
const scheme = arg('scheme', 'light')
mkdirSync(out, { recursive: true })

// The scenarios, as the scenario index and the overlap check list them
const scenarios = [...readFileSync('src/dev/scenarioList.ts', 'utf8').matchAll(/^\s+'([a-z0-9-]+)',?$/gm)].map((m) => m[1])

const press = (name) => async (p) => {
  await p.getByRole('button', { name, exact: true }).first().click()
  await p.waitForTimeout(600)
}
const scrollTo = (text) => async (p) => {
  await p.getByText(text, { exact: true }).first().scrollIntoViewIfNeeded()
  await p.waitForTimeout(300)
}
const steps =
  (...fns) =>
  async (p) => {
    for (const f of fns) await f(p)
  }

/** [name, query, interaction?, size override?] */
const cases = [
  ...scenarios.map((sc) => [sc, sc]),
  ['home-two', 'online&devices=2'],
  ['home-six', 'online&devices=6'],
  ['chooser', 'online&devices=3', press('Choose where files go')],
  ['queue', 'online', steps(press('Add files'), async (p) => p.waitForTimeout(1800))],
  ['cancel-ask', 'sending', press('Cancel')],
  ['settings', 'online', press('Settings')],
  ['settings-devices', 'online&devices=2', steps(press('Settings'), scrollTo('Received files'))],
  ['settings-bottom', 'online', steps(press('Settings'), scrollTo('Get test builds'))],
  ['about', 'online&update=ready', steps(press('Settings'), press('About'))],
  ['advanced', 'online', steps(press('Settings'), press('Advanced'))],
  ['clipboard', 'online&clip=history', press('Clipboard')],
  ['clipboard-sync', 'online&clip=sync', press('Clipboard')],
  ['clipboard-paused', 'online&clip=paused', press('Clipboard')],
  ['shelf', 'online&shelf=1', press('Shelf')],
  ['shelf-empty', 'online', press('Shelf')],
  ['shelf-revealed', 'online&shelf=1', steps(press('Shelf'), async (p) => {
    await p.getByRole('button', { name: /^Reveal/ }).first().click()
    await p.waitForTimeout(400)
  })],
  ['help', 'online', steps(press('Settings'), press('Help'))],
  ['details', 'online', press('Details')],
  [
    'add',
    'online&devices=2',
    steps(press('Choose where files go'), async (p) => {
      await p.getByRole('menuitem', { name: 'Pair another computer' }).click()
      await p.waitForTimeout(600)
    }),
  ],
  ['doctor', 'online', steps(press('Settings'), press('Advanced'), press('Connection check'))],
  ['connect', 'online', steps(press('Settings'), press('Advanced'), press('Connect by IP'))],
  ['update-ready', 'online&update=ready'],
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
]

const browser = await chromium.launch({ channel: 'chrome' })
let failures = 0
let taken = 0
for (const [name, query, act, own] of cases) {
  if (only.length && !only.includes(name)) continue
  for (const os of oses) {
    for (const size of own ? ['default'] : sizes) {
      const [width, height] = own ?? SIZES[size]
      const page = await browser.newPage({ viewport: { width, height }, deviceScaleFactor: 1, colorScheme: scheme })
      const errors = []
      page.on('pageerror', (e) => errors.push(e.message))
      page.on('console', (m) => m.type() === 'error' && errors.push(m.text()))
      await page.goto(`${base}?mock=${query}&os=${os}`)
      await page.locator('main').waitFor()
      await page.waitForTimeout(1300)
      // Mini mode has no Settings, Clipboard or Shelf to press: its own note shows
      if (act && size === 'default') await act(page).catch((e) => errors.push(`couldn't: ${String(e.message).split('\n')[0]}`))
      const file = `${out}/${name}-${os}-${own ? `${width}x${height}` : size}.png`
      await page.screenshot({ path: file })
      taken++
      if (errors.length) {
        failures++
        console.log(`✗ ${file}: ${errors.join(' | ')}`)
      }
      await page.close()
    }
  }
}
await browser.close()
console.log(`${taken} screenshots in ${out}${failures ? `, ${failures} with errors` : ''}`)
process.exit(failures ? 1 : 0)
