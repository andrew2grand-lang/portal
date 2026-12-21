// Taking one delivery off Send's Recent takes only that one (the owner's report on
// 0.6.0-beta.4: the × on one row cleared every row there). In the mock the home screen shows two
// Recent rows and the core knows a third; the rule (DECISIONS 488, 578) is:
//   - the × (hover or keyboard) and right-click → Remove take off that row and no other;
//   - an older delivery never slides up into the place it left;
//   - taking both off leaves no Recent section at all.
// Runs on both skins (the Mac and Windows chrome), in a fresh window each time (empty storage).
//
// Usage: node scripts/with-dev-server.mjs scripts/recent-remove.mjs [--engine=chrome|webkit|msedge]
import { chromium, webkit } from 'playwright'

const arg = (name, fallback) => process.argv.find((a) => a.startsWith(`--${name}=`))?.slice(name.length + 3) ?? fallback
const base = process.env.PORTAL_URL ?? 'http://localhost:5180/'
const engine = arg('engine', 'chromium')
const launcher = engine === 'webkit' ? webkit : chromium
const channel = engine === 'msedge' || engine === 'chrome' ? engine : undefined
const browser = await launcher.launch({ channel })
console.log(`engine: ${engine} ${browser.version()}`)

const FIRST = 'Quarterly report.pdf'
const SECOND = 'Site photos'
const THIRD = '3 files' // the third delivery the core holds: it must never take a freed place

const problems = []
const rowsOf = (page) => page.$$eval('section[aria-label="Recent"] li', (lis) => lis.map((li) => li.querySelector('p')?.textContent ?? ''))

async function fresh(os) {
  const ctx = await browser.newContext({ viewport: { width: 620, height: 940 } })
  const page = await ctx.newPage()
  await page.goto(`${base}?mock=online&os=${os}`)
  await page.waitForSelector('section[aria-label="Recent"] li', { state: 'attached', timeout: 10_000 })
  return { ctx, page }
}

const hoverRow = (page, n) => page.locator('section[aria-label="Recent"] li').nth(n).hover()
const crossOf = (page, n) => page.locator('section[aria-label="Recent"] li').nth(n).getByRole('button', { name: /^Remove .* from Recent$/ })

const CASES = [
  {
    name: '× on the top row takes off only the top row',
    run: async (page) => {
      await hoverRow(page, 0)
      await crossOf(page, 0).click()
    },
    expect: [SECOND],
  },
  {
    name: '× on the second row takes off only the second row',
    run: async (page) => {
      await hoverRow(page, 1)
      await crossOf(page, 1).click()
    },
    expect: [FIRST],
  },
  {
    name: 'the × by keyboard (focus, Enter) on the top row takes off only the top row',
    run: async (page) => {
      await crossOf(page, 0).focus()
      await page.keyboard.press('Enter')
    },
    expect: [SECOND],
  },
  {
    name: 'right-click → Remove on the top row takes off only the top row',
    run: async (page) => {
      await page.locator('section[aria-label="Recent"] li').nth(0).click({ button: 'right' })
      await page.getByRole('menuitem', { name: 'Remove' }).click()
    },
    expect: [SECOND],
  },
  {
    name: 'both taken off, one after the other: no Recent section',
    run: async (page) => {
      await hoverRow(page, 0)
      await crossOf(page, 0).click()
      await page.waitForFunction(() => document.querySelectorAll('section[aria-label="Recent"] li').length === 1, null, { timeout: 3000 })
      await hoverRow(page, 0)
      await crossOf(page, 0).click()
    },
    expect: [],
  },
]

for (const os of ['mac', 'win']) {
  for (const c of CASES) {
    const { ctx, page } = await fresh(os)
    const before = await rowsOf(page)
    if (before.join('|') !== [FIRST, SECOND].join('|')) problems.push(`${os}: expected the home screen to start with ${FIRST} and ${SECOND}, got ${JSON.stringify(before)}`)
    try {
      await c.run(page)
    } catch (e) {
      // a step that couldn't be done (the row it needs is already gone) is a failed case, not a crash
      problems.push(`${os}: ${c.name}: ${String(e.message).split('\n')[0]}`)
      console.log(`✗ ${os}  ${c.name}  → could not finish the steps`)
      await ctx.close()
      continue
    }
    await page.waitForTimeout(250)
    const after = await rowsOf(page)
    const ok = after.join('|') === c.expect.join('|') && !after.includes(THIRD)
    console.log(`${ok ? '✓' : '✗'} ${os}  ${c.name}  → ${JSON.stringify(after)}`)
    if (!ok) problems.push(`${os}: ${c.name}: expected ${JSON.stringify(c.expect)}, got ${JSON.stringify(after)}`)
    await ctx.close()
  }
}

await browser.close()
if (problems.length) {
  console.error(`\n${problems.length} problem(s):\n- ${problems.join('\n- ')}`)
  process.exit(1)
}
console.log('\nRecent: taking one off takes only that one, and nothing older slides up.')
