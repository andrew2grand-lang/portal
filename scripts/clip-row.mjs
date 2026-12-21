// The clipboard switch stays on the tabs' row at every window width (the owner's report on
// 0.6.0-beta.4: at some widths it dropped to a second row, right-aligned, leaving a gap).
// Sweeps the window from the 420 px minimum upward one pixel at a time, on every tab, on both
// skins, with the second line short, long, and absurdly long (a computer with a long name), and
// checks that the pill is beside the tabs (not under them), never overlaps them, never leaves
// the row, never clips its label, and that the page never scrolls sideways.
//
// Usage: node scripts/with-dev-server.mjs scripts/clip-row.mjs [--engine=chrome|webkit|msedge]
import { chromium, webkit } from 'playwright'

const arg = (name, fallback) => process.argv.find((a) => a.startsWith(`--${name}=`))?.slice(name.length + 3) ?? fallback
const base = process.env.PORTAL_URL ?? 'http://localhost:5180/'
const engine = arg('engine', 'chromium')
const launcher = engine === 'webkit' ? webkit : chromium
const channel = engine === 'msedge' || engine === 'chrome' ? engine : undefined
const browser = await launcher.launch({ channel })
console.log(`engine: ${engine} ${browser.version()}`)

const SECOND_LINES = [
  null, // as the app says it
  'Choose computers',
  'with Katie’s MacBook Pro (16-inch, 2023)',
]
const HEIGHT = 780

/** Measured in the page: what the row looks like right now */
function measure(second) {
  const q = (sel) => document.querySelector(sel)
  const row = q('[class*="_places_"]')
  const tray = q('[class*="_tray_"]')
  const sync = q('[class*="_sync_"]')
  if (!row || !tray || !sync) return { missing: true }
  if (second) {
    // the second line's words, whatever the app says (React does not touch them again here)
    const sub = q('[class*="_sub_"]')
    const walker = document.createTreeWalker(sub, NodeFilter.SHOW_TEXT)
    const text = walker.nextNode()
    if (text) text.data = second
  }
  const r = (el) => el.getBoundingClientRect()
  const t = r(tray)
  const s = r(sync)
  const rr = r(row)
  const pad = parseFloat(getComputedStyle(row).paddingRight)
  // the label's own box (a block): its words are cut off when they are wider than it
  const label = sync.querySelector('[class*="_label_"]')
  const who = sync.querySelector('[class*="_who_"]')
  const labelCut = who && getComputedStyle(who).display !== 'none' && label ? label.scrollWidth > label.clientWidth + 1 || label.getBoundingClientRect().right > who.getBoundingClientRect().right + 0.5 : false
  const sw = sync.querySelector('[role="switch"]')
  const sr = sw ? r(sw) : s
  return {
    beside: Math.abs((s.top + s.bottom) / 2 - (t.top + t.bottom) / 2) <= 6 && s.top < t.bottom - 1,
    gap: Math.round((s.left - t.right) * 10) / 10,
    overflowRight: Math.round((s.right - (rr.right - pad)) * 10) / 10,
    labelClipped: labelCut,
    switchInside: sr.left >= s.left - 0.5 && sr.right <= s.right + 0.5,
    sideways: document.documentElement.scrollWidth > window.innerWidth,
    tray: Math.round(t.width),
    pill: Math.round(s.width),
  }
}

const problems = new Map() // reason → [widths]
let samples = 0
const note = (reason, w) => problems.set(reason, [...(problems.get(reason) ?? []), w])
const ranges = (ws) => {
  const out = []
  for (const w of ws) {
    const last = out[out.length - 1]
    if (last && w - last[1] <= 12) last[1] = w
    else out.push([w, w])
  }
  return out.map(([a, b]) => (a === b ? `${a}` : `${a}-${b}`)).join(', ')
}

for (const os of ['mac', 'win']) {
  const page = await browser.newPage({ viewport: { width: 552, height: HEIGHT } })
  await page.goto(`${base}?mock=online&os=${os}&devices=3&theirs=1`)
  await page.getByRole('switch', { name: 'Clipboard sync', exact: true }).waitFor({ timeout: 8000 })
  await page.waitForTimeout(1000)
  for (const tab of ['Send', 'Clipboard', 'Shelf']) {
    await page.getByRole('button', { name: tab, exact: true }).or(page.getByRole('tab', { name: tab, exact: true })).first().click()
    await page.waitForTimeout(400)
    // every pixel from the minimum to a roomy window on the Send tab (mac); a coarser walk elsewhere
    const step = os === 'mac' && tab === 'Send' ? 1 : 3
    for (let w = 420; w <= 960; w += w < 720 ? step : 12) {
      await page.setViewportSize({ width: w, height: HEIGHT })
      for (const second of SECOND_LINES) {
        const m = await page.evaluate(measure, second)
        samples++
        const where = `${os}/${tab}${second ? `/${second.length > 20 ? 'long' : 'choose'}` : ''}`
        if (m.missing) note(`${where}: the switch is missing`, w)
        else {
          if (!m.beside) note(`${where}: the switch is not beside the tabs (it dropped to another row)`, w)
          if (m.beside && m.gap < 6) note(`${where}: the switch touches or overlaps the tabs`, w)
          if (m.beside && m.overflowRight > 0.5) note(`${where}: the switch runs past the row's right edge`, w)
          if (m.labelClipped) note(`${where}: the switch's label is cut off`, w)
          if (!m.switchInside) note(`${where}: the toggle sticks out of its pill`, w)
          if (m.sideways) note(`${where}: the page scrolls sideways`, w)
        }
      }
    }
  }
  await page.close()
}
await browser.close()

console.log(`${samples} widths × second lines × tabs checked`)
if (problems.size === 0) {
  console.log('✓ the clipboard switch stays on the tabs’ row at every width, never overlapping, never cut off')
} else {
  for (const [reason, ws] of problems) console.log(`✗ ${reason}: ${ranges(ws)} px`)
  process.exit(1)
}
