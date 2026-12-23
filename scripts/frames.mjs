// Mission 10 §1.1: a screen is in its final layout from its first frame.
//
// The owner's beta.3 frames showed the old and the new screen side by side,
// squeezed to half width each, for the length of the screen-change animation.
// Stills can't catch that, so this steps through the screen changes of the real
// window against the mock core and, on EVERY animation frame, checks:
//   1. once a screen has appeared, the card (the stage's white card) keeps its
//      box: it may change size in the very frame a new screen mounts (that IS
//      the new screen's layout) but never after it, so nothing settles, grows
//      or shrinks later (the "window of a screen" = from the frame a new layer
//      first exists until the next new layer; compared per card element:
//      Settings' bare card and the stage card are different elements);
//   2. every screen layer in the card, the leaving one and the arriving one,
//      fills the card exactly (layout box, so the slide and fade don't count):
//      two screens never share the card's row or column.
//
// It runs each change twice: as is, and with the page's CSP changed the way
// Tauri changes it at build time when index.html holds an inline <style> (a
// nonce in style-src, which makes browsers ignore 'unsafe-inline'). That was the
// cause: motion's popLayout pins the leaving screen with a <style> it injects
// at run time, and under that CSP it's blocked. The layout must not depend on it.
//
// Usage: node scripts/with-dev-server.mjs scripts/frames.mjs [--os=mac,win]
//   [--engine=chromium|webkit|msedge|chrome] [--themes=light,dark]
//   [--only=case,case] [--csp=both|on|off]
// CI: Chrome on Linux is enough for layout (the engines agree on this);
// the Mac and Windows skins are the `os` parameter. On this Mac: --engine=chrome
// (the installed Chrome; no browser is downloaded).
import { chromium, webkit } from 'playwright'
import { ledger } from './known-failures.mjs'

const arg = (name, fallback) => process.argv.find((a) => a.startsWith(`--${name}=`))?.slice(name.length + 3) ?? fallback
const base = process.env.PORTAL_URL ?? 'http://localhost:5180/'
const oses = arg('os', 'mac,win').split(',')
const themes = arg('themes', 'light,dark').split(',')
const engine = arg('engine', 'chromium')
const only = arg('only', '')
const cspModes = { both: [false, true], on: [true], off: [false] }[arg('csp', 'both')]
const SIZES = [
  [552, 780],
  [420, 560],
]

const tab = (p, name) => p.getByRole('tab', { name, exact: true }).or(p.getByRole('button', { name, exact: true })).first().click()
const press = (p, name) => p.getByRole('button', { name, exact: true }).first().click()
const settle = (p, ms = 750) => p.waitForTimeout(ms)

// [name, mock scenario, extra query, steps]: every screen change of the window
const CASES = [
  ['tabs', 'online', '&devices=2', async (p) => { for (const t of ['Clipboard', 'Shelf', 'Send', 'Shelf', 'Clipboard', 'Send']) { await tab(p, t); await settle(p) } }],
  ['tabs-quick', 'online', '&devices=2', async (p) => { for (const t of ['Clipboard', 'Shelf', 'Send', 'Clipboard']) { await tab(p, t); await p.waitForTimeout(120) } await settle(p) }],
  ['transfer-tabs', 'sending', '&devices=2', async (p) => { for (const t of ['Clipboard', 'Send', 'Shelf', 'Send']) { await tab(p, t); await settle(p) } }],
  ['paused-tabs', 'paused-in', '&devices=2', async (p) => { for (const t of ['Shelf', 'Send', 'Clipboard', 'Send']) { await tab(p, t); await settle(p) } }],
  ['offer-accept', 'offer-in', '&devices=2', async (p) => { await press(p, 'Accept'); await p.waitForTimeout(5200) }],
  ['instant', 'instant', '&devices=2', async (p) => { await p.waitForTimeout(300); await press(p, 'Accept'); await settle(p, 1500) }],
  ['done', 'done-in', '&devices=2', async (p) => { await tab(p, 'Clipboard'); await settle(p); await tab(p, 'Send'); await settle(p) }],
  ['settings', 'online', '&devices=2', async (p) => { await press(p, 'Settings'); await settle(p); await press(p, 'Advanced'); await settle(p); await press(p, 'History'); await settle(p) }],
  ['help', 'online', '&devices=2', async (p) => { await press(p, 'Settings'); await settle(p); await press(p, 'Help'); await settle(p) }],
  ['details', 'sending', '&devices=2', async (p) => { await press(p, 'Details'); await settle(p) }],
  ['pairing', 'nearby', '', async (p) => { await press(p, 'Pair'); await settle(p, 2200) }],
  ['searching', 'searching', '', async (p) => { await settle(p, 1500) }],
  // Mission 10 §10: Ready to send as a grid appears, its thumbnails arrive, items go
  ['ready-grid', 'online', '&devices=2&pick=mixed', async (p) => { await press(p, 'Add files'); await settle(p, 3200) }],
  ['ready-grid-remove', 'online', '&devices=2&pick=mixed', async (p) => {
    await press(p, 'Add files')
    await settle(p, 3000)
    for (let i = 0; i < 3; i++) { await p.locator('button[aria-label^="Remove "]').first().click({ force: true }); await settle(p, 450) }
  }],
  ['ready-grid-many', 'online', '&devices=2&pick=many', async (p) => { await press(p, 'Add files'); await settle(p, 3600) }],
  ['ready-grid-tabs', 'online', '&devices=2&pick=mixed', async (p) => {
    await press(p, 'Add files')
    await settle(p, 2600)
    for (const t of ['Clipboard', 'Send', 'Shelf', 'Send']) { await tab(p, t); await settle(p) }
  }],
  ['ready-list', 'online', '&devices=2&pick=mixed&ready=list', async (p) => { await press(p, 'Add files'); await settle(p, 3200) }],
  ['launch', 'online', '&devices=2', async () => {}],
]

const RECORDER = () => {
  const frames = (window.__frames = [])
  window.__violations = []
  const t0 = performance.now()
  const known = new WeakSet()
  let epoch = null // { card, box } from the frame a new screen layer first existed
  const tick = () => {
    const card = document.querySelector('[data-stage-card]')
    if (card) {
      const c = { w: card.clientWidth, h: card.clientHeight }
      const layers = [...card.querySelectorAll(':scope > [data-stage-view]')]
      const views = layers.map((v) => ({
        w: v.offsetWidth,
        h: v.offsetHeight,
        pos: getComputedStyle(v).position,
      }))
      // Before the stylesheet applies (dev server only: Vite injects CSS from
      // script) or before the card has a size, there is nothing to judge.
      const styled = layers.length > 0 && views.every((v) => v.pos === 'absolute' || v.pos === 'static') && c.h > 100
      const fresh = layers.filter((v) => !known.has(v))
      layers.forEach((v) => known.add(v))
      frames.push({ t: Math.round(performance.now() - t0), card: c, views })
      if (styled) {
        if (fresh.length || !epoch || epoch.card !== card) epoch = { card, box: c }
        else if (Math.abs(epoch.box.w - c.w) > 0.5 || Math.abs(epoch.box.h - c.h) > 0.5)
          window.__violations.push({
            t: Math.round(performance.now() - t0),
            why: `the card changed size after the new screen's first frame: ${epoch.box.w}×${epoch.box.h} → ${c.w}×${c.h}`,
          })
        for (const v of views) {
          if (Math.abs(v.w - c.w) > 1 || Math.abs(v.h - c.h) > 1)
            window.__violations.push({
              t: Math.round(performance.now() - t0),
              why: `a screen is ${v.w}×${v.h} in a card of ${c.w}×${c.h} (${views.length} screens, ${views.map((x) => x.pos).join('/')})`,
            })
        }
      }
    }
    if (!window.__stop) requestAnimationFrame(tick)
  }
  requestAnimationFrame(tick)
}

const launcher = engine === 'webkit' ? webkit : chromium
const channel = engine === 'msedge' || engine === 'chrome' ? engine : undefined
const browser = await launcher.launch({ channel })
console.log(`engine: ${engine} ${browser.version()}`)

// What fails today and is on the list (scripts/known-failures.mjs) is said and not counted
const book = ledger('frames', { cases: CASES.map(([name]) => name), verbose: !!process.env.FRAMES_VERBOSE })
for (const os of oses) {
  for (const theme of themes) {
    for (const [w, h] of SIZES) {
      for (const csp of cspModes) {
        for (const [name, scenario, extra, steps] of CASES) {
          if (only && !only.split(',').includes(name)) continue
          // at launch the dev server injects its CSS from script, which a nonce'd CSP blocks:
          // only the plain run means anything there (the build links its stylesheet)
          if (name === 'launch' && csp) continue
          const where = { engine: engine === 'webkit' ? 'webkit' : 'chromium', os, theme, size: `${w}×${h}`, csp: csp ? 'nonce CSP' : '' }
          const page = await browser.newPage({ viewport: { width: w, height: h }, colorScheme: theme })
          try {
            if (name === 'launch') {
              // the first paint: record from the moment the page starts
              await page.addInitScript(`(${RECORDER.toString()})()`)
            }
            await page.goto(`${base}?mock=${scenario}&os=${os}${extra}`)
            if (name !== 'launch') {
              await page.waitForSelector('[data-stage-card]', { timeout: 20000 }) // starting isn't what's measured here
              await page.waitForTimeout(900)
            }
            if (csp) {
              // what Tauri does to the CSP when index.html has an inline <style>
              await page.evaluate(() => {
                const m = document.createElement('meta')
                m.httpEquiv = 'Content-Security-Policy'
                m.content = "style-src 'self' 'unsafe-inline' 'nonce-tauri-build-time'"
                document.head.appendChild(m)
              })
            }
            if (name !== 'launch') await page.evaluate(`(${RECORDER.toString()})()`)
            await steps(page)
            // The recorder counts frames from the moment the card exists. At launch a slow computer
            // (Edge on a CI runner, the dev server) can mount it well after the page's load event:
            // wait for it, then record a fixed stretch, so what is judged is the first paint and
            // not the runner's speed ("only 1 frames recorded" on Windows CI, 2026-12-20).
            if (name === 'launch') await page.waitForSelector('[data-stage-card]', { timeout: 20000 })
            await page.waitForTimeout(name === 'launch' ? 1200 : 200)
            await page.evaluate(() => { window.__stop = true })
            const frames = await page.evaluate(() => window.__frames.length)
            const violations = await page.evaluate(() => window.__violations)
            if (frames < 5) book.run(name, where, [{ what: 'recorded', text: `only ${frames} frames` }])
            else
              book.run(
                name,
                where,
                violations.length ? [{ what: 'layout', text: `${violations.length} bad frames of ${frames}; first: t=${violations[0].t} ms, ${violations[0].why}` }] : [],
              )
          } catch (e) {
            book.run(name, where, [{ what: 'error', text: String(e).split('\n')[0] }])
          } finally {
            await page.close()
          }
        }
      }
    }
  }
}
await browser.close()
process.exit(book.done() ? 1 : 0)
