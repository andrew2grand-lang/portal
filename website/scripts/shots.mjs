// Screenshots of the site: the home page at desktop (1440 wide) and phone
// (390 wide), full length, with both live windows painted; then the hero
// mid-demo (a transfer running, the Shelf open), and the FAQ and changelog.
//
// Usage: npm run dev (or npm run preview), then
//   node scripts/shots.mjs [--url=http://localhost:5190] [--out=shots] [--only=home,demo,pages] [--font=inter]
// Uses the installed Google Chrome.
import { mkdirSync } from 'node:fs'
import { chromium } from 'playwright'

const arg = (name, fallback) => process.argv.find((a) => a.startsWith(`--${name}=`))?.slice(name.length + 3) ?? fallback
const base = arg('url', 'http://localhost:5190').replace(/\/$/, '')
const out = arg('out', 'shots')
const only = arg('only', 'home,demo,pages').split(',')
const font = arg('font', '')
const q = font ? `?font=${font}` : ''
const tag = font ? `-${font}` : ''
mkdirSync(out, { recursive: true })

const browser = await chromium.launch({ channel: 'chrome' })
const VIEWS = { desktop: { width: 1440, height: 900, deviceScaleFactor: 1 }, phone: { width: 390, height: 844, deviceScaleFactor: 2, isMobile: true, hasTouch: true } }

async function open(view, path) {
  const ctx = await browser.newContext({ viewport: { width: VIEWS[view].width, height: VIEWS[view].height }, deviceScaleFactor: VIEWS[view].deviceScaleFactor, isMobile: VIEWS[view].isMobile, hasTouch: VIEWS[view].hasTouch })
  const page = await ctx.newPage()
  page.on('pageerror', (e) => console.error(`[${view} ${path}] page error:`, e.message))
  page.on('console', (m) => m.type() === 'error' && console.error(`[${view} ${path}] console:`, m.text()))
  await page.goto(`${base}${path}${q}`, { waitUntil: 'load' })
  return { ctx, page }
}

/** Both windows painted (or 12 s, whichever first) */
async function heroReady(page) {
  await page.waitForFunction(() => document.querySelectorAll('.os-window[data-ready]').length === 2, null, { timeout: 12_000 }).catch(() => console.error('hero not ready'))
  await page.waitForTimeout(700)
}

const frame = (page, os) => page.frames().find((f) => f.url().includes(`os=${os}`))

if (only.includes('home')) {
  for (const view of Object.keys(VIEWS)) {
    const { ctx, page } = await open(view, '/')
    await heroReady(page)
    await page.screenshot({ path: `${out}/home-${view}${tag}.png`, fullPage: true })
    await page.screenshot({ path: `${out}/home-${view}-fold${tag}.png` })
    console.log(`${out}/home-${view}${tag}.png`)
    await ctx.close()
  }
}

/** A press inside an iframe. (Playwright's pointer misses inside a scaled
    iframe; a person's tap doesn't.) */
const press = (fr, text) =>
  fr.evaluate((t) => {
    const b = [...document.querySelectorAll('button, [role="radio"]')].filter((x) => x.textContent?.trim().startsWith(t) && !x.disabled).at(-1)
    b?.click()
    return !!b
  }, text)

/** The hero and a margin around it, as it sits in the window (a
    full-page capture would reset the phone's swipe position) */
async function shootHero(page, path) {
  await page.locator('.hero').evaluate((el) => el.scrollIntoView({ block: 'center' }))
  await page.waitForTimeout(200)
  const box = await page.locator('.hero').boundingBox()
  const y = Math.max(0, box.y - 24)
  await page.screenshot({ path, clip: { x: 0, y, width: page.viewportSize().width, height: Math.min(page.viewportSize().height - y, box.height + 48) } })
  console.log(path)
}

if (only.includes('demo')) {
  for (const view of Object.keys(VIEWS)) {
    const { ctx, page } = await open(view, '/')
    await page.setViewportSize({ width: VIEWS[view].width, height: view === 'phone' ? 900 : 1100 })
    await heroReady(page)
    await page.locator('.hero').evaluate((el) => el.scrollIntoView({ block: 'center' }))
    const mac = frame(page, 'mac')
    const win = frame(page, 'win')
    // Add files → (a moment of counting) → Send
    await press(mac, 'Add files')
    await page.waitForTimeout(2200)
    await press(mac, 'Send')
    await page.waitForTimeout(view === 'phone' ? 4500 : 3500)
    await shootHero(page, `${out}/demo-sending-${view}${tag}.png`)
    await page.waitForTimeout(9000)
    await shootHero(page, `${out}/demo-landed-${view}${tag}.png`)
    // The Shelf on the PC, Clipboard on the Mac
    await press(win, 'Shelf')
    await press(mac, 'Clipboard')
    await page.waitForTimeout(800)
    await shootHero(page, `${out}/demo-shelf-clipboard-${view}${tag}.png`)
    await ctx.close()
  }
}

if (only.includes('pages')) {
  for (const path of ['/faq/', '/changelog/']) {
    for (const view of Object.keys(VIEWS)) {
      const { ctx, page } = await open(view, path)
      await page.waitForTimeout(400)
      const name = path.replaceAll('/', '')
      await page.screenshot({ path: `${out}/${name}-${view}${tag}.png`, fullPage: true })
      console.log(`${out}/${name}-${view}${tag}.png`)
      await ctx.close()
    }
  }
}

await browser.close()
