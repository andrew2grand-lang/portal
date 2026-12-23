// What the Received screen's keys do and say, pressed in the browser preview (Mission 11 §4):
//   - Copy answers on the key itself: "Copied" with a tick for a moment, and the key doesn't
//     change its width; then it's "Copy" again;
//   - what isn't there any more is said on this screen, near the key, not in the window's foot;
//   - the same with some of it gone: the rest is copied, and it says so.
// On both skins, light and dark. The core's own side is tested in crates/portal-core/tests/copy.rs.
//
// Usage: node scripts/with-dev-server.mjs scripts/received.mjs [--engine=chrome|webkit|msedge]
import { chromium, webkit } from 'playwright'

const arg = (name, fallback) => process.argv.find((a) => a.startsWith(`--${name}=`))?.slice(name.length + 3) ?? fallback
const base = process.env.PORTAL_URL ?? 'http://localhost:5180/'
const engine = arg('engine', 'chromium')
const launcher = engine === 'webkit' ? webkit : chromium
const channel = engine === 'msedge' || engine === 'chrome' ? engine : undefined
const browser = await launcher.launch({ channel })
console.log(`engine: ${engine} ${browser.version()}`)

const problems = []
let checked = 0

/** The Received screen, with `query` added to the preview's address */
async function received(os, theme, query, size = { width: 552, height: 780 }) {
  const ctx = await browser.newContext({ viewport: size, colorScheme: theme })
  const page = await ctx.newPage()
  await page.goto(`${base}?mock=done-in&os=${os}&theme=${theme}${query}`)
  await page.getByRole('heading', { name: 'Received' }).waitFor({ timeout: 60_000 })
  await page.waitForTimeout(700) // the screen's own entrance
  return { ctx, page }
}

const copyKey = (page) => page.getByRole('button', { name: /^(Copy|Copied)$/ })
const width = async (page) => (await copyKey(page).boundingBox()).width
/** What a line on the screen says, and how far under the key's top it is (above it: negative) */
const line = (page, text) => page.getByText(text, { exact: true })

const CASES = [
  {
    name: 'the keys in the row are one size',
    query: '',
    run: async (page, no) => {
      const boxes = await Promise.all((await page.getByRole('button', { name: /^(Done|Copy|Open|Show in .*)$/ }).all()).map((b) => b.boundingBox()))
      const tall = boxes.map((b) => Math.round(b.height))
      if (new Set(tall).size !== 1) no(`they are ${tall.join(', ')} px high`)
      if (new Set(boxes.map((b) => Math.round(b.y))).size !== 1) no('they don’t stand on one line')
    },
  },
  {
    name: 'Copy says “Copied” on the key, at the same width, for a moment',
    query: '',
    run: async (page, no) => {
      const before = await width(page)
      await copyKey(page).click()
      try {
        await page.getByRole('button', { name: 'Copied' }).waitFor({ timeout: 600 })
      } catch {
        return no('the key never said “Copied”')
      }
      const at = Date.now()
      const during = await width(page)
      if (Math.abs(during - before) > 0.5) no(`the key’s width went from ${before} to ${during} px`)
      if ((await copyKey(page).locator('svg').count()) !== 1) no('no tick (or two icons) on the key')
      await page.getByRole('button', { name: 'Copy', exact: true }).waitFor({ timeout: 4000 })
      const stayed = Date.now() - at
      if (stayed < 1200 || stayed > 2200) no(`it said so for ${stayed} ms, not about 1.5 s`)
      if (Math.abs((await width(page)) - before) > 0.5) no('the key isn’t as wide as before')
    },
  },
  {
    name: 'moved or deleted: said here, and nothing was copied',
    query: '&moved=1',
    run: async (page, no) => {
      await copyKey(page).click()
      const said = line(page, 'They aren’t in Downloads any more. They may have been moved or deleted.')
      try {
        await said.waitFor({ timeout: 1000 })
      } catch {
        return no('it doesn’t say what happened')
      }
      if (await page.getByRole('button', { name: 'Copied' }).isVisible()) no('the key says “Copied”')
      const [a, b] = [await said.boundingBox(), await copyKey(page).boundingBox()]
      if (a.y + a.height > b.y) no('it’s said below the keys, away from what was pressed')
    },
  },
  {
    name: 'a part of it gone: the rest is copied, and it says so',
    query: '&moved=some',
    run: async (page, no) => {
      await copyKey(page).click()
      try {
        await page.getByRole('button', { name: 'Copied' }).waitFor({ timeout: 600 })
        await line(page, '1 of them isn’t in Downloads any more, so it wasn’t copied.').waitFor({ timeout: 600 })
      } catch (e) {
        no(String(e).split('\n')[0])
      }
    },
  },
]

for (const os of ['mac', 'win'])
  for (const theme of ['light', 'dark'])
    for (const c of CASES) {
      const { ctx, page } = await received(os, theme, c.query)
      checked++
      await c.run(page, (why) => problems.push(`${os} ${theme}: ${c.name}: ${why}`))
      await ctx.close()
    }

await browser.close()
if (problems.length) {
  console.error(problems.map((p) => `✗ ${p}`).join('\n'))
  process.exit(1)
}
console.log(`✓ ${checked} cases on the Received screen`)
