// What the Received screen's keys do and say, pressed in the browser preview (Mission 11 §4, §8.2):
//   - three keys on one line, in the smallest window too, and the picture opens the file;
//   - Copy answers on the key itself: "Copied" with a tick for a moment, and the key doesn't
//     change its width; then it's "Copy" again;
//   - what isn't there any more is said on this screen, near the key, not in the window's foot;
//   - the same with some of it gone: the rest is copied, and it says so;
//   - which names were taken is one press away, in a card that Esc closes;
//   - more than fifty at once: loose or together, there and back, and every time from now on;
//   - the first delivery ever: where files go, with the path of what's chosen.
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
async function received(os, theme, { query, mock = 'done-in', size = { width: 552, height: 780 } }) {
  const ctx = await browser.newContext({ viewport: size, colorScheme: theme })
  const page = await ctx.newPage()
  await page.goto(`${base}?mock=${mock}&os=${os}&theme=${theme}${query}`)
  await page.getByRole('heading', { name: 'Received' }).waitFor({ timeout: 60_000 })
  await page.waitForTimeout(700) // the screen's own entrance
  return { ctx, page }
}

const copyKey = (page) => page.getByRole('button', { name: /^(Copy|Copied)$/ })
const width = async (page) => (await copyKey(page).boundingBox()).width
/** What a line on the screen says, and how far under the key's top it is (above it: negative) */
const line = (page, text) => page.getByText(text, { exact: true })

/** What the window has asked for since, by its name: ["portal_open_file"] */
const asked = (page) => page.evaluate(() => window.__mock.calls.splice(0).map((c) => [c.cmd, JSON.stringify(c.args)]))
const SMALLEST = { width: 420, height: 560 }

/** Three keys, of one size, on one line */
const threeKeys = async (page, no) => {
  const boxes = await Promise.all((await page.getByRole('button', { name: /^(Done|Copy|Open|Show in .*)$/ }).all()).map((b) => b.boundingBox()))
  const tall = boxes.map((b) => Math.round(b.height))
  if (boxes.length !== 3) no(`there are ${boxes.length}`)
  if (new Set(tall).size !== 1) no(`they are ${tall.join(', ')} px high`)
  if (new Set(boxes.map((b) => Math.round(b.y))).size !== 1) no('they don’t stand on one line')
}
/** Is this picture the chosen one? */
const chosen = (page, name) => page.getByRole('radio', { name, exact: true, checked: true }).waitFor({ timeout: 1500 })
const says = (page, text) => page.getByText(text).first().waitFor({ timeout: 1500 })
/** The person's words, not the browser's */
const attempt = async (no, steps) => {
  try {
    await steps()
  } catch (e) {
    no(String(e).split('\n')[0])
  }
}

const CASES = [
  { name: 'three keys of one size on one line', query: '', run: threeKeys },
  { name: 'three keys of one size on one line, in the smallest window', query: '&got=pdf', size: SMALLEST, run: threeKeys },
  { name: 'three keys of one size on one line, in the smallest window with a question', mock: 'done-many', query: '', size: SMALLEST, run: threeKeys },
  {
    name: 'the picture opens the file, by the mouse and by Enter',
    query: '&got=pdf',
    run: async (page, no) => {
      const picture = page.getByRole('button', { name: /^Open The_Big_Kitchen/ })
      if ((await picture.getAttribute('title')) !== 'Open') no('it doesn’t say “Open” under the pointer')
      for (const how of ['click', 'Enter']) {
        await asked(page)
        await (how === 'click' ? picture.click() : picture.press('Enter'))
        await page.waitForTimeout(80)
        const opened = (await asked(page)).filter(([cmd]) => cmd === 'portal_open_file')
        if (opened.length !== 1) no(`${how}: it asked for ${opened.length} files`)
        else if (!opened[0][1].includes('The_Big_Kitchen')) no(`${how}: it opened ${opened[0][1]}`)
      }
    },
  },
  {
    name: 'a folder’s picture is only a picture',
    query: '&got=folder',
    run: async (page, no) => {
      if (await page.getByRole('button', { name: /^Open/ }).count()) no('there’s something to open')
    },
  },
  {
    name: 'the names that were taken stand in a card, and Esc closes only that',
    query: '&got=three&taken=3',
    run: (page, no) =>
      attempt(no, async () => {
        await says(page, '3 names were taken')
        const show = page.getByRole('button', { name: 'Show the names that were taken' })
        await show.click()
        const card = page.getByRole('dialog', { name: '3 names were taken' })
        await card.getByText('saved as “Notes (2).txt”').waitFor({ timeout: 1000 })
        await page.keyboard.press('Escape')
        await card.waitFor({ state: 'detached', timeout: 1000 })
        await page.getByRole('heading', { name: 'Received' }).waitFor({ timeout: 500 })
        if (!(await show.evaluate((el) => el === document.activeElement))) no('the focus isn’t back where it was')
      }),
  },
  {
    name: 'more than fifty: together and back again, and everything says where they are',
    mock: 'done-many',
    query: '',
    run: (page, no) =>
      attempt(no, async () => {
        await chosen(page, 'Leave them loose')
        for (let twice = 0; twice < 2; twice++) {
          await page.getByRole('radio', { name: 'Keep them together' }).click()
          await chosen(page, 'Keep them together')
          await says(page, /saved in [Ss]am[\\/]Downloads[\\/]From .+, 22 Dec/)
          await page.getByRole('radio', { name: 'Leave them loose' }).click()
          await chosen(page, 'Leave them loose')
          await says(page, /saved in [Ss]am[\\/]Downloads$/)
        }
        // By the keys too
        await page.keyboard.press('ArrowRight')
        await chosen(page, 'Keep them together')
      }),
  },
  {
    name: 'more than fifty: “Do this whenever…” remembers the picture that’s chosen, and follows it',
    mock: 'done-many',
    query: '',
    run: (page, no) =>
      attempt(no, async () => {
        const tick = async (on) => {
          await page.getByRole('checkbox', { name: 'Do this whenever more than 50 arrive' }).click()
          await page.getByRole('checkbox', { name: 'Do this whenever more than 50 arrive', checked: on }).waitFor({ timeout: 1500 })
        }
        const saved = async () => (await asked(page)).filter(([cmd]) => cmd === 'portal_save_settings').map(([, args]) => JSON.parse(args).patch.many)
        await page.getByRole('radio', { name: 'Keep them together' }).click()
        await chosen(page, 'Keep them together')
        if ((await saved()).length) no('it’s remembered without being asked')
        await tick(true)
        await page.getByRole('radio', { name: 'Leave them loose' }).click()
        await chosen(page, 'Leave them loose')
        await tick(false)
        await tick(true)
        const what = (await saved()).join(', ')
        if (what !== 'folder, ask, loose') no(`it saved: ${what}`)
      }),
  },
  {
    name: 'the first delivery: what’s pressed is the setting, and its path is there',
    mock: 'done-first',
    query: '',
    run: (page, no) =>
      attempt(no, async () => {
        await chosen(page, 'Downloads')
        await says(page, /They go to [Ss]am[\\/]Downloads\. You can change it in Settings\./)
        await page.getByRole('radio', { name: 'Ithmo folder' }).click()
        await says(page, /They go to Downloads[\\/]Ithmo\./)
        await says(page, /saved in Downloads[\\/]Ithmo$/)
        await page.getByRole('radio', { name: 'New folder each time' }).click()
        await says(page, /They go to a new folder in [Ss]am[\\/]Downloads\./)
        await page.getByRole('radio', { name: 'Downloads', exact: true }).click()
        await says(page, /saved in [Ss]am[\\/]Downloads$/)
        // Its picture still opens it, where it is now
        await page.waitForTimeout(200)
        await asked(page)
        await page.getByRole('button', { name: 'Open Proposal.docx' }).click()
        await page.waitForTimeout(80)
        if (!(await asked(page)).some(([cmd, args]) => cmd === 'portal_open_file' && /Downloads.{1,2}Proposal\.docx/.test(args))) no('the picture opens another file, or none')
      }),
  },
  {
    name: 'Copy says “Copied” on the key, at the same width, for a moment',
    query: '',
    run: async (page, no) => {
      // (timed in the page itself: a busy computer hears of it late)
      const seen = await copyKey(page).evaluate(
        (key) =>
          new Promise((done) => {
            const of = () => ({ at: performance.now(), said: key.getAttribute('aria-label') ?? key.innerText.trim(), wide: key.getBoundingClientRect().width, icons: [...key.querySelectorAll('svg')].filter((x) => x.checkVisibility({ opacityProperty: true })).length })
            const all = [of()]
            const look = () => {
              const now = of()
              if (now.said !== all.at(-1).said) all.push(now)
              if (all.length === 3 || now.at - all[0].at > 5000) done(all)
              else requestAnimationFrame(look)
            }
            requestAnimationFrame(look)
            key.click()
          }),
      )
      const [before, during, after] = seen
      if (!during || !/Copied/.test(during.said)) return no(`the key never said “Copied”: ${seen.map((x) => x.said).join(', ')}`)
      if (!after) return no('it never went back to “Copy”')
      if (Math.abs(during.wide - before.wide) > 0.5) no(`the key’s width went from ${before.wide} to ${during.wide} px`)
      if (during.icons !== 1) no(`${during.icons} icons on the key`)
      const stayed = Math.round(after.at - during.at)
      if (stayed < 1200 || stayed > 2200) no(`it said so for ${stayed} ms, not about 1.5 s`)
      if (Math.abs(after.wide - before.wide) > 0.5) no('the key isn’t as wide as before')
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

// (the four looks side by side: each has its own pages)
await Promise.all(
  ['mac', 'win'].flatMap((os) =>
    ['light', 'dark'].map(async (theme) => {
      for (const c of CASES) {
        const { ctx, page } = await received(os, theme, c)
        checked++
        await c.run(page, (why) => problems.push(`${os} ${theme}: ${c.name}: ${why}`))
        await ctx.close()
      }
    }),
  ),
)

await browser.close()
if (problems.length) {
  console.error(problems.map((p) => `✗ ${p}`).join('\n'))
  process.exit(1)
}
console.log(`✓ ${checked} cases on the Received screen`)
