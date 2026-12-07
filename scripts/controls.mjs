// Counts what each screen shows (the owner's rule in Mission 08: Ithmo stays
// simple; no screen gets busier than 0.6.0-beta.1 unless the brief replaced
// one thing with another). For every state: the visible buttons (keys, tabs,
// chips, links, the ⋯), the visible switches, and the lines of text outside
// controls (visual rows: text side by side on one line counts once), in the
// window as it is (nothing scrolled), Mac, 552 × 780.
//
//   npm run dev (and a second copy of another version on another port), then
//   node scripts/controls.mjs http://localhost:5182/=beta.1=<its src/dev/scenarioList.ts> http://localhost:5181/=now
// (a version's own scenario list, when given, marks scenarios it doesn't have as "new")
//
// Prints a Markdown table, one row per state, one column group per version.
// Uses the installed Google Chrome.
import { readFileSync } from 'node:fs'
import { chromium } from 'playwright'

const listOf = (path) => [...readFileSync(path, 'utf8').matchAll(/^\s+'([a-z0-9-]+)',?$/gm)].map((m) => m[1])
const versions = process.argv.slice(2).map((a) => {
  const [url, name, list] = a.split('=')
  return { url, name: name ?? url, has: list ? new Set(listOf(list)) : null }
})
if (!versions.length) {
  console.error('usage: node scripts/controls.mjs <url>=<name> …')
  process.exit(2)
}

const scenarios = listOf('src/dev/scenarioList.ts')
const tab = (name) => async (p) => {
  await p.getByRole('button', { name, exact: true }).first().click()
  await p.waitForTimeout(700)
}
/** [name, query, interaction?]: the scenarios, then the places a click opens */
const CASES = [
  ...scenarios.map((s) => [s, s]),
  ['home-two', 'online&devices=2'],
  ['home-three', 'online&devices=3'],
  ['clipboard', 'online&clip=history', tab('Clipboard')],
  ['clipboard-sync', 'online&clip=sync', tab('Clipboard')],
  ['clipboard-paused', 'online&clip=paused', tab('Clipboard')],
  ['shelf', 'online&shelf=1', tab('Shelf')],
  ['shelf-empty', 'online', tab('Shelf')],
  ['settings', 'online', tab('Settings')],
  // The owner's Send review: one of two chosen (board 1), nothing can receive (board 4)
  ['send-one-chosen', 'online&devices=2', async (p) => {
    await p.getByRole('checkbox').nth(1).click()
    await p.waitForTimeout(700)
  }],
  ['send-none', 'incompatible&devices=2&away=1'],
  ['home-six', 'online&devices=6'],
  // The owner's round (boards 1–6): History (the link at the bottom, before
  // that See all), Advanced, Clipboard and Shelf with two computers, the
  // question for a pairing from before, Pair another computer finding nothing
  ['history', 'online', async (p) => {
    const link = p.getByRole('button', { name: 'History', exact: true })
    await (await link.count() ? link : p.getByRole('button', { name: 'See all', exact: true })).first().click()
    await p.waitForTimeout(700)
  }],
  ['advanced', 'online', async (p) => {
    await tab('Settings')(p)
    await tab('Advanced')(p)
  }],
  ['clipboard-two', 'online&devices=2&clip=history', tab('Clipboard')],
  ['shelf-two', 'online&devices=2&shelf=1', tab('Shelf')],
  ['owner-existing', 'online&yours=ask'],
  ['pair-another-none', 'online&looked=1', async (p) => {
    await tab('Settings')(p)
    await p.getByRole('tab', { name: 'Devices' }).click()
    await p.waitForTimeout(400)
    await tab('Pair another computer')(p)
  }],
  // Details: the bar at the bottom (beta.1, beta.2, decision 474); between them Settings → Advanced
  ['details', 'online', async (p) => {
    const direct = p.getByRole('button', { name: 'Details', exact: true })
    if (await direct.count()) return tab('Details')(p)
    await tab('Settings')(p)
    await tab('Advanced')(p)
    await tab('Details')(p)
  }],
]

/** In the page: what's on screen now */
function count() {
  const view = { w: innerWidth, h: innerHeight }
  const onScreen = (el) => {
    if (!el.checkVisibility({ opacityProperty: true, visibilityProperty: true })) return false
    const r = el.getBoundingClientRect()
    if (r.width < 2 || r.height < 2) return false
    if (r.bottom <= 0 || r.right <= 0 || r.top >= view.h || r.left >= view.w) return false
    // Not hidden behind something else (a fade, a covering card)
    const x = Math.min(Math.max(r.left + r.width / 2, 0), view.w - 1)
    const y = Math.min(Math.max(r.top + r.height / 2, 0), view.h - 1)
    const hit = document.elementFromPoint(x, y)
    return !!hit && (el === hit || el.contains(hit) || hit.contains(el))
  }
  const controlSel = 'button, a[href], [role="button"], [role="checkbox"], [role="radio"], [role="tab"], [role="menuitem"], input, textarea, select, [role="switch"]'
  const isSwitch = (el) => el.getAttribute('role') === 'switch' || (el.tagName === 'INPUT' && el.type === 'checkbox')
  let buttons = 0
  let switches = 0
  const seen = new Set()
  for (const el of document.querySelectorAll(controlSel)) {
    // A control inside another control counts once (a switch's input in its label)
    const outer = el.parentElement?.closest(controlSel)
    // A switch's input is drawn invisible (its track is what shows): judged by its label
    const shown = isSwitch(el) ? onScreen(el.closest('label') ?? el) : onScreen(el)
    if (outer || seen.has(el) || !shown) continue
    seen.add(el)
    if (isSwitch(el) || el.querySelector('[role="switch"], input[type="checkbox"]')) switches++
    else if (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.tagName === 'SELECT') buttons++
    else buttons++
  }
  // Lines of text outside controls: each text node's line boxes, by row
  const rows = new Set()
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT)
  for (let n = walker.nextNode(); n; n = walker.nextNode()) {
    if (!n.textContent.trim()) continue
    const el = n.parentElement
    // Visible text counts, whatever it says to screen readers
    if (!el || el.closest(controlSel) || !onScreen(el)) continue
    const range = document.createRange()
    range.selectNodeContents(n)
    for (const r of range.getClientRects()) {
      if (r.width < 2 || r.bottom <= 0 || r.top >= view.h) continue
      // Visual rows: whatever sits on one line counts once (a name and its
      // size side by side are one line), as a person reads it
      rows.add(Math.round((r.top + r.height / 2) / 8))
    }
  }
  // Text on one line in different sizes ("44" and "%") lands in neighbouring
  // rows: neighbours are one line (real lines are at least two rows apart)
  const keys = [...rows].sort((a, b) => a - b)
  const lines = keys.filter((k, i) => i === 0 || k - keys[i - 1] > 1).length
  return { buttons, switches, lines }
}

const browser = await chromium.launch({ channel: 'chrome' })
const results = new Map()
for (const v of versions) {
  for (const [name, query, act] of CASES) {
    if (!results.has(name)) results.set(name, {})
    if (v.has && !act && query === name && !v.has.has(name)) {
      results.get(name)[v.name] = 'new'
      continue
    }
    const page = await browser.newPage({ viewport: { width: 552, height: 780 } })
    try {
      await page.goto(`${v.url}?mock=${query}&os=mac`, { timeout: 60_000 })
      await page.locator('main').waitFor({ timeout: 30_000 })
      // Past every entrance animation
      await page.waitForTimeout(2200)
      if (act) await act(page)
      await page.mouse.move(0, 779)
      await page.waitForTimeout(200)
      const c = await page.evaluate(count)
      if (!results.has(name)) results.set(name, {})
      results.get(name)[v.name] = c
    } catch {
      if (!results.has(name)) results.set(name, {})
      results.get(name)[v.name] = null
    }
    await page.close()
  }
}
await browser.close()

const cell = (c) => (c === 'new' ? 'new' : c ? `${c.buttons} / ${c.switches} / ${c.lines}` : '–')
console.log(`| Screen | ${versions.map((v) => `${v.name}: buttons / switches / lines`).join(' | ')} |`)
console.log(`|---|${versions.map(() => '---').join('|')}|`)
for (const [name, byVersion] of results) {
  console.log(`| ${name} | ${versions.map((v) => cell(byVersion[v.name])).join(' | ')} |`)
}
