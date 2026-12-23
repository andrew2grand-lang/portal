// A picture takes its page's place without a jump (Mission 11 §4.3, §5.4). While a photo's picture
// is being made, the drawing of a page stands there: in its tile in the send list, and on Received.
// Then, frame by frame:
//   - the place is never empty: the page stays until the picture covers it, and then it's gone, so
//     nothing shows behind a picture with see-through parts;
//   - nothing round it moves: a tile keeps its place and size, and "Received" and the lines under it
//     theirs, whatever shape the picture has; what belongs to the object, the tick on its corner and
//     the light under it, goes along with it over several frames;
//   - a picture that can't be painted leaves the page standing;
//   - with "reduce motion" on it changes at once, and nothing is empty or moves then either.
//
// Usage: node scripts/with-dev-server.mjs scripts/picture-arrives.mjs [--engine=chrome|webkit|msedge]
//   [--verbose]   (every frame of the change; about half a minute)
import { chromium, webkit } from 'playwright'

const arg = (name, fallback) => process.argv.find((a) => a.startsWith(`--${name}=`))?.slice(name.length + 3) ?? fallback
const base = process.env.PORTAL_URL ?? 'http://localhost:5180/'
const verbose = process.argv.includes('--verbose')
const engine = arg('engine', 'chromium')
const channel = engine === 'msedge' || engine === 'chrome' ? engine : undefined
const browser = await (engine === 'webkit' ? webkit : chromium).launch({ channel })
console.log(`engine: ${engine} ${browser.version()}`)

let checked = 0
const problems = []
const check = (what, ok, detail) => {
  checked++
  if (!ok) problems.push(`${what}: ${detail}`)
}

/** In the page: on every frame, each photo's place (a tile, or the object on Received): how much of
    the page and of the picture is there (0 to 1; null: not in the page at all), its box, and what
    must stay where it is */
const RECORD = () => {
  const frames = (window.__frames = [])
  const start = performance.now()
  const round = (n) => Math.round(n * 10) / 10
  const box = (el, from = { x: 0, y: 0 }) => {
    const b = el.getBoundingClientRect()
    return { x: round(b.x - from.x), y: round(b.y - from.y), w: round(b.width), h: round(b.height) }
  }
  const there = (el, place) => {
    if (!el) return null
    if (el instanceof HTMLImageElement && !(el.complete && el.naturalWidth)) return 0
    let o = 1
    for (let e = el; e !== place; e = e.parentElement) o *= Number(getComputedStyle(e).opacity)
    return Math.round(o * 100) / 100
  }
  const tick = () => {
    const at = Math.round(performance.now() - start)
    for (const place of document.querySelectorAll('[class*="tileWrap"], [class*="successFront"]')) {
      const name = place.querySelector('[aria-label]')?.getAttribute('aria-label') ?? 'Received'
      // The screen itself slides in: where things are on it is what counts
      const pane = place.closest('[class*="paneBody"]')?.getBoundingClientRect()
      const words = place.closest('[class*="paneBody"]')?.querySelectorAll('[class*="successWords"] > *') ?? []
      const badge = place.querySelector('[class*="successBadge"]')
      const b = badge && box(badge, pane)
      const glow = place.parentElement.querySelector('[class*="successGlow"]')
      const g = glow && box(glow, pane)
      frames.push({
        at,
        name,
        page: there(place.querySelector('[data-art="page"]'), place),
        picture: there(place.querySelector('img'), place),
        box: box(place, pane),
        words: [...words].map((el) => box(el, pane).y),
        tick: b && [b.x + b.w / 2, b.y + b.h / 2],
        light: g && [g.x, g.x + g.w],
      })
    }
    requestAnimationFrame(tick)
  }
  requestAnimationFrame(tick)
}

/** In the same place, to half a pixel */
const same = (a, b) => (typeof a === 'number' ? Math.abs(a - b) <= 0.5 : Object.keys(a).every((k) => same(a[k], b[k])))

/** One photo's frames, from the first in which its place is there */
const watch = (what, frames, { still, glides }) => {
  const arrives = frames.findIndex((f) => f.picture !== null)
  check(`${what}: its picture comes after the page (or this shows nothing)`, arrives > 0 && frames[0].page !== null, `it's there from the start, or never`)
  if (arrives < 1) return
  const change = frames.slice(arrives - 1)
  if (verbose) {
    let last = ''
    for (const f of change) {
      const more = f.tick && `, words at ${f.words.join(' ')}, tick at ${f.tick.map(Math.round).join(', ')}, light ${f.light.map(Math.round).join(' to ')}`
      const line = `page ${f.page ?? 'gone'}, picture ${f.picture ?? 'none'}, ${f.box.w}×${f.box.h} at ${f.box.x}, ${f.box.y}${more ?? ''}`
      if (line !== last) console.log(`  ${what}: ${String(f.at).padStart(5)} ms  ${line}`)
      last = line
    }
  }
  const covered = Math.min(...change.map((f) => 1 - (1 - (f.page ?? 0)) * (1 - (f.picture ?? 0))))
  check(`${what}: never empty while it changes`, covered >= 0.9, `only ${Math.round(covered * 100)} % of it is there in one frame`)
  const end = change.at(-1)
  check(`${what}: in the end the picture is there, and nothing behind it`, end.picture === 1 && end.page === null, `picture ${end.picture}, page ${end.page}`)
  for (const key of still) {
    const moved = change.find((f) => !same(f[key], change[0][key]))
    check(`${what}: ${key === 'box' ? 'the tile doesn’t move or change size' : 'the words under it don’t move'}`, !moved, moved && `from ${JSON.stringify(change[0][key])} to ${JSON.stringify(moved[key])}`)
  }
  if (!end.tick) return
  const [x, y] = [end.box.x + end.box.w, end.box.y + end.box.h]
  check(`${what}: the tick is on the picture's corner`, Math.abs(end.tick[0] - x) <= 3 && Math.abs(end.tick[1] - y) <= 3, `${end.tick} beside ${x}, ${y}`)
  if (!glides) return
  for (const [key, name] of [['tick', 'the tick'], ['light', 'the light under it']]) {
    const far = (a, b) => Math.hypot(a[key][0] - b[key][0], a[key][1] - b[key][1])
    const way = far(end, change[0])
    const most = Math.max(...change.slice(1).map((f, i) => far(f, change[i])))
    check(`${what}: ${name} goes along over several frames`, way < 4 || most < way * 0.7, `${Math.round(most)} of ${Math.round(way)} px in one frame`)
  }
}

for (const motion of ['no-preference', 'reduce']) {
  const tag = motion === 'reduce' ? ', with less motion' : ''
  const open = async (query) => {
    const page = await browser.newPage({ viewport: { width: 552, height: 780 }, colorScheme: 'dark', reducedMotion: motion })
    await page.addInitScript(RECORD)
    await page.goto(`${base}?${query}`)
    return page
  }

  // The send list: two photos among other files
  {
    const page = await open('mock=online&os=mac&pick=mixed')
    const add = page.getByRole('button', { name: 'Add files', exact: true }).first()
    await add.waitFor()
    await page.waitForTimeout(600)
    await add.click()
    await page.waitForTimeout(2600) // counted at 1.5 s, pictures 60 to 300 ms after
    const frames = await page.evaluate(() => window.__frames)
    const photos = [...new Set(frames.filter((f) => f.picture !== null).map((f) => f.name.split(',')[0]))]
    check(`the send list${tag}: its photos get their pictures`, photos.length === 2, photos.join(' and ') || 'none')
    for (const name of photos) watch(`${name} in the send list${tag}`, frames.filter((f) => f.name.startsWith(name)), { still: ['box'] })
    await page.close()
  }

  // Received: a photo taken lying down, and one taken upright
  for (const [got, name] of [['photo', 'a wide photo'], ['portrait', 'an upright photo']]) {
    const page = await open(`mock=done-in&os=mac&got=${got}`)
    await page.getByRole('heading', { name: 'Received' }).waitFor()
    await page.waitForTimeout(1600) // the picture comes 400 ms after the screen
    watch(`Received, ${name}${tag}`, await page.evaluate(() => window.__frames), { still: ['words'], glides: motion !== 'reduce' })
    await page.close()
  }
}

// A picture that arrives damaged: the page stays
{
  const page = await browser.newPage({ viewport: { width: 552, height: 780 }, colorScheme: 'dark' })
  await page.goto(`${base}?mock=online&os=mac&pick=mixed`)
  const add = page.getByRole('button', { name: 'Add files', exact: true }).first()
  await add.waitFor()
  await page.waitForTimeout(600)
  await page.evaluate(() => {
    const tauri = window.__TAURI_INTERNALS__
    const invoke = tauri.invoke.bind(tauri)
    tauri.invoke = (cmd, ...rest) => (cmd === 'portal_thumbnail' ? Promise.resolve('data:image/jpeg;base64,AAAA') : invoke(cmd, ...rest))
  })
  await add.click()
  await page.waitForTimeout(2600)
  await page.evaluate(RECORD)
  await page.waitForTimeout(200)
  const last = (await page.evaluate(() => window.__frames)).filter((f) => /\.(jpg|HEIC)/.test(f.name)).slice(-2)
  check('a damaged picture leaves the page standing', last.length === 2 && last.every((f) => f.page === 1 && !f.picture), JSON.stringify(last.map((f) => [f.name, f.page, f.picture])))
  await page.close()
}

await browser.close()
if (problems.length) {
  console.error(problems.map((p) => `✗ ${p}`).join('\n'))
  console.error(`${problems.length} of ${checked} checks failed`)
  process.exit(1)
}
console.log(`✓ a picture takes its page's place without a jump (${checked} checks)`)
