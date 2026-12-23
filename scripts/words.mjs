// Words on each screen (Mission 05 §6, Mission 07 §4.7): the visible words in
// the window's card, the notices above it and the panel, per state of the
// mock core, at the default size on the Mac. Run it against two dev servers
// to compare versions:
//   node scripts/words.mjs http://localhost:5180/ > now.json
//   node scripts/words.mjs http://localhost:5181/ > before.json
import { chromium } from 'playwright'

const base = process.argv[2] ?? 'http://localhost:5180/'
const pick = (p, name) => p.getByRole('button', { name, exact: true }).first().click()

const STATES = [
  ['Send', 'online'],
  ['Send, 3 computers', 'online&devices=3'],
  ['Sending', 'sending'],
  ['Receiving', 'receiving'],
  ['Sending, connection lost', 'reconnecting'],
  ['Offer', 'offer-in'],
  ['Done (received)', 'done-in'],
  ['Done (sent)', 'done-out'],
  ['Failed', 'failed'],
  ['Pairing code', 'pairing-type'],
  ['Searching', 'searching'],
  ['Nearby', 'nearby'],
  ['Disconnected', 'disconnected'],
  ['Not reachable', 'offline'],
  ['Clipboard', 'online&clip=history', (p) => pick(p, 'Clipboard')],
  ['Shelf', 'online&shelf=1', (p) => pick(p, 'Shelf')],
  ['Settings', 'online', (p) => pick(p, 'Settings')],
  ['File gone', 'asks-gone'],
]

const browser = await chromium.launch({ channel: 'chrome' })
const out = {}
for (const [name, query, act] of STATES) {
  const page = await browser.newPage({ viewport: { width: 552, height: 780 } })
  await page.goto(`${base}?mock=${query}&os=mac&still=1&history=0`, { timeout: 60_000 })
  await page.waitForTimeout(1200)
  if (act) {
    await act(page).catch(() => {})
    await page.waitForTimeout(900)
  }
  // Everything under the title bar except Details (what a person reads)
  const text = await page.evaluate(() => {
    // The window's body (CSS module class "_body_…"), without Details
    const body = [...document.querySelectorAll('div')].find((d) => [...d.classList].some((c) => /^_body_/.test(c))) ?? document.body
    const clone = body.cloneNode(true)
    clone.querySelectorAll('[aria-hidden="true"], .sr-only').forEach((n) => n.remove())
    clone.querySelectorAll('div').forEach((d) => {
      if ([...d.classList].some((c) => /^_foot_/.test(c))) d.remove()
    })
    document.body.appendChild(clone)
    const text = clone.innerText
    clone.remove()
    return text
  })
  out[name] = text.split(/\s+/).filter((w) => /[\p{L}\p{N}]/u.test(w)).length
  await page.close()
}
await browser.close()
console.log(JSON.stringify(out, null, 2))
