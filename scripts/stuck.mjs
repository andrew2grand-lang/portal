// Evidence, not a check: opens the same few screens over and over, a few pages at once, and writes down
// everything about whatever stays invisible.  --engine=webkit --minutes=10 --jobs=6
import { chromium, webkit } from 'playwright'

const arg = (name, fallback) => process.argv.find((a) => a.startsWith(`--${name}=`))?.slice(name.length + 3) ?? fallback
const base = process.env.PORTAL_URL ?? 'http://localhost:5180/'
const engine = arg('engine', 'webkit')
const until = Date.now() + Number(arg('minutes', '10')) * 60_000
const browser = await (engine === 'webkit' ? webkit : chromium).launch({ channel: engine === 'msedge' ? engine : undefined })
console.log(`engine: ${engine} ${browser.version()}`)

/** Every ancestor of what should be seen that's see-through, and what moves it */
const LOOK = () => {
  const one = (el) => {
    const c = getComputedStyle(el)
    return {
      what: `${el.tagName.toLowerCase()}.${String(el.className).slice(0, 40)}`,
      view: el.dataset.stageView,
      opacity: c.opacity, transform: c.transform, filter: c.filter, visibility: c.visibility, display: c.display,
      style: el.getAttribute('style'),
      box: (({ x, y, width, height }) => [x, y, width, height].map(Math.round))(el.getBoundingClientRect()),
      kids: el.childElementCount,
      moves: el.getAnimations().map((a) => ({
        state: a.playState, pending: a.pending, at: a.currentTime, start: a.startTime, rate: a.playbackRate, replace: a.replaceState,
        timing: (({ duration, delay, fill, progress }) => ({ duration, delay, fill, progress }))(a.effect.getComputedTiming()),
        frames: a.effect.getKeyframes().map((k) => ({ offset: k.offset, opacity: k.opacity, transform: k.transform, filter: k.filter })),
      })),
    }
  }
  const targets = [...document.querySelectorAll('[data-stage-view], [role="dialog"], [data-stage-card]')]
  const seen = new Set()
  const wrong = []
  for (const t of targets)
    for (let el = t; el && el !== document.documentElement; el = el.parentElement) {
      if (seen.has(el)) continue
      seen.add(el)
      if (Number(getComputedStyle(el).opacity) < 0.95 || getComputedStyle(el).visibility === 'hidden') wrong.push(one(el))
    }
  const card = document.querySelector('[data-stage-card]')
  const empty = !card || !card.innerText.trim()
  return {
    wrong, empty,
    views: [...document.querySelectorAll('[data-stage-view]')].map(one),
    card: empty ? card?.outerHTML.slice(0, 1500) : undefined,
    now: performance.now(), timeline: document.timeline.currentTime, visible: document.visibilityState, all: document.getAnimations().length,
  }
}
/** Everything that happens to a screen's or a sheet's fading */
const RECORD = () => {
  const log = (window.__log = [])
  const its = (el) => /_over_|_view_/.test(String(el.className)) && String(el.className).slice(0, 8)
  const say = (el, ...what) => log.push([Math.round(performance.now()), its(el), ...what])
  const { animate } = Element.prototype
  Element.prototype.animate = function (frames, how) {
    const a = animate.call(this, frames, how)
    if (its(this)) {
      const which = Object.keys(frames).join()
      say(this, 'animate', which, JSON.stringify(frames[which]), how.duration)
      a.addEventListener('finish', () => say(this, 'finish event', which))
      const { cancel } = a
      a.cancel = () => (say(this, 'cancel', which, a.playState, a.currentTime, String(new Error().stack).split('\n').slice(1, 5).map((l) => l.replace(/https?:.*\//, '')).join(' < ')), cancel.call(a))
    }
    return a
  }
  new MutationObserver((all) => {
    for (const m of all) {
      if (m.type === 'attributes' && its(m.target)) say(m.target, 'style', m.target.getAttribute('style'))
      for (const n of m.addedNodes) if (n.nodeType === 1) for (const el of [n, ...n.querySelectorAll('*')]) if (its(el)) say(el, 'added', el.getAttribute('style'))
      for (const n of m.removedNodes) if (n.nodeType === 1 && its(n)) say(n, 'removed')
    }
  }).observe(document, { subtree: true, childList: true, attributes: true, attributeFilter: ['style'] })
}
const key = (p, name) => p.getByRole('button', { name, exact: true }).first()
const frames = (p) => p.evaluate(() => new Promise((done) => { let n = 0; const t = performance.now(); const f = () => (++n === 10 ? done(Math.round(performance.now() - t)) : requestAnimationFrame(f)); requestAnimationFrame(f) }))

const SCREENS = {
  chosen: ['online&devices=2&devices=1&still=1', async (p, see) => {
    await p.waitForTimeout(400)
    await see('opened')
    await p.getByRole('checkbox').nth(1).click()
    await p.waitForTimeout(500)
    await see('one chosen')
  }],
  report: ['sending&long=1&devices=2', async (p, see) => {
    for (const time of ['first', 'second', 'third', 'again']) {
      await key(p, 'About this speed').click()
      await p.waitForTimeout(450)
      await key(p, 'Seems far too slow? Report it').click()
      await p.waitForTimeout(500)
      await see(`the sheet, ${time}`)
      if (time !== 'again') await p.keyboard.press('Escape')
      await p.waitForTimeout(500)
    }
    await key(p, 'Save report').click()
    await p.waitForTimeout(700)
    await see('saved')
  }],
  tabs: ['online&devices=2', async (p, see) => {
    for (const name of ['Clipboard', 'Shelf', 'Send', 'Clipboard', 'Settings', 'Send']) {
      await key(p, name).click().catch(() => {})
      await p.waitForTimeout(name === 'Shelf' ? 60 : 180)
    }
    await p.waitForTimeout(600)
    await see('at rest')
  }],
}

const count = {}
const found = {}
const names = Object.keys(SCREENS).filter((n) => arg('only', n) === n)
let turn = 0
await Promise.all(Array.from({ length: Number(arg('jobs', '6')) }, async () => {
  const context = await browser.newContext({ colorScheme: 'light' })
  while (Date.now() < until) {
    const name = names[turn++ % names.length]
    const [query, steps] = SCREENS[name]
    const page = await context.newPage()
    await page.setViewportSize({ width: 552, height: 780 })
    await page.addInitScript(RECORD)
    await page.addInitScript(() => localStorage.setItem('ithmo.tips.seen', '["send","clipboard","shelf"]'))
    count[name] = (count[name] ?? 0) + 1
    const see = async (when) => {
      const first = await page.evaluate(LOOK)
      if (!first.wrong.length && !first.empty) return
      // Does it get there by itself?
      await page.waitForTimeout(3000)
      const later = await page.evaluate(LOOK)
      const stuck = later.wrong.length || later.empty
      const id = `${name}, ${when}: ${stuck ? 'STUCK' : 'late'}`
      found[id] = (found[id] ?? 0) + 1
      if (found[id] > (stuck ? 4 : 1)) return
      console.log(`\n=== ${id}; ten frames take ${await frames(page)} ms`)
      console.log(`first: ${JSON.stringify(first)}`)
      if (stuck) console.log(`3 s later: ${JSON.stringify(later)}`)
      if (stuck) console.log(`what happened:\n${(await page.evaluate(() => window.__log.slice(-40))).map((l) => `  ${l.join(' | ')}`).join('\n')}`)
      if (stuck) {
        await page.setViewportSize({ width: 700, height: 800 })
        await page.waitForTimeout(500)
        const after = await page.evaluate(LOOK)
        console.log(`after a new size: ${after.wrong.length || after.empty ? 'still so' : 'it’s there'}`)
      }
    }
    try {
      await page.goto(`${base}?mock=${query}&os=mac`, { timeout: 60_000 })
      await page.waitForFunction(() => document.body.innerText.trim().length > 0, null, { timeout: 60_000 })
      await steps(page, see)
    } catch (e) {
      const id = `${name}: ${String(e.message).split('\n')[0]}`
      found[id] = (found[id] ?? 0) + 1
    }
    await page.close()
  }
  await context.close()
}))
await browser.close()
console.log(`\nopened: ${JSON.stringify(count)}\nfound: ${JSON.stringify(found, null, 1)}`)
