// Mission 10 §10b: run the window hard against the mock core. Random fast tab
// switching, resizing between the minimum and a wide window (during a transfer too),
// pause and resume, the clipboard switch, Settings, Help, Escape, in a few seeded
// sequences per scenario. Fails on any page error, console error, or when the window
// stops answering or loses its card.
//
// Usage: node scripts/with-dev-server.mjs scripts/stress.mjs [--engine=chrome] [--seconds=20] [--seed=1]
import { chromium, webkit } from 'playwright'

const arg = (name, fallback) => process.argv.find((a) => a.startsWith(`--${name}=`))?.slice(name.length + 3) ?? fallback
const base = process.env.PORTAL_URL ?? 'http://localhost:5180/'
const engine = arg('engine', 'chromium')
const seconds = Number(arg('seconds', '20'))
let seed = Number(arg('seed', '1'))
const rand = () => ((seed = (seed * 1664525 + 1013904223) % 4294967296) / 4294967296)
const pick = (list) => list[Math.floor(rand() * list.length)]

const SCENARIOS = ['online', 'sending', 'reconnecting-in', 'receiving', 'offer-in', 'nearby', 'offline', 'done-in']
const ACTIONS = [
  async (p) => p.getByRole('tab', { name: pick(['Send', 'Clipboard', 'Shelf']), exact: true }).first().click({ timeout: 800 }),
  async (p) => p.getByRole('button', { name: pick(['Send', 'Clipboard', 'Shelf']), exact: true }).first().click({ timeout: 800 }),
  async (p) => p.setViewportSize({ width: 420 + Math.floor(rand() * 600), height: 560 + Math.floor(rand() * 400) }),
  async (p) => p.getByRole('button', { name: pick(['Pause', 'Resume', 'Cancel', 'Keep it paused']), exact: true }).first().click({ timeout: 500 }),
  async (p) => p.getByRole('switch', { name: 'Clipboard sync' }).first().click({ timeout: 500 }),
  async (p) => p.getByRole('button', { name: 'Settings', exact: true }).first().click({ timeout: 500 }),
  async (p) => p.getByRole('button', { name: pick(['Help', 'Done', 'Back', 'Details', 'History']), exact: true }).first().click({ timeout: 500 }),
  async (p) => p.keyboard.press('Escape'),
  async (p) => p.waitForTimeout(Math.floor(rand() * 250)),
]

const launcher = engine === 'webkit' ? webkit : chromium
const channel = engine === 'msedge' || engine === 'chrome' ? engine : undefined
const browser = await launcher.launch({ channel })
console.log(`engine: ${engine} ${browser.version()}; ${SCENARIOS.length} scenarios × ${seconds} s, seed ${arg('seed', '1')}`)
let failed = 0
for (const scenario of SCENARIOS) {
  for (const os of ['mac', 'win']) {
    const page = await browser.newPage({ viewport: { width: 552, height: 780 }, colorScheme: rand() < 0.5 ? 'light' : 'dark' })
    const errors = []
    page.on('pageerror', (e) => errors.push(`page error: ${e.message}`))
    page.on('console', (m) => {
      if (m.type() === 'error' && !/Couldn't find callback id|TAURI|Failed to load resource/.test(m.text())) errors.push(`console: ${m.text().slice(0, 200)}`)
    })
    await page.goto(`${base}?mock=${scenario}&os=${os}&devices=${pick([1, 2, 3])}`)
    await page.waitForSelector('[data-stage-card]', { timeout: 10000 }).catch(() => errors.push('the window never showed its card'))
    const until = Date.now() + seconds * 1000
    let steps = 0
    while (Date.now() < until && !errors.length) {
      await pick(ACTIONS)(page).catch(() => {}) // a control that isn't there right now is fine
      steps++
      if (steps % 25 === 0) {
        const alive = await Promise.race([page.evaluate(() => !!document.querySelector('[data-stage-card]')), new Promise((r) => setTimeout(() => r('hung'), 4000))])
        if (alive !== true) errors.push(alive === 'hung' ? 'the window stopped answering' : 'the stage card is gone')
      }
    }
    if (errors.length) {
      failed++
      console.log(`✗ ${scenario} · ${os}: ${errors[0]} (after ${steps} steps)`)
    } else console.log(`✓ ${scenario} · ${os}: ${steps} steps`)
    await page.close()
  }
}
await browser.close()
process.exit(failed ? 1 : 0)
