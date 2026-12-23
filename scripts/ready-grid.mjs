// Mission 10 §10: Ready to send as a grid, against the mock core.
//
// Frame by frame (every animation frame, not still screenshots):
//   1. A tile's box is reserved from its first frame: every tile is the token's
//      size (--ready-tile-w × --ready-tile-h) in every frame, and none moves while
//      thumbnails arrive and the header's line changes ("Counting…" to "112 MB, …").
//      At 420×560 the 2 columns are there in the very first frame (not 3, then 2).
//   2. Removing a tile (the ×, or Delete on a focused tile) closes the gap: the
//      others only slide; none changes size; the grid settles in the layout a
//      fresh grid of the rest would have.
// With 500 photos:
//   3. Thumbnails are asked for only for tiles in or near the view, never more than
//      three at once, and the ones kept are bounded; the page's memory stays small;
//      no long task blocks the page while the list is scrolled from the top to the end.
// Keyboard and the ×:
//   4. Arrow keys move between tiles (one tile is in the tab order), Home and End
//      jump, Delete removes the focused tile and focus stays in the grid; the × is
//      hidden until hover or keyboard focus.
// Types without a picture (HEIC on Windows, a damaged photo, no type, a folder, a
//   shortcut) show their icon, never a blank or a broken tile.
//
// Usage: node scripts/with-dev-server.mjs scripts/ready-grid.mjs [--os=mac,win]
//   [--engine=chromium|webkit|msedge|chrome] [--themes=light,dark]
import { chromium, webkit } from 'playwright'
import { ledger } from './known-failures.mjs'

const arg = (name, fallback) => process.argv.find((a) => a.startsWith(`--${name}=`))?.slice(name.length + 3) ?? fallback
const base = process.env.PORTAL_URL ?? 'http://localhost:5180/'
const oses = arg('os', 'mac,win').split(',')
const themes = arg('themes', 'light').split(',')
const engine = arg('engine', 'chromium')
const launcher = engine === 'webkit' ? webkit : chromium
const channel = engine === 'msedge' || engine === 'chrome' ? engine : undefined
const browser = await launcher.launch({ channel })
console.log(`engine: ${engine} ${browser.version()}`)

// What fails today and is on the list (scripts/known-failures.mjs) is said and not counted
const book = ledger('ready-grid', { verbose: !!process.env.READY_VERBOSE })
const check = (where, promise, ok, detail = '') => book.run(promise, where, ok ? [] : [{ text: detail || 'it isn’t so' }])

/** Runs inside the page: every frame, the box of every tile and of the grid */
const RECORDER = () => {
  window.__tiles = []
  window.__stop = false
  const t0 = performance.now()
  const tick = () => {
    const wraps = [...document.querySelectorAll('[class*="tileWrap"]')]
    if (wraps.length) {
      window.__tiles.push({
        t: Math.round(performance.now() - t0),
        boxes: wraps.map((w) => {
          const r = w.getBoundingClientRect()
          const i = w.querySelector('[data-index]')?.getAttribute('data-index')
          return { i: Number(i), x: Math.round(r.x * 10) / 10, y: Math.round(r.y * 10) / 10, w: Math.round(r.width * 10) / 10, h: Math.round(r.height * 10) / 10 }
        }),
        photos: document.querySelectorAll('img[class*="photo"]').length,
      })
    }
    if (!window.__stop) requestAnimationFrame(tick)
  }
  requestAnimationFrame(tick)
}

const open = async (page, query) => {
  await page.goto(`${base}?${query}`)
  const add = page.getByRole('button', { name: 'Add files', exact: true }).first()
  await add.waitFor({ timeout: 15000 })
  await page.waitForTimeout(600)
  return add
}

const tokenPx = (page, name) =>
  page.evaluate((n) => parseFloat(getComputedStyle(document.documentElement).getPropertyValue(n)), name)

for (const os of oses) {
  for (const theme of themes) {
    const tag = `${os} ${theme}`
    const at = { engine: engine === 'webkit' ? 'webkit' : 'chromium', os, theme }

    // 1 and 2: the boxes, frame by frame, at the default size and at the smallest
    for (const [w, h] of [[552, 780], [420, 560]]) {
      const page = await browser.newPage({ viewport: { width: w, height: h }, colorScheme: theme })
      const add = await open(page, `mock=online&os=${os}&pick=mixed`)
      const tw = await tokenPx(page, '--ready-tile-w')
      const th = await tokenPx(page, '--ready-tile-h')
      await page.evaluate(`(${RECORDER.toString()})()`)
      await add.click()
      await page.waitForTimeout(3500) // counted at 1.5 s; thumbnails at 60 to 300 ms after
      const frames = await page.evaluate(() => window.__tiles)
      const firstWith6 = frames.findIndex((f) => f.boxes.length === 6)
      check({ ...at, size: `${w}×${h}` }, `the grid appears with all 6 tiles at once`, firstWith6 >= 0, `${frames.length} frames`)
      if (firstWith6 >= 0) {
        const grid = frames.slice(firstWith6)
        const bad = grid.filter((f) => f.boxes.some((b) => Math.abs(b.w - tw) > 0.5 || Math.abs(b.h - th) > 0.5))
        check({ ...at, size: `${w}×${h}` }, `every tile is ${tw}×${th} in every frame`, bad.length === 0, bad[0] && `t=${bad[0].t} ms ${JSON.stringify(bad[0].boxes[0])}`)
        const first = grid[0].boxes
        const moved = grid.find((f) => f.boxes.some((b, k) => Math.abs(b.x - first[k].x) > 0.5 || Math.abs(b.y - first[k].y) > 0.5))
        check({ ...at, size: `${w}×${h}` }, `no tile moves after its first frame (thumbnails and the header's line change)`, !moved, moved && `t=${moved.t} ms`)
        const cols = new Set(first.map((b) => b.x)).size
        check({ ...at, size: `${w}×${h}` }, `${w === 552 ? 3 : 2} columns from the first frame`, cols === (w === 552 ? 3 : 2), `${cols} columns`)
        const last = grid.at(-1)
        // HEIC has no thumbnail on Windows (the mock says so, as the core does): that tile keeps its icon
        const want = os === 'win' ? 1 : 2
        check({ ...at, size: `${w}×${h}` }, `the photos have their thumbnail in the end (${want})`, last.photos === want, `${last.photos} pictures`)
        check({ ...at, size: `${w}×${h}` }, `a picture arrived after the tiles did (so the test means something)`, grid[0].photos < last.photos)
      }
      await page.evaluate(() => { window.__stop = true })

      // removal: the ×, then Delete; the gap closes, nothing changes size
      await page.evaluate(`(${RECORDER.toString()})()`)
      const tile1 = page.locator('[class*="tileWrap"]').nth(1)
      await tile1.hover()
      const remove = tile1.locator('button[class*="remove"]')
      await page.waitForTimeout(250)
      const opacity = await remove.evaluate((el) => getComputedStyle(el).opacity)
      check({ ...at, size: `${w}×${h}` }, `the × shows on hover`, Number(opacity) > 0.95, `opacity ${opacity}`)
      await remove.click()
      await page.waitForTimeout(700)
      let now = await page.evaluate(() => window.__tiles.at(-1))
      check({ ...at, size: `${w}×${h}` }, `the × removes that item at once`, now.boxes.length === 5, `${now.boxes.length} tiles`)
      const slid = await page.evaluate(() => window.__tiles)
      const during = slid.filter((f) => f.boxes.length === 5)
      const resized = during.filter((f) => f.boxes.some((b) => Math.abs(b.w - tw) > 0.5 || Math.abs(b.h - th) > 0.5))
      check({ ...at, size: `${w}×${h}` }, `while the gap closes no tile changes size`, resized.length === 0)
      // The gap closes smoothly: the tile that was third slides to where the second was, over several frames
      const after = slid.filter((f) => f.boxes.length === 5)
      const xs = after.map((f) => f.boxes.find((b) => b.i === 1)?.x).filter((x) => x !== undefined)
      const distinct = new Set(xs)
      check({ ...at, size: `${w}×${h}` }, `the gap closes smoothly (a neighbour slides over several frames)`, distinct.size >= 4, `${distinct.size} different places on the way: ${[...distinct].slice(0, 6).join(', ')}`)
      const names = await page.locator('[class*="cell"] [class*="_name_"]').allTextContents()
      check({ ...at, size: `${w}×${h}` }, `the right one went`, !names.includes('IMG_2041.HEIC') && names.length === 5, names.join(', '))
      await page.evaluate(() => { window.__stop = true })
      await page.close()
    }

    // 4: keyboard
    {
      const page = await browser.newPage({ viewport: { width: 552, height: 780 }, colorScheme: theme })
      const add = await open(page, `mock=online&os=${os}&pick=mixed`)
      await add.click()
      await page.locator('[class*="tileWrap"]').nth(5).waitFor()
      await page.waitForTimeout(1800)
      const index = () => page.evaluate(() => document.activeElement?.getAttribute('data-index') ?? `(${document.activeElement?.tagName})`)
      const tabbable = await page.locator('[data-index][tabindex="0"]').count()
      check(at, `one tile is in the tab order`, tabbable === 1, `${tabbable}`)
      await page.locator('[data-index="0"]').focus()
      const seq = []
      for (const k of ['ArrowRight', 'ArrowRight', 'ArrowDown', 'ArrowLeft', 'ArrowUp', 'End', 'Home']) {
        await page.keyboard.press(k)
        seq.push(await index())
      }
      check(at, `arrow keys, Home and End move between tiles`, seq.join(',') === '1,2,5,4,1,5,0', seq.join(','))
      await page.mouse.move(2, 2)
      await page.waitForTimeout(300)
      const hidden = await page.locator('[class*="tileWrap"]').nth(3).locator('button[class*="remove"]').evaluate((el) => getComputedStyle(el).opacity)
      check(at, `the × is hidden on a tile nobody is on`, Number(hidden) < 0.05, `opacity ${hidden}`)
      await page.keyboard.press('ArrowDown')
      await page.waitForTimeout(200)
      const shown = await page.locator('[class*="tileWrap"]').nth(3).locator('button[class*="remove"]').evaluate((el) => getComputedStyle(el).opacity)
      check(at, `the × shows on keyboard focus`, Number(shown) > 0.95, `opacity ${shown}`)
      await page.keyboard.press('Delete')
      await page.waitForTimeout(500)
      check(at, `Delete removes the focused tile`, (await page.locator('[data-index]').count()) === 5)
      check(at, `focus stays in the grid, on the tile that took its place`, (await index()) === '3', await index())
      await page.locator('[data-index="4"]').focus()
      await page.keyboard.press('Delete')
      await page.waitForTimeout(500)
      check(at, `Delete on the last one moves focus back one`, (await index()) === '3', await index())
      await page.close()
    }

    // Types without a picture: the icon, never blank or broken
    {
      const page = await browser.newPage({ viewport: { width: 552, height: 780 }, colorScheme: theme })
      const add = await open(page, `mock=online&os=${os}&pick=names`)
      await add.click()
      await page.locator('[class*="tileWrap"]').nth(9).waitFor()
      await page.waitForTimeout(2600)
      const tiles = await page.evaluate(() =>
        [...document.querySelectorAll('[data-index]')].map((t) => ({
          name: t.getAttribute('aria-label'),
          shows: t.getAttribute('data-shows'),
          picture: t.hasAttribute('data-picture'),
          broken: [...t.querySelectorAll('img')].some((i) => !i.complete || i.naturalWidth === 0),
          hasIcon: !!t.querySelector('svg') || !!t.querySelector('[class*="page"]'),
          size: [t.offsetWidth, t.offsetHeight],
        })),
      )
      check(at, `no tile is broken or empty`, tiles.every((t) => !t.broken && (t.picture || t.hasIcon)), JSON.stringify(tiles.filter((t) => t.broken || (!t.picture && !t.hasIcon))))
      const by = (needle) => tiles.find((t) => t.name.includes(needle))
      check(at, `a photo has its picture`, by('A very long')?.picture === true)
      check(at, `a damaged photo keeps its image icon`, by('broken-photo')?.picture === false && by('broken-photo')?.shows === 'image')
      check(at, `a RAW photo keeps its icon`, by('DSC_0044')?.picture === false)
      check(at, `HEIC ${os === 'win' ? 'on Windows has no picture, an icon' : 'on a Mac has its picture'}`, by('IMG_2041')?.picture === (os !== 'win'))
      check(at, `a folder shows a folder`, by('Site photos')?.shows === 'folder')
      check(at, `a file with no type is a plain page`, by('Makefile')?.shows === 'page')
      check(at, `all tiles are one size`, new Set(tiles.map((t) => t.size.join('×'))).size === 1)
      await page.close()
    }

    // 3: 500 photos
    {
      const page = await browser.newPage({ viewport: { width: 552, height: 780 }, colorScheme: theme })
      await page.addInitScript(() => {
        window.__long = []
        new PerformanceObserver((l) => l.getEntries().forEach((e) => window.__long.push([Math.round(e.startTime), Math.round(e.duration)]))).observe({ type: 'longtask', buffered: true })
      })
      const add = await open(page, `mock=online&os=${os}&pick=many`)
      // count what the grid asks the core for, and how many at once
      await page.evaluate(() => {
        const ti = window.__TAURI_INTERNALS__
        const real = ti.invoke.bind(ti)
        window.__asked = { thumbs: 0, inFlight: 0, peak: 0, paths: new Set() }
        ti.invoke = (cmd, args, opts) => {
          if (cmd !== 'portal_thumbnail') return real(cmd, args, opts)
          const a = window.__asked
          a.thumbs++
          a.paths.add(args.path)
          a.peak = Math.max(a.peak, ++a.inFlight)
          const done = () => a.inFlight--
          return real(cmd, args, opts).then((v) => (done(), v), (e) => (done(), Promise.reject(e)))
        }
      })
      const heap = () => page.evaluate(() => (performance.memory ? performance.memory.usedJSHeapSize : 0))
      const before = await heap()
      const clickedAt = await page.evaluate(() => performance.now())
      await add.click()
      await page.locator('[class*="tileWrap"]').nth(499).waitFor({ timeout: 20000 })
      await page.waitForTimeout(3500)
      const first = await page.evaluate(() => ({ asked: window.__asked.thumbs, imgs: document.querySelectorAll('img[class*="photo"]').length, tiles: document.querySelectorAll('[data-index]').length }))
      check(at, `500 tiles in the grid`, first.tiles === 500, `${first.tiles}`)
      check(at, `at first only the tiles in view ask for a thumbnail`, first.asked > 0 && first.asked <= 40, `${first.asked} asked`)
      // scroll the whole list, the way a wheel does, a row at a time
      const scroller = page.locator('[class*="scroller"]').first()
      const scrollFrom = await page.evaluate(() => performance.now())
      const total = await scroller.evaluate((el) => el.scrollHeight - el.clientHeight)
      const t0 = Date.now()
      for (let y = 0; y <= total + 400; y += 160) {
        await scroller.evaluate((el, top) => el.scrollTo({ top }), y)
        await page.waitForTimeout(40)
      }
      await page.waitForTimeout(1500)
      const end = await page.evaluate(() => ({
        asked: window.__asked.thumbs,
        distinct: window.__asked.paths.size,
        peak: window.__asked.peak,
        imgs: document.querySelectorAll('img[class*="photo"]').length,
        long: window.__long,
        dom: document.querySelectorAll('*').length,
      }))
      const after = await heap()
      const took = Date.now() - t0
      check(at, `never more than 3 thumbnails at once`, end.peak <= 3, `peak ${end.peak}`)
      check(at, `scrolling to the end asked for the tiles it passed, each once`, end.asked === end.distinct && end.distinct <= 500, `${end.asked} asked, ${end.distinct} different`)
      check(at, `the pictures kept are bounded (not 500 in the page)`, end.imgs <= 220, `${end.imgs} pictures in the page`)
      // Long tasks (over 50 ms): while the 500 tiles first appear and are counted, and while scrolling
      const adding = end.long.filter(([at]) => at >= clickedAt && at < scrollFrom).map(([, ms]) => ms)
      const scrolling = end.long.filter(([at]) => at >= scrollFrom).map(([, ms]) => ms)
      const worst = Math.max(0, ...scrolling)
      check(at, `scrolling 500 photos never blocks the page (no task over 100 ms)`, worst < 100, `${scrolling.length} long tasks, the worst ${worst} ms, over ${took} ms`)
      check(at, `adding 500 photos blocks the page for under half a second at a time (dev build, one-off)`, Math.max(0, ...adding) < 500, adding.join(', ') + ' ms')
      if (before && after) check(at, `the page's memory stays small`, after - before < 60 * 1024 * 1024, `${Math.round((after - before) / 1048576)} MB more JS heap`)
      console.log(`  500 photos · ${tag}: ${end.asked} thumbnails asked for, peak ${end.peak} at once, ${end.imgs} pictures in the page, ${end.dom} DOM nodes, long tasks while adding ${adding.join('/') || 'none'} ms and while scrolling ${scrolling.join('/') || 'none'} ms (dev build), heap +${Math.round((after - before) / 1048576)} MB`)
      await page.close()
    }
  }
}
await browser.close()
process.exit(book.done() ? 1 : 0)
