// Owner's call before beta.4: a computer that is asleep or off is dimmed in its tile only;
// its name and its status keep WCAG AA (4.5:1) as they are drawn, in both themes, in the
// Send row's tiles and in the clipboard's per-computer choice (someone else's computer).
// Measures the real thing: each word's colour against the colour actually behind it
// (the backgrounds in front of it laid over each other).
//
// Usage: node scripts/with-dev-server.mjs scripts/dim-contrast.mjs [--engine=chrome]
import { chromium, webkit } from 'playwright'

const arg = (name, fallback) => process.argv.find((a) => a.startsWith(`--${name}=`))?.slice(name.length + 3) ?? fallback
const base = process.env.PORTAL_URL ?? 'http://localhost:5180/'
const engine = arg('engine', 'chromium')
const launcher = engine === 'webkit' ? webkit : chromium
const channel = engine === 'msedge' || engine === 'chrome' ? engine : undefined
const browser = await launcher.launch({ channel })
console.log(`engine: ${engine} ${browser.version()}`)

/** In the page: each matching element's text colour, and the colour behind it, with the
    element's own opacity and every ancestor's folded in. Returns the contrast ratio. */
const MEASURE = (selector) => {
  const parse = (c) => {
    const m = c.match(/rgba?\(([^)]+)\)/)
    if (!m) return [0, 0, 0, 0]
    const p = m[1].split(/[ ,/]+/).filter(Boolean).map(Number)
    return [p[0], p[1], p[2], p[3] ?? 1]
  }
  const over = (top, bottom) => {
    const a = top[3] + bottom[3] * (1 - top[3])
    return a === 0 ? [0, 0, 0, 0] : [0, 1, 2].map((i) => (top[i] * top[3] + bottom[i] * bottom[3] * (1 - top[3])) / a).concat(a)
  }
  const lum = ([r, g, b]) => {
    const [x, y, z] = [r, g, b].map((v) => v / 255).map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4))
    return 0.2126 * x + 0.7152 * y + 0.0722 * z
  }
  return [...document.querySelectorAll(selector)].map((el) => {
    // the effective opacity of the word (its own and its ancestors')
    let opacity = 1
    for (let e = el; e; e = e.parentElement) opacity *= Number(getComputedStyle(e).opacity)
    // the colour behind: backgrounds from the page up to the element (translucent ones laid over)
    const chain = []
    for (let e = el; e; e = e.parentElement) chain.push(e)
    let bg = [255, 255, 255, 1]
    for (const e of chain.reverse()) {
      const b = parse(getComputedStyle(e).backgroundColor)
      if (b[3] > 0) bg = over(b, bg)
    }
    const fg = parse(getComputedStyle(el).color)
    const text = over([fg[0], fg[1], fg[2], fg[3] * opacity], bg)
    const [a, b] = [lum(text), lum(bg)].sort((m, n) => n - m)
    return { text: el.textContent.trim().slice(0, 40), ratio: (a + 0.05) / (b + 0.05), opacity }
  })
}

let bad = 0
const check = async (label, page, selector, expectAtLeast = 1) => {
  await page.waitForSelector(selector, { timeout: 8000 }).catch(() => {})
  const found = await page.evaluate(MEASURE, selector)
  if (found.length < expectAtLeast) {
    console.log(`✗ ${label}: found ${found.length} of "${selector}", wanted ≥ ${expectAtLeast}`)
    bad++
    return
  }
  for (const f of found) {
    const ok = f.ratio >= 4.5
    if (!ok) bad++
    console.log(`${ok ? '✓' : '✗'} ${label}: “${f.text}” ${f.ratio.toFixed(2)}:1${f.opacity < 1 ? ` (opacity ${f.opacity})` : ''}`)
  }
}

for (const theme of ['light', 'dark']) {
  for (const os of ['mac', 'win']) {
    // Send: a row with an asleep computer (data-off)
    let page = await browser.newPage({ viewport: { width: 552, height: 780 }, colorScheme: theme })
    await page.goto(`${base}?mock=offline&os=${os}&devices=2`)
    await page.waitForTimeout(1500)
    await check(`${theme}/${os} send row, asleep: name`, page, '[data-off] [class*="_pickName_"]')
    await check(`${theme}/${os} send row, asleep: status`, page, '[data-off] [class*="_metaText_"]')
    await page.close()
    // Clipboard: the choice of computers, with someone else's one greyed
    page = await browser.newPage({ viewport: { width: 552, height: 780 }, colorScheme: theme })
    await page.goto(`${base}?mock=online&os=${os}&devices=3&theirs=1&clip=history`)
    await page.waitForTimeout(1200)
    await page.getByRole('button', { name: /Clipboard sync/ }).first().click()
    await page.waitForTimeout(600)
    await check(`${theme}/${os} clipboard choice, someone else's: note`, page, '[data-off] [class*="_shareTheirs_"]')
    await check(`${theme}/${os} clipboard choice, someone else's: name`, page, '[data-off] [class*="_shareName_"]')
    await page.close()
  }
}
await browser.close()
console.log(bad ? `\n${bad} below 4.5:1` : '\nevery word on a dimmed computer is at least 4.5:1')
process.exit(bad ? 1 : 0)
