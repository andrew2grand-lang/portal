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
//   3. Only the tiles in view exist, and two rows beside them (Mission 11 §5.4), from the top to
//      the end; thumbnails are asked for only for those, never more than three at once, and the
//      ones kept are bounded; the page's memory stays small; no long task blocks the page while
//      the list is scrolled. (How fast it opens: grid-speed.mjs.)
// Keyboard and the ×:
//   4. Arrow keys move between tiles (one tile is in the tab order), Home and End
//      jump, Delete removes the focused tile and focus stays in the grid; the × is
//      hidden until hover or keyboard focus.
// The keyboard as people use it (Mission 11 §5.3):
//   5. The ring is where the arrow keys are, from the first press on, clicked or not, and stays
//      through Page Up and Down, Delete and Backspace; while keys are used, what the pointer lies
//      on looks like any other tile; a screen reader hears what went. The ring is what the eye
//      sees: a tile's edge differs from the same tile's edge at rest, however it's drawn. (Which
//      element has the focus says nothing: in WebKit it had it, and showed nothing.)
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
  // (the first page of a run waits for the dev server to have read every file)
  await page.goto(`${base}?${query}`, { timeout: 60_000 })
  const add = page.getByRole('button', { name: 'Add files', exact: true }).first()
  await add.waitFor({ timeout: 60_000 })
  await page.waitForTimeout(600)
  return add
}

/** Runs in the page: how each tile looks, by its name: its edge and its face, and whatever is drawn around it */
const LOOKS = () => {
  const of = (el, part) => {
    const cs = getComputedStyle(el, part)
    if (part && cs.content === 'none') return ''
    const outline = cs.outlineStyle === 'none' ? '' : `${cs.outlineStyle} ${cs.outlineWidth} ${cs.outlineColor}`
    return [cs.boxShadow, outline, cs.borderColor, cs.borderWidth, cs.backgroundColor, cs.transform, cs.filter, part ? cs.opacity : ''].join(' | ')
  }
  return [...document.querySelectorAll('[data-index]')].map((tile) => {
    const wrap = tile.closest('[class*="tileWrap"]') ?? tile
    // (its × has its own promises)
    const drawn = [wrap, ...wrap.children].filter((el) => el.tagName !== 'BUTTON')
    return { i: Number(tile.dataset.index), name: tile.getAttribute('aria-label').replace(/, [^,]*$/, ''), look: drawn.flatMap((el) => [of(el), of(el, '::before'), of(el, '::after')]).join('\n') }
  })
}

/** Runs in the page: from here on it's a browser that never says `:focus-visible`. Some WebKits don't
    of a focus that the arrow keys move after a click (bugs.webkit.org 260637): on such a Mac the ring
    was missing (Mission 11 §5.3), while the WebKit these checks run in may have the mistake or not */
const WITHOUT_FOCUS_VISIBLE = () => {
  const change = (rules) => {
    for (const rule of rules) {
      if (rule.selectorText?.includes(':focus-visible')) rule.selectorText = rule.selectorText.replaceAll(':focus-visible', ':not(*)')
      if (rule.cssRules?.length) change(rule.cssRules)
    }
  }
  for (const sheet of document.styleSheets) change(sheet.cssRules)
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
      const add = await open(page, `mock=online&os=${os}&pick=mixed&thumbs=late`)
      const tw = await tokenPx(page, '--ready-tile-w')
      const th = await tokenPx(page, '--ready-tile-h')
      await page.evaluate(`(${RECORDER.toString()})()`)
      await add.click()
      await page.waitForTimeout(3500) // counted at 1.5 s; thumbnails 0.7 to 0.94 s after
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
      const names = await page.locator('li[aria-posinset] [class*="_name_"]').allTextContents()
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

    // 5: the keyboard as people use it (Mission 11 §5.3)
    {
      const page = await browser.newPage({ viewport: { width: 552, height: 780 }, colorScheme: theme })
      /** The grid, just opened, the pointer away from it, and how its tiles look at rest */
      let rest
      const grid = async (pick = 'mixed', tiles = 6, { quiet = false } = {}) => {
        const add = await open(page, `mock=online&os=${os}&pick=${pick}`)
        if (quiet) await page.evaluate(WITHOUT_FOCUS_VISIBLE)
        await add.click()
        await page.locator('[data-index]').nth(tiles - 1).waitFor({ timeout: 20000 })
        await page.waitForTimeout(2600)
        await page.mouse.move(2, 2)
        await page.waitForTimeout(300)
        rest = new Map((await page.evaluate(LOOKS)).map((t) => [t.name, t.look]))
      }
      const tile = (i) => page.locator(`[data-index="${i}"]`)
      /** The tiles that don't look as they do at rest, by their place */
      const ringed = async () => {
        await page.waitForTimeout(250)
        const now = await page.evaluate(LOOKS)
        // (one that wasn't there at rest, out of view then, is held against what most look like)
        const looks = now.map((t) => t.look)
        const most = looks.toSorted((a, b) => looks.filter((x) => x === b).length - looks.filter((x) => x === a).length)[0]
        return now.flatMap((t) => ((rest.get(t.name) ?? most) !== t.look ? [t.i] : []))
      }
      const press = (k) => page.keyboard.press(k)
      const places = (list) => (list.length ? `the ring is on ${list.map((i) => `tile ${i + 1}`).join(' and ')}` : 'no tile has a ring')
      const remove = (i) => page.locator('[class*="tileWrap"]', { has: tile(i) }).locator('button').evaluate((el) => Number(getComputedStyle(el).opacity))

      await grid()
      await press('ArrowRight')
      let ring = await ringed()
      check(at, `the first arrow key shows a ring, without a click`, ring.length === 1, places(ring))
      await press('Home')
      const seq = []
      for (const k of ['', 'ArrowRight', 'ArrowRight', 'ArrowDown', 'ArrowLeft', 'ArrowUp', 'End', 'Home']) {
        if (k) await press(k)
        seq.push((await ringed()).join('+') || '-')
      }
      check(at, `…and arrows, Home and End move it`, seq.join(',') === '0,1,2,5,4,1,5,0', seq.join(','))

      await grid()
      await page.evaluate(() => window.__mock.dropFiles(['Notes.txt', 'Minutes.pdf']))
      await page.locator('[data-index]').nth(7).waitFor({ timeout: 8000 }).catch(() => {})
      await page.waitForTimeout(2000)
      await press('ArrowRight')
      ring = await ringed()
      check(at, `the first arrow key after items were added shows a ring`, ring.length === 1, places(ring))

      await grid()
      await tile(0).click()
      await press('ArrowRight')
      ring = await ringed()
      check(at, `click the first tile, press →: the second has the ring`, ring.includes(1), places(ring))
      check(at, `the tile with the ring shows its own ×`, ring.includes(1) && (await remove(1)) > 0.95, `opacity ${await remove(1)}; ${places(ring)}`)
      // The pointer still lies on the first one
      check(at, `while keys are used the × under the pointer is hidden`, (await remove(0)) < 0.05, `opacity ${await remove(0)}`)
      check(at, `while keys are used the tile under the pointer looks like any other`, !ring.includes(0), places(ring))
      const box = await tile(0).boundingBox()
      await page.evaluate(() => {
        window.__ev = []
        for (const t of ['pointermove', 'mousemove', 'pointerdown', 'keydown', 'focusin']) window.addEventListener(t, (e) => window.__ev.push(`${t} ${e.screenX},${e.screenY} client ${e.clientX},${e.clientY} ${e.pointerType ?? ''} ${Math.round(performance.now())}`), true)
        new MutationObserver(() => window.__ev.push(`data-keys ${!!document.querySelector('[data-keys]')} ${Math.round(performance.now())}`)).observe(document.body, { subtree: true, attributes: true, attributeFilter: ['data-keys'] })
      })
      await page.mouse.move(box.x + 30, box.y + 40, { steps: 3 })
      // (a slow computer takes longer than the 0.3 s it's meant to; one that never shows it fails here all the same)
      for (let i = 0; i < 20 && (await remove(0)) <= 0.95; i++) await page.waitForTimeout(100)
      const under = await page.evaluate(([x, y]) => {
        const names = (el) => (el ? `${el.tagName.toLowerCase()}.${String(el.className).slice(0, 24)}` : 'nothing')
        return `${document.querySelector('[data-keys]') ? 'it still goes by the keys' : 'it goes by the mouse'}; there lies ${names(document.elementFromPoint(x, y))}, and the browser thinks the mouse is on ${names([...document.querySelectorAll(':hover')].at(-1))} | ${window.__ev.join(' | ')}`
      }, [box.x + 30, box.y + 40])
      check(at, `the × under the pointer is back when the mouse moves`, (await remove(0)) > 0.95, `opacity ${await remove(0)}; ${under}`)

      await press('Delete')
      ring = await ringed()
      check(at, `after Delete the next tile has the ring`, (await page.locator('[data-index]').count()) === 5 && ring.includes(1), `${await page.locator('[data-index]').count()} tiles; ${places(ring)}`)
      const heard = await page.evaluate(() => [...document.querySelectorAll('[aria-live]:not([aria-live="off"]), [role="status"], [role="alert"]')].map((el) => el.textContent).join(' · '))
      check(at, `a screen reader hears what went, and how many are left`, heard.includes('IMG_2041.HEIC') && /\b(5|five)\b/.test(heard), `it hears “${heard}”`)
      await press('Backspace')
      ring = await ringed()
      check(at, `Backspace does the same`, (await page.locator('[data-index]').count()) === 4 && ring.includes(1), `${await page.locator('[data-index]').count()} tiles; ${places(ring)}`)
      await press('End')
      await press('Delete')
      ring = await ringed()
      check(at, `after Delete on the last tile the one before it has the ring`, (await page.locator('[data-index]').count()) === 3 && ring.includes(2), `${await page.locator('[data-index]').count()} tiles; ${places(ring)}`)

      // The ring is the app's own, not the browser's opinion of the focus
      await grid('mixed', 6, { quiet: true })
      await tile(0).click()
      await press('ArrowRight')
      ring = await ringed()
      check(at, `…also in a browser that doesn’t show the focus then`, ring.includes(1), places(ring))

      await grid('many', 12)
      await tile(0).click()
      await press('PageDown')
      ring = await ringed()
      const far = Math.max(...ring, 0)
      const inView = await tile(far).evaluate((el) => {
        const [r, v] = [el.getBoundingClientRect(), el.closest('[class*="scroller"]').getBoundingClientRect()]
        return r.top >= v.top - 1 && r.bottom <= v.bottom + 1
      })
      check(at, `Page Down moves the ring by more than a row, and it stays in view`, far > 5 && inView, `${places(ring)}${inView ? '' : ', out of view'}`)
      await press('PageUp')
      ring = await ringed()
      check(at, `Page Up brings it back`, far > 5 && ring.includes(0) && !ring.includes(far), places(ring))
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

    // 3: 500 photos. Its two promises about time get a second try: another program on this computer
    // can hold one task up, and the page itself holds it up both times
    for (let again = true; again; ) {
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
      await page.getByRole('heading', { name: '500 items' }).waitFor({ timeout: 20000 })
      await page.locator('[data-index="0"]').waitFor({ timeout: 5000 })
      await page.waitForTimeout(3500)
      const first = await page.evaluate(() => ({ asked: window.__asked.thumbs, imgs: document.querySelectorAll('img[class*="photo"]').length, tiles: document.querySelectorAll('[data-index]').length }))
      // scroll the whole list, the way a wheel does, a row at a time
      const scroller = page.locator('[class*="scroller"]').first()
      const scrollFrom = await page.evaluate(() => performance.now())
      const total = await scroller.evaluate((el) => el.scrollHeight - el.clientHeight)
      const t0 = Date.now()
      /** The most tiles there ever were, and whether a row in view was ever missing */
      let most = 0
      let bare = 0
      for (let y = 0; y <= total + 400; y += 160) {
        await scroller.evaluate((el, top) => el.scrollTo({ top }), y)
        await page.waitForTimeout(40)
        const seen = await scroller.evaluate((el) => {
          const v = el.getBoundingClientRect()
          const tiles = [...el.querySelectorAll('[data-index]')]
          const rows = new Set(tiles.map((t) => t.getBoundingClientRect()).filter((r) => r.bottom > v.top + 20 && r.top < v.bottom - 60).map((r) => Math.round(r.top)))
          return { tiles: tiles.length, rows: rows.size, want: Math.floor((v.height - 80) / 134) }
        })
        most = Math.max(most, seen.tiles)
        if (seen.rows < seen.want) bare++
      }
      const lastOne = await page.locator('[data-index="499"]').count()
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
      // Long tasks (over 50 ms): while the 500 tiles first appear and are counted, and while scrolling
      const adding = end.long.filter(([at]) => at >= clickedAt && at < scrollFrom).map(([, ms]) => ms)
      const scrolling = end.long.filter(([at]) => at >= scrollFrom).map(([, ms]) => ms)
      const worst = Math.max(0, ...scrolling)
      const slow = worst >= 100 || Math.max(0, ...adding) >= 500
      if (slow && again !== 'once more') {
        again = 'once more'
        console.log(`  500 photos · ${tag}: a task of ${Math.max(worst, ...adding)} ms; once more, to see whether it’s the page’s`)
        await page.close()
        continue
      }
      again = false
      check(at, `only the tiles in view exist, and two rows beside them`, first.tiles >= 9 && Math.max(first.tiles, most) <= 27, `${first.tiles} at the top, ${most} at most on the way`)
      check(at, `…and every row in view does, all the way to the last one`, bare === 0 && lastOne === 1, bare ? `${bare} times a row was missing` : 'the last one isn’t there')
      check(at, `at first only the tiles in view ask for a thumbnail`, first.asked > 0 && first.asked <= 40, `${first.asked} asked`)
      check(at, `never more than 3 thumbnails at once`, end.peak <= 3, `peak ${end.peak}`)
      check(at, `scrolling to the end asked for the tiles it passed, each once`, end.asked === end.distinct && end.distinct <= 500, `${end.asked} asked, ${end.distinct} different`)
      check(at, `the pictures in the page are those of the tiles there`, end.imgs <= 27, `${end.imgs} pictures in the page`)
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
