// A send of 5,000 items (Mission 11 §3.3): its list opens, scrolls and follows as one of five does.
// Pressed and measured in the browser preview, in the default window and the smallest:
//   - Show all: the rows are on screen within 100 ms of the press;
//   - only the rows in view exist in the page (and two more on each side), wherever it's scrolled to;
//   - scrolling never shows a hole: at every frame the rows in view are there;
//   - news of how far it got, more of it than the core ever has, costs under 5 ms of any frame's 16
//     with the list open (Chromium and Edge say what the page's thread did; WebKit doesn't: there the
//     frames are counted);
//   - many items at once going by never leave a frame without the rows in view;
//   - it follows the item in flight, until somebody scrolls: then it stays where they put it;
//   - as many that were added to it open as quickly (Mission 12 §17).
// The numbers it prints are of the computer it runs on: CI's are what counts.
//
// Usage: node scripts/with-dev-server.mjs scripts/long-list.mjs [--engine=chrome|webkit|msedge] [--items=5000]
import { chromium, webkit } from 'playwright'

const arg = (name, fallback) => process.argv.find((a) => a.startsWith(`--${name}=`))?.slice(name.length + 3) ?? fallback
const base = process.env.PORTAL_URL ?? 'http://localhost:5180/'
const engine = arg('engine', 'chromium')
const items = Number(arg('items', '5000'))
const browser = await (engine === 'webkit' ? webkit : chromium).launch({ channel: engine === 'msedge' || engine === 'chrome' ? engine : undefined })
console.log(`engine: ${engine} ${browser.version()}, ${items} items`)

const OPENS = 100 // ms
const FRAMES = 0.8 // of those without news
// WebKit on GitHub's Linux draws without a graphics card: the same list opened in 78 ms and in 366. How fast it is
// is only said there; a Mac and Edge hold it to the limits (DECISIONS 717)
const TIMED = !(engine === 'webkit' && process.platform === 'linux')
const UPDATE = 5 // ms (4.1 once on GitHub’s Windows)
const ROW = 52
let checked = 0
const problems = []
const check = (what, ok, said) => {
  checked++
  console.log(`${ok ? '✓' : '✗'} ${what}: ${said}`)
  if (!ok) problems.push(what)
}

/** Inside the page: which rows exist, and which are in view */
const LOOK = () => {
  const box = document.querySelector('li[aria-posinset]')?.closest('ul').parentElement
  const rows = [...(box?.querySelectorAll('li') ?? [])].map((li) => Number(li.getAttribute('aria-posinset')) - 1)
  const first = Math.floor((box?.scrollTop ?? 0) / 52)
  const last = Math.min(Number(box?.querySelector('li')?.getAttribute('aria-setsize') ?? 0) - 1, Math.floor(((box?.scrollTop ?? 0) + (box?.clientHeight ?? 0) - 1) / 52))
  return { rows: rows.length, from: rows[0], to: rows.at(-1), first, last, covered: rows.length > 0 && rows[0] <= first && rows.at(-1) >= last }
}

for (const [w, h, says] of [[552, 780, 'the default window'], [420, 560, 'the smallest']]) {
  const page = await browser.newPage({ viewport: { width: w, height: h } })
  await page.goto(`${base}?mock=sending&os=${engine === 'webkit' ? 'mac' : 'win'}&items=${items}&done=30&still=1`)
  const all = page.getByRole('button', { name: 'Show all' })
  await all.waitFor({ timeout: 60_000 })
  await page.waitForTimeout(900)
  await page.evaluate(`window.__look = ${LOOK}`)

  const opening = () => page.evaluate(async () => {
    const t0 = performance.now()
    document.querySelector('[data-list-toggle]').click()
    const frame = () => new Promise((done) => requestAnimationFrame(done))
    // (the frame after the one they're first in: it has been painted then)
    for (let i = 0; i < 120 && !window.__look().rows; i++) await frame()
    await frame()
    return performance.now() - t0
  })
  const took = [await opening()]
  // (GitHub's Linux now and then gives WebKit no frame at all for seconds: there the middle one of three)
  while (engine === 'webkit' && took.length < 3) {
    await page.evaluate(() => document.querySelector('[data-list-toggle]').click())
    await page.waitForFunction(() => !window.__look().rows)
    await page.waitForTimeout(300)
    took.push(await opening())
  }
  const opens = took.sort((a, b) => a - b)[took.length >> 1]
  check(`${says}: Show all opens it`, opens < OPENS || !TIMED, `${opens.toFixed(0)} ms (${TIMED ? `at most ${OPENS}` : 'not held to a limit here'})`)
  await page.waitForTimeout(500)

  const seen = await page.evaluate(() => window.__look())
  const most = seen.last - seen.first + 1 + 4
  check(`${says}: only the rows in view exist`, seen.covered && seen.rows <= most, `${seen.rows} of ${items} (${seen.last - seen.first + 1} in view)`)
  const flying = Math.floor(await page.evaluate(() => Number(/(\d+) of \d+ done/.exec(document.body.innerText)?.[1])))
  check(`${says}: the item in flight is in view`, seen.first <= flying && flying <= seen.last, `item ${flying}, rows ${seen.first} to ${seen.last}`)

  // News, ten times as often as the core has any; each time it's further on
  const cdp = engine === 'webkit' ? undefined : await page.context().newCDPSession(page)
  await cdp?.send('Performance.enable')
  const busy = async () => (cdp ? (await cdp.send('Performance.getMetrics')).metrics.find((m) => m.name === 'TaskDuration').value * 1000 : 0)
  const during = async (updates, from = 0.3) => {
    const [t0, b0] = [Date.now(), await busy()]
    const frames = await page.evaluate(
      async ([updates, from]) => {
        const times = []
        let i = 0
        const start = performance.now()
        await new Promise((done) => {
          const tick = (now) => {
            times.push(now)
            if (updates && i < updates && now - start > (i * 1500) / updates) window.__mock.progress(from + 0.0004 * ++i)
            if (now - start < 1500) requestAnimationFrame(tick)
            else done()
          }
          requestAnimationFrame(tick)
        })
        return { count: times.length, longest: Math.max(...times.slice(1).map((t, k) => t - times[k])) }
      },
      [updates, from],
    )
    return { ...frames, busy: (await busy()) - b0, took: Date.now() - t0 }
  }
  // (without a graphics card one count of frames can be a fifth off by itself: there the middle one of three counts)
  const rounds = []
  for (let r = 0; r < (cdp ? 1 : 3); r++) rounds.push([await during(0), await during(60, 0.3 + r * 0.03)])
  const middle = (which) => rounds.map((r) => r[which]).sort((a, b) => a.count - b.count)[rounds.length >> 1]
  const [quiet, news] = [middle(0), middle(1)]
  if (cdp) {
    const each = (news.busy - quiet.busy) / news.count
    check(`${says}: news of how far it got`, each < UPDATE, `${each.toFixed(2)} ms of a frame more than without (at most ${UPDATE}); ${news.count} frames in 1.5 s, ${quiet.count} without`)
  } else check(`${says}: news of how far it got`, news.count > quiet.count * FRAMES || !TIMED, `${news.count} frames while it comes, ${quiet.count} without${TIMED ? '' : ' (not held to a limit here)'}`)
  // (it glides there: a slow computer is given three seconds to arrive)
  let [after, now] = []
  const arrives = () => after?.covered && after.first <= now && now <= after.last
  for (let i = 0; i < 30 && !arrives(); i++) {
    await page.waitForTimeout(i ? 100 : 400)
    after = await page.evaluate(() => window.__look())
    now = Number(await page.evaluate(() => /(\d+) of \d+ done/.exec(document.body.innerText)?.[1]))
  }
  check(`${says}: it follows`, arrives(), `item ${now}, rows ${after.first} to ${after.last}`)

  // Small files fly by: ten rows further each time, and in every frame that's painted the rows in view are there
  const flies = await page.evaluate(async () => {
    const holes = []
    let frames = 0
    for (let i = 1; i <= 40; i++) {
      window.__mock.progress(0.33 + i * 0.002)
      for (let f = 0; f < 3; f++) {
        await new Promise((done) => requestAnimationFrame(done))
        frames++
        const l = window.__look()
        if (!l.covered) holes.push(`rows ${l.from} to ${l.to} drawn, ${l.first} to ${l.last} in view`)
      }
    }
    return { holes, frames }
  })
  check(`${says}: no blank frame while many go by`, !flies.holes.length, flies.holes.length ? `${flies.holes.length} of ${flies.frames} frames: ${flies.holes[0]}` : `${flies.frames} frames`)

  // A person scrolls: far, and fast
  const box = page.locator('ul:has(> li[aria-posinset])').locator('..')
  await box.hover()
  await page.mouse.wheel(0, 300)
  const scroll = await page.evaluate(async () => {
    const box = document.querySelector('li[aria-posinset]').closest('ul').parentElement
    const holes = []
    let [most, last, longest] = [0, performance.now(), 0]
    for (let i = 0; i < 90; i++) {
      box.scrollTop += i % 30 === 29 ? 40_000 : 180
      await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)))
      const now = performance.now()
      longest = Math.max(longest, now - last)
      last = now
      const l = window.__look()
      most = Math.max(most, l.rows)
      if (!l.covered) holes.push(`rows ${l.from} to ${l.to} drawn, ${l.first} to ${l.last} in view`)
    }
    return { holes, most, longest }
  })
  check(`${says}: scrolling shows no hole`, !scroll.holes.length, scroll.holes[0] ?? `never more than ${scroll.most} rows in the page; the slowest step took ${scroll.longest.toFixed(0)} ms`)
  await page.waitForTimeout(200)
  const put = await page.evaluate(() => document.querySelector('li[aria-posinset]').closest('ul').parentElement.scrollTop)
  for (let i = 1; i <= 5; i++) {
    await page.evaluate((i) => window.__mock.progress(0.42 + i * 0.01), i)
    await page.waitForTimeout(120)
  }
  await page.waitForTimeout(500)
  const still = await page.evaluate(() => document.querySelector('li[aria-posinset]').closest('ul').parentElement.scrollTop)
  check(`${says}: …and it stays where they put it`, Math.abs(still - put) < 1, `${Math.round(put / ROW)} → ${Math.round(still / ROW)}`)

  // As many added to a send that's under way: their own list, with a key on each row (Mission 12 §17)
  // (with the list above it closed: that it was open is remembered, and it comes back once this one is closed)
  await page.evaluate(() => localStorage.clear())
  await page.goto(`${base}?mock=added&os=${engine === 'webkit' ? 'mac' : 'win'}&added=${items}&still=1`)
  await page.getByRole('button', { name: 'Show what was added' }).waitFor({ timeout: 60_000 })
  await page.waitForTimeout(900)
  await page.evaluate(`window.__look = ${LOOK}`)
  const adds = []
  while (adds.length < 3) {
    adds.push(
      await page.evaluate(async () => {
        const t0 = performance.now()
        document.querySelector('button[aria-label="Show what was added"]').click()
        const frame = () => new Promise((done) => requestAnimationFrame(done))
        for (let i = 0; i < 120 && !window.__look().rows; i++) await frame()
        await frame()
        return performance.now() - t0
      }),
    )
    await page.waitForTimeout(300)
    if (adds.length === 3) break
    await page.getByRole('button', { name: 'Hide what was added' }).click()
    await page.waitForFunction(() => !window.__look().rows)
    await page.waitForTimeout(300)
  }
  const added = adds.sort((a, b) => a - b)[1]
  check(`${says}: what was added opens as quickly`, added < OPENS || !TIMED, `${added.toFixed(0)} ms (${TIMED ? `at most ${OPENS}` : 'not held to a limit here'})`)
  const list = await page.evaluate(() => ({ ...window.__look(), all: Number(document.querySelector('li[aria-posinset]').getAttribute('aria-setsize')) }))
  check(`${says}: …all of it, and only the rows in view exist`, list.all === items && list.covered && list.rows <= list.last - list.first + 1 + 4, `${list.rows} of ${list.all} (${list.last - list.first + 1} in view)`)
  await page.close()
}
await browser.close()
console.log(problems.length ? `\n${problems.length} of ${checked} failed` : `\nall ${checked} hold`)
process.exit(problems.length ? 1 : 0)
