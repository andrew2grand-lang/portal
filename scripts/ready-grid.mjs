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
//      The dashed Add more is their last stop (Mission 12, item 30): Enter and Space open its menu.
// The wide window (Mission 12, item 6, refs 01 and 02): from 900 px on, in a card at least 480 px high:
//   6. One thing: its picture 62 % of the card's height wide (336 to 560 px), 10 : 7, the words and the keys
//      under it (520 px, Send 1.7 times as wide), all of it in the middle both ways; a picture that's too
//      small for that is a drawn page in the same frame.
//   7. More: the title over centred rows of at most five, the dashed tile the last, the keys (600 px) under
//      them; what doesn't fit scrolls between the title and the keys, up to six across, with + Add among them.
//   8. From one to two, and from fitting to scrolling, in one step: no frame shows a third layout.
//   9. The keys on the keyboard work there too, and so do the computers' tiles: equally wide, the + at the end.
//      A smaller window, or a lower one, is as it was.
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

/** Runs in the page: how what's ready to send stands (Mission 12, item 6) */
const WIDE = () => {
  const at = (el) => {
    const { x, y, width: w, height: h } = el.getBoundingClientRect()
    return { x, y, w, h }
  }
  const card = document.querySelector('[data-stage-card]')
  const pane = card.querySelector('[aria-label="Send list"]').closest('[data-stage-view]').firstElementChild
  const words = (el) => el && { ...at(el), text: el.textContent, size: parseFloat(getComputedStyle(el).fontSize) }
  const [title, sub] = [pane.querySelector('h2'), pane.querySelector('[class*="_sub_"]')]
  const foot = pane.querySelector('[data-main-keys]')
  const keys = [...foot.querySelectorAll('button')].map((b) => ({ ...at(b), name: b.getAttribute('aria-label') ?? b.textContent.trim() }))
  const cells = [...pane.querySelectorAll('[data-cell]')].map((c) => ({ ...at(c), add: !c.querySelector('[data-index]') })).sort((a, b) => a.y - b.y || a.x - b.x)
  const scroller = pane.querySelector('[class*="scroller"]')
  const c = at(card)
  // Everything that stands in the middle: how far off it is, sideways and up and down
  const tiles = [...pane.querySelectorAll('[data-index]')].map((t) => at(t))
  const all = [at(title), at(sub), ...tiles, ...cells, ...keys]
  const [left, right, top, bottom] = [Math.min(...all.map((r) => r.x)), Math.max(...all.map((r) => r.x + r.w)), Math.min(...all.map((r) => r.y)), Math.max(...all.map((r) => r.y + r.h))]
  return {
    mode: pane.getAttribute('data-wide'),
    card: c,
    title: words(title),
    sub: words(sub),
    name: words(pane.querySelector('[class*="oneName"]')),
    tiles,
    cells,
    keys,
    keysW: keys.at(-1).x + keys.at(-1).w - keys[0].x,
    adds: pane.querySelectorAll('[aria-haspopup="menu"]').length,
    photos: pane.querySelectorAll('img[class*="photo"]').length,
    pages: pane.querySelectorAll('[class*="_page_"]').length,
    scrolls: scroller.scrollHeight > scroller.clientHeight + 2,
    off: [(left + right) / 2 - c.x - c.w / 2, (top + bottom) / 2 - c.y - c.h / 2].map((n) => Math.round(n * 10) / 10),
  }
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
      for (const k of ['ArrowRight', 'ArrowRight', 'ArrowDown', 'ArrowLeft', 'ArrowUp', 'End', 'ArrowRight', 'Home']) {
        await page.keyboard.press(k)
        seq.push(await index())
      }
      check(at, `arrow keys, Home and End move between tiles, Add more behind the last`, seq.join(',') === '1,2,5,4,1,5,(BUTTON),0', seq.join(','))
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
      for (const k of ['', 'ArrowRight', 'ArrowRight', 'ArrowDown', 'ArrowLeft', 'ArrowUp', 'End', 'ArrowRight', 'Home']) {
        if (k) await press(k)
        seq.push((await ringed()).join('+') || '-')
      }
      // (on Add more no item has it: Delete would take nothing)
      check(at, `…and arrows, Home and End move it`, seq.join(',') === '0,1,2,5,4,1,5,-,0', seq.join(','))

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
      await page.mouse.move(box.x + 30, box.y + 40, { steps: 3 })
      // (a slow computer takes longer than the 0.3 s it's meant to; one that never shows it fails here all the same)
      for (let i = 0; i < 20 && (await remove(0)) <= 0.95; i++) await page.waitForTimeout(100)
      const under = await page.evaluate(([x, y]) => {
        const names = (el) => (el ? `${el.tagName.toLowerCase()}.${String(el.className).slice(0, 24)}` : 'nothing')
        return `${document.querySelector('[data-keys]') ? 'it still goes by the keys' : 'it goes by the mouse'}; there lies ${names(document.elementFromPoint(x, y))}, and the browser thinks the mouse is on ${names([...document.querySelectorAll(':hover')].at(-1))}`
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
      // (End is the last file, as it always was: End and Delete take it off)
      await press('End')
      await press('ArrowRight')
      await press('Delete')
      check(at, `Delete on Add more takes nothing`, (await page.locator('[data-index]').count()) === 4, `${await page.locator('[data-index]').count()} tiles`)
      await press('ArrowLeft')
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

    // The dashed tile is the arrows' last stop (Mission 12, item 30), whatever the window's size
    for (const [w, h] of [[552, 780], [1274, 841]]) {
      const here = { ...at, size: `${w}×${h}` }
      const page = await browser.newPage({ viewport: { width: w, height: h }, colorScheme: theme })
      // (one thing alone in a wide window has no dashed tile: its + Add is a key)
      for (const [pick, n] of [...(w < 900 ? [['one', 1]] : []), ['5', 5], ['mixed', 6], ['60', 60]]) {
        const add = await open(page, `mock=online&os=${os}&pick=${pick}`)
        await add.click()
        await page.locator('[data-index="0"]').waitFor()
        await page.waitForTimeout(1900)
        await page.mouse.move(2, 2)
        const press = (k) => page.keyboard.press(k)
        const on = () =>
          page.evaluate(() => {
            const el = document.activeElement
            const add = el?.closest('[data-cell]') && !el.hasAttribute('data-index')
            const [marked, box] = [[...document.querySelectorAll('[data-current]')], add ? el.querySelector('[class*="addBox"]') : null]
            const [r, v] = [el.getBoundingClientRect(), document.querySelector('[class*="scroller"]').getBoundingClientRect()]
            return { at: add ? 'Add more' : (el?.getAttribute('data-index') ?? el?.tagName), marks: marked.length, ring: box ? getComputedStyle(box).boxShadow !== 'none' : null, seen: r.top >= v.top - 8 && r.bottom <= v.bottom + 1 }
          })
        const menu = () => page.getByRole('menu', { name: 'Add more' })
        const says = (o) => `${n} items: ${JSON.stringify(o)}`
        await press('ArrowRight')
        await press('End')
        check(here, `End goes to the last item (${n})`, (await on()).at === String(n - 1), says(await on()))
        await press('ArrowRight')
        const end = await on()
        check(here, `the arrows’ last stop is Add more (${n})`, end.at === 'Add more' && end.ring && end.marks === 1 && end.seen, says(end))
        await press('ArrowRight')
        check(here, `…and there it ends (${n})`, (await on()).at === 'Add more', says(await on()))
        await press('ArrowLeft')
        check(here, `…back to the last item (${n})`, (await on()).at === String(n - 1), says(await on()))
        await press('ArrowRight')
        check(here, `…and there again from the last item (${n})`, (await on()).at === 'Add more', says(await on()))
        // Down from the row above it, wherever that ends
        await press('Home')
        const way = []
        for (let i = 0; i < 40 && way.at(-1) !== 'Add more'; i++) {
          const before = way.at(-1)
          await press('ArrowDown')
          way.push((await on()).at)
          if (way.at(-1) === before) await press('ArrowRight')
        }
        check(here, `…and with ↓ alone (→ in the last row) (${n})`, way.at(-1) === 'Add more', says(way))
        for (const k of ['Enter', ' ']) {
          await press(k)
          const opened = await menu().waitFor({ timeout: 1500 }).then(() => true, () => false)
          const first = await page.evaluate(() => document.activeElement?.textContent)
          await press('Escape')
          await page.waitForTimeout(150)
          check(here, `${k === ' ' ? 'Space' : k} opens its menu, Esc closes it, and the arrows go on (${n})`, opened && first === 'Add files' && !(await menu().count()) && (await on()).at === 'Add more', says([opened, first, await on()]))
        }
        await press('ArrowUp')
        const up = await on()
        check(here, `↑ leads back among the items (${n})`, n === 1 || /^\d+$/.test(up.at), says(up))
      }
      await page.close()
    }

    // The computers' row in a wide window: they share it equally, and nothing scrolls (the review of Mission 12: five
    // did up to 1000 px)
    {
      const page = await browser.newPage({ colorScheme: theme })
      for (const devices of [2, 3, 5]) {
        await page.setViewportSize({ width: 900, height: 700 })
        await open(page, `mock=online&os=${os}&devices=${devices}`)
        for (const w of [900, 951, 1000, 1274]) {
          await page.setViewportSize({ width: w, height: 700 })
          await page.waitForTimeout(150)
          const row = await page.evaluate(() => {
            const picks = [...document.querySelectorAll('[class*="_pick_"]')]
            const box = picks[0]?.parentElement
            const cut = picks.flatMap((p) => [...p.querySelectorAll('[class*="_pickName_"], [class*="_pickMeta_"], [class*="_pickMeta_"] *')]).filter((el) => el.scrollWidth > el.clientWidth + 1 && el.clientWidth).map((el) => el.textContent)
            return { cut, wide: picks.map((p) => Math.round(p.getBoundingClientRect().width * 10) / 10), over: box ? box.scrollWidth - box.clientWidth : -1 }
          })
          check({ ...at, size: `${w}×700` }, `${devices} computers share the row equally, and their names and what they do can be read`, !row.cut.length && row.wide.length === devices && row.over <= 0 && Math.max(...row.wide) - Math.min(...row.wide) < 1, JSON.stringify(row))
        }
      }
      await page.close()
    }

    // Where the wide grid scrolls a tile of the next row is always cut by its edge, its picture too and not only its name:
    // everybody sees that there's more
    {
      const page = await browser.newPage({ viewport: { width: 1274, height: 841 }, colorScheme: theme })
      const add = await open(page, `mock=online&os=${os}&pick=60&devices=5`)
      await add.click()
      await page.locator('[data-index="0"]').waitFor()
      await page.waitForTimeout(1500)
      const wrong = []
      for (const [w, from, to] of [[1274, 760, 960], [1600, 860, 1080]])
        for (let h = from; h <= to; h += 7) {
          await page.setViewportSize({ width: w, height: h })
          const looks = () => page.evaluate(() => {
            const box = document.querySelector('[class*="scroller"]')
            const { bottom } = box.getBoundingClientRect()
            const cells = [...box.querySelectorAll('[data-cell]')].map((c) => c.getBoundingClientRect()).filter((c) => c.top < bottom)
            const last = Math.max(...cells.map((c) => c.top))
            const keys = [...document.querySelectorAll('[class*="wideFoot"] button')].map((k) => k.getBoundingClientRect())
            const card = document.querySelector('[data-stage-card]').getBoundingClientRect()
            return { mode: document.querySelector('[data-wide]')?.dataset.wide, strip: Math.round(bottom - last), cell: Math.round(cells[0].height), under: Math.round(card.bottom - Math.max(...keys.map((k) => k.bottom))) }
          })
          // (the grid at rest: it learns its new size with the next frame, and GitHub's Linux may take longer for one than
          // two looks do. So it's frames that are waited for, not milliseconds)
          const drawn = () => page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => setTimeout(done)))))
          let [now, was] = [null, null]
          for (let n = 0; n < 12 && (n < 2 || JSON.stringify(now) !== JSON.stringify(was)); n++) {
            await drawn()
            ;[was, now] = [now, await looks()]
          }
          if (now.mode !== 'scrolls' || now.strip < 16 || now.strip > now.cell - 42 || now.under < 14) wrong.push(`${w}×${h}: ${JSON.stringify(now)}`)
        }
      check(at, `where the wide grid scrolls a strip of the next row shows, at every height`, !wrong.length, wrong.slice(0, 4).join('; '))
      await page.close()
    }

    // What the Send key says stands inside it, whatever the other computer is called (the review of the whole: from 15
    // letters on the words ran over its edges). A longer name makes the key wider; once the row is as wide as the card
    // lets it be, the name is cut in its middle, and its end stays
    {
      const page = await browser.newPage({ viewport: { width: 1274, height: 841 }, colorScheme: theme })
      const NAMES = ['Desk PC', 'DESKTOP-4F7K2QX', 'Kitchen MacBook Air', 'Kitchen MacBook Pro 14', 'The long name somebody gave the iMac in the study upstairs']
      for (const pick of ['one', 'mixed', '60']) {
        const usual = {}
        for (const name of NAMES) {
          const add = await open(page, `mock=online&os=${os}&pick=${pick}&devices=1&peer=${encodeURIComponent(name)}`)
          await add.click()
          await page.locator('[data-index="0"]').waitFor()
          await page.waitForTimeout(900)
          for (const [w, h] of [[900, 800], [1274, 841], [1600, 900]]) {
            await page.setViewportSize({ width: w, height: h })
            await page.waitForTimeout(250)
            const now = await page.evaluate(() => {
              const row = document.querySelector('[class*="wideFoot"]')
              const keys = [...row.querySelectorAll('button')].map((b) => b.getBoundingClientRect())
              const send = [...row.querySelectorAll('button')].at(-1)
              const key = send.getBoundingClientRect()
              const rects = [...send.querySelectorAll('svg')].map((x) => x.getBoundingClientRect()).filter((r) => r.width)
              const walk = document.createTreeWalker(send, NodeFilter.SHOW_TEXT)
              for (let n = walk.nextNode(); n; n = walk.nextNode()) {
                const range = document.createRange()
                range.selectNodeContents(n)
                rects.push((n.parentElement.closest('[data-ellipsis]') ?? range).getBoundingClientRect())
              }
              const head = send.querySelector('[data-ellipsis]')
              const card = document.querySelector('[data-stage-card]').getBoundingClientRect()
              const round = (n) => Math.round(n * 10) / 10
              return {
                says: send.getAttribute('aria-label') ?? send.textContent.trim(),
                inside: [round(Math.min(...rects.map((r) => r.left)) - key.left), round(key.right - Math.max(...rects.map((r) => r.right)))],
                others: keys.slice(0, -1).map((k) => round(k.width)),
                send: round(key.width),
                cut: !!head && head.scrollWidth > head.clientWidth + 1,
                row: round(keys.at(-1).right - keys[0].left),
                beside: round((card.width - (keys.at(-1).right - keys[0].left)) / 2),
              }
            })
            usual[w] ??= now
            const why = []
            if (now.says !== `Send to ${name}`) why.push(`it’s called “${now.says}”`)
            if (Math.min(...now.inside) < 15) why.push('its words come too close to its edge, or go over it')
            if (now.others.join() !== usual[w].others.join()) why.push('the other keys change their size')
            if (now.send < usual[w].send - 0.5) why.push('it’s narrower than with a short name')
            if (now.beside < 23.5) why.push('the row goes too near to the card’s edge')
            if (now.cut && now.beside > 25 && now.row < 719) why.push('the name is cut though there’s room')
            check({ ...at, size: `${w}×${h}` }, `Send to a computer with ${name.length} letters, ${pick === 'one' ? 'one thing' : pick === 'mixed' ? 'six' : 'sixty'}: the words stand inside the key`, !why.length, `${why.join('; ')} ${JSON.stringify(now)}`)
          }
        }
      }
      await page.close()
    }

    // 6 to 9: the wide window
    for (const [w, h] of [[1082, 780], [1274, 841], [1440, 900], [1919, 1065]]) {
      const here = { ...at, size: `${w}×${h}` }
      const page = await browser.newPage({ viewport: { width: w, height: h }, colorScheme: theme })
      const near = (a, b, by = 1) => Math.abs(a - b) <= by
      const look = () => page.evaluate(WIDE)
      const grid = async (pick, devices = 3) => {
        const add = await open(page, `mock=online&os=${os}&pick=${pick}&devices=${devices}`)
        await add.click()
        await page.locator('[data-index="0"]').waitFor()
        await page.mouse.move(2, 2)
        await page.waitForTimeout(2300)
        return look()
      }
      const says = (o) => JSON.stringify(o)

      const one = await grid('one', 2)
      const frame = Math.min(560, Math.max(336, one.card.h * 0.62))
      check(here, `one thing: its picture is ${Math.round(frame)} px wide, 10 : 7`, one.mode === 'one' && near(one.tiles[0].w, frame, 2) && near(one.tiles[0].w / one.tiles[0].h, 10 / 7, 0.02), says([one.mode, one.tiles[0], one.card.h]))
      check(here, `…with the picture in it`, one.photos === 1)
      check(here, `…its words under it: “Ready to send”, the name, the size and where it goes`, one.title.text === 'Ready to send' && one.title.size === 30 && near(one.title.y - one.tiles[0].y - one.tiles[0].h, 26) && one.name.w <= 420 && one.name.text.endsWith('.png') && / to MacBook Pro and Studio iMac$| to Desk PC and Studio iMac$/.test(one.sub.text), says([one.title, one.name, one.sub]))
      check(here, `…and the keys: Clear, Add, Send, 520 px, Send 1.7 times as wide`, one.keys.map((k) => k.name).join() === 'Clear,Add more,Send to 2 computers' && near(one.keysW, 520) && near(one.keys[2].w / one.keys[0].w, 1.7, 0.03) && near(one.keys[0].w, one.keys[1].w) && near(one.keys[0].y - one.sub.y - one.sub.h, 32), says([one.keys, one.keysW, one.sub]))
      check(here, `…all of it in the middle, both ways`, one.off.every((o) => Math.abs(o) <= 2), says(one.off))
      check(here, `…with one + Add`, one.adds === 1, `${one.adds}`)

      const six = await grid('mixed')
      const [tw, th] = w >= 1500 ? [190, 144] : [160, 122]
      const rows = (l) => [...Map.groupBy(l.cells, (c) => c.y).values()]
      check(here, `six: tiles of ${tw}×${th}`, six.mode === 'fits' && six.tiles.every((t) => near(t.w, tw, 0.5) && near(t.h, th, 0.5)), says([six.mode, six.tiles[0]]))
      check(here, `…five in a row, then the last and the dashed one in the middle`, rows(six).map((r) => r.length).join() === '5,2' && rows(six).every((r) => near((r[0].x + r.at(-1).x + r.at(-1).w) / 2, six.card.x + six.card.w / 2, 1.5)) && six.cells.at(-1).add, says(rows(six).map((r) => r.map((c) => c.x))))
      check(here, `…“6 items ready to send”, and the keys: Clear, Send, 600 px`, six.title.text === '6 items ready to send' && six.sub.text === '112 MB to 3 computers' && six.keys.map((k) => k.name).join() === 'Clear,Send to 3 computers' && near(six.keysW, 600) && near(six.keys[1].w / six.keys[0].w, 1.7, 0.03), says([six.title.text, six.sub.text, six.keys]))
      check(here, `…all of it in the middle, both ways`, six.off.every((o) => Math.abs(o) <= 2), says(six.off))
      check(here, `…with one Add more, and none in the title’s row`, six.adds === 1, `${six.adds}`)

      const many = await grid('60')
      const across = Math.min(6, Math.floor((many.card.w - 48) / (tw + 30)))
      check(here, `sixty: ${across} in a row, and the grid scrolls`, many.mode === 'scrolls' && many.scrolls && rows(many)[0].length === across, says([many.mode, many.scrolls, rows(many)[0].length]))
      check(here, `…the title at the top, the keys at the bottom, + Add among them`, near(many.title.y - many.card.y, 24) && near(many.card.y + many.card.h - many.keys[0].y - many.keys[0].h, 25, 7.5) && many.keys.map((k) => k.name).join() === 'Clear,Add more,Send to 3 computers' && near(many.keysW, 600), says([many.title, many.keys, many.card]))
      await page.locator('[class*="scroller"]').evaluate((el) => el.scrollTo(0, el.scrollHeight))
      await page.waitForTimeout(300)
      const end = await look()
      const last = rows(end).at(-1)
      check(here, `…filled from the left, the dashed one last`, last.at(-1).add && near(last[0].x, rows(end)[0][0].x), says(last))

      // From one to two and back, and from fitting to scrolling: what's drawn on every frame
      await grid('one', 2)
      const step = async (what, act, want) => {
        await page.evaluate(`window.__wide = []; window.__stop = false; (() => { const look = ${WIDE.toString()}; const tick = () => { const l = look(); window.__wide.push([l.mode, l.title.text, l.title.y, l.keys.map((k) => k.name + k.x + ',' + k.y).join(' '), l.tiles[0]?.w].join(' | ')); if (!window.__stop) requestAnimationFrame(tick) }; tick() })()`)
        await act()
        await page.waitForTimeout(900)
        const drawn = await page.evaluate(() => ((window.__stop = true), window.__wide))
        const layouts = drawn.filter((l, i) => l !== drawn[i - 1])
        check(here, what, layouts.length === 2 && layouts[1].startsWith(want), layouts.join('  →  '))
      }
      const drop = (n) => page.evaluate((n) => window.__mock.dropFiles(Array.from({ length: n }, (_, i) => `Minutes ${i + 1}.pdf`)), n)
      // (the size of what was dropped is counted a moment later: that's a line of words, not a layout)
      await step('from one to two in one step', () => drop(1), 'fits')
      await step('…and back', async () => {
        await page.locator('[data-index="1"]').click()
        await page.keyboard.press('Delete')
      }, 'one')
      await step('from fitting to scrolling in one step', () => drop(30), 'scrolls')

      // The keyboard, and Delete
      await grid('mixed')
      await page.locator('[data-index="0"]').click()
      const seq = []
      for (const k of ['ArrowRight', 'ArrowRight', 'ArrowDown', 'ArrowUp', 'Home']) {
        await page.keyboard.press(k)
        seq.push(await page.evaluate(() => document.querySelector('[data-current]')?.getAttribute('data-index') ?? '-'))
      }
      check(here, `arrow keys go to what stands nearest`, seq.join() === '1,2,5,1,0', seq.join())
      await page.keyboard.press('Delete')
      await page.waitForTimeout(600)
      const five = await look()
      check(here, `Delete takes the marked one, and the rest stands in the middle again`, five.tiles.length === 5 && rows(five).every((r) => near((r[0].x + r.at(-1).x + r.at(-1).w) / 2, five.card.x + five.card.w / 2, 1.5)), says(rows(five).map((r) => r.map((c) => c.x))))

      // One that's too small to stand so large, a document, a folder: a drawing in the same frame
      for (const pick of ['tiny', 'doc']) {
        const drawn = await grid(pick, 2)
        check(here, `${pick === 'tiny' ? 'a picture of 64 px' : 'a document'}: a drawn page in the same frame`, drawn.photos === 0 && drawn.pages === 1 && near(drawn.tiles[0].w, frame, 2), says([drawn.photos, drawn.pages, drawn.tiles[0]]))
      }
      await page.close()
    }
    // The computers share the row from 900 px on, on every page; below that, and with one, it's as it was
    for (const [w, h, devices, equal] of [[900, 640, 2, true], [1082, 780, 3, true], [1919, 1065, 5, true], [899, 780, 2, false]]) {
      const page = await browser.newPage({ viewport: { width: w, height: h }, colorScheme: theme })
      await open(page, `mock=online&os=${os}&devices=${devices}`)
      for (const place of ['Send', 'Clipboard', 'Shelf']) {
        await page.getByRole('button', { name: place, exact: true }).first().click()
        await page.waitForTimeout(500)
        const row = await page.evaluate(() => {
          const at = (el) => el.getBoundingClientRect()
          const picks = [...document.querySelectorAll('[aria-label="Send to"] [role="checkbox"]')].map((el) => at(el))
          const plus = at(document.querySelector('[aria-label="Send to"]').parentElement.lastElementChild)
          return { w: picks.map((r) => r.width), gap: plus.left - picks.at(-1).right }
        })
        const same = Math.max(...row.w) - Math.min(...row.w) <= 1
        check({ ...at, size: `${w}×${h}` }, equal ? `${devices} computers share the row equally, the + at its end (${place})` : `below 900 px a computer’s tile is as wide as it was (${place})`, same && (equal ? row.gap >= 7 && row.gap <= 13 : row.w[0] === 280), JSON.stringify(row))
      }
      await page.close()
    }
    // …and a window that's wide, but low: as before
    {
      const page = await browser.newPage({ viewport: { width: 1280, height: 700 }, colorScheme: theme })
      const add = await open(page, `mock=online&os=${os}&pick=mixed`)
      await add.click()
      await page.locator('[data-index="5"]').waitFor()
      await page.waitForTimeout(1800)
      const low = await page.evaluate(WIDE)
      check({ ...at, size: '1280×700' }, `a wide window whose card is lower than 480 px is as it was`, low.mode === null && low.title.text === '6 items', JSON.stringify([low.mode, low.title.text, low.card.h]))
      await page.setViewportSize({ width: 1280, height: 841 })
      await page.waitForTimeout(400)
      const high = await page.evaluate(WIDE)
      check({ ...at, size: '1280×841' }, `…and the wide one as soon as it’s higher`, high.mode === 'fits', `${high.mode}`)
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
