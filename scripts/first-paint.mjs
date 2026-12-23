// Opening Ithmo never flashes: on a dark computer nothing white or blue shows before the app does,
// and on a light one nothing dark (Mission 11 §10). The app is held back for a moment, so what shows
// before it runs can be looked at; then it's let go, and picture after picture is taken until it
// stands still. Looks at real pixels: the colour most of the picture has is its ground.
//
// Before this check, a dark computer saw the dark ground for one frame, then the light page
// (`body`'s own colour), then a slow fade back to dark once the app had loaded and set its theme.
//
// Usage: node scripts/with-dev-server.mjs scripts/first-paint.mjs [--engine=chrome|webkit|msedge]
// On a built page (its stylesheet is linked there, so even the time before any script runs can be
// looked at; Chrome or Edge): npm run build, serve dist/, then PORTAL_URL=<its address> … --built
import { chromium, webkit } from 'playwright'

const arg = (name, fallback) => process.argv.find((a) => a.startsWith(`--${name}=`))?.slice(name.length + 3) ?? fallback
const base = process.env.PORTAL_URL ?? 'http://localhost:5180/'
const built = process.argv.includes('--built')
const engine = arg('engine', 'chromium')
const launcher = engine === 'webkit' ? webkit : chromium
const channel = engine === 'msedge' || engine === 'chrome' ? engine : undefined
const browser = await launcher.launch({ channel })
console.log(`engine: ${engine} ${browser.version()}${built ? ', the built page' : ''}`)

const NOTICE = { width: 300, height: 64 }
/** what opens, the computer's appearance, and the ground it must have all along */
const CASES = built
  ? [
      ['the page', '', 'dark', 'dark'],
      ['the page', '', 'light', 'light'],
      // (with a theme of its own it can't know before a script has read its address, but its window
      // isn't shown until the page has loaded: overlay.rs)
      ['the corner notice', '?view=overlay', 'dark', 'dark', NOTICE],
    ]
  : [
      ['the welcome', '?mock=first-run&os=mac', 'dark', 'dark'],
      ['the window', '?mock=online&os=win', 'dark', 'dark'],
      ['the window that asks', '?mock=offer-in&os=mac&view=accept', 'dark', 'dark', { width: 440, height: 560 }],
      // (a mock too, though it needs none: WebKit takes no picture of a page that hasn't loaded, and
      // without one the app held back is the last thing this page is waiting for)
      ['the corner notice', '?mock=first-run&view=overlay&app=Tor%20Browser', 'dark', 'dark', NOTICE],
      ['the corner notice, Ithmo set to dark on a light computer', '?mock=first-run&view=overlay&app=Tor%20Browser&theme=dark', 'light', 'dark', NOTICE],
      ['the welcome', '?mock=first-run&os=mac', 'light', 'light'],
      ['the window', '?mock=online&os=win', 'light', 'light'],
    ]

/** A page of its own to read pictures with */
const reader = await browser.newPage()
/** The middle value of each channel over the whole picture: its ground, whatever is written on it */
const ground = async (png) =>
  reader.evaluate(async (src) => {
    const img = new Image()
    img.src = src
    await img.decode()
    const c = document.createElement('canvas')
    c.width = img.width
    c.height = img.height
    const g = c.getContext('2d')
    g.drawImage(img, 0, 0)
    const { data } = g.getImageData(0, 0, c.width, c.height)
    return [0, 1, 2].map((ch) => {
      const count = new Uint32Array(256)
      for (let i = ch; i < data.length; i += 4) count[data[i]]++
      let left = data.length / 8
      let v = 0
      while (left > count[v]) left -= count[v++]
      return v
    })
  }, `data:image/png;base64,${png.toString('base64')}`)

const hex = (c) => `#${c.map((v) => v.toString(16).padStart(2, '0')).join('')}`
/** Dark: nearly black and without a tint. Light: nearly white (its faint lilac is the design's). */
const fits = (c, want) => (want === 'dark' ? Math.max(...c) <= 0x22 && Math.max(...c) - Math.min(...c) <= 8 : Math.min(...c) >= 0xd8)

let bad = 0
for (const [what, query, computer, want, viewport = { width: 552, height: 780 }] of CASES) {
  const page = await browser.newPage({ viewport, colorScheme: computer })
  const label = `${what} (${computer} computer)`
  try {
    let letGo
    const held = new Promise((r) => (letGo = r))
    // dev: the app itself, once main.tsx has brought the styles in. Built: every script
    await page.route(built ? /\.js(\?|$)/ : /\/src\/App\.tsx/, async (route) => {
      await held
      await route.continue()
    })
    await page.goto(`${base}${query}`, { waitUntil: 'commit' })
    await page.waitForFunction(() => getComputedStyle(document.documentElement).getPropertyValue('--window-first-paint').trim(), null, { timeout: 15000 })
    await page.waitForTimeout(150)
    const grounds = [['before the app runs', await ground(await page.screenshot())]]
    letGo()
    // until the app is there, however long that takes here, and then the time a fade would take
    const from = Date.now()
    let there = 0
    while (!there || Date.now() - there < 1200) {
      const png = await page.screenshot()
      grounds.push([`${Date.now() - from} ms after it started`, await ground(png)])
      if (!there && (await page.evaluate(() => document.getElementById('root')?.childElementCount))) there = Date.now()
      if (!there && Date.now() - from > 20000) throw new Error('the app never came')
    }
    const wrong = grounds.filter(([, c]) => !fits(c, want))
    if (wrong.length) {
      bad++
      const some = wrong.length > 3 ? [wrong[0], wrong[Math.floor(wrong.length / 2)], wrong.at(-1)] : wrong
      console.log(`✗ ${label}: ${wrong.length} of ${grounds.length} pictures have the wrong ground: ${some.map(([when, c]) => `${hex(c)} ${when}`).join('; ')}`)
    } else console.log(`✓ ${label}: ${hex(grounds[0][1])} before the app runs, ${hex(grounds.at(-1)[1])} after; ${grounds.length} pictures`)
  } catch (e) {
    bad++
    console.log(`✗ ${label}: ${String(e).split('\n')[0]}`)
  } finally {
    await page.close()
  }
}
await browser.close()
console.log(bad ? `\n${bad} of ${CASES.length} flash while they open` : '\nnothing flashes while it opens')
process.exit(bad ? 1 : 0)
