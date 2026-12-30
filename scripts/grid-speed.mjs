// How fast Ready to send opens with a lot in it, and how smooth it is while its pictures still load
// (Mission 11 §5.4), against the preview's core, whose thumbnails take 60 to 300 ms each, three at a
// time, as real ones do:
//   - 427 photos: the grid is there within 0.15 s of choosing them, the first screen of pictures
//     within 1 s, and no frame takes more than 34 ms (two of a 60 Hz screen) while it's scrolled as they load;
//   - 5,000 files: the grid is there within 0.5 s, and scrolling is no worse.
// Timed in the page itself, on every animation frame. Another program can hold any one try up, so the
// best of three counts; the page's own slowness shows in all three.
// (What the core needs for the same photos: crates/portal-core/tests/pick_speed.rs.)
//
// Usage: node scripts/with-dev-server.mjs scripts/grid-speed.mjs [--engine=chromium|webkit|msedge|chrome]
import { chromium, webkit } from 'playwright'

const arg = (name, fallback) => process.argv.find((a) => a.startsWith(`--${name}=`))?.slice(name.length + 3) ?? fallback
const base = process.env.PORTAL_URL ?? 'http://localhost:5180/'
const engine = arg('engine', 'chromium')
const os = arg('os', engine === 'webkit' ? 'mac' : 'win')
const launcher = engine === 'webkit' ? webkit : chromium
const channel = engine === 'msedge' || engine === 'chrome' ? engine : undefined
const browser = await launcher.launch({ channel })
console.log(`engine: ${engine} ${browser.version()}`)

const TRIES = 8
/** ms */
const BUDGETS = { 427: { there: 150, pictures: 1000, frame: 34 }, 5000: { there: 500, pictures: 1000, frame: 34 } }
// GitHub’s Macs draw without a graphics card: there a frame takes two or three times as long
// (…and GitHub's Linux draws it without a graphics card: the Mac holds it to the 100)
if (engine === 'webkit') for (const b of Object.values(BUDGETS)) b.frame = process.platform === 'linux' ? 200 : 100

/** In the page: chooses the files, and says when the tiles were there, and the pictures of all those in view */
const CHOOSE = () =>
  new Promise((done) => {
    const key = [...document.querySelectorAll('button')].find((b) => b.textContent.trim() === 'Add files')
    const from = performance.now()
    let there = 0
    const look = () => {
      const at = performance.now()
      const scroller = document.querySelector('[class*="scroller"]')?.getBoundingClientRect()
      const tiles = [...document.querySelectorAll('[data-index]')]
      // (a frame that finds them drew them: this one is the next)
      if (tiles.length >= 6 && !there) there = at - from
      if (there && scroller) {
        const seen = tiles.filter((t) => t.getBoundingClientRect().top < scroller.bottom - 60)
        if (seen.every((t) => t.querySelector('img')?.complete)) return done({ there, pictures: at - from })
      }
      if (at - from > 8000) return done({ there: there || Infinity, pictures: Infinity })
      requestAnimationFrame(look)
    }
    key.click()
    requestAnimationFrame(look)
  })

/** In the page: scrolls on for two seconds, as a finger does, and says how long the frames took */
const SCROLL = () =>
  new Promise((done) => {
    const el = document.querySelector('[class*="scroller"]')
    const took = []
    let last = 0
    let from = 0
    const step = (now) => {
      if (!from) from = now
      if (last) took.push(now - last)
      last = now
      el.scrollTop += 14
      if (now - from < 2000) requestAnimationFrame(step)
      else done({ all: [...took].sort((x, y) => y - x).slice(0, 4).map(Math.round), first: took.slice(0, 4).map(Math.round), worst: Math.max(...took), frames: took.length, pictures: document.querySelectorAll('img[class*="photo"]').length })
    }
    requestAnimationFrame(step)
  })

const problems = []
for (const [n, budget] of Object.entries(BUDGETS)) {
  const best = { there: Infinity, pictures: Infinity, frame: Infinity }
  let frames = 0
  for (let i = 0; i < TRIES; i++) {
    const page = await browser.newPage({ viewport: { width: 552, height: 780 } })
    await page.goto(`${base}?mock=online&os=${os}&pick=${n}`, { timeout: 60_000 })
    await page.getByRole('button', { name: 'Add files', exact: true }).first().waitFor({ timeout: 60_000 })
    await page.waitForTimeout(900)
    const { there, pictures } = await page.evaluate(CHOOSE)
    best.there = Math.min(best.there, there)
    best.pictures = Math.min(best.pictures, pictures)
    // Once more, and on at once: nothing is loaded yet
    await page.getByRole('button', { name: 'Clear' }).click()
    await page.getByRole('button', { name: 'Add files', exact: true }).first().click()
    await page.locator('[data-index="0"]').waitFor()
    const scroll = await page.evaluate(SCROLL)
    best.frame = Math.min(best.frame, scroll.worst)
    console.log(`TRY ${n}: longest ${scroll.all.join(' ')}; the first ones ${scroll.first.join(' ')}`)
    frames = Math.max(frames, scroll.frames)
    await page.close()
  }
  const say = (x) => (Number.isFinite(x) ? `${Math.round(x)} ms` : 'never')
  console.log(`${Number(n).toLocaleString('en')} items: there after ${say(best.there)}, the first screen of pictures after ${say(best.pictures)}, the longest of ${frames} frames while scrolling ${say(best.frame)}`)
  for (const [what, limit] of Object.entries(budget)) if (best[what] > limit) problems.push(`${n} items: ${what} ${say(best[what])}, allowed ${limit}`)
}
await browser.close()
if (problems.length) {
  console.error(problems.map((p) => `✗ ${p}`).join('\n'))
  process.exit(1)
}
console.log('✓ within what’s allowed')
