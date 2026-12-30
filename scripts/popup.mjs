// Ithmo's own pop-up, frame by frame (Mission 11 §7.1; ref 11). Plays every message of the app's table
// (src/dev/popupMessages.ts) in the page's preview, records every frame that's drawn, and
// checks (the rules: popup-judge.mjs):
//   - it grows from its middle and its lower edge: neither moves by more than half a pixel while it opens
//     and gets small again, also when it turns round half way, and it never jumps;
//   - nothing on it runs into anything else, and no word leaves the shape;
//   - small and open it's as wide as its words, as wide as it told the app, and never wider than 230 and
//     460 px; what's too long gives way in the right place, and the keys are always whole;
//   - it comes up and goes down in the middle, one at a time, and says once that it has gone; what happens
//     quickly one after the other (open, small, open; gone while it opens; the next one while it goes) ends
//     as it should;
//   - a press, of the mouse or told by the app, is exactly one `popup_press` with what was pressed, and the
//     key under the pointer looks the same whoever says where the pointer is;
//   - its page is see-through around it, and has its edge and the light on it, a whole pixel each at 1×;
//   - it's always dark, the same picture dot for dot on a light and on a dark computer, also when that
//     changes while it's up (Mission 12, item 38);
//   - a screen reader is told the whole message once; with reduced motion nothing moves.
//
// Usage: node scripts/with-dev-server.mjs scripts/popup.mjs [--engine=chromium|webkit|msedge|chrome]
//   [--only=part of a case's name] [--jobs=6]
import { chromium, webkit } from 'playwright'
import { judgeCalm, judgeMove, judgeRest } from './popup-judge.mjs'

const arg = (name, fallback) => process.argv.find((a) => a.startsWith(`--${name}=`))?.slice(name.length + 3) ?? fallback
const base = process.env.PORTAL_URL ?? 'http://localhost:5180/'
const engine = arg('engine', 'chromium')
const only = arg('only', '')
const launcher = engine === 'webkit' ? webkit : chromium
const channel = engine === 'msedge' || engine === 'chrome' ? engine : undefined
const browser = await launcher.launch({ channel })
console.log(`engine: ${engine} ${browser.version()}`)

/** Its window (tokens.css: --popup-window-w, --popup-window-h, --popup-foot) */
const WINDOW = { width: 560, height: 170 }
const FOOT = 110
const MIDDLE = 280
const MOST = { small: 230, open: 460 }

/* ---- Recording ----------------------------------------------------------------- */

/** Runs in the page: what's there on every frame */
const RECORDER = () => {
  const round = (n) => Math.round(n * 1000) / 1000
  const box = (el, o) => {
    const r = el.getBoundingClientRect()
    return { x: round(r.x), y: round(r.y), w: round(r.width), h: round(r.height), o: round(o) }
  }
  /** One frame: the shapes and what's on them */
  const look = (ms) => {
    const known = new Map()
    const shows = (el) => {
      if (!el || el === document.documentElement) return 1
      let o = known.get(el)
      if (o === undefined) known.set(el, (o = Number(getComputedStyle(el).opacity) * shows(el.parentElement)))
      return o
    }
    const shapes = []
    const pieces = []
    for (const el of document.querySelectorAll('[data-popup]')) {
      const inside = el.querySelector('[data-popup-inside]')
      const [a, b] = [el.getBoundingClientRect(), inside.getBoundingClientRect()]
      shapes.push({ ...box(el, shows(el)), clips: getComputedStyle(inside).overflowX === 'clip' && Math.abs(a.width - b.width) < 0.5 && Math.abs(a.height - b.height) < 0.5 })
      for (const p of el.querySelectorAll('[data-piece]')) {
        const kind = p.dataset.piece
        const all = kind === 'keys' ? [...p.children] : [p]
        for (const one of all) {
          const words = (one.getAttribute('aria-label') ?? one.textContent).trim()
          pieces.push({ kind, name: kind === 'icon' ? 'the icon' : `“${words.length > 30 ? `${words.slice(0, 29)}…` : words}”`, ...box(one, shows(one)) })
        }
      }
    }
    return { ms, shapes, pieces }
  }
  let film = []
  let running = false
  const tick = (ms) => {
    if (!running) return
    film.push(look(ms))
    requestAnimationFrame(tick)
  }
  const same = (a, b) => JSON.stringify([a.shapes, a.pieces]) === JSON.stringify([b.shapes, b.pieces])
  window.__film = {
    look: () => look(performance.now()),
    start() {
      film = [look(performance.now())]
      window.__film.acted = Infinity
      running = true
      requestAnimationFrame(tick)
    },
    acted: Infinity,
    /** Nothing has moved for ten frames, all of them after what was done last (and not in the moment
        before it begins) */
    still: () => {
      const since = film.filter((f) => f.ms > window.__film.acted + 60)
      return since.length > 10 && since.slice(-10).every((f) => same(f, since.at(-1)))
    },
    stop() {
      running = false
      return film
    },
    said: [],
  }
  // What a screen reader is told, each time it's told something
  for (const role of ['status', 'alert']) {
    const place = document.querySelector(`[role="${role}"]`)
    new MutationObserver(() => place.textContent && window.__film.said.push([role, place.textContent])).observe(place, { childList: true, characterData: true, subtree: true })
  }
}

/** The page with nothing on it yet, and a way to make something happen and see all of it. (On a light computer:
    it's dark all the same) */
async function open({ scale = 1, motion = 'no-preference', computer = 'light' } = {}) {
  const context = await browser.newContext({ viewport: WINDOW, deviceScaleFactor: scale, reducedMotion: motion, colorScheme: computer })
  context.setDefaultTimeout(15_000)
  const page = await context.newPage()
  const errors = []
  page.on('pageerror', (e) => errors.push(e.message))
  page.on('console', (m) => m.type() === 'error' && errors.push(m.text()))
  await page.goto(`${base}?view=popup&msg=none&still=1&ground=none`)
  await page.waitForSelector('[data-popup-page]', { state: 'attached', timeout: 60_000 })
  // (its own letters: what's measured is their width)
  await page.waitForFunction(() => [...document.fonts].some((f) => f.status === 'loaded'))
  await page.evaluate(RECORDER)
  return {
    page,
    errors,
    close: () => context.close(),
    /** What the page has told the app since the last time, without `popup_ready` */
    told: () => page.evaluate(() => window.__popup.calls.splice(0).filter((c) => c.cmd !== 'popup_ready')),
    does: (js, ...args) => page.evaluate(([js, args]) => new Function('app', '...args', js)(window.__popup, ...args), [js, args]),
    /** Films what follows until it's still. `js` runs in the page, with `app` = window.__popup */
    async film(js, ...args) {
      await page.evaluate(() => window.__film.start())
      await page.evaluate(([js, args]) => new Function('app', '...args', `return (async () => { const wait = (ms) => new Promise((r) => setTimeout(r, ms)); ${js}; window.__film.acted = performance.now() })()`)(window.__popup, ...args), [js, args])
      await page.waitForFunction(() => window.__film.still())
      return page.evaluate(() => window.__film.stop())
    },
    look: () => page.evaluate(() => window.__film.look()),
  }
}

/* ---- What's checked ---------------------------------------------------------------- */

const problems = []
let films = 0
const names = await (async () => {
  const page = await browser.newPage()
  await page.goto(`${base}?view=popup&msg=none&still=1&ground=none`)
  await page.waitForFunction(() => window.__popup, null, { timeout: 60_000 })
  const names = await page.evaluate(() => window.__popup.names)
  await page.close()
  return names
})()

/** Every message: it comes, opens, gets small, turns round on its way, and goes */
const everyMessage = (some) => ({
  name: `every message: ${some[0]} to ${some.at(-1)}`,
  async run(no) {
    const it = await open()
    for (const name of some) {
      const wrong = (step, list) => list.forEach((p) => no(`${name}, ${step}: ${p.what}: ${p.text}`))
      const comes = await it.film('app.show(args[0])', name)
      const [size, ...more] = await it.told()
      if (size?.cmd !== 'popup_size' || more.length) {
        no(`${name}: it told the app ${[size, ...more].map((c) => c?.cmd).join(', ')} as it came, not its size once`)
        continue
      }
      const place = { foot: FOOT, middle: MIDDLE, small: size.args.small, open: size.args.open }
      wrong('comes', judgeMove(comes, place, { goes: 'comes', ends: 'small' }))
      wrong('small', judgeRest(comes.at(-1), { ...place, is: 'small', max: MOST.small }))
      const opens = await it.film('app.open(true)')
      wrong('opens', judgeMove(opens, place, { goes: 'opens', ends: 'open' }))
      wrong('open', judgeRest(opens.at(-1), { ...place, is: 'open', max: MOST.open }))
      wrong('open', (await it.page.evaluate(CUT, name.startsWith('long_'))).map((text) => ({ what: 'cut', text })))
      wrong('gets small', judgeMove(await it.film('app.open(false)'), place, { goes: 'closes', ends: 'small' }))
      wrong('turns round', judgeMove(await it.film('app.open(true); await wait(90); app.open(false); await wait(70); app.open(true); await wait(120); app.open(false)'), place, { goes: 'turns', ends: 'small' }))
      wrong('goes', judgeMove(await it.film('app.leave()'), place, { goes: 'goes', ends: 'gone' }))
      films += 5
      const last = await it.told()
      if (JSON.stringify(last.map((c) => [c.cmd, c.args.id])) !== JSON.stringify([['popup_gone', size.args.id]])) no(`${name}: as it went it told the app ${JSON.stringify(last)}, not once that it has gone`)
    }
    it.errors.forEach((e) => no(e))
    await it.close()
  },
})
/** In the page: words that are cut although they aren't too long, and keys that are cut at all */
const CUT = (long) => {
  const wrong = []
  const cut = (el) => el.scrollWidth > el.clientWidth + 1
  const shape = document.querySelector('[data-popup]')
  for (const key of shape.querySelectorAll('[data-piece="keys"] button')) if (cut(key)) wrong.push(`the key “${key.textContent}” is cut`)
  const words = [...shape.querySelectorAll('[data-piece="title"] > *, [data-piece="line"] > *')].filter((el) => cut(el))
  if (!long && words.length) wrong.push(`“${words[0].textContent}” is cut, and it isn’t long`)
  if (!long && shape.querySelectorAll('[data-piece="title"] > *').length > 1) wrong.push('its name is cut, and it isn’t long')
  // In a line only a name is shortened: what happened stands there to its last word
  for (const el of words.filter((el) => el.closest('[data-piece="line"]'))) wrong.push(`“${el.textContent}” is cut at its end`)
  // …and in a name the dots stand right behind a whole letter
  const [head, dots] = shape.querySelectorAll('[data-piece="title"] > *')
  if (dots && dots.textContent === '…' && dots.getBoundingClientRect().width > 1) {
    const range = document.createRange()
    const text = head.firstChild
    const edge = head.getBoundingClientRect().right
    const ends = [...text.data].map((_, i) => (range.setStart(text, i), range.setEnd(text, i + 1), range.getBoundingClientRect().right))
    // (the last letter that shows is the last that's there: it can end a little sooner than it would in front of the next)
    const near = Math.min(...ends.map((e) => (e <= edge ? Math.max(0, edge - e - 1) : e - edge)))
    if (near > 0.6) wrong.push(`its name is cut through a letter (${near.toFixed(1)} px off)`)
  }
  return wrong
}

/** Things that happen quickly one after the other: [name, what happens, what's there at the end, what the app is told] */
const QUICK = [
  ['it opens, gets small and opens again within 0.2 s', "app.show('arrived'); await wait(650); app.open(true); await wait(80); app.open(false); await wait(80); app.open(true)", { open: true, says: '3 photos arrived' }, ['popup_size 1']],
  ['it’s told to go while it opens', "app.show('arrived'); await wait(650); app.open(true); await wait(90); app.leave()", null, ['popup_size 1', 'popup_gone 1']],
  ['it’s told to go while it comes up', "app.show('arrived'); await wait(120); app.leave()", null, ['popup_size 1', 'popup_gone 1']],
  ['it’s taken back before it’s there', "app.show('wants_to_send'); app.leave()", null, ['popup_gone 1']],
  ['the next one comes while it goes', "app.show('not_shared'); await wait(650); app.leave(); await wait(60); app.show('arrived')", { says: '3 photos arrived' }, ['popup_size 1', 'popup_gone 1', 'popup_size 2']],
  ['another kind: the one there goes first', "app.show('not_shared'); await wait(650); app.open(true); await wait(500); app.show('stopped')", { says: 'Transfer stopped' }, ['popup_size 1', 'popup_size 2']],
  ['three at once: only the newest is seen', "app.show('not_shared'); await wait(650); app.show('arrived'); await wait(30); app.show('stopped')", { says: 'Transfer stopped' }, ['popup_size 1', 'popup_size 3']],
  ['the same kind while it’s small: other words in its place', "app.show('arrived'); await wait(650); app.show('long_file')", { says: 'The_Big_K' }, ['popup_size 1', 'popup_size 2'], 'changes'],
  ['the same kind while it’s open, wider', "app.show('arrived'); await wait(650); app.open(true); await wait(700); app.show('arrived_many')", { open: true, says: '427 files arrived' }, ['popup_size 1', 'popup_size 2'], 'changes'],
  ['the same kind while it’s open, narrower', "app.show('arrived_many'); await wait(650); app.open(true); await wait(700); app.show('arrived_file')", { open: true, says: 'plan.pdf arrived' }, ['popup_size 1', 'popup_size 2'], 'changes'],
  ['the same kind while it’s open, the same keys further over', "app.show('arrived'); await wait(650); app.open(true); await wait(700); app.show('long_file')", { open: true, says: 'The_Big_K' }, ['popup_size 1', 'popup_size 2'], 'changes'],
  ['the same kind twice in a row', "app.show('arrived'); await wait(650); app.open(true); await wait(700); app.show('arrived_many'); await wait(70); app.show('arrived_folder')", { open: true, says: 'Site photos arrived' }, ['popup_size 1', 'popup_size 2', 'popup_size 3'], 'changes'],
]
const quickly = ([name, js, end, told, changes]) => ({
  name,
  async run(no) {
    const it = await open()
    const film = await it.film(js)
    films++
    const calls = await it.told()
    const said = calls.map((c) => `${c.cmd} ${c.args.id}`)
    if (said.join() !== told.join()) no(`the app was told ${said.join(', ')}, not ${told.join(', ')}`)
    const two = film.filter((f) => f.shapes.filter((s) => s.o > 0.05).length > 1).length
    if (two) no(`two pop-ups at once, for ${two} frames`)
    const last = film.at(-1)
    const [shape] = last.shapes
    if (!end) {
      if (shape) no('it’s still there at the end')
    } else {
      const size = calls.filter((c) => c.cmd === 'popup_size').at(-1)?.args
      const title = last.pieces.filter((p) => p.kind === 'title')
      if (title.length !== 1 || !title[0].name.includes(end.says)) no(`at the end it says ${title.map((t) => t.name).join(' and ')}, not “${end.says}”`)
      const widths = calls.filter((c) => c.cmd === 'popup_size').flatMap((c) => [c.args.small, c.args.open])
      const place = { foot: FOOT, middle: MIDDLE, small: size.small, open: size.open }
      const what = judgeMove(film.slice(-14), place, { goes: 'turns', ends: end.open ? 'open' : 'small' }).filter((p) => p.what === 'the end')
      if (changes) {
        // From the moment it stood: it doesn't go, it doesn't come, and only its width changes with its words
        const stood = film.slice(film.findIndex((f) => f.shapes[0]?.o > 0.999))
        if (stood.some((f) => !(f.shapes[0]?.o > 0.99))) no('it went away for a moment')
        const most = { ...place, small: Math.min(...widths), open: Math.max(...widths) }
        what.push(...judgeMove(stood, most, { goes: 'changes', ends: end.open ? 'open' : 'small' }).filter((p) => p.what !== 'the end'))
      }
      what.forEach((p) => no(`${p.what}: ${p.text}`))
    }
    it.errors.forEach((e) => no(e))
    await it.close()
  },
})

/** Pressed and pointed at, by the mouse and by the app's word: every key there is */
const PRESSED = ['not_shared', 'arrived', 'arrived_many', 'wants_to_send', 'wants_to_pair', 'not_synced', 'not_synced_busy', 'clipboard_not_sent', 'stopped']
const presses = (some) => ({
  name: `one press, one popup_press: ${some.join(', ')}`,
  async run(no) {
    const it = await open()
    const middle = (selector) => it.page.evaluate((q) => { const r = document.querySelector(q).getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2] }, selector)
    const pressed = async (say, does, id) => {
      await it.page.waitForTimeout(40)
      const got = (await it.told()).filter((c) => c.cmd === 'popup_press').map((c) => `${c.args.does} ${c.args.id}`)
      if (got.join() !== `${does} ${id}`) no(`${say}: the app was told ${got.join(', ') || 'nothing'}, not ${does} ${id}`)
      // (the next one is another press)
      await it.page.waitForTimeout(310)
    }
    const looks = (does) => it.page.evaluate((does) => { const cs = getComputedStyle(document.querySelector(`[data-does="${does}"]`)); return [cs.backgroundColor, cs.color, cs.transform].join(' ') }, does)
    let id = 0
    for (const name of some) {
      await it.film('app.show(args[0])', name)
      id++
      await it.told()
      const [x, y] = [MIDDLE, FOOT - 16]
      await it.page.mouse.click(x, y)
      await pressed(`${name}, small, clicked`, 'tap', id)
      await it.does('app.press(args[0], args[1])', x, y)
      await pressed(`${name}, small, pressed by the app`, 'tap', id)
      await it.film('app.open(true)')
      const keys = await it.page.evaluate(() => [...document.querySelectorAll('[data-piece="keys"] [data-does]')].map((k) => k.dataset.does))
      for (const does of keys) {
        const [kx, ky] = await middle(`[data-piece="keys"] [data-does="${does}"]`)
        const plain = await looks(does)
        await it.page.mouse.move(kx, ky)
        const mouse = await looks(does)
        await it.page.mouse.click(kx, ky)
        await pressed(`${name}, “${does}”, clicked`, does, id)
        await it.page.mouse.move(2, 2)
        await it.does('app.point(args[0], args[1])', kx, ky)
        await it.page.waitForTimeout(40)
        const told = await looks(does)
        const others = await it.page.evaluate(() => [...document.querySelectorAll('[data-hover]')].map((k) => k.dataset.does))
        if (others.join() !== does) no(`${name}: with the pointer on “${does}” these look it: ${others.join(', ') || 'none'}`)
        if (mouse === plain) no(`${name}, “${does}”: nothing to see under the pointer`)
        if (told !== mouse) no(`${name}, “${does}”: under the mouse it’s ${mouse}, by the app’s word ${told}`)
        // …and where the web view heard of the press too, a real click comes right after (all of it in the
        // page: on a busy computer a click from out here can take longer than a press looks pressed)
        const down = await it.page.evaluate(async ([x, y]) => {
          window.__popup.press(x, y)
          let down = false
          for (let i = 0; i < 3; i++) down ||= await new Promise((r) => requestAnimationFrame(() => r(!!document.querySelector('[data-down]'))))
          // (what's there can be a key's drawing, which has no click() of its own)
          document.elementFromPoint(x, y).dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true }))
          return down
        }, [kx, ky])
        if (!down) no(`${name}, “${does}”: it doesn’t look pressed`)
        await pressed(`${name}, “${does}”, pressed by the app and clicked`, does, id)
        await it.page.mouse.move(2, 2)
        await it.does('app.point(null)')
        await it.page.waitForTimeout(40)
        if (await it.page.evaluate(() => document.querySelector('[data-hover], [data-down]'))) no(`${name}, “${does}”: it still looks pointed at`)
      }
      // The card beside its keys: on its words, and at its very edge
      const [tx, ty] = await middle('[data-piece="title"]')
      await it.page.mouse.click(tx, ty)
      await pressed(`${name}, open, on its title`, 'card', id)
      await it.does('app.press(args[0], args[1])', MIDDLE, FOOT - 2)
      await pressed(`${name}, open, at its lower edge`, 'card', id)
      // …and beside it nothing of the page takes a click
      const around = await it.page.evaluate(() => { const r = document.querySelector('[data-popup]').getBoundingClientRect(); return [[r.x - 6, r.y + 20], [r.right + 6, r.y + 20], [r.x + 60, r.y - 6], [r.x + 60, r.bottom + 6]].filter(([x, y]) => document.elementFromPoint(x, y)?.closest('[data-popup-page]')) })
      if (around.length) no(`${name}: the page takes clicks beside the pop-up (${around.join('; ')})`)
      await it.film('app.leave()')
      await it.told()
    }
    it.errors.forEach((e) => no(e))
    await it.close()
  },
})

/** What a screen reader is told */
const spoken = {
  name: 'a screen reader hears it once',
  async run(no) {
    const it = await open()
    for (const [name, role, says] of [
      ['not_shared', 'status', 'Not shared. “Tor Browser” marks copies as private. Send anyway: you can do that in Ithmo’s window too.'],
      ['wants_to_send', 'alert', 'Anna’s laptop wants to send. 3 files, 24 MB. Decline or Accept: you can do that in Ithmo’s window too.'],
      ['clipboard_sent', 'status', 'Clipboard sent. To Desk PC.'],
    ]) {
      await it.film("app.show(args[0]); await wait(650); app.open(true); await wait(500); app.open(false); await wait(500); app.leave()", name)
      const said = await it.page.evaluate(() => window.__film.said.splice(0))
      if (JSON.stringify(said) !== JSON.stringify([[role, says]])) no(`${name}: it was told ${JSON.stringify(said)}`)
    }
    await it.close()
  },
}

/** With reduced motion */
const calm = {
  name: 'reduced motion: it only fades',
  async run(no) {
    const it = await open({ motion: 'reduce' })
    for (const name of ['arrived', 'long_file', 'clipboard_sent']) {
      const film = await it.film("app.show(args[0]); await wait(500); app.open(true); await wait(80); app.open(false); await wait(400); app.open(true); await wait(500); app.leave()", name)
      films++
      const calls = await it.told()
      const size = calls.find((c) => c.cmd === 'popup_size').args
      judgeCalm(film, { foot: FOOT, middle: MIDDLE, small: size.small, open: size.open }).forEach((p) => no(`${name}: ${p.what}: ${p.text}`))
      if (!film.some((f) => f.shapes.some((s) => s.o > 0.99 && Math.abs(s.w - size.open) < 0.5))) no(`${name}: it never was open`)
      if (!film.some((f) => f.shapes.some((s) => s.o > 0.2 && s.o < 0.8))) no(`${name}: it doesn’t fade`)
      if (film.at(-1).shapes.length || calls.filter((c) => c.cmd === 'popup_gone').length !== 1) no(`${name}: it hasn’t gone`)
    }
    await it.close()
  },
}

/** Pixels: see-through around it, and its edge, at 1× (a 1080p monitor) and at 2× */
const pixels = (scale) => ({
  name: `its pixels, ${scale}×`,
  async run(no) {
    const it = await open({ scale })
    for (const is of ['small', 'open']) {
      if (is === 'small') await it.film("app.show('not_shared')")
      else await it.film('app.open(true)')
      const shape = (await it.look()).shapes[0]
      const png = (await it.page.screenshot({ omitBackground: true })).toString('base64')
      const got = await it.page.evaluate(
        async ([src, s, scale]) => {
          const img = new Image()
          img.src = `data:image/png;base64,${src}`
          await img.decode()
          const c = document.createElement('canvas')
          c.width = img.width
          c.height = img.height
          const g = c.getContext('2d')
          g.drawImage(img, 0, 0)
          const at = (x, y) => [...g.getImageData(Math.round(x * scale), Math.round(y * scale), 1, 1).data]
          const face = at(s.x + s.w / 2 + 3, s.y + 5)
          // From above into its edge, pixel by pixel: how many rows are neither what's behind it nor its face
          const rows = []
          for (let y = Math.round(s.y * scale) - 4; y < Math.round(s.y * scale) + 8; y++) rows.push([...g.getImageData(Math.round((s.x + s.w / 2) * scale), y, 1, 1).data])
          const below = Math.round((s.y + s.h) * scale) - 1
          const low = (part) => [...g.getImageData(Math.round((s.x + s.w * part) * scale), below, 1, 1).data]
          return { corner: at(1, 1), side: at(4, 85), face, rows, left: low(0.22), right: low(0.78), edge: getComputedStyle(document.documentElement).getPropertyValue('--pop-hair').trim() }
        },
        [png, shape, scale],
      )
      const say = (what) => no(`${is}: ${what}`)
      if (got.corner[3] || got.side[3]) say(`the window isn’t see-through beside it (${got.corner}; ${got.side})`)
      if (got.face[3] !== 255) say(`its face is see-through (${got.face})`)
      const hair = [1, 3, 5].map((i) => parseInt(got.edge.slice(i, i + 2), 16))
      const near = (a, b, by) => a.slice(0, 3).every((v, i) => Math.abs(v - b[i]) <= by)
      const lines = got.rows.filter((r) => r[3] === 255 && near(r, hair, 6)).length
      if (lines < 1 || lines > 2 * scale) say(`its upper edge is ${lines} pixels of its own colour, not one or two (${got.rows.map((r) => r.join('.')).join(' ')})`)
      const [l, r] = [got.left, got.right]
      if (!(l[2] > l[0] + 40)) say(`the light on its lower edge isn’t blue on the left (${l})`)
      if (!(r[0] > r[2] + 40)) say(`…nor orange on the right (${r})`)
    }
    await it.close()
  },
})

/** The owner, 26 Dec: "the pop-up should stay in dark mode even if someone puts the app in light mode" */
const alwaysDark = {
  name: 'always dark: the same picture, dot for dot, whatever the computer is set to',
  async run(no) {
    const [light, dark] = [await open({ computer: 'light' }), await open({ computer: 'dark' })]
    const picture = async (it) => (await it.page.screenshot({ omitBackground: true })).toString('base64')
    for (const name of ['not_shared', 'arrived', 'wants_to_send', 'clipboard_sent'])
      for (const is of ['small', 'open']) {
        for (const it of [light, dark]) await (is === 'small' ? it.film('app.show(args[0])', name) : it.film('app.open(true)'))
        const [a, b] = [await picture(light), await picture(dark)]
        if (a !== b) no(`${name}, ${is}: another picture on a dark computer than on a light one`)
        // …and it changes while it's up
        await light.page.emulateMedia({ colorScheme: 'dark' })
        await light.page.waitForTimeout(120)
        if ((await picture(light)) !== a) no(`${name}, ${is}: it changes with the computer`)
        await light.page.emulateMedia({ colorScheme: 'light' })
        const [r, g, bl] = await light.page.evaluate(() => getComputedStyle(document.querySelector('[data-popup]')).color.match(/\d+/g).map(Number))
        if (Math.min(r, g, bl) < 200) no(`${name}, ${is}: its words are ${[r, g, bl]}, not light on dark`)
      }
    for (const it of [light, dark]) {
      it.errors.forEach((e) => no(e))
      await it.close()
    }
  },
}

/* ---- The run ------------------------------------------------------------------------- */

const inParts = (list, of) => Array.from({ length: Math.ceil(list.length / of) }, (_, i) => list.slice(i * of, (i + 1) * of))
const CASES = [
  ...inParts(names, 5).map(everyMessage),
  ...QUICK.map(quickly),
  ...inParts(PRESSED, 2).map(presses),
  spoken,
  calm,
  ...[1, 2].map(pixels),
  alwaysDark,
]
const queue = CASES.filter((c) => c.name.includes(only))
const asked = queue.length
const began = Date.now()
await Promise.all(
  Array.from({ length: Number(arg('jobs', '6')) }, async () => {
    for (let c = queue.shift(); c; c = queue.shift()) {
      const no = (why) => problems.push(`${c.name}: ${why}`)
      await c.run(no).catch((e) => no(String(e.message ?? e).split('\n')[0]))
    }
  }),
)
await browser.close()
if (!asked) problems.push('nothing was run: is the name in --only misspelt?')
for (const p of problems) console.log(`✗ ${p}`)
console.log(`${problems.length ? '✗' : '✓'} ${asked} cases, ${films} films of ${names.length} messages, ${problems.length} wrong (${Math.round((Date.now() - began) / 1000)} s)`)
process.exit(problems.length ? 1 : 0)
