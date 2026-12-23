// The file page and the folder have an edge you can see, on a 1080p monitor too (Mission 11 §4.3).
// Every drawing of one ([data-art]) on Received, Sent and in the send list, in light and dark, at 1×,
// 1.25×, 1.5× and 2×: on each of its sides at least one whole pixel of the screen (two at 2×) stands
// out 3:1 or better from what the drawing lies on, the card or the list's tile, and isn't lost in the
// shadow and the light beside it. At 1× and 2× that's at every size it's drawn at, and the step beside
// the folder's tab too; at 1.25× and 1.5× it's the four sides, in a window of the usual size (what's
// drawn smaller in a low window can't be whole pixels at every scale).
//
// It looks at the pixels, because the stylesheet can't tell: a half-pixel line, or a whole one that
// lies across two pixels, is an edge there and a grey haze on the screen. That's how this went
// unnoticed: a Mac's screen draws half a pixel, a 1080p monitor can't. Chrome and Edge are started
// at the real scale (Windows' 125 % and 150 %): an emulated one is painted at 1× and stretched.
//
// Usage: node scripts/with-dev-server.mjs scripts/drawn-edges.mjs [--engine=chrome|webkit|msedge]
//   [--densities=1,1.25,1.5,2] [--verbose]   (about half a minute for each of them)
import { chromium, webkit } from 'playwright'

const arg = (name, fallback) => process.argv.find((a) => a.startsWith(`--${name}=`))?.slice(name.length + 3) ?? fallback
const base = process.env.PORTAL_URL ?? 'http://localhost:5180/'
const verbose = process.argv.includes('--verbose')
const engine = arg('engine', 'chromium')
const channel = engine === 'msedge' || engine === 'chrome' ? engine : undefined
// WebKit is the Mac's engine, and a Mac's screen is 1× (a monitor) or 2×: nothing in between
const densities = arg('densities', engine === 'webkit' ? '1,2' : '1,1.25,1.5,2').split(',').map(Number)
/** Against what the drawing lies on, and against the pixel right beside it (its shadow, the light) */
const LEAST = 3
const LEAST_BESIDE = 1.5

const addFiles = async (page) => {
  await page.getByRole('button', { name: 'Add files', exact: true }).first().click()
  await page.locator('[data-shows]').first().waitFor()
  await page.waitForTimeout(1800) // counted, thumbnails in
}
/** The object on Received and Sent has three sizes: the window's height decides (px) */
const HEIGHTS = [780, 620, 560]
/** What to open, how high the window is, what it lies on (a token), what has to be drawn there.
    Sent is Received's own object: at 1× and 2× only. */
const SCENES = [
  { name: 'Received', query: 'mock=done-in&got=pdf&os=mac', heights: HEIGHTS, on: '--surface-card', want: ['page'] },
  { name: 'Received', query: 'mock=done-in&got=folder&os=win', heights: HEIGHTS, on: '--surface-card', want: ['folder'] },
  { name: 'Received, asking', query: 'mock=done-first&os=win', heights: [780], on: '--surface-card', want: ['place-app_folder', 'place-numbered'], whole: true },
  { name: 'Sent', query: 'mock=done-out&got=word&os=mac', heights: [780], on: '--surface-card', want: ['page'], whole: true },
  { name: 'the send list', query: 'mock=online&pick=names&os=win', heights: [1100], on: '--ready-tile-bg', steps: addFiles, want: ['page', 'folder'] },
]

/** Its sides, from this far down (px); which way is inside has to be said */
const PLACE = (top) => [
  ['left', (top + 30) / 64, 39 / 136, 1],
  ['right', (top + 30) / 64, 97 / 136, -1],
  ['top', 44 / 136, top / 64, 1],
  ['bottom', 0.4, (top + 41) / 64, -1],
]

/** Where each kind of drawing has a side to look at: how far along it, and where its edge begins
    (both as a part of its box). Away from its corners, the fold, and the tick on Received. */
const SIDES = {
  page: [
    ['left', 0.5, 0],
    ['right', 0.45, 1],
    ['top', 0.35, 0],
    ['bottom', 0.35, 1],
  ],
  folder: [
    ['left', 0.6, 0],
    ['right', 0.6, 1],
    ['top', 0.17, 0],
    ['shoulder', 0.78, 6 / 44],
    ['bottom', 0.35, 1],
  ],
  // The folder in the pictures of where files land: 58 × 41 in the middle of its 136 × 64
  'place-app_folder': PLACE(17),
  // (its left and right side lie on the folders behind it)
  'place-numbered': PLACE(18).slice(2),
}

/** In the page: every drawing that's wholly in view, with its box, and the colour they lie on.
    An item that can't be sent is faded on purpose. */
const FIND = (on) => ({
  ground: getComputedStyle(document.documentElement).getPropertyValue(on).trim(),
  drawings: [...document.querySelectorAll('[data-art]')].flatMap((el) => {
    const b = el.getBoundingClientRect()
    if (b.width === 0 || el.closest('[data-unusable]')) return []
    const scroller = el.closest('[class*="scroller"]')?.getBoundingClientRect()
    const bottom = scroller ? scroller.bottom - 48 : innerHeight // what's below fades out
    if (b.top < (scroller?.top ?? 0) || b.bottom > bottom) return []
    return [{ kind: el.dataset.art, x: b.x, y: b.y, w: b.width, h: b.height }]
  }),
})

/** In the page too, from its own picture: for each side, the pixels across its edge, from one
    outside to two inside */
const MEASURE = async ({ src, drawings, ground, sides, dpr }) => {
  const img = new Image()
  img.src = src
  await img.decode()
  const c = document.createElement('canvas')
  c.width = img.width
  c.height = img.height
  const g = c.getContext('2d', { willReadFrequently: true })
  g.drawImage(img, 0, 0)
  const { data } = g.getImageData(0, 0, c.width, c.height)
  const lin = (v) => ((v /= 255) <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)
  const lum = (r, gr, b) => 0.2126 * lin(r) + 0.7152 * lin(gr) + 0.0722 * lin(b)
  const at = (x, y) => lum(...data.slice((y * c.width + x) * 4, (y * c.width + x) * 4 + 3))
  const ratio = (a, b) => (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05)
  const on = lum(...[1, 3, 5].map((i) => parseInt(ground.slice(i, i + 2), 16)))
  return drawings.map((d) => ({
    ...d,
    sides: (sides[d.kind] ?? []).map(([side, along, from, way]) => {
      const across = side === 'left' || side === 'right'
      const inward = way ?? (from === 1 ? -1 : 1)
      const line = Math.floor((across ? d.y + d.h * along : d.x + d.w * along) * dpr)
      const edge = (across ? d.x + d.w * from : d.y + d.h * from) * dpr
      const get = (k) => (across ? at(k, line) : at(line, k))
      const first = inward === 1 ? Math.floor(edge - 1) : Math.ceil(edge)
      const beside = get(first - inward * Math.ceil(dpr))
      return { side, seen: Array.from({ length: Math.ceil(3 * dpr) }, (_, i) => [ratio(get(first + i * inward), on), ratio(get(first + i * inward), beside)]) }
    }),
  }))
}

/** Chrome's own window, resized until its page has this size */
const resize = async (page, cdp, width, height) => {
  if (!cdp) return page.setViewportSize({ width, height })
  const { windowId } = await cdp.send('Browser.getWindowForTarget')
  for (let i = 0; i < 3; i++) {
    const { bounds } = await cdp.send('Browser.getWindowBounds', { windowId })
    const [w, h] = await page.evaluate(() => [innerWidth, innerHeight])
    if (w === width && h === height) return
    await cdp.send('Browser.setWindowBounds', { windowId, bounds: { width: bounds.width + width - w, height: bounds.height + height - h } })
    await page.waitForTimeout(80)
  }
}

let bad = 0
let looked = 0
/** The weakest edge of each drawing on each screen, for the lines at the end */
const weakest = new Map()
const look = async (page, scene, height, theme, dpr) => {
  const { ground, drawings } = await page.evaluate(FIND, scene.on)
  const label = `${scene.name}, ${theme}, ${dpr}×`
  for (const kind of scene.want) {
    if (drawings.some((d) => d.kind === kind)) continue
    bad++
    console.log(`✗ ${label}, a window ${height} high: no ${kind} is drawn`)
  }
  if (!drawings.length) return
  const src = `data:image/png;base64,${(await page.screenshot()).toString('base64')}`
  for (const d of await page.evaluate(MEASURE, { src, drawings, ground, sides: SIDES, dpr })) {
    looked++
    for (const { side, seen } of d.sides) {
      if (side === 'shoulder' && !Number.isInteger(dpr)) continue
      // The strongest whole pixels: as many as a true pixel has on this screen
      const got = seen.map(([on, beside]) => (beside >= LEAST_BESIDE ? on : 1)).sort((a, b) => b - a)[Math.floor(dpr) - 1]
      const key = `${d.kind}, ${scene.name}, ${theme}`
      const size = `${Math.round(d.w)}×${Math.round(d.h)}`
      if (!weakest.has(key) || got < weakest.get(key).got) weakest.set(key, { got, side, dpr, size })
      if (got < LEAST) bad++
      if (got < LEAST || verbose)
        console.log(`${got < LEAST ? '✗' : ' '} ${label}: the ${d.kind}'s ${side} edge (${size} at ${d.x.toFixed(2)}, ${d.y.toFixed(2)}): ${got.toFixed(2)}:1 [${seen.map(([on, beside]) => `${on.toFixed(1)}/${beside.toFixed(1)}`).join(' ')}]`)
    }
  }
}

// One browser and one page at a time: this runs beside other work on small machines
for (const dpr of densities) {
  const browser = engine === 'webkit' ? await webkit.launch() : await chromium.launch({ channel, args: [`--force-device-scale-factor=${dpr}`] })
  if (dpr === densities[0]) console.log(`engine: ${engine} ${browser.version()}`)
  const context = await browser.newContext(engine === 'webkit' ? { deviceScaleFactor: dpr, colorScheme: 'dark' } : { viewport: null, colorScheme: 'dark' })
  const page = await context.newPage()
  const cdp = engine === 'webkit' ? null : await context.newCDPSession(page)
  const whole = Number.isInteger(dpr)
  for (const scene of SCENES) {
    if (scene.whole && !whole) continue
    await resize(page, cdp, 552, scene.heights[0])
    await page.goto(`${base}?${scene.query}`)
    await page.locator('h2').first().waitFor()
    if (scene.steps) await scene.steps(page)
    else await page.waitForTimeout(1200) // the tick and the light have settled
    const real = await page.evaluate(() => devicePixelRatio)
    if (real !== dpr) throw new Error(`the screen is at ${real}×, not ${dpr}×`)
    for (const theme of ['dark', 'light']) {
      await page.emulateMedia({ colorScheme: theme })
      await page.waitForFunction((t) => document.documentElement.dataset.theme === t, theme)
      await page.waitForTimeout(300)
      for (const height of whole ? scene.heights : scene.heights.slice(0, 1)) {
        await resize(page, cdp, 552, height)
        await page.waitForTimeout(120)
        await look(page, scene, height, theme, dpr)
      }
    }
  }
  await browser.close()
}
console.log([...weakest].map(([k, v]) => `  ${k}: ${v.got.toFixed(2)}:1 at its weakest (${v.side}, ${v.size}, ${v.dpr}×)`).join('\n'))
console.log(bad ? `✗ ${bad} edges can't be seen, of ${looked} drawings looked at` : `✓ all ${looked} drawings have an edge of a true pixel, ${LEAST}:1 or better, on every side`)
process.exit(bad ? 1 : 0)
