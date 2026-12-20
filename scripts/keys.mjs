// Mission 10 §1.4: the keys are the same size on Windows at 100–175 % display
// scaling as on the Mac.
//
// The owner: "how obnoxiously large the Done, Copy and Show in File Explorer
// buttons are on the Windows version. It's normal on the Mac." Display scaling
// doesn't change CSS pixels, but it does change how many fit on a screen: a
// maximised window on a 1920 × 1080 screen is 1536 × 864 CSS px at 125 %,
// 1280 × 720 at 150 % and 1097 × 617 at 175 %. The docked keys (Done, Copy, Show
// in File Explorer) shared the whole row, so in a window that size each was
// ~390 px wide. They keep the boxes they have in the default window.
//
// For every screen that docks keys, in the Mac and the Windows skin, at each of
// those window sizes: each key has the box it has at the default 552 × 780
// (±1 px), and no key is wider than the docked row (MAX_KEY px). With --shots=dir it also saves
// the Received screen at each size (Windows skin at 100, 125, 150, 175 %, and
// the Mac), for looking at.
//
// Usage: node scripts/with-dev-server.mjs scripts/keys.mjs [--engine=chrome]
//   [--shots=dir]
import { chromium, webkit } from 'playwright'
import { mkdirSync } from 'node:fs'

const arg = (name, fallback) => process.argv.find((a) => a.startsWith(`--${name}=`))?.slice(name.length + 3) ?? fallback
const base = process.env.PORTAL_URL ?? 'http://localhost:5180/'
const engine = arg('engine', 'chromium')
const shots = arg('shots', '')
const DEFAULT = [552, 780]
// [label, CSS width, CSS height, device scale factor]: a maximised window on a 1920 × 1080 screen
const WINDOWS = [
  ['100%', 1920, 1040, 1],
  ['125%', 1536, 832, 1.25],
  ['150%', 1280, 693, 1.5],
  ['175%', 1097, 594, 1.75],
  ['default', ...DEFAULT, 1],
]
// a lone key (Done) fills the docked row, which is 464 px in the default window and never more
const MAX_KEY = 464
// Screens whose keys are docked at the foot of the card
const SCREENS = ['done-in', 'done-out', 'offer-in', 'offer-out', 'paused-here', 'failed', 'cancelled', 'online&pick=mixed', 'offline&pick=mixed']
// Screens that need a step first: Ready to send (Mission 10 §10) is reached by adding files
const READY = async (p) => {
  await p.getByRole('button', { name: 'Add files', exact: true }).first().click()
  await p.waitForTimeout(2600)
}
const STEPS = { 'online&pick=mixed': READY, 'offline&pick=mixed': READY }

const launcher = engine === 'webkit' ? webkit : chromium
const channel = engine === 'msedge' || engine === 'chrome' ? engine : undefined
const browser = await launcher.launch({ channel })
console.log(`engine: ${engine} ${browser.version()}`)
if (shots) mkdirSync(shots, { recursive: true })

const measure = (page) =>
  page.evaluate(() =>
    [...document.querySelectorAll('[data-stage-card] button[data-size]')]
      .filter((b) => b.offsetParent)
      .map((b) => ({ t: b.innerText.trim().slice(0, 24), w: Math.round(b.getBoundingClientRect().width), h: Math.round(b.getBoundingClientRect().height) })),
  )

let failed = 0
for (const os of ['mac', 'win']) {
  for (const scenario of SCREENS) {
    const boxes = {}
    for (const [label, w, h, dsf] of WINDOWS) {
      const ctx = await browser.newContext({ viewport: { width: w, height: h }, deviceScaleFactor: dsf })
      const page = await ctx.newPage()
      await page.goto(`${base}?mock=${scenario}&os=${os}&devices=2`)
      await page.waitForSelector('[data-stage-card] button[data-size]', { timeout: 8000 }).catch(() => {})
      await page.waitForTimeout(1600)
      if (STEPS[scenario]) await STEPS[scenario](page)
      boxes[label] = await measure(page)
      if (shots && scenario === 'done-in') await page.screenshot({ path: `${shots}/keys-${os}-${label.replace('%', '')}.png` })
      if (shots && scenario === 'online&pick=mixed') await page.screenshot({ path: `${shots}/ready-${os}-${label.replace('%', '')}.png` })
      await ctx.close()
    }
    const base0 = boxes.default
    if (!base0.length) {
      console.log(`- ${scenario} · ${os}: no keys on that screen, skipped`)
      continue
    }
    for (const [label] of WINDOWS.filter(([l]) => l !== 'default')) {
      const got = boxes[label]
      const same = got.length === base0.length && got.every((k, i) => Math.abs(k.w - base0[i].w) <= 1 && Math.abs(k.h - base0[i].h) <= 1)
      const wide = got.filter((k) => k.w > MAX_KEY)
      if (!same || wide.length) {
        failed++
        console.log(`✗ ${scenario} · ${os} · ${label}: keys ${got.map((k) => `${k.t || '·'} ${k.w}×${k.h}`).join(', ')}; default ${base0.map((k) => `${k.w}×${k.h}`).join(', ')}`)
      }
    }
  }
}
await browser.close()
console.log(failed ? `${failed} window sizes gave keys a different size` : 'the keys are the same size at every window size, in both skins')
process.exit(failed ? 1 : 0)
