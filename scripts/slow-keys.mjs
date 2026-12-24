// Every key shows something within a tenth of a second (Mission 11 §13.2): done, working, or why not.
// "Nothing happens" was the owner's word for a key whose answer takes a moment. So: a preview whose core
// takes a second and a half for every answer, one press on each key of each screen, and a look 100 ms later:
// has anything in the window changed (words, a mark, a state)? A key pressed down doesn't count: that
// says it was hit, not that something is happening.
//
// Usage: node scripts/with-dev-server.mjs scripts/slow-keys.mjs [--engine=chrome|webkit|msedge] [--only=state] [--jobs=3]
import { chromium, webkit } from 'playwright'

const arg = (name, fallback) => process.argv.find((a) => a.startsWith(`--${name}=`))?.slice(name.length + 3) ?? fallback
const base = process.env.PORTAL_URL ?? 'http://localhost:5180/'
const engine = arg('engine', 'chromium')
const only = arg('only', '')
const SOON = 100
const SLOW = 1500

const press = (name) => async (p) => {
  await p.getByRole('button', { name, exact: true }).or(p.getByRole('tab', { name, exact: true })).first().click()
  await p.waitForTimeout(700)
}
/** [name, query, how to get there] */
const STATES = [
  ['send', 'online'],
  ['clipboard', 'online&clip=history', press('Clipboard')],
  ['shelf', 'online&shelf=1', press('Shelf')],
  ['ready', 'online&pick=mixed', press('Add files')],
  ['offer', 'offer-in'],
  ['sending', 'sending&still=1'],
  ['receiving', 'receiving&still=1'],
  ['paused', 'paused-here&still=1'],
  ['several', 'online&devices=3&many=1'],
  ['received', 'done-in'],
  ['received-many', 'done-many'],
  ['received-first', 'done-first'],
  ['sent', 'done-out'],
  ['stopped', 'failed'],
  ['cancelled', 'cancelled'],
  ['asks', 'asks-changed'],
  ['offline', 'offline'],
  ['disconnected', 'disconnected'],
  ['nearby', 'nearby'],
  ['none-found', 'searching-long'],
  ['asked-to-pair', 'pairing-incoming'],
  ['pairing-code', 'pairing-show'],
  ['paired', 'pairing-paired'],
  ['pairing-locked', 'pairing-locked'],
  ['history', 'online', press('History')],
  ['settings', 'online&devices=2', press('Settings')],
  ['update', 'online&update=ready'],
]
/** Silent for a reason: [state or *, key (or how it begins), why] */
const FINE = [
  ['settings', 'Open at login', 'it follows what the system answers'],
  ['shelf', 'Add', 'nothing is typed yet'],
]

/** What can be pressed here: name, and which of that name */
const keysOf = (p) =>
  p.evaluate(() => {
    const seen = {}
    return [...document.querySelectorAll('button, [role="switch"], [role="radio"], a[href]')]
      .filter((k) => !k.disabled && k.getAttribute('aria-disabled') !== 'true' && !k.closest('[inert]') && k.checkVisibility?.({ opacityProperty: true, visibilityProperty: true }) && k.getBoundingClientRect().width > 4)
      // (the tab that's open and the choice that's made: nothing is to happen)
      .filter((k) => !(k.getAttribute('role') !== 'switch' && ['aria-pressed', 'aria-checked', 'aria-selected', 'aria-current'].some((a) => ['true', 'page'].includes(k.getAttribute(a)))))
      .map((k) => (k.getAttribute('aria-label') || k.textContent.trim() || k.labels?.[0]?.textContent || (k.getAttribute('aria-labelledby') ?? '').split(' ').map((id) => document.getElementById(id)?.textContent ?? '').join(' ')).trim().replace(/\s+/g, ' '))
      .map((name) => ({ name, nth: (seen[name] = (seen[name] ?? -1) + 1) }))
      .filter(({ nth }) => nth < 2) // (two rows of a list are enough)
  })
/** Everything somebody could see or hear of the window, without what only moves */
const look = () =>
  [...document.querySelectorAll('body *')]
    .map((e) => {
      const own = [...e.childNodes].filter((n) => n.nodeType === 3).map((n) => n.textContent).join('')
      const marks = [...e.attributes].filter((a) => /^(aria-|data-|disabled|inert|hidden|role|value|class)/.test(a.name)).map((a) => `${a.name}=${a.value}`)
      return `${e.tagName}${own}${marks.join()}`
    })
    .join('\n')

const launcher = engine === 'webkit' ? webkit : chromium
const browser = await launcher.launch({ channel: engine === 'msedge' || engine === 'chrome' ? engine : undefined })
console.log(`engine: ${engine} ${browser.version()}`)
const context = await browser.newContext({ viewport: { width: 552, height: 780 } })
await context.addInitScript(() => localStorage.setItem('ithmo.tips.seen', '["send","clipboard","shelf"]'))
const open = async ([, query, act]) => {
  const p = await context.newPage()
  await p.goto(`${base}?mock=${query}&os=mac`)
  await p.waitForSelector('#root button')
  await p.waitForTimeout(900)
  await act?.(p)
  // (on a slow computer the screen before it can still be fading out, and its keys count too)
  for (let [last, same] = [-1, 0], i = 0; same < 3 && i < 40; i++) {
    const n = await p.locator('button, [role="switch"], [role="radio"], a[href]').filter({ visible: true }).count()
    same = n === last ? same + 1 : 0
    last = n
    await p.waitForTimeout(100)
  }
  return p
}

const jobs = []
const states = STATES.filter(([name]) => !only || only.split(',').includes(name))
await Promise.all(
  states.map(async (state, i) => {
    await new Promise((r) => setTimeout(r, i * 250))
    const p = await open(state)
    for (const key of await keysOf(p)) jobs.push({ state, key })
    await p.close()
  }),
)
const silent = []
let pressed = 0
let asked = 0
const all = jobs.length
await Promise.all(
  Array.from({ length: Number(arg('jobs', '3')) }, async () => {
    for (let job = jobs.shift(); job; job = jobs.shift()) {
      const { state, key } = job
      const p = await open(state)
      try {
        const calls = await p.evaluate((ms) => {
          window.__mock.slow = ms
          return window.__mock.calls.length
        }, SLOW)
        const el = p.locator('button, [role="switch"], [role="radio"], a[href]').filter({ visible: true })
        const at = await el.evaluateAll((els, { name, nth }) => {
          const same = els.map((k, i) => [i, (k.getAttribute('aria-label') || k.textContent.trim() || k.labels?.[0]?.textContent || (k.getAttribute('aria-labelledby') ?? '').split(' ').map((id) => document.getElementById(id)?.textContent ?? '').join(' ')).trim().replace(/\s+/g, ' ')]).filter(([, n]) => n === name)
          return same[nth]?.[0] ?? -1
        }, key)
        if (at < 0) continue
        const target = el.nth(at)
        await target.scrollIntoViewIfNeeded({ timeout: 4000 })
        await target.hover({ timeout: 10_000 })
        await p.waitForTimeout(250)
        const before = await p.evaluate(look)
        await target.click({ timeout: 10_000 })
        pressed++
        await p.waitForTimeout(SOON)
        const [after, cmds] = await p.evaluate(`[(${look})(), window.__mock.calls.slice(${calls}).map((c) => c.cmd).filter((c) => !/^plugin:(event|window|webview)|portal_(pressed|screen|looking)/.test(c))]`)
        if (cmds.length) asked++
        if (before === after) silent.push([state[0], key.name, cmds.join(', ') || 'asks nothing'])
      } catch (e) {
        // (a page that was slow to settle, or something passing over the key: once more, on a new page)
        if (!job.again) jobs.push({ ...job, again: true })
        else {
          // (what stood in the way is in the last lines, not in the first)
          const said = String(e.message).split('\n').map((l) => l.trim()).filter(Boolean)
          silent.push([state[0], key.name, `couldn’t be pressed: ${said[0].slice(0, 120)} … ${said.slice(-3).join(' · ').slice(0, 300)}`])
        }
      } finally {
        await p.close()
      }
    }
  }),
)
await browser.close()
const wrong = silent.filter(([s, k]) => !FINE.some(([fs, fk]) => (fs === '*' || fs === s) && k.startsWith(fk)))
for (const [s, k, what] of wrong) console.log(`✗ ${s}: “${k}” shows nothing (${what})`)
console.log(`slow-keys: ${pressed} of ${all} keys pressed, ${asked} of them ask for something, ${wrong.length} show nothing within ${SOON} ms`)
process.exit(wrong.length ? 1 : 0)
