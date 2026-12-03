// First-load size and request count of a page, cold (cache off), counted
// as bytes over the wire (compressed), split into the page itself and the
// hero's live windows (the two iframes, which load after first paint).
//   node scripts/measure.mjs [--url=http://localhost:5192/] [--view=desktop|phone]
import { chromium } from 'playwright'

const arg = (name, fallback) => process.argv.find((a) => a.startsWith(`--${name}=`))?.slice(name.length + 3) ?? fallback
const url = arg('url', 'http://localhost:5192/')
const view = arg('view', 'desktop')
const viewport = view === 'phone' ? { width: 390, height: 844 } : { width: 1440, height: 900 }

const browser = await chromium.launch({ channel: 'chrome' })
const ctx = await browser.newContext({ viewport, isMobile: view === 'phone', hasTouch: view === 'phone' })
const page = await ctx.newPage()
const cdp = await ctx.newCDPSession(page)
await cdp.send('Network.enable')
// A fresh profile: nothing cached yet, as on a first visit (the two
// iframes still share what the first one downloaded, as in a browser)
const { frameTree } = await cdp.send('Page.getFrameTree')
const mainFrame = frameTree.frame.id

const reqs = new Map()
cdp.on('Network.requestWillBeSent', (e) => {
  if (e.request.url.startsWith('data:')) return
  reqs.set(e.requestId, { url: e.request.url, frame: e.frameId, type: e.type, bytes: 0, start: e.timestamp })
})
cdp.on('Network.loadingFinished', (e) => {
  const r = reqs.get(e.requestId)
  if (r) r.bytes = e.encodedDataLength
})

await page.goto(url, { waitUntil: 'load' })
await page.waitForFunction(() => document.querySelectorAll('.os-window[data-ready]').length === 2, null, { timeout: 15000 }).catch(() => {})
await page.waitForLoadState('networkidle')
await page.waitForTimeout(800)

const paint = await page.evaluate(() => ({
  fcp: Math.round(performance.getEntriesByName('first-contentful-paint')[0]?.startTime ?? 0),
  load: Math.round(performance.getEntriesByType('navigation')[0]?.loadEventEnd ?? 0),
}))

const all = [...reqs.values()]
const pageReqs = all.filter((r) => r.frame === mainFrame)
const heroReqs = all.filter((r) => r.frame !== mainFrame)
const kb = (list) => (list.reduce((n, r) => n + r.bytes, 0) / 1024).toFixed(1)
const short = (u) => u.replace(/^https?:\/\/[^/]+/, (h) => (h.includes('localhost') ? '' : h))

console.log(`${url} (${view}, cold: a fresh profile; compressed bytes)`)
console.log(`  page itself: ${kb(pageReqs)} KB in ${pageReqs.length} requests; first paint ${paint.fcp} ms, load ${paint.load} ms`)
for (const r of pageReqs) console.log(`    ${(r.bytes / 1024).toFixed(1).padStart(6)} KB  ${short(r.url)}`)
console.log(`  hero windows (two iframes, after first paint): ${kb(heroReqs)} KB in ${heroReqs.length} requests`)
for (const r of heroReqs) console.log(`    ${(r.bytes / 1024).toFixed(1).padStart(6)} KB  ${short(r.url)}`)
console.log(`  everything: ${kb(all)} KB in ${all.length} requests`)
await browser.close()
