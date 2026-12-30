// The Shelf's room to write (Mission 11 §6), used in the browser preview as a person does:
//   - the small box grows with its text, line by line, up to six (four in a short window), then it
//     scrolls; its first line, the lock and Add stay in their columns, and what stands under it glides:
//     never up, and never by more than a line in one frame;
//   - nothing typed is lost: the arrows in, Esc, another tab, Settings, a send that takes the screen, or
//     closing the window, and the text and its lock are in the small box, with the cursor and the place in a
//     long text where they were (Mission 12, item 26). A refusal keeps them too;
//   - what isn't private is written down while it's typed, and is there again however Ithmo ended (Mission 12,
//     item 27). A private one: until it's kept, no command carries it and nothing is stored;
//   - ⌘/Ctrl + Return keeps it. A kept item opens on the same page; its change is saved, undone, or waits:
//     then its row says "Not saved yet", and nobody is asked;
//   - a private one isn't in the page, not even hidden, until Reveal is pressed;
//   - the keyboard is in the text when the page opens, and back where it was when it closes;
//   - the smallest window shows the title, four lines and the keys; a wide one a column of 720 px.
// On both skins. What each state says is src/window/stage/Shelf.test.tsx's.
//
// Usage: node scripts/with-dev-server.mjs scripts/shelf-note.mjs [--engine=chrome|webkit|msedge]
//   [--os=mac,win] [--only=words in a case's name]
import { chromium, webkit } from 'playwright'

const arg = (name, fallback) => process.argv.find((a) => a.startsWith(`--${name}=`))?.slice(name.length + 3) ?? fallback
const base = process.env.PORTAL_URL ?? 'http://localhost:5180/'
const engine = arg('engine', 'chromium')
const only = arg('only', '')
const launcher = engine === 'webkit' ? webkit : chromium
const channel = engine === 'msedge' || engine === 'chrome' ? engine : undefined
const browser = await launcher.launch({ channel })
console.log(`engine: ${engine} ${browser.version()}`)

/** The box's line, and the page's (tokens.css) */
const LINE = 21
const PAGE_LINE = 24
/** What's typed: on three lines */
const NOTE = 'Harbour walk, Sunday\nTake the thick coats\nThe kiosk opens at 8'

const key = (page, name) => page.getByRole('button', { name, exact: true }).first()
const small = (page) => page.getByRole('textbox', { name: 'Text to keep' })
/** The cursor behind the last letter. (Not with End: that's another place on every system) */
const atTheEnd = (box) => box.evaluate((el) => (el.focus(), el.setSelectionRange(el.value.length, el.value.length)))
const sheet = (page) => page.getByRole('dialog')
const text = (page) => sheet(page).getByRole('textbox', { name: 'Note' })
/** A key of the page: what's under it has a lock and Copy too */
const its = (page, name) => sheet(page).getByRole('button', { name, exact: true })
/** Until what opens, closes or grows has stood still for a moment */
const still = (page) =>
  page.evaluate(async () => {
    const look = () =>
      [...document.querySelectorAll('[data-stage-view], [role="dialog"], textarea[aria-label="Text to keep"], ul[aria-label="Shelf"]')]
        .map((el) => {
          const { x, y, width, height } = el.getBoundingClientRect()
          return [x, y, width, height, getComputedStyle(el).opacity].join()
        })
        .join(' ')
    let last = ''
    for (let since = performance.now(); performance.now() - since < 120; ) {
      await new Promise((done) => requestAnimationFrame(done))
      const now = look()
      if (now !== last) since = performance.now()
      last = now
    }
  })
const row = (page, n = 0) => page.locator('ul[aria-label="Shelf"] > li').nth(n)
const gone = (page) => sheet(page).waitFor({ state: 'detached' })
/** Types as fingers do: Return for a new line */
async function type(page, words) {
  const lines = words.split('\n')
  for (const [i, line] of lines.entries()) {
    if (i) await page.keyboard.press('Enter')
    if (line) await page.keyboard.type(line)
  }
}
/** The page's key that makes it small again, where the × was */
const SMALLER = 'Make it small'
const newNote = async (page) => {
  await key(page, 'Open as a page').click()
  await text(page).waitFor()
  await still(page)
}
const openItem = async (page, name = 'Open this item') => {
  await key(page, name).click()
  await sheet(page).waitFor()
  await still(page)
}
/** Another computer changes the nth item on the Shelf */
const elsewhere = (page, n, { text = null, lock = null }) =>
  page.evaluate(
    async ([n, text, lock]) => {
      const { invoke } = window.__TAURI_INTERNALS__
      const { shelf } = await invoke('portal_snapshot')
      return invoke('portal_shelf_edit', { id: shelf[n].id, name: null, text, private: lock, seen: null })
    },
    [n, text, lock],
  )
const focused = (page) => page.evaluate(() => document.activeElement?.getAttribute('aria-label') ?? document.activeElement?.textContent ?? '')

/** What the small box is and has */
const box = (page) =>
  page.evaluate(() => {
    const at = (el) => {
      const { x, y, width, height } = el.getBoundingClientRect()
      return { x, y, w: width, h: height }
    }
    const area = document.querySelector('textarea[aria-label="Text to keep"]')
    const cs = getComputedStyle(area)
    const button = (name) => [...area.parentElement.parentElement.querySelectorAll('button')].find((b) => (b.getAttribute('aria-label') ?? b.textContent) === name)
    return {
      whole: at(area.parentElement.parentElement),
      area: at(area),
      /** So much of the text shows */
      shows: area.clientHeight - parseFloat(cs.paddingTop) - parseFloat(cs.paddingBottom),
      scrolls: /auto|scroll/.test(cs.overflowY),
      scrolled: area.scrollTop,
      hidden: area.scrollHeight - area.clientHeight,
      arrows: at(button('Open as a page')),
      lock: at(button('Private')),
      add: at(button('Add')),
      list: at(document.querySelector('ul[aria-label="Shelf"]')),
    }
  })
const near = (a, b, by = 1) => Math.abs(a - b) <= by

/** Everything on every frame while `act` is done and until nothing has moved for a while: how the list
    under the box goes, and whether the text's first line stays */
async function film(page, act) {
  await page.evaluate(() => {
    const area = document.querySelector('textarea[aria-label="Text to keep"]')
    const list = document.querySelector('ul[aria-label="Shelf"]')
    const frames = []
    const look = (now) => {
      frames.push({ now, list: list.getBoundingClientRect().y, line: area.getBoundingClientRect().y - area.scrollTop })
      window.__film.id = requestAnimationFrame(look)
    }
    window.__film = { frames, id: requestAnimationFrame(look) }
  })
  await act()
  await page.waitForFunction(
    () => {
      const { frames } = window.__film
      const last = frames.at(-1)
      const before = frames.findLast((f) => last.now - f.now > 150)
      return before && frames.filter((f) => f.now >= before.now).every((f) => Math.abs(f.list - last.list) < 0.01)
    },
    null,
    { timeout: 8000 },
  )
  return page.evaluate(() => {
    cancelAnimationFrame(window.__film.id)
    return window.__film.frames
  })
}

/** Remembers every command the window gives the core, with what it carries */
const listen = (page) =>
  page.evaluate(() => {
    const core = window.__TAURI_INTERNALS__
    const ask = core.invoke
    window.__calls = []
    core.invoke = (cmd, args, ...rest) => {
      window.__calls.push({ cmd, args: JSON.stringify(args ?? {}) })
      return ask(cmd, args, ...rest)
    }
  })
/** "Send with Ithmo", in Finder or Explorer: the files take the screen, whatever is on it */
const sendWith = (page, names) =>
  page.evaluate((names) => {
    const core = window.__TAURI_INTERNALS__
    const ask = core.invoke
    const paths = names.map((n) => `/Users/sam/Desktop/${n}`)
    core.invoke = (cmd, ...rest) => (cmd === 'portal_take_staged' ? Promise.resolve(paths.splice(0)) : ask(cmd, ...rest))
    return core.invoke('plugin:event|emit', { event: 'portal:staged', payload: null })
  }, names)
/** The window is closed: it's only hidden, and the page stays loaded (src-tauri/src/lib.rs) */
const windowIs = (page, hidden) =>
  page.evaluate((hidden) => {
    Object.defineProperty(document, 'hidden', { configurable: true, get: () => hidden })
    Object.defineProperty(document, 'visibilityState', { configurable: true, get: () => (hidden ? 'hidden' : 'visible') })
    document.dispatchEvent(new Event('visibilitychange'))
  }, hidden)

/** …and on Windows, where the page isn't told: the app says it (src-tauri/src/window.rs) */
const appSays = (page, on) => page.evaluate((on) => window.__TAURI_INTERNALS__.invoke('plugin:event|emit', { event: 'portal:showing', payload: on }), on)
/** A key that the input method takes while something is being composed: as Chrome and WebKit send it, and as WebKit
    sends the one that ends composing, a moment later (Playwright can't compose) */
const composed = (page, key, over = {}) =>
  page.evaluate(
    ([key, over]) => {
      for (const how of [{ isComposing: true, keyCode: 229 }, { isComposing: false, keyCode: 229 }]) {
        const e = new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true, ...over, ...how })
        document.activeElement.dispatchEvent(e)
      }
    },
    [key, over],
  )

/** The core takes its time for this command, until `window.__go()` */
const slow = (page, which) =>
  page.evaluate((which) => {
    const core = window.__TAURI_INTERNALS__
    const ask = core.invoke
    const held = []
    core.invoke = (cmd, ...rest) => (cmd === which ? new Promise((done) => held.push(() => done(ask(cmd, ...rest)))) : ask(cmd, ...rest))
    window.__go = () => {
      core.invoke = ask
      for (const go of held.splice(0)) go()
    }
  }, which)

const toShelf = async (page) => {
  // (from another screen: the Shelf has left it)
  await page.locator('[data-stage-view="shelf"]').waitFor({ state: 'detached' })
  await key(page, 'Shelf').click()
  await small(page).waitFor()
}
/** [how, what's pressed, how to come back] */
const WAYS = [
  ['the arrows in', (page) => its(page, SMALLER).click()],
  ['Esc', (page) => page.keyboard.press('Escape')],
  ['another tab', (page) => key(page, 'Clipboard').click(), toShelf],
  ['Settings', (page) => key(page, 'Settings').click(), async (page) => {
    await key(page, 'Done').click()
    await toShelf(page)
  }],
  ['a send that takes the screen', (page) => sendWith(page, ['Floor plan.dwg']), toShelf],
]

const SMALL = [420, 560]
// [name, what's done, options: { query, size, reduced }]. They follow one another on the same page, as
// long as the query is the same: each begins on the Shelf with nothing open and nothing typed
const CASES = [
  ['the box grows line by line, up to six, then scrolls', async (page, no) => {
    await small(page).click()
    const first = await box(page)
    if (!near(first.whole.h, 44) || !near(first.shows, LINE)) no(`with nothing in it it’s ${first.whole.h} px high, its line ${first.shows}`)
    const [shown, wrong] = [[], []]
    for (let n = 1; n <= 8; n++) {
      const frames = await film(page, () => type(page, n > 1 ? `\nline ${n}` : 'line 1'))
      for (const [i, f] of frames.entries()) {
        const before = frames[i - 1] ?? f
        // (a slow computer draws fewer frames of the same movement)
        const most = (LINE + 1) * Math.max(1, (f.now - before.now) / 17)
        const by = f.list - before.list
        if (by < -0.5 || by > most) wrong.push(`at line ${n} the list went ${by.toFixed(1)} px in a frame of ${Math.round(f.now - before.now)} ms`)
        // (until it scrolls)
        if (n <= 6 && !near(f.line, frames[0].line, 0.5)) wrong.push(`at line ${n} the text itself moved by ${(f.line - frames[0].line).toFixed(1)} px`)
      }
      const b = await box(page)
      shown.push(b.shows)
      if (!near(b.lock.x, first.lock.x, 0.5) || !near(b.add.x, first.add.x, 0.5)) no(`at line ${n} the lock or Add moved sideways`)
      const under = b.add.y >= b.area.y + b.area.h
      if (n === 1 ? under || b.area.x + b.area.w > b.arrows.x : !under || !near(b.area.w, b.whole.w)) no(`at line ${n} the keys are ${under ? 'under' : 'beside'} a text ${Math.round(b.area.w)} px wide, in a box of ${Math.round(b.whole.w)}`)
      if (n > 1 && b.arrows.x > b.whole.x + 20) no(`at line ${n} the arrows aren’t at the row’s other end`)
      if (b.scrolls !== n > 6) no(`at line ${n} it ${b.scrolls ? 'scrolls' : 'doesn’t scroll'}`)
      if (!b.scrolls && b.scrolled) no(`at line ${n} the text is scrolled by ${b.scrolled} px, though all of it fits`)
      if (!near(b.list.y - b.whole.y - b.whole.h, first.list.y - first.whole.y - first.whole.h)) no(`at line ${n} the list isn’t where the box ends`)
    }
    if (String(shown) !== String([21, 42, 63, 84, 105, 124, 124, 124])) no(`its lines show ${shown.join(', ')} px`)
    if (wrong.length) no(`${wrong[0]}${wrong.length > 1 ? ` (and ${wrong.length - 1} more)` : ''}`)
    // …and back again
    await small(page).fill('one line')
    await still(page)
    const last = await box(page)
    if (JSON.stringify(last.whole) !== JSON.stringify(first.whole) || JSON.stringify(last.area) !== JSON.stringify(first.area)) no('with one line again it isn’t what it was')
  }],
  ['the line somebody is on is never in the fade at the box’s edge, nor at the very edge of the page', async (page, no) => {
    /** How far above the edge it ends, and how much of the edge fades ("there's more") */
    const line = async (field = small(page)) => {
      await page.waitForTimeout(80) // (WebKit follows the cursor a moment later)
      return field.evaluate((el) => {
        const cs = getComputedStyle(el)
        const n = el.value.slice(0, el.selectionStart).split('\n').length
        return { n, above: el.clientHeight - (parseFloat(cs.paddingTop) + n * parseFloat(cs.lineHeight) - el.scrollTop), fade: el.hasAttribute('data-more') ? 16 : 0 }
      })
    }
    // (the letters end 3 px above their line's end)
    const clear = ({ above, fade }) => above + 3 >= fade
    await small(page).click()
    const at = []
    for (let i = 1; i <= 9; i++) {
      await type(page, `${i > 1 ? '\n' : ''}line ${i}`)
      at.push(await line())
    }
    for (const l of at.filter((l) => !clear(l))) no(`writing line ${l.n}, it ends ${Math.round(l.above)} px above the edge, where ${l.fade} px fade`)
    await small(page).evaluate((el) => {
      el.setSelectionRange(0, 0)
      el.scrollTop = 0
    })
    at.length = 0
    for (let i = 0; i < 8; i++) {
      await page.keyboard.press('ArrowDown')
      at.push(await line())
    }
    for (const l of at.filter((l) => !clear(l))) no(`going down to line ${l.n}, it ends ${Math.round(l.above)} px above the edge, where ${l.fade} px fade`)
    // On the page nothing fades; there's a little room under the line that's being written
    await small(page).fill('line\n'.repeat(40))
    await newNote(page)
    await type(page, 'the last one')
    const end = await line(text(page))
    if (end.above < 12) no(`at the end of the page the line is ${Math.round(end.above)} px above its edge`)
    for (let i = 0; i < 6; i++) await page.keyboard.press('Enter')
    const next = await line(text(page))
    if (next.above < 12) no(`six lines on, ${Math.round(next.above)} px`)
  }],
  ['four lines in the smallest window', async (page, no) => {
    await small(page).click()
    await type(page, 'one\ntwo\nthree\nfour')
    await still(page)
    const four = await box(page)
    if (four.scrolls || !near(four.shows, 4 * LINE)) no(`four lines show ${four.shows} px, and it ${four.scrolls ? 'scrolls' : 'doesn’t scroll'}`)
    await type(page, '\nfive')
    await still(page)
    const five = await box(page)
    if (!five.scrolls || five.whole.h !== four.whole.h) no('with a fifth it grows on instead of scrolling')
    // The window gets higher, and no wider: so does the box
    await page.setViewportSize({ width: SMALL[0], height: 780 })
    await still(page)
    const roomy = await box(page)
    if (roomy.scrolls || !near(roomy.shows, 5 * LINE)) no(`in a higher window the five lines show ${roomy.shows} px`)
  }, { size: SMALL }],
  ['a line too long for the room beside the keys', async (page, no) => {
    await small(page).click()
    // Letter by letter over the edge: it changes once, and stays
    const was = []
    for (const letter of 'Bring the thick coats and the old map, not the new one, the') {
      await page.keyboard.type(letter)
      const b = await box(page)
      was.push(b.area.w > b.whole.w - 1)
    }
    if (!was.at(-1)) no('a text wider than its place is still beside the keys')
    if (was.lastIndexOf(false) > was.indexOf(true)) no('it went back and forth between beside and under')
    // Dots are wider than an l: the same letters, private, need the whole width
    await small(page).fill('l'.repeat(60))
    await still(page)
    const open = await box(page)
    await key(page, 'Private').click()
    await still(page)
    const dots = await box(page)
    if (open.shows !== LINE || dots.shows < 2 * LINE) no(`60 letters show ${open.shows} px, as dots ${dots.shows}`)
    if (dots.hidden > 2) no(`${dots.hidden} px of the dots don’t show`)
  }],
  ['a private text is as high as its dots, however it came there', async (page, no) => {
    // (WebKit makes a dot of a line's end, or doesn't, by how the text got into the box)
    const all = async (how) => {
      await still(page)
      const b = await box(page)
      if (b.hidden > 2) no(`${how}: ${b.hidden} px of it are cut off`)
      if (b.scrolls) no(`${how}: it scrolls`)
      const dots = await small(page).evaluate((el) => {
        const was = [el.style.height, el.scrollTop]
        el.style.height = '0'
        const high = el.scrollHeight - parseFloat(getComputedStyle(el).paddingTop)
        ;[el.style.height, el.scrollTop] = was
        return high
      })
      if (b.shows - dots > 2) no(`${how}: the box has room for ${b.shows} px, its dots take ${dots}`)
    }
    await small(page).click()
    await type(page, 'one\ntwo\nthree\nfour')
    await key(page, 'Private').click()
    await all('locked after it was typed')
    await atTheEnd(small(page))
    await page.keyboard.type('!')
    await all('typed on')
    await key(page, 'Clipboard').click()
    await toShelf(page)
    await all('back from another tab')
    await key(page, 'Private').click()
    await all('unlocked')
    if ((await box(page)).shows !== 4 * LINE) no(`unlocked, its four lines show ${(await box(page)).shows} px`)
    await small(page).fill('')
    await key(page, 'Private').click()
    await small(page).click()
    await type(page, 'one\ntwo\nthree\nfour')
    await all('typed as dots')
  }],
  ['nothing typed is lost, whichever way somebody leaves', async (page, no) => {
    await listen(page)
    let typed = NOTE
    await key(page, 'Private').click()
    for (const [i, [how, leave, back]] of WAYS.entries()) {
      await newNote(page)
      await type(page, i ? ` ${how}` : NOTE)
      if (i) typed += ` ${how}`
      if ((await text(page).inputValue()) !== typed) no(`${how}: the page has “${await text(page).inputValue()}”`)
      await leave(page)
      await back?.(page)
      await gone(page).catch(() => no(`${how}: the page is still there`))
      const [has, lock] = [await small(page).inputValue(), await key(page, 'Private').getAttribute('aria-pressed')]
      if (has !== typed) no(`${how}: “${typed}” came back as “${has}”`)
      if (lock !== 'true') no(`${how}: the lock is off`)
      await small(page).fill(typed)
    }
    // From the box itself: Esc leaves the Shelf
    typed += ' and more'
    await atTheEnd(small(page))
    await page.keyboard.type(' and more')
    await page.keyboard.press('Escape')
    await toShelf(page)
    if ((await small(page).inputValue()) !== typed || (await key(page, 'Private').getAttribute('aria-pressed')) !== 'true') no(`Esc in the box: “${await small(page).inputValue()}” came back`)
    // It may be private: nobody has been told, and nothing is stored
    const told = await page.evaluate(() => [...window.__calls.map((c) => `${c.cmd} ${c.args}`), JSON.stringify({ ...localStorage }), JSON.stringify({ ...sessionStorage })])
    for (const line of NOTE.split('\n')) for (const t of told) if (t.includes(line)) no(`a draft left the page: ${t.slice(0, 120)}`)
  }],
  ['no key and no menu loads the page again while something is typed', async (page, no) => {
    // (in the preview only then: whoever makes Ithmo reloads it. In a build: src/window/stayLoaded.test.ts)
    await page.evaluate(() => {
      window.__on = []
      for (const type of ['keydown', 'contextmenu']) window.addEventListener(type, (e) => setTimeout(() => window.__on.push([e.key ?? 'the menu', e.defaultPrevented])))
    })
    const past = () => page.evaluate(() => new Promise((done) => setTimeout(() => done(window.__on.splice(0).filter(([what, stopped]) => !stopped && !/Control|Meta|Shift/.test(what)).map(([what]) => what)), 20)))
    await newNote(page)
    await type(page, NOTE)
    await past()
    for (const keys of ['F5', 'Control+r', 'Meta+r', 'Control+Shift+R']) await page.keyboard.press(keys)
    await sheet(page).getByRole('heading').click({ button: 'right' })
    const left = await past()
    if (left.length) no(`nothing keeps it from ${left.join(', ')}`)
    if (!(await text(page).count()) || (await text(page).inputValue()) !== NOTE) return no('the text is gone')
    await text(page).click({ button: 'right' })
    if (String(await past()) !== 'the menu') no('in the text itself there’s no menu to paste with')
    await page.keyboard.press('Escape')
  }],
  ['closing the window keeps the page as it was, a private text as dots', async (page, no) => {
    await key(page, 'Private').click()
    await newNote(page)
    await type(page, NOTE)
    await key(page, 'Reveal').click()
    const dots = () => text(page).evaluate((el) => getComputedStyle(el).webkitTextSecurity)
    if ((await dots()) !== 'none') no('Reveal doesn’t show the text')
    await windowIs(page, true)
    await windowIs(page, false)
    if ((await text(page).inputValue()) !== NOTE) no('the text is gone')
    if ((await dots()) !== 'disc') no('a private text is still readable when the window is opened again')
    // On Windows, where only the app knows: closed, or minimised
    await its(page, 'Reveal').click()
    if ((await dots()) !== 'none') no('Reveal doesn’t show the text a second time')
    await appSays(page, false)
    await appSays(page, true)
    if ((await dots()) !== 'disc') no('on Windows a private text is still readable when the window is opened again')
    await page.keyboard.press('Escape')
    await gone(page)
    if ((await small(page).inputValue()) !== NOTE) no('…or isn’t in the small box')
  }],
  ['the page and the box are the same text, and the cursor goes along', async (page, no) => {
    // Anywhere in the box is the place to write, the room between its keys too
    await small(page).fill('one\ntwo')
    await key(page, 'Add').focus()
    await still(page)
    const { arrows, lock } = await box(page)
    await page.mouse.click((arrows.x + arrows.w + lock.x) / 2, lock.y + lock.h / 2)
    if ((await focused(page)) !== 'Text to keep') no(`a press between the box’s keys puts the keyboard on “${await focused(page)}”`)
    await small(page).fill('')
    await small(page).click()
    await type(page, 'Harbour, Sunday')
    for (let i = 0; i < ', Sunday'.length; i++) await page.keyboard.press('ArrowLeft')
    await newNote(page)
    if ((await focused(page)) !== 'Note') no(`the keyboard is on “${await focused(page)}”`)
    await page.keyboard.type(' walk')
    if ((await text(page).inputValue()) !== 'Harbour walk, Sunday') no(`typed on, the page says “${await text(page).inputValue()}”`)
    await page.keyboard.press('Escape')
    await gone(page)
    if ((await focused(page)) !== 'Text to keep') no(`back on the Shelf the keyboard is on “${await focused(page)}”`)
    await page.keyboard.type(' home')
    if ((await small(page).inputValue()) !== 'Harbour walk home, Sunday') no(`typed on, the box says “${await small(page).inputValue()}”`)
    // All of it with the keyboard: into the page, over its keys, and out
    await page.keyboard.press('Tab')
    if ((await focused(page)) !== 'Open as a page') no(`Tab goes from the box to “${await focused(page)}”`)
    await page.keyboard.press('Enter')
    await text(page).waitFor()
    const names = []
    for (let i = 0; i < 2; i++) {
      await page.keyboard.press('Tab')
      names.push(await focused(page))
    }
    if (String(names) !== 'Private,Keep on Shelf') no(`Tab goes to ${names.join(', ')}`)
  }],
  ['made big and small, five times over: the text, the cursor and the place in a long one stay', async (page, no) => {
    /** (lines too short to break: so a line's place is its number) */
    const look = (field) =>
      field.evaluate((el) => {
        const cs = getComputedStyle(el)
        const line = parseFloat(cs.lineHeight)
        const n = el.value.slice(0, el.selectionEnd).split('\n').length
        const end = parseFloat(cs.paddingTop) + n * line - el.scrollTop
        return { cursor: [el.selectionStart, el.selectionEnd], first: Math.round(el.scrollTop / line), seen: end - line > -2 && end < el.clientHeight + 2, has: document.activeElement === el }
      })
    let all = Array.from({ length: 80 }, (_, i) => `line ${i + 1}`).join('\n')
    let at = all.indexOf('line 41') - 1
    await small(page).fill(all)
    await small(page).evaluate((el, at) => el.setSelectionRange(at, at), at)
    const types = async (field, letter) => {
      await page.keyboard.type(letter)
      all = all.slice(0, at) + letter + all.slice(at)
      at += letter.length
      const [has, now] = [await field.inputValue(), await look(field)]
      if (has !== all) no(`after “${letter}” the text is another one, from ${[...has].findIndex((c, i) => c !== all[i])}`)
      return now
    }
    await small(page).focus()
    await types(small(page), 'a')
    for (let i = 0; i < 5; i++) {
      await key(page, 'Open as a page').click()
      await text(page).waitFor()
      const big = await look(text(page))
      if (String(big.cursor) !== String([at, at]) || !big.has || !big.seen) no(`big for the ${i + 1}. time: ${JSON.stringify(big)}, the cursor was at ${at}`)
      await types(text(page), 'b')
      await (i % 2 ? page.keyboard.press('Escape') : its(page, SMALLER).click())
      await gone(page)
      const box = await look(small(page))
      if (String(box.cursor) !== String([at, at]) || !box.has || !box.seen) no(`small for the ${i + 1}. time: ${JSON.stringify(box)}, the cursor was at ${at}`)
      await types(small(page), 'c')
    }
    // What's selected stays selected
    await small(page).evaluate((el) => el.setSelectionRange(300, 320))
    await newNote(page)
    if (String((await look(text(page))).cursor) !== '300,320') no(`selected letters: ${(await look(text(page))).cursor}`)
    // Reading somewhere else than at the cursor: it's that place that stays
    const reads = async (field, line) => field.evaluate((el, line) => (el.scrollTop = line * parseFloat(getComputedStyle(el).lineHeight)), line)
    await reads(text(page), 50)
    await page.keyboard.press('Escape')
    await gone(page)
    const read = await look(small(page))
    if (Math.abs(read.first - 50) > 2) no(`read from line 50 on the page, the box shows it from line ${read.first}`)
    await reads(small(page), 20)
    await newNote(page)
    const there = await look(text(page))
    if (Math.abs(there.first - 20) > 2) no(`read from line 20 in the box, the page shows it from line ${there.first}`)
    if (String(there.cursor) !== '300,320') no('…and the cursor isn’t where it was')
  }],
  ['a private item isn’t in the page until it’s revealed', async (page, no) => {
    await listen(page)
    const secret = 'sk_live_51H…demo'
    const inPage = () => page.evaluate((secret) => document.documentElement.innerHTML.includes(secret) || [...document.querySelectorAll('textarea')].some((t) => t.value.includes(secret)), secret)
    await openItem(page, 'Open this private item')
    if (await inPage()) no('its text is in the page already')
    if (await page.evaluate(() => window.__calls.some((c) => c.cmd === 'portal_shelf_reveal'))) no('the core was asked for it before Reveal')
    if ((await focused(page)) !== 'Reveal') no(`the keyboard is on “${await focused(page)}”`)
    await page.keyboard.press('Enter')
    await text(page).waitFor()
    if ((await text(page).inputValue()) !== secret) no(`revealed it says “${await text(page).inputValue()}”`)
    if ((await focused(page)) !== 'Note') no(`revealed, the keyboard is on “${await focused(page)}”`)
    if (await key(page, 'Reveal this private item').count()) await its(page, SMALLER).click()
    await gone(page)
    // Readable in its row: readable on its page
    await key(page, 'Reveal this private item').click()
    await openItem(page, 'Open this private item')
    if ((await text(page).evaluate((el) => getComputedStyle(el).webkitTextSecurity)) !== 'none') no('one that was revealed in its row is dots on its page')
  }],
  ['…nor when it’s opened again after a look at another tab', async (page, no) => {
    const hide = key(page, 'Hide this private item') // (still readable in its row from before)
    if (await hide.count()) await hide.click()
    await openItem(page, 'Open this private item')
    await its(page, 'Reveal').click()
    await text(page).waitFor()
    const comeBack = async () => {
      await key(page, 'Clipboard').click()
      await toShelf(page)
    }
    await comeBack()
    await openItem(page, 'Open this private item')
    if (await text(page).count()) no('what was revealed before is there at once')
    await its(page, SMALLER).click()
    await gone(page)
    // …and it was changed on the other computer in between
    await openItem(page, 'Open this private item')
    await its(page, 'Reveal').click()
    await text(page).waitFor()
    await comeBack()
    await elsewhere(page, 1, { text: 'hunter3' })
    await openItem(page, 'Open this private item')
    if (await text(page).count()) no(`its text is there at once: “${await text(page).inputValue()}”`)
    if ((await focused(page)) !== 'Reveal') no(`the keyboard is on “${await focused(page)}”`)
    await its(page, 'Reveal').click()
    await text(page).waitFor()
    if ((await text(page).inputValue()) !== 'hunter3') no(`Reveal shows an old text: “${await text(page).inputValue()}”`)
  }],
  ['too long is said before it’s refused', async (page, no) => {
    const TOO_LONG = 'That’s too long for the Shelf.'
    const says = page.getByText(TOO_LONG, { exact: true })
    const [most, over] = ['a'.repeat(65_536), 'a'.repeat(65_537)]
    await small(page).fill(most)
    if (await says.count()) no('64 KB is too long already')
    await small(page).fill(over)
    if (!(await says.isVisible())) no('the box doesn’t say so')
    if (await key(page, 'Add').count()) no('there’s still an Add')
    if (!(await key(page, 'Send as a file').isEnabled())) no('it can’t be sent as a file')
    await key(page, 'Private').click()
    if (await key(page, 'Send as a file').count()) no('a private one can be sent as a file')
    if (!(await key(page, 'Add').isDisabled())) no('Add can be pressed')
    await key(page, 'Private').click()
    const t0 = Date.now()
    await atTheEnd(small(page))
    await page.keyboard.type('typing on')
    if (Date.now() - t0 > 4000) no(`nine letters took ${Date.now() - t0} ms`)
    await newNote(page)
    if (!(await sheet(page).getByText(TOO_LONG, { exact: true }).isVisible()) || !(await its(page, 'Send as a file').isEnabled())) no('the page doesn’t say so')
    await text(page).fill('short')
    if (await says.count()) no('it still says so when it fits again')
  }],
  ['too long: it goes as a file, and is gone from the box only once that has arrived', async (page, no) => {
    const long = `Harbour walk\n${'a'.repeat(65_536)}`
    const says = page.getByText('It’s on its way as a file.', { exact: true })
    const sent = () => page.evaluate(() => window.__mock.calls.filter((c) => c.cmd === 'portal_send').map((c) => c.args.paths))
    const send = async () => {
      await key(page, 'Send as a file').click()
      await says.waitFor({ timeout: 2000 })
    }
    const inBox = async () => (await small(page).inputValue()) === long
    await small(page).fill(long)
    // Somebody there says no: it's still in the box, and can go again
    await send()
    if (!(await key(page, 'Send as a file').isDisabled())) no('it can be sent twice')
    if (!(await inBox())) no('it’s gone, and hasn’t arrived')
    const [paths] = await sent()
    if (!/[\\/]Note \d{4}-\d\d-\d\d \d\d\.\d\d\.\d\d\.txt$/.test(paths?.[0])) no(`it was sent as ${paths}`)
    const written = await page.evaluate(() => window.__mock.calls.find((c) => c.cmd === 'portal_text_file')?.args.text)
    if (written !== long) no('the file says something else')
    await page.evaluate(() => window.__mock.set({ phase: 'declined', shown: null }))
    await says.waitFor({ state: 'detached', timeout: 2000 }).catch(() => no('it was turned down, and it’s still “on its way”'))
    if (!(await inBox())) no('it was turned down, and it’s gone')
    // From its page this time, and there it's taken
    await newNote(page)
    await its(page, 'Send as a file').click()
    await says.last().waitFor({ timeout: 2000 })
    await page.evaluate(() => window.__mock.finish())
    await gone(page).catch(() => no('it has arrived, and its page is still open'))
    if (await small(page).inputValue()) no('it has arrived, and it’s still in the box')
    if (!(await key(page, 'Add').count())) no('Add isn’t back')
  }, { query: '&shelf=1&still=1' }],
  ['the smallest window has the title, four lines and the keys', async (page, no) => {
    const fits = async (what, main) => {
      const seen = await page.evaluate(() => {
        const card = document.querySelector('[data-stage-card]').getBoundingClientRect()
        const page = document.querySelector('[role="dialog"]')
        const inside = (el) => {
          const r = el.getBoundingClientRect()
          const top = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2)
          return r.top >= card.top && r.bottom <= card.bottom && r.left >= card.left && r.right <= card.right && (el.contains(top) || top?.contains(el))
        }
        const area = page.querySelector('textarea')
        const cs = area && getComputedStyle(area)
        return {
          title: inside(page.querySelector('h2')),
          // (the light under the main key once made the card a few pixels longer than it is: a press could move all of it)
          scrolls: [...document.querySelectorAll('[data-stage-card], [data-stage-view], [role="dialog"]')].some((el) => {
            el.scrollTop = 9999
            const moved = el.scrollTop
            el.scrollTop = 0
            return moved > 0
          }),
          keys: [...page.querySelectorAll('button')].filter((b) => !inside(b)).map((b) => b.getAttribute('aria-label') ?? b.textContent),
          lines: area ? area.clientHeight - parseFloat(cs.paddingTop) : null,
        }
      })
      if (!seen.title) no(`${what}: the title isn’t in view`)
      if (seen.scrolls) no(`${what}: the card itself can be scrolled`)
      if (seen.keys.length) no(`${what}: not in view: ${seen.keys.join(', ')}`)
      if (seen.lines !== null && seen.lines < 4 * PAGE_LINE) no(`${what}: only ${seen.lines} px for the text`)
      if (!(await key(page, main).isVisible())) no(`${what}: no ${main}`)
    }
    await newNote(page)
    await fits('a new note', 'Keep on Shelf')
    await its(page, 'Private').click()
    await page.keyboard.press('Escape')
    await gone(page)
    await newNote(page)
    await fits('a private one', 'Keep on Shelf')
    await page.keyboard.press('Escape')
    await gone(page)
    await openItem(page)
    await fits('a kept one', SMALLER)
    await page.keyboard.type('X')
    await fits('a changed one', 'Save')
    await its(page, 'Private').click()
    await fits('a changed one, private', 'Undo changes')
  }, { size: SMALL }],
  ...[['with a question above the card', '&shelf=1&clip=request', false], ['with very large text', '&shelf=1', true], ['with both', '&shelf=1&clip=request', true]].map(([how, query, large]) => [
    `the smallest window ${how}: four lines, and every key can be reached`,
    async (page, no) => {
      const asks = page.getByText('Share your clipboard with').first()
      if (query.includes('request')) await asks.waitFor()
      if (large) await page.evaluate(() => (document.documentElement.style.fontSize = '200%'))
      // (with both, hardly anything of the list is in view: by the keyboard)
      await key(page, 'Open this item').focus()
      await page.keyboard.press('Enter')
      await text(page).waitFor()
      await still(page)
      const broken = await sheet(page).getByRole('heading').evaluate((el) => el.getBoundingClientRect().height > 1.6 * parseFloat(getComputedStyle(el).fontSize))
      if (broken) no('its title takes two lines')
      const seen = await sheet(page).evaluate(async (el) => {
        const card = document.querySelector('[data-stage-card]').getBoundingClientRect()
        const area = el.querySelector('textarea')
        const cs = getComputedStyle(area)
        const out = { lines: (area.clientHeight - parseFloat(cs.paddingTop)) / parseFloat(cs.lineHeight), hidden: [], idle: 0 }
        for (const b of el.querySelectorAll('button, h2')) {
          b.scrollIntoView({ block: 'nearest' })
          const r = b.getBoundingClientRect()
          const top = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2)
          if (r.top < card.top - 1 || r.bottom > card.bottom + 1 || !(b.contains(top) || top?.contains(b))) out.hidden.push(b.getAttribute('aria-label') ?? b.textContent)
        }
        // Whatever doesn't need to move doesn't
        el.scrollTop = 9999
        out.moves = el.scrollTop
        el.scrollTop = 0
        const foot = el.querySelector('[data-main-keys]').getBoundingClientRect()
        out.over = foot.bottom - card.bottom
        return out
      })
      if (seen.lines < 4) no(`${seen.lines.toFixed(1)} lines of text`)
      if (seen.hidden.length) no(`can’t be reached: ${seen.hidden.join(', ')}`)
      if (seen.moves && seen.over <= 0) no(`the page can be scrolled by ${seen.moves} px, with all of it in view`)
      await page.keyboard.press('Escape')
      await gone(page)
      if (query.includes('request') && !(await asks.isVisible())) no('the question isn’t there again')
      await page.evaluate(() => (document.documentElement.style.fontSize = ''))
    },
    { query, size: SMALL },
  ]),
  ['at double text size nothing lies over anything', async (page, no) => {
    await page.evaluate(() => (document.documentElement.style.fontSize = '200%'))
    /** What lies over what, and what isn't in the card, of the keys, the words and the text in `inside` */
    const crowded = (inside) =>
      page.evaluate((inside) => {
        const card = document.querySelector('[data-stage-card]').getBoundingClientRect()
        const root = document.querySelector(inside)
        const all = [...root.querySelectorAll('button, h2, p, textarea, span[aria-hidden]')].filter((el) => !el.closest('button') || el.matches('button')).filter((el) => el.getClientRects().length)
        const name = (el) => el.getAttribute('aria-label') ?? el.textContent.trim().slice(0, 30)
        const at = all.map((el) => [name(el), el.getBoundingClientRect()])
        // (the page keeps four lines for the text and scrolls when that's too much: then what's above or below is only a scroll away)
        const scrolls = root.matches('[role="dialog"]') && root.scrollHeight > root.clientHeight
        const wrong = at.filter(([, r]) => (!scrolls && (r.top < card.top - 1 || r.bottom > card.bottom + 1)) || r.left < card.left || r.right > card.right).map(([n]) => `${n} isn’t in the card`)
        for (const [i, [a, p]] of at.entries())
          for (const [b, q] of at.slice(i + 1)) if (Math.min(p.right, q.right) - Math.max(p.left, q.left) > 2 && Math.min(p.bottom, q.bottom) - Math.max(p.top, q.top) > 2) wrong.push(`${a} and ${b} lie over each other`)
        return wrong
      }, inside)
    const look = async (what, inside = '[role="dialog"]') => {
      await still(page)
      for (const w of await crowded(inside)) no(`${what}: ${w}`)
    }
    await small(page).fill('a'.repeat(65_537))
    await look('too long, in the box', 'div:has(> div > textarea[aria-label="Text to keep"])')
    await small(page).fill('hunter2')
    await key(page, 'Private').click()
    await newNote(page)
    await look('a private note')
    await page.keyboard.press('Escape')
    await gone(page)
    await openItem(page)
    await look('a kept one')
    await page.keyboard.type('X')
    await look('a changed one')
    await page.evaluate(() => (document.documentElement.style.fontSize = ''))
  }],
  ['a wide window has it in one column in the middle', async (page, no) => {
    await openItem(page)
    const { card, left, right } = await page.evaluate(() => {
      const at = [...document.querySelectorAll('[role="dialog"] :is(h2, button, textarea)')].map((el) => el.getBoundingClientRect())
      const { left, right } = document.querySelector('[data-stage-card]').getBoundingClientRect()
      return { card: { left, right }, left: Math.min(...at.map((r) => r.left)), right: Math.max(...at.map((r) => r.right)) }
    })
    if (right - left > 721) no(`it’s ${Math.round(right - left)} px wide`)
    if (!near(left - card.left, card.right - right, 3)) no(`there are ${Math.round(left - card.left)} px left of it and ${Math.round(card.right - right)} right of it`)
  }, { size: [1920, 1040] }],
  ['with reduced motion the box is as high as its text at once', async (page, no) => {
    await small(page).click()
    const frames = await film(page, () => type(page, 'one\ntwo'))
    const places = new Set(frames.map((f) => Math.round(f.list)))
    if (places.size > 2) no(`the list was in ${places.size} places on its way`)
  }, { reduced: true }],
  ['⌘/Ctrl + Return keeps it', async (page, no, os) => {
    const rows = await page.locator('ul[aria-label="Shelf"] > li').count()
    await newNote(page)
    await type(page, NOTE)
    await page.keyboard.press(os === 'mac' ? 'Meta+Enter' : 'Control+Enter')
    await gone(page).catch(() => no('the page is still there'))
    if (!(await row(page).innerText()).startsWith('Harbour walk, Sunday')) no(`the first row is “${await row(page).innerText()}”`)
    if ((await page.locator('ul[aria-label="Shelf"] > li').count()) !== rows + 1) no('there isn’t one row more')
    if (await small(page).inputValue()) no('the small box still has it')
    // From the box itself, private: then the lock is off again
    await small(page).click()
    await type(page, 'hunter2\nand a second line')
    await key(page, 'Private').click()
    await small(page).press(os === 'mac' ? 'Meta+Enter' : 'Control+Enter')
    await key(page, 'Reveal this private item').waitFor()
    await page.waitForFunction(() => !document.querySelector('textarea[aria-label="Text to keep"]').value, null).catch(() => no('the box still has it'))
    if ((await key(page, 'Private').getAttribute('aria-pressed')) !== 'false') no('the lock is still on')
    if ((await row(page).innerText()).includes('hunter2')) no('a private one can be read in its row')
    await still(page)
    const b = await box(page)
    if (!near(b.whole.h, 44)) no(`empty again, the box is ${b.whole.h} px high`)
  }],
  ['Remove on the page: red first, gone with the second press', async (page, no) => {
    const rows = page.locator('ul[aria-label="Shelf"] > li')
    const count = await rows.count()
    await openItem(page)
    const remove = sheet(page).getByRole('button', { name: /^Remove this item/ })
    const before = await remove.boundingBox()
    await remove.click()
    await sheet(page).getByRole('button', { name: 'Remove this item: press again' }).waitFor({ timeout: 1000 })
    if ((await rows.count()) !== count) no('the first press removed it')
    if (JSON.stringify(await remove.boundingBox()) !== JSON.stringify(before)) no('the key changes its size')
    // Esc takes only the red back
    await page.keyboard.press('Escape')
    if (!(await sheet(page).getByRole('button', { name: 'Remove this item', exact: true }).count())) no('Esc doesn’t take it back, or closes the page')
    await remove.dblclick()
    if ((await rows.count()) !== count) no('a double click removes it')
    await page.waitForTimeout(450)
    await remove.click()
    await gone(page).catch(() => no('the page is still there'))
    if ((await rows.count()) !== count - 1) no('it’s still on the Shelf')
    if ((await focused(page)) !== 'Text to keep') no(`the keyboard is on “${await focused(page)}”`)
  }],
  ['in high contrast the red key looks different, and so does the one with the keyboard', async (page, no) => {
    // (drawn without faces and shadows; an engine that hasn't got it has nothing to show)
    if (!(await page.evaluate(() => matchMedia('(forced-colors: active)').matches))) return
    const picture = async (key) => {
      const { x, y, width, height } = await key.boundingBox()
      return (await page.screenshot({ clip: { x: x - 6, y: y - 6, width: width + 12, height: height + 12 } })).toString('base64')
    }
    await openItem(page)
    const remove = sheet(page).getByRole('button', { name: /^Remove this item/ })
    await remove.hover()
    const before = await picture(remove)
    await remove.click()
    await sheet(page).getByRole('button', { name: 'Remove this item: press again' }).waitFor()
    if ((await picture(remove)) === before) no('Remove looks the same after its first press: the second removes the item')
    await page.keyboard.press('Escape')
    await text(page).focus()
    await page.keyboard.type('X')
    const undo = its(page, 'Undo changes')
    const plain = await picture(undo)
    await page.keyboard.press('Tab')
    await page.keyboard.press('Tab')
    if ((await focused(page)) !== 'Undo changes') no(`the keyboard is on “${await focused(page)}”`)
    if ((await picture(undo)) === plain) no('nothing shows that Undo changes has the keyboard')
  }, { forced: true }],
  ['a full Shelf doesn’t slow the typing down', async (page, no) => {
    // (every letter drew all the rows again once: a tenth of a second with 200 of them. GitHub's Windows needs up
    // to 40 ms for one with none of that)
    await page.evaluate(async () => {
      const add = (i) => window.__TAURI_INTERNALS__.invoke('portal_shelf_add', { name: '', text: `note ${i}`, private: i % 3 === 0 }).catch(() => {})
      for (let i = 0; i < 200; i++) await add(i)
    })
    await page.waitForFunction(() => document.querySelectorAll('ul[aria-label="Shelf"] > li').length === 200)
    await still(page)
    const letter = (name) =>
      page.evaluate(async (name) => {
        const area = document.querySelector(`textarea[aria-label="${name}"]`)
        const put = Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value').set
        const took = []
        for (let i = 0; i < 15; i++) {
          const t0 = performance.now()
          put.call(area, `${area.value}x`)
          area.dispatchEvent(new Event('input', { bubbles: true }))
          void area.offsetHeight
          took.push(performance.now() - t0)
          await new Promise((done) => requestAnimationFrame(done))
        }
        return took.sort((a, b) => a - b)[7]
      }, name)
    const inBox = await letter('Text to keep')
    await newNote(page)
    const onPage = await letter('Note')
    for (const [where, ms] of [['in the box', inBox], ['on the page', onPage]]) if (ms > 60) no(`a letter ${where} takes ${Math.round(ms)} ms`)
  }],
  ['with a question above the card, Add is still in view', async (page, no) => {
    await page.getByText('Share your clipboard with').first().waitFor()
    await small(page).click()
    await type(page, 'one\ntwo\nthree\nfour\nfive')
    await still(page)
    // (it grows, and then it's scrolled into view: a slow computer rests in between)
    const above = async () => {
      const [add, card] = [await key(page, 'Add').boundingBox(), await page.locator('[data-stage-card]').boundingBox()]
      return Math.round(card.y + card.height - add.y - add.height)
    }
    for (let i = 0; i < 20 && (await above()) < 18; i++) await page.waitForTimeout(100)
    if ((await above()) < 18) no(`it ends ${await above()} px above the card’s edge, where everything fades`)
  }, { query: '&shelf=1&clip=request', size: SMALL }],
  ['what the core refuses is still there', async (page, no) => {
    await newNote(page)
    await type(page, NOTE)
    await key(page, 'Keep on Shelf').click()
    await page.locator('[data-note]').waitFor().catch(() => no('nobody says that it wasn’t kept'))
    if (!(await text(page).isVisible()) || (await text(page).inputValue()) !== NOTE) no('the page or its text is gone')
    await page.keyboard.press('Escape')
    await gone(page)
    await key(page, 'Add').click()
    if ((await small(page).inputValue()) !== NOTE) no('the small box lost it')
  }, { query: '&shelf=1&fail=portal_shelf_add' }],
  ['a kept item: read, changed and saved', async (page, no) => {
    await openItem(page)
    const whole = await text(page).inputValue()
    if (whole.split('\n').length < 12) no(`only “${whole}” of it is there`)
    if (await text(page).evaluate((el) => el.scrollTop)) no('it doesn’t begin at its top')
    // Only read: nothing to save, nothing to undo
    await listen(page)
    for (const name of ['Save', 'Undo changes']) if (await its(page, name).count()) no(`nothing was changed, and there’s a ${name}`)
    await its(page, SMALLER).click()
    await gone(page).catch(() => no('the arrows don’t make it small'))
    if (await page.evaluate(() => window.__calls.some((c) => c.cmd === 'portal_shelf_edit'))) no('nothing was changed, and it was saved all the same')
    if ((await row(page).innerText()).includes('Not saved yet')) no('nothing was changed, and its row says that it isn’t saved')
    if ((await focused(page)) !== 'Open this item') no(`the keyboard is on “${await focused(page)}”, not on the row`)
    await openItem(page)
    await text(page).fill('Harbour walk, Saturday\nThe rest as before')
    await key(page, 'Save').click()
    await gone(page).catch(() => no('Save doesn’t close it'))
    if (!(await row(page).innerText()).startsWith('Harbour walk, Saturday')) no(`its row says “${await row(page).innerText()}”`)
    await openItem(page)
    if ((await text(page).inputValue()) !== 'Harbour walk, Saturday\nThe rest as before') no('opened again it isn’t what was saved')
  }, { query: '&shelf=long' }],
  ['an item that another computer changes while its page is open', async (page, no) => {
    const rows = page.locator('ul[aria-label="Shelf"] > li')
    const count = await rows.count()
    const beside = sheet(page).getByText('This was changed on another computer. Save keeps both.', { exact: true })
    // Only being read: it says what it says now, and nobody is moved
    await openItem(page)
    const middle = await text(page).evaluate((el) => {
      el.scrollTop = 40
      return el.scrollTop
    })
    if (!middle) no('(the long note doesn’t scroll)')
    const theirs = `Harbour walk, Monday\n${'and a line\n'.repeat(60)}`
    await elsewhere(page, 0, { text: theirs })
    await page.waitForFunction((theirs) => document.querySelector('[role="dialog"] textarea')?.value === theirs, theirs).catch(() => no('a page that’s only read still shows the old text'))
    await still(page)
    const at = await text(page).evaluate((el) => el.scrollTop)
    if (!near(at, middle)) no(`the new text took somebody from ${middle} px to ${at}`)
    if ((await focused(page)) !== 'Note') no(`the keyboard went to “${await focused(page)}”`)
    // Something typed: it stays, the page says that there are two, and Save keeps both
    await text(page).fill('Harbour walk, mine')
    await elsewhere(page, 0, { text: 'Harbour walk, theirs' })
    await beside.waitFor().catch(() => no('nothing says that it was changed on another computer'))
    if ((await text(page).inputValue()) !== 'Harbour walk, mine') no('what was typed is gone')
    await its(page, 'Save').click()
    await gone(page).catch(() => no('Save doesn’t close it'))
    await page.locator('[data-note]').getByText('Yours is kept beside it.').waitFor({ timeout: 2000 }).catch(() => no('nobody says that both are there'))
    const now = await rows.allInnerTexts()
    if (now.length !== count + 1 || !now[0].startsWith('Harbour walk, mine') || !now[1].startsWith('Harbour walk, theirs')) no(`the Shelf has ${now.slice(0, 2).map((t) => `“${t.split('\n')[0]}”`).join(' and ')}, ${now.length} in all`)
    // The same when the news comes too late: the core knows
    await openItem(page)
    await text(page).fill('Harbour walk, mine again')
    await page.evaluate(() => {
      const core = window.__TAURI_INTERNALS__
      const ask = core.invoke
      core.invoke = (cmd, ...rest) => (cmd === 'plugin:event|emit' ? Promise.resolve(null) : ask(cmd, ...rest))
      window.__news = () => (core.invoke = ask)
    })
    await elsewhere(page, 0, { text: 'Harbour walk, theirs again' })
    await page.evaluate(() => window.__news())
    if (await beside.count()) no('(the news wasn’t held back)')
    await its(page, 'Save').click()
    await gone(page).catch(() => no('Save doesn’t close it, with the news on its way'))
    const both = await rows.allInnerTexts()
    if (!both[0].startsWith('Harbour walk, mine again') || !both[1].startsWith('Harbour walk, theirs again')) no(`with the news on its way, the Shelf has “${both[0].split('\n')[0]}” and “${both[1].split('\n')[0]}”`)
    // Only its lock was turned there: saved, and it stays on
    await openItem(page)
    await text(page).fill('Harbour walk, saved')
    await elsewhere(page, 0, { lock: true })
    await page.waitForFunction(() => document.querySelector('[role="dialog"] button[aria-label="Private"]')?.getAttribute('aria-pressed') === 'true').catch(() => no('the lock put on there isn’t on here'))
    if (await beside.count()) no('only the lock was turned, and it speaks of two texts')
    await its(page, 'Save').click()
    await gone(page)
    if ((await rows.count()) !== count + 2) no('only the lock was turned, and there are two of it')
    if (!(await row(page).innerText()).includes('Private')) no('Save took the lock off again')
    // A private one that somebody has revealed: dots again, and its new text isn't in the window
    await openItem(page, 'Open this private item')
    await its(page, 'Reveal').click()
    await text(page).waitFor()
    await elsewhere(page, 0, { text: 'hunter3' })
    await text(page).waitFor({ state: 'detached' }).catch(() => no('a private one that was changed there still shows its old text'))
    if (await page.evaluate(() => document.documentElement.innerHTML.includes('hunter3'))) no('its new text is in the page before Reveal')
    if ((await focused(page)) !== 'Reveal') no(`the keyboard is on “${await focused(page)}”`)
    await page.keyboard.press('Enter')
    await text(page).waitFor()
    if ((await text(page).inputValue()) !== 'hunter3') no(`revealed, it says “${await text(page).inputValue()}”`)
  }, { query: '&shelf=long&two=1' }],
  ['a letter typed and taken back is no change, whatever a text’s lines end with', async (page, no) => {
    // (kept from the PC's clipboard, a text has Windows' line ends; a field gives back plain ones)
    await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('portal_shelf_add', { name: '', text: 'one\r\ntwo\r\nthree', private: false }))
    await row(page).getByText('one').waitFor()
    await openItem(page)
    await page.keyboard.type('x')
    if (!(await its(page, 'Copy').isDisabled())) no('Copy can be pressed while something else is on the page')
    await page.keyboard.press('Backspace')
    if (await its(page, 'Copy').isDisabled()) no('put back, it still counts as changed: Copy is off')
    await page.keyboard.press('Escape')
    await gone(page).catch(() => no('put back, Esc doesn’t make it small'))
    if ((await row(page).innerText()).includes('Not saved yet')) no('put back, its row says that it isn’t saved')
  }],
  ['words copied from a private note stay private', async (page, no) => {
    await listen(page)
    // What the web view would do by itself: an ordinary copy, for Recent and every computer
    await page.evaluate(() => {
      window.__own = []
      for (const type of ['copy', 'cut']) window.addEventListener(type, (e) => window.__own.push(e.defaultPrevented ? 'stopped' : type))
    })
    const own = () => page.evaluate(() => window.__own.splice(0).join())
    const told = () => page.evaluate(() => window.__calls.splice(0).filter((c) => c.cmd === 'portal_copy_text').map((c) => c.args).join())
    const want = (words) => JSON.stringify({ text: words, private: true })
    const pick = (field, from, to) => field.evaluate((el, [from, to]) => el.setSelectionRange(from, to), [from, to])
    for (const [where, field, lock] of [['in the box', small(page), key(page, 'Private')], ['on the page', text(page), its(page, 'Private')]]) {
      if (where === 'on the page') await newNote(page)
      await field.fill('user: sam\nhunter2')
      if ((await lock.getAttribute('aria-pressed')) === 'false') await lock.click()
      await field.focus()
      await pick(field, 0, 0)
      await page.keyboard.press('ControlOrMeta+c')
      if (await told()) no(`${where}: with nothing selected the clipboard is emptied`)
      await own()
      await pick(field, 10, 17)
      await page.keyboard.press('ControlOrMeta+c')
      const [did, said] = [await own(), await told()]
      if (did !== 'stopped') no(`${where}: the web view copies “hunter2” by itself`)
      if (said !== want('hunter2')) no(`${where}: the core was told ${said || 'nothing'}`)
      if ((await field.inputValue()) !== 'user: sam\nhunter2') no(`${where}: a copy changed the text`)
      // Cut: it takes away, and gives back, just what the engine's own deleting does (they differ in what
      // undo takes back, and in the last line of a text of dots)
      const taken = async (keys) => {
        await field.fill('user: sam\nhunter2')
        await field.focus()
        await pick(field, 6, 9)
        await page.keyboard.press(keys)
        await page.waitForTimeout(60)
        const left = await field.inputValue()
        await page.keyboard.press('ControlOrMeta+z')
        await page.waitForTimeout(60)
        return JSON.stringify([left, await field.inputValue()])
      }
      const [plain, cut] = [await taken('Backspace'), await taken('ControlOrMeta+x')]
      if ((await told()) !== want('sam')) no(`${where}: a cut wasn’t told to the core as private`)
      if (!cut.startsWith('["user: \\nhunter2"') || cut !== plain) no(`${where}: cut leaves, and undone gives, ${cut}; deleting does ${plain}`)
      // …and only once the words are safe
      await field.fill('user: sam\nhunter2')
      await page.evaluate(() => window.__mock.refuse('portal_copy_text', 'Couldn’t put it on the clipboard: another app has it.'))
      await field.focus()
      await pick(field, 10, 17)
      await page.keyboard.press('ControlOrMeta+x')
      await page.locator('[data-note]').waitFor().catch(() => no(`${where}: nobody says that it wasn’t copied`))
      if ((await field.inputValue()) !== 'user: sam\nhunter2') no(`${where}: refused, and the words are gone`)
      await page.evaluate(() => window.__mock.refuse('portal_copy_text', null))
      await key(page, 'Dismiss').click()
      // Not private: a copy like any other
      await lock.click()
      await field.focus()
      await pick(field, 10, 17)
      await Promise.all([own(), told()])
      await page.keyboard.press('ControlOrMeta+c')
      const [does, says] = [await own(), await told()]
      if (does !== 'copy' || says) no(`${where}: an ordinary note’s copy isn’t the web view’s own (${does || 'nothing'}; the core: ${says || 'nothing'})`)
    }
  }],
  ['an answer that comes late keeps nothing twice, and closes no other page', async (page, no) => {
    const rows = page.locator('ul[aria-label="Shelf"] > li')
    const count = await rows.count()
    await slow(page, 'portal_shelf_add')
    await newNote(page)
    await type(page, NOTE)
    await key(page, 'Keep on Shelf').click()
    if (await its(page, 'Keeping…').count()) no('it says so at once: the key flickers each time')
    await its(page, 'Keeping…').waitFor({ timeout: 1500 }).catch(() => no('it takes long, and nothing says that it’s working'))
    await page.keyboard.press('Escape')
    await gone(page)
    if (!(await key(page, 'Adding…').isDisabled().catch(() => false))) no('back in the box, Add can be pressed for the same note')
    await small(page).press('ControlOrMeta+Enter')
    // Meanwhile a kept item is opened, and something is typed there
    await openItem(page)
    await page.keyboard.type('X')
    await page.evaluate(() => window.__go())
    await page.waitForFunction((n) => document.querySelectorAll('ul[aria-label="Shelf"] > li').length > n, count)
    await page.waitForTimeout(300)
    if ((await rows.count()) !== count + 1) no(`it’s on the Shelf ${(await rows.count()) - count} times`)
    if (!(await text(page).count())) return no('the page of another item closed by itself')
    if (!(await text(page).inputValue()).includes('X')) no('what was typed there is gone')
    if (await small(page).inputValue()) no('the box still has the note')
  }],
  ['a slow Save: another tab and back, and the page doesn’t stay on without its text', async (page, no) => {
    await slow(page, 'portal_shelf_edit')
    await openItem(page)
    await page.keyboard.type('X')
    await key(page, 'Save').click()
    await key(page, 'Send').click()
    await toShelf(page)
    if (!(await text(page).count())) return no('before the core has answered the change isn’t there')
    await page.evaluate(() => window.__go())
    await gone(page).catch(() => no('it’s saved, and its page stays, as if it were private'))
    await openItem(page)
    if (!(await text(page).inputValue()).includes('X')) no('it isn’t saved')
    await page.keyboard.press('Escape')
    await gone(page)
  }],
  ['the lock of a note that’s on its way to the core can’t be turned any more', async (page, no) => {
    const lock = key(page, 'Private')
    await slow(page, 'portal_shelf_add')
    await small(page).click()
    await type(page, 'hunter2')
    await key(page, 'Add').click()
    await lock.click({ force: true }) // (it may be off by now)
    if ((await lock.getAttribute('aria-pressed')) !== 'false') no('it closes, and the note is kept without it')
    await page.evaluate(() => window.__go())
    await page.waitForFunction(() => !document.querySelector('textarea[aria-label="Text to keep"]').value)
    await lock.click()
    if ((await lock.getAttribute('aria-pressed')) !== 'true') no('afterwards it doesn’t turn either')
    await lock.click()
  }],
  // Ended by force, the page is gone from one moment to the next: loaded again here, with a core that has what it was
  // told (`&draft=keep`). That it's on the drive by then is crates/portal-core/tests/shelf.rs's, and the walk's
  ['ended by force while something is typed: started again, it’s there, line breaks and all', async (page, no) => {
    const starts = async (keys = '') => {
      if (keys) await page.keyboard.type(keys)
      await page.reload()
      await key(page, 'Shelf').click()
      await small(page).waitFor()
    }
    const inBox = async (what, want) => {
      await page.waitForFunction((want) => document.querySelector('textarea[aria-label="Text to keep"]').value === want, want, { timeout: 1500 }).catch(async () => no(`${what}: the box says “${await small(page).inputValue()}”`))
    }
    const NOTE = 'Flat viewing, Saturday\n\n10.30 at the corner\nBring: passport'
    await small(page).click()
    await type(page, NOTE)
    await starts('!')
    await inBox('after a start', `${NOTE}!`)
    if ((await key(page, 'Private').getAttribute('aria-pressed')) !== 'false') no('it’s private all of a sudden')
    // …and typed on, on its page this time
    await newNote(page)
    await starts(' and pay slips')
    await inBox('typed on, on its page', `${NOTE}! and pay slips`)
    // A change to a kept item, and the note stays what it is
    await openItem(page)
    await text(page).fill('Wi-Fi:\nHome-6G')
    await starts()
    await row(page).getByText('Not saved yet').waitFor({ timeout: 1500 }).catch(() => no('the change to a kept item is gone'))
    await openItem(page)
    if ((await text(page).inputValue()) !== 'Wi-Fi:\nHome-6G') no(`the item’s page says “${await text(page).inputValue()}”`)
    await key(page, 'Save').click()
    await gone(page)
    // Kept, or emptied by hand: gone for good
    await key(page, 'Add').click()
    await page.waitForFunction(() => !document.querySelector('textarea[aria-label="Text to keep"]').value)
    await starts()
    await page.waitForTimeout(300)
    await inBox('kept on the Shelf', '')
    if (await sheet(page).count()) no('a change that was saved is there again')
    await small(page).click()
    await page.keyboard.type('Milk')
    await small(page).fill('')
    await starts()
    await page.waitForTimeout(300)
    await inBox('emptied by hand', '')
    // Private: nothing of it is stored, and nothing is there after a start
    await small(page).click()
    await page.keyboard.type('hunter2')
    await key(page, 'Private').click()
    await atTheEnd(small(page))
    await page.keyboard.type(' and more')
    const stored = await page.evaluate(() => JSON.stringify([{ ...localStorage }, { ...sessionStorage }]))
    if (stored.includes('hunter2')) no(`a private one is stored: ${stored}`)
    await starts()
    await page.waitForTimeout(300)
    await inBox('a private one', '')
  }, { query: '&shelf=1&draft=keep' }],
  ['Quit asks before a private note that isn’t kept is lost, over whatever is there', async (page, no) => {
    const asks = page.getByRole('dialog', { name: 'Quit Ithmo?' })
    const quits = () => page.evaluate(() => window.__mock.quits())
    const told = (cmd) => page.evaluate((cmd) => window.__mock.calls.filter((c) => c.cmd === cmd).length, cmd)
    const answer = (name) => asks.getByRole('button', { name, exact: true })
    await small(page).click()
    await type(page, 'hunter2')
    if (await page.evaluate(() => window.__mock.calls.some((c) => c.cmd === 'portal_writing' && c.args.on))) no('one that isn’t private counts as lost')
    await key(page, 'Private').click()
    // On another screen
    await key(page, 'Send').click()
    const heard = await told('portal_writing')
    await quits()
    await asks.waitFor({ timeout: 1000 })
    if (!(await asks.innerText()).includes('That loses the private note you typed on the Shelf.')) no('it doesn’t say what would be lost')
    if ((await focused(page)) !== 'Go back') no(`the keyboard is on “${await focused(page)}”`)
    if ((await told('portal_writing')) !== heard + 1) no('the app isn’t told that the window lives')
    await page.keyboard.press('Escape')
    await asks.waitFor({ state: 'detached', timeout: 1000 }).catch(() => no('Esc doesn’t close it'))
    // Pressed twice: it's asked once
    await quits()
    await quits()
    await asks.waitFor({ timeout: 1000 })
    if ((await asks.count()) !== 1) no(`it’s asked ${await asks.count()} times`)
    await answer('Go back').click()
    await small(page).waitFor()
    if ((await small(page).inputValue()) !== 'hunter2') no('on the Shelf the note is gone')
    await page.waitForTimeout(150)
    if (await small(page).evaluate((el) => el !== document.activeElement || el.selectionEnd !== el.value.length)) no(`after Go back the keyboard isn’t at the end of the note, but on “${await focused(page)}”`)
    if (await told('portal_quit')) return no('it quits by itself')
    await quits()
    await answer('Quit anyway').click()
    if ((await told('portal_quit')) !== 1) no('Quit anyway doesn’t quit')
    if (!(await answer('Quitting…').isDisabled().catch(() => false))) no('nothing says that it’s quitting')
    // (a page of its own: the real one would be gone now)
  }, { query: '&shelf=1&quits=1' }],
  ['…and with nothing to lose it doesn’t', async (page, no) => {
    // (kept or cleared in the moment between the press and the question)
    await page.evaluate(() => window.__mock.quits())
    await page.waitForFunction(() => window.__mock.calls.some((c) => c.cmd === 'portal_quit'), null, { timeout: 1000 }).catch(() => no('it doesn’t quit'))
    if (await sheet(page).count()) no('it asks')
  }, { query: '&shelf=1&quits=2' }],
  ['the question about a restart goes when the note is kept', async (page, no) => {
    const asks = page.getByText('A restart loses the private note you typed on the Shelf.', { exact: true })
    await small(page).click()
    await type(page, 'hunter2')
    await key(page, 'Private').click()
    await key(page, 'Try again').click()
    await asks.waitFor({ timeout: 1000 }).catch(() => no('nothing asks'))
    await key(page, 'Add').click()
    await asks.waitFor({ state: 'detached', timeout: 1500 }).catch(() => no('it’s kept, and the notice still says that it isn’t'))
    if (!(await key(page, 'Try again').count())) no('its own key isn’t back')
  }, { query: '&shelf=1&update=failed' }],
  ['with a private note that isn’t kept, a restart for an update asks first', async (page, no) => {
    const asks = page.getByText('A restart loses the private note you typed on the Shelf.', { exact: true })
    const restart = key(page, 'Restart Ithmo to update')
    const told = (cmd) => page.evaluate((cmd) => window.__calls.filter((c) => c.cmd === cmd).map((c) => c.args), cmd)
    const settings = async () => {
      await key(page, 'Settings').click()
      await restart.waitFor()
    }
    await listen(page)
    await small(page).click()
    await type(page, 'hunter2')
    await key(page, 'Private').click()
    await settings()
    const before = await restart.boundingBox()
    await restart.click()
    await asks.waitFor({ timeout: 1000 }).catch(() => no('nothing asks'))
    if ((await told('portal_update_restart')).length) return no('it restarts, and the note is gone')
    if ((await focused(page)) !== 'Go back') no(`the keyboard is on “${await focused(page)}”`)
    const now = await asks.boundingBox()
    if (now && Math.abs(now.y - before.y) > 60) no('the question isn’t where the key was')
    await key(page, 'Go back').click()
    await small(page).waitFor()
    if ((await small(page).inputValue()) !== 'hunter2') no('on the Shelf the note is gone')
    await page.waitForTimeout(150)
    if (await small(page).evaluate((el) => el !== document.activeElement || el.selectionEnd !== el.value.length)) no(`after Go back the keyboard isn’t at the end of the note, but on “${await focused(page)}”`)
    // A change to a private item counts too; one that was only read doesn't
    await small(page).fill('')
    await openItem(page, 'Open this private item')
    await its(page, 'Reveal').click()
    await text(page).waitFor()
    await page.keyboard.type('X')
    await settings()
    await restart.click()
    await asks.waitFor({ timeout: 1000 }).catch(() => no('a changed item doesn’t count'))
    await key(page, 'Restart anyway').click()
    if (String(await told('portal_update_restart')) !== JSON.stringify({ anyway: true })) no(`the shell was told ${await told('portal_update_restart')}`)
    // It knew all along that there was something, and never what
    const said = (await told('portal_writing')).join()
    if (said !== '{"on":true},{"on":false},{"on":true}') no(`the shell heard ${said}`)
  }, { query: '&shelf=1&update=ready' }],
  ['…and with one that isn’t private it doesn’t: that’s there again afterwards', async (page, no) => {
    await listen(page)
    await small(page).click()
    await type(page, 'Milk')
    await key(page, 'Settings').click()
    await key(page, 'Restart Ithmo to update').click()
    const said = await page.evaluate(() => window.__calls.filter((c) => c.cmd === 'portal_update_restart').map((c) => c.args).join())
    if (said !== '{"anyway":false}') no(`the shell was told ${said || 'nothing'}`)
    await key(page, 'Done').click()
    await toShelf(page)
  }, { query: '&shelf=1&update=ready&again=1' }],
  ['with reduced motion the box gets lower again, too', async (page, no) => {
    await small(page).click()
    await type(page, 'one\ntwo\nthree')
    await still(page)
    const high = (await box(page)).whole.h
    if (high < 44 + 2 * LINE) no(`with three lines it’s ${high} px high`)
    await key(page, 'Add').click()
    await page.waitForFunction(() => !document.querySelector('textarea[aria-label="Text to keep"]').value)
    await still(page)
    const low = (await box(page)).whole.h
    if (!near(low, 44)) no(`empty again, it’s ${low} px high`)
    await small(page).click() // (on a Mac a click on a key takes the keyboard away from the box)
    await type(page, 'one\ntwo')
    if ((await small(page).inputValue()) !== 'one\ntwo') return no('what’s typed isn’t in the box')
    await still(page)
    await page.keyboard.press('ControlOrMeta+a')
    await page.keyboard.press('Backspace')
    await still(page)
    if (!near((await box(page)).whole.h, 44)) no(`with its lines deleted, it’s ${(await box(page)).whole.h} px high`)
  }, { reduced: true }],
  ['with reduced motion Tab still reaches every key', async (page, no) => {
    await openItem(page)
    await page.keyboard.type('X')
    const names = []
    for (let i = 0; i < 3; i++) {
      await page.keyboard.press('Tab')
      names.push(await focused(page))
    }
    if (String(names) !== 'Private,Undo changes,Save') no(`Tab goes to ${names.join(', ')}`)
  }, { reduced: true }],
  ...[460, 470, 479, 480, 500].map((width) => [`at ${width} px the hint is whole and the keys stand in one row`, async (page, no) => {
    const cut = await small(page).evaluate((el) => {
      const cs = getComputedStyle(el)
      const pen = document.createElement('canvas').getContext('2d')
      pen.font = `${cs.fontWeight} ${cs.fontSize} ${cs.fontFamily}`
      pen.letterSpacing = cs.letterSpacing
      return pen.measureText(el.placeholder).width - (el.clientWidth - parseFloat(cs.paddingLeft) - parseFloat(cs.paddingRight))
    })
    if (cut > 0) no(`the box’s hint is ${cut.toFixed(1)} px too long`)
    await key(page, 'Private').click()
    await newNote(page)
    const beside = await sheet(page).evaluate((el) => {
      const at = [...el.querySelectorAll('[data-main-keys] button')].map((b) => b.getBoundingClientRect())
      return Math.max(...at.map((r) => r.top)) < Math.min(...at.map((r) => r.bottom))
    })
    if (!beside) no('a private note’s keys stand in two rows')
  }, { size: [width, 780] }]),
  ['Esc and Return that belong to the input method do nothing here', async (page, no, os) => {
    const send = os === 'mac' ? { metaKey: true } : { ctrlKey: true }
    const rows = await page.locator('ul[aria-label="Shelf"] > li').count()
    // In the small box: the Shelf stays, and nothing is added
    await small(page).click()
    await type(page, 'にほんご')
    await composed(page, 'Escape')
    await composed(page, 'Enter', send)
    await page.waitForTimeout(150)
    if (!(await small(page).count())) return no('Esc in the box, while composing, leaves the Shelf')
    if ((await small(page).inputValue()) !== 'にほんご') no('⌘/Ctrl+Return in the box, while composing, adds it')
    // On the page
    await newNote(page)
    await composed(page, 'Escape')
    await composed(page, 'Enter', send)
    await page.waitForTimeout(300)
    if (!(await text(page).count())) no('on the page, while composing, one of them closes it')
    await page.keyboard.press('Escape')
    await gone(page).catch(() => no('Esc by itself doesn’t close the page any more'))
    if ((await page.locator('ul[aria-label="Shelf"] > li').count()) !== rows) no('something was kept')
    // A name in Settings, and the card it's changed on
    await key(page, 'Settings').click()
    const done = key(page, 'Done')
    await done.waitFor()
    await composed(page, 'Escape')
    await page.waitForTimeout(150)
    if (!(await done.count())) return no('Esc in Settings, while composing, closes them')
    await page.getByRole('button', { name: 'Change', exact: true }).click()
    const name = page.locator('[data-sheet] input').first()
    await name.waitFor()
    await composed(page, 'Escape')
    await composed(page, 'Enter')
    await page.waitForTimeout(150)
    if (!(await name.count())) no('a name’s card closes while the name is being composed')
    else await page.keyboard.press('Escape')
    await done.click()
    await toShelf(page)
  }],
  // (Mission 12, item 26, in place of "Leave without saving?")
  ['a kept item: changed, undone, made small with a change, and saved later: nothing is asked, nothing goes by accident', async (page, no) => {
    const NOT_YET = 'Not saved yet'
    const says = (n, want, when) => row(page, n).innerText().then((t) => t.includes(NOT_YET) !== want && no(`${when}, row ${n + 1} ${want ? 'doesn’t say' : 'says'} “${NOT_YET}”: ${t.replaceAll('\n', ' | ')}`))
    await listen(page)
    await openItem(page)
    const was = await text(page).inputValue()
    const place = await text(page).boundingBox()
    await text(page).fill('Something else')
    if (JSON.stringify(await text(page).boundingBox()) !== JSON.stringify(place)) no('the page moves when there’s something to save')
    await its(page, 'Undo changes').click()
    if ((await text(page).inputValue()) !== was) no(`undone, it says “${(await text(page).inputValue()).slice(0, 40)}”`)
    if (await its(page, 'Save').count()) no('undone, there’s still something to save')
    if ((await focused(page)) !== 'Note') no(`undone, the keyboard is on “${await focused(page)}”`)
    // Small in the middle of a change, by the arrows and by Esc: nobody is asked, and it waits
    await text(page).fill('Something else')
    await its(page, SMALLER).click()
    await gone(page).catch(() => no('the arrows don’t make it small'))
    if ((await focused(page)) !== 'Open this item') no(`small, the keyboard is on “${await focused(page)}”`)
    await says(0, true, 'made small with a change')
    if (!(await row(page).innerText()).startsWith(was.split('\n')[0])) no('its row shows what isn’t saved')
    if (await small(page).inputValue()) no('it’s in the box for new ones')
    await key(page, 'Send').click()
    await toShelf(page)
    if (await sheet(page).count()) no('after a look at another tab its page is open again')
    await says(0, true, 'after a look at another tab')
    // Another one meanwhile, a private one: its text isn't in the page, and it's dots when it's opened again
    await openItem(page, 'Open this private item')
    await its(page, 'Reveal').click()
    await text(page).waitFor()
    await text(page).fill('hunter3')
    await page.keyboard.press('Escape')
    await gone(page)
    await says(1, true, 'a private one, made small with a change')
    if (await page.evaluate(() => document.documentElement.innerHTML.includes('hunter3'))) no('made small, a private one’s text is in the page')
    await openItem(page, 'Open this private item')
    if ((await text(page).evaluate((el) => getComputedStyle(el).webkitTextSecurity)) !== 'disc') no('opened again, a private one can be read')
    if ((await text(page).inputValue()) !== 'hunter3') no('…and what was typed is gone')
    await its(page, 'Undo changes').click()
    await page.keyboard.press('Escape')
    await gone(page)
    await says(1, false, 'undone')
    // …and the first one is still as it was left, with its page open in another tab's way
    await openItem(page)
    if ((await text(page).inputValue()) !== 'Something else') no(`opened again, it says “${(await text(page).inputValue()).slice(0, 40)}”`)
    await key(page, 'Send').click()
    await toShelf(page)
    if (!(await text(page).count()) || (await text(page).inputValue()) !== 'Something else') no('left open for another tab, it isn’t open any more')
    if (await page.evaluate(() => window.__calls.some((c) => c.cmd === 'portal_shelf_edit'))) no('something was saved, and nobody pressed Save')
    await its(page, 'Save').click()
    await gone(page).catch(() => no('Save doesn’t close it'))
    await says(0, false, 'saved')
    if (!(await row(page).innerText()).startsWith('Something else')) no('saved, its row says something else')
  }, { query: '&shelf=long' }],
  // The review of Mission 12: both texts stayed in the draft's file, and the page showed it readable for 18 frames
  ['…locked on another computer meanwhile: it’s dots from its first frame on, and nothing of it is written down', async (page, no) => {
    await listen(page)
    const handed = () => page.evaluate(() => window.__calls.filter((c) => c.cmd === 'portal_keep_draft').at(-1)?.args ?? '')
    await openItem(page)
    await text(page).fill('The new door code')
    await page.keyboard.press('Escape')
    await gone(page)
    if (!(await handed()).includes('The new door code')) no('(before that it’s written down)')
    await elsewhere(page, 0, { lock: true })
    await page.locator('ul[aria-label="Shelf"] > li').first().getByText('Private').waitFor()
    if ((await handed()).includes('door code')) no('it’s still written down')
    await page.evaluate(() => {
      window.__seen = []
      const look = () => {
        const field = document.querySelector('[role="dialog"] textarea')
        if (field?.value && getComputedStyle(field).webkitTextSecurity === 'none') window.__seen.push(field.value)
        window.__looking = requestAnimationFrame(look)
      }
      look()
    })
    await openItem(page, 'Open this private item')
    await page.waitForTimeout(500)
    const readable = await page.evaluate(() => (cancelAnimationFrame(window.__looking), window.__seen.length))
    if (readable) no(`its text can be read for ${readable} frames`)
    await its(page, 'Undo changes').click()
    await page.keyboard.press('Escape')
    await gone(page)
    // (the next case has the same page)
    await elsewhere(page, 0, { lock: false })
    await key(page, 'Open this item').waitFor()
  }, { query: '&shelf=1&own=1' }],
  ['a password that’s pasted locks the note before a word of it is written down', async (page, no) => {
    await listen(page)
    const paste = (field, words) =>
      field.evaluate((el, words) => {
        el.focus()
        const data = new DataTransfer()
        data.setData('text/plain', words)
        el.dispatchEvent(new ClipboardEvent('paste', { clipboardData: data, bubbles: true, cancelable: true }))
        document.execCommand('insertText', false, words)
      }, words)
    const handed = () => page.evaluate(() => window.__calls.filter((c) => c.cmd === 'portal_keep_draft').map((c) => c.args).join())
    const lock = (where) => where.getByRole('button', { name: 'Private', exact: true })
    await paste(small(page), 'Milk ')
    await page.waitForTimeout(100)
    if (!(await handed()).includes('Milk')) no('(an ordinary copy is written down as ever)')
    if ((await lock(page).first().getAttribute('aria-pressed')) !== 'false') no('an ordinary copy locks it')
    await paste(small(page), 'hunter2')
    await page.waitForFunction(() => document.querySelector('button[aria-label="Private"]')?.getAttribute('aria-pressed') === 'true', null, { timeout: 1500 }).catch(() => no('the lock doesn’t close'))
    await page.waitForTimeout(300)
    if ((await handed()).includes('hunter2')) no('it was written down')
    if ((await small(page).inputValue()) !== 'Milk hunter2') no(`the box says “${await small(page).inputValue()}”`)
    await small(page).fill('')
    // …and on an item's page
    await openItem(page)
    await paste(text(page), 'hunter2')
    await page.waitForFunction(() => document.querySelector('[role="dialog"] button[aria-label="Private"]')?.getAttribute('aria-pressed') === 'true', null, { timeout: 1500 }).catch(() => no('on an item’s page the lock doesn’t close'))
    if ((await handed()).includes('hunter2')) no('on an item’s page it was written down')
    await its(page, 'Undo changes').click()
    await page.keyboard.press('Escape')
    await gone(page)
  }, { query: '&shelf=1&own=1' }],
  ['…removed on another computer meanwhile: what was typed is in the box. Removed here: it’s gone', async (page, no) => {
    const removed = (n) => page.evaluate(async (n) => {
      const { invoke } = window.__TAURI_INTERNALS__
      const { shelf } = await invoke('portal_snapshot')
      return invoke('portal_shelf_remove', { ids: [shelf[n].id] })
    }, n)
    const count = await page.locator('ul[aria-label="Shelf"] > li').count()
    await small(page).fill('Milk')
    await openItem(page)
    await text(page).fill('Something else')
    await page.keyboard.press('Escape')
    await gone(page)
    await removed(0)
    await page.waitForFunction((n) => document.querySelectorAll('ul[aria-label="Shelf"] > li').length < n, count)
    if ((await small(page).inputValue()) !== 'Milk\n\nSomething else') no(`the box says “${await small(page).inputValue()}”`)
    await small(page).fill('')
    await openItem(page, 'Open this private item')
    await its(page, 'Reveal').click()
    await text(page).waitFor()
    await text(page).fill('hunter3')
    await page.keyboard.press('Escape')
    await gone(page)
    await key(page, 'Remove this private item').click()
    await page.waitForTimeout(450)
    await key(page, 'Remove this private item: press again').click()
    await page.waitForFunction((n) => document.querySelectorAll('ul[aria-label="Shelf"] > li').length < n - 1, count)
    if (await small(page).inputValue()) no(`removed here, the box says “${await small(page).inputValue()}”`)
  }, { query: '&shelf=1&own=1' }],
]

const problems = []
let checked = 0
const OPENS_AT = [552, 780]

async function load(context, os, query) {
  const page = await context.newPage()
  await page.setViewportSize({ width: OPENS_AT[0], height: OPENS_AT[1] })
  await page.goto(`${base}?mock=online&os=${os}${query}`, { timeout: 60_000 })
  await key(page, 'Shelf').waitFor({ timeout: 60_000 })
  await page.evaluate(() => document.fonts.ready)
  await key(page, 'Shelf').click()
  await small(page).waitFor()
  return page
}

/** Back to where every case begins: nothing open, nothing typed */
async function putAway(page) {
  for (let i = 0; i < 6; i++) {
    const [undo, waits] = [its(page, 'Undo changes'), page.locator('ul[aria-label="Shelf"] > li', { hasText: 'Not saved yet' })]
    if (await sheet(page).count()) {
      if (await undo.count()) await undo.click()
      await page.keyboard.press('Escape')
    } else if (await waits.count()) await waits.first().getByRole('button', { name: /^Open this/ }).click()
    else break
    await still(page)
  }
  await small(page).fill('')
  if ((await key(page, 'Private').getAttribute('aria-pressed')) === 'true') await key(page, 'Private').click()
}

async function skin(os) {
  const context = await browser.newContext({ colorScheme: os === 'mac' ? 'dark' : 'light' })
  context.setDefaultTimeout(5000)
  await context.addInitScript(() => localStorage.setItem('ithmo.tips.seen', '["send","clipboard","shelf"]'))
  let page = null
  let has = ''
  let broke = []
  for (const [name, run, { query = '&shelf=1', size = OPENS_AT, reduced, forced } = {}] of CASES) {
    if (!name.includes(only)) continue
    const wrong = []
    checked++
    const began = Date.now()
    try {
      if (!page || has !== query) {
        await page?.close()
        page = await load(context, os, query)
        has = query
        broke = []
        page.on('pageerror', (e) => broke.push(e.message))
      }
      await page.setViewportSize({ width: size[0], height: size[1] })
      await page.emulateMedia({ reducedMotion: reduced ? 'reduce' : 'no-preference', forcedColors: forced ? 'active' : 'none' })
      await putAway(page)
      await still(page)
      await run(page, (why) => wrong.push(why), os)
    } catch (e) {
      wrong.push(`couldn’t go on: ${String(e.message ?? e).split('\n')[0]}`)
    }
    for (const e of broke.splice(0)) wrong.push(`the page broke: ${e}`)
    problems.push(...wrong.map((why) => `${os}: ${name}: ${why}`))
    // Whatever it left behind isn't the next one's problem
    if (wrong.length) has = ''
    if (process.env.SHELF_VERBOSE) console.log(`  ${os} ${name}: ${Date.now() - began} ms`)
  }
  await context.close()
}
await Promise.all(arg('os', 'mac,win').split(',').map(skin))

await browser.close()
if (!checked) problems.push(`no case is called “${only}”`)
if (problems.length) {
  console.error(problems.map((p) => `✗ ${p}`).join('\n'))
  process.exit(1)
}
console.log(`✓ ${checked} cases of writing on the Shelf`)
