// The Ithmo tile and its rings are one rigid unit (the owner's report on 0.6.0-beta.4: moving
// the window, the logo sat off-centre in its rings). Measures every cluster the app draws, with
// the breathing animation stopped, at four pixel densities and many window sizes, and checks:
//   - every ring has the tile's centre, exactly;
//   - the tile's middle is its box's middle, with rings and without: a card lays the box out, so a
//     tile off its own middle sits off-centre on the card (Mission 11 §10: a tile without rings sat
//     up to 10 px too far right, pushed by its glow, and nothing here looked at one);
//   - every size and offset inside the cluster is a whole, even number of pixels, so the centres
//     land on pixel boundaries and nothing is left to be rounded differently by a layer;
//   - the cluster's box is the outermost ring (or the tile), so it takes exactly its room;
//   - waiting and looking there are three rings, never one, at any size (Mission 12, item 1), and on
//     the waiting card none is cut off.
// This proves the geometry. How the Mac web view paints it while the window moves is the owner's
// last check (docs/MANUAL-TESTS.md).
//
// Usage: node scripts/with-dev-server.mjs scripts/tile-rings.mjs [--engine=chrome|webkit|msedge]
import { chromium, webkit } from 'playwright'

const arg = (name, fallback) => process.argv.find((a) => a.startsWith(`--${name}=`))?.slice(name.length + 3) ?? fallback
const base = process.env.PORTAL_URL ?? 'http://localhost:5180/'
const engine = arg('engine', 'chromium')
const launcher = engine === 'webkit' ? webkit : chromium
const channel = engine === 'msedge' || engine === 'chrome' ? engine : undefined
const browser = await launcher.launch({ channel })
console.log(`engine: ${engine} ${browser.version()}`)

// the scenes that draw a cluster: waiting (every computer asleep, with and without files on the list),
// looking, the welcome
const SCENES = [
  ['waiting', '?mock=offline&os=mac&devices=2&away=1'],
  ['waiting with files', '?mock=offline&os=mac&pick=mixed', (page) => page.getByRole('button', { name: 'Add files', exact: true }).first().click()],
  ['looking', '?mock=searching&os=mac'],
  ['welcome', '?mock=first-run&os=mac'],
]

/** In the page: one entry per cluster on screen */
function measure() {
  document.getAnimations().forEach((a) => a.cancel())
  const r = (el) => el.getBoundingClientRect()
  // from the tile, not from its rings: a tile without rings is one too
  return [...document.querySelectorAll('[data-tile]')]
    .map((tile) => {
      const root = tile.parentElement
      const rb = r(root)
      const tb = r(tile)
      const rings = [...root.querySelectorAll('[class*="_ring_"]')].map((e) => r(e))
      const cx = (b) => b.left + b.width / 2
      const cy = (b) => b.top + b.height / 2
      const parts = [
        { what: 'the tile', b: tb },
        ...rings.map((b, i) => ({ what: `ring ${i + 1}`, b })),
      ]
      return {
        box: [rb.width, rb.height],
        // how far the tile's middle is from its box's, right and down
        middle: [cx(tb) - cx(rb), cy(tb) - cy(rb)],
        off: Math.max(0, ...rings.map((b) => Math.hypot(cx(b) - cx(tb), cy(b) - cy(tb)))),
        // sizes and offsets from the cluster's own corner, which is what a layer is placed by
        fractional: parts.flatMap(({ what, b }) =>
          [b.width, b.height, b.left - rb.left, b.top - rb.top].some((v) => Math.abs(v - Math.round(v)) > 0.01) ? [what] : [],
        ),
        odd: parts.flatMap(({ what, b }) => (Math.round(b.width) % 2 || Math.round(b.height) % 2 ? [what] : [])),
        boxIsOutermost: Math.abs(rb.width - Math.max(tb.width, ...rings.map((b) => b.width))) < 0.01,
        rings: rings.length,
        tile: tb.width,
        // (the looking screen's rings fade out at their edges on purpose)
        cut: (() => {
          const card = tile.closest('[class*="waitCard"]')
          return card ? Math.round(Math.max(0, r(card).top - rb.top, rb.bottom - r(card).bottom, r(card).left - rb.left)) : 0
        })(),
      }
    })
}

/** In the page: hears of the waiting card's new size right after the card itself, in the same frame and before it's
    painted, and writes down where a ring is cut off then. (The window that's snapped or put back jumps far) */
function watchPainted() {
  window.__cut = []
  const card = document.querySelector('[class*="waitCard"]')
  if (!card) return
  new ResizeObserver(() => {
    const [c, box] = [card, card.querySelector('[data-tile]').parentElement].map((el) => el.getBoundingClientRect())
    const by = Math.round(Math.max(c.top - box.top, box.bottom - c.bottom, c.left - box.left))
    if (by > 0) window.__cut.push(`${innerWidth}×${innerHeight}: ${by} px`)
  }).observe(card)
}

const bad = new Map()
let clusters = 0
const seen = new Set()
const note = (why, at) => bad.set(why, [...(bad.get(why) ?? []), at])
async function check(page, scene, dpr) {
  const { width, height } = page.viewportSize()
  for (const c of await page.evaluate(measure)) {
    clusters++
    seen.add(c.rings)
    const at = `${scene} ${width}×${height} @${dpr}x (tile ${c.tile}, ${c.rings} ring${c.rings === 1 ? '' : 's'})`
    if (c.off > 0.01) note('a ring is off the tile’s centre', at)
    if (c.middle.some((v) => Math.abs(v) > 0.01))
      note('the tile is off its box’s middle', `${at}: ${c.middle.map((v) => Math.round(v * 10) / 10).join(' px right, ')} px down`)
    if (c.fractional.length) note(`a part is not on whole pixels (${[...new Set(c.fractional)].join(', ')})`, at)
    if (c.odd.length) note(`a part has an odd size (${[...new Set(c.odd)].join(', ')})`, at)
    if (scene !== 'welcome' && c.rings !== 3) note('fewer than three rings', at)
    if (c.cut) note('a ring is cut off at the card’s edge', `${at}: ${c.cut} px`)
    if (!c.boxIsOutermost) note('the box is not the outermost ring', at)
  }
}

for (const dpr of [1, 1.25, 1.5, 2]) {
  const ctx = await browser.newContext({ deviceScaleFactor: dpr, viewport: { width: 552, height: 780 } })
  const page = await ctx.newPage()
  for (const [scene, query, act] of SCENES) {
    await page.goto(`${base}${query}`)
    await act?.(page)
    await page.waitForSelector('[data-tile]', { state: 'attached', timeout: 8000 })
    await page.waitForTimeout(900)
    await page.evaluate(watchPainted)
    // sizes: widths from the minimum, heights through the card's three steps and the welcome's two
    for (let w = 420; w <= 700; w += 31) {
      for (let h = 560; h <= 900; h += 17) {
        await page.setViewportSize({ width: w, height: h })
        // (what the last frame has painted, not what the next one will)
        await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))))
        await check(page, scene, dpr)
      }
    }
    for (const at of await page.evaluate(() => window.__cut)) note('a ring is cut off for a frame, on the way to another size', `${scene} ${at} @${dpr}x`)
  }
  await ctx.close()
}
await browser.close()

// every form it's drawn in was really there to measure (a check that finds nothing passes too easily)
for (const n of [2, 3]) if (!seen.has(n)) note('never on screen, so never checked', `a tile with ${n} rings`)

console.log(`${clusters} clusters measured`)
if (bad.size === 0) {
  console.log('✓ the tile and its rings are one rigid unit: shared centre, whole even pixels, at every size and density')
} else {
  for (const [why, ats] of bad) console.log(`✗ ${why}: ${ats.length} times, e.g. ${ats.slice(0, 3).join('; ')}`)
  process.exit(1)
}
