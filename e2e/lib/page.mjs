/* The window as the walk uses it. A press is what a person does: the key is on screen, nothing is
   on top of it, the mouse goes there; and it isn't done until what it should do has happened.
   `press` can't be called without saying what that is, so no key is ever pressed unchecked. */
import { mac } from './app.mjs'
import { inPage } from './inpage.mjs'
import { sleep, until } from './wait.mjs'

/** No person is faster from one key to the next (ms): a press that comes sooner after a question has come up was
    meant for what was there before, and Ithmo passes over it (src/engine/pressing.ts) */
const HAND = 450

const fits = (want, got) => want === undefined || (want instanceof RegExp ? want.test(got) : want === got)

export class Page {
  #driver
  #ledger
  /** When something was pressed last */
  #last = 0

  constructor(driver, ledger) {
    this.#driver = driver
    this.#ledger = ledger
  }

  get driver() {
    return this.#driver
  }
  /** Ithmo was started anew: this is the way in to its page now */
  through(driver) {
    this.#driver = driver
  }

  /** One of the page's own helpers (inpage.mjs); they're put there when a page has none yet */
  async #ask(what, ...args) {
    const call = `return window.__e2e.${what}(...arguments)`
    if (!(await this.#driver.exec('return !!window.__e2e'))) await this.#driver.exec(`(${inPage})()`)
    return this.#driver.exec(call, args)
  }

  /** A command to the real core, from inside the page */
  async invoke(cmd, args = {}) {
    const r = await this.#driver.execAsync(
      'const done = arguments[arguments.length - 1];' +
        'window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then((v) => done({ ok: v === undefined ? null : v }), (e) => done({ err: String(e) }))',
      [cmd, args],
    )
    if (r?.err) throw new Error(`${cmd}: ${r.err}`)
    return r?.ok
  }

  /** The same command many times, one after the other, without a way back and forth for each */
  async invokeAll(cmd, all) {
    const r = await this.#driver.execAsync(
      'const done = arguments[arguments.length - 1]; const [cmd, all] = arguments;' +
        '(async () => { for (const args of all) await window.__TAURI_INTERNALS__.invoke(cmd, args) })().then(() => done({ ok: true }), (e) => done({ err: String(e) }))',
      [cmd, all],
    )
    if (r?.err) throw new Error(`${cmd}, many times: ${r.err}`)
  }

  /** One of Ithmo's own windows, as Ithmo knows it: `shown`, `front` (it has the keyboard; on Windows only
      while that isn't in the page: trip.mjs), and where it is on the screen, in the screen's own pixels.
      Null: there's none by that name */
  async ownWindow(label) {
    if (label === 'popup' && this.#driver.panel) return this.#driver.panel()
    const said = await this.#driver.execAsync(
      'const done = arguments[arguments.length - 1]; const [label] = arguments;' +
        "Promise.all(['is_visible', 'is_focused', 'outer_position', 'outer_size', 'scale_factor'].map((what) => window.__TAURI_INTERNALS__.invoke(`plugin:window|${what}`, { label })))" +
        '.then((all) => done({ all }), (e) => done({ err: String(e) }))',
      [label],
    )
    if (said?.err) {
      if (/not found/i.test(said.err)) return null
      throw new Error(`its window “${label}”: ${said.err}`)
    }
    const [visible, front, { x, y }, { width, height }, scale] = said.all
    // (a Mac counts places on its screen in points)
    const s = mac ? scale : 1
    return { shown: visible, front, x: x / s, y: y / s, w: width / s, h: height / s }
  }

  snap = () => this.invoke('portal_snapshot')
  me = async () => (await this.snap()).me
  text = () => this.#ask('text')
  heading = () => this.#ask('heading')
  exec = (script, args = []) => this.#driver.exec(script, args)

  /** What the page asked of Ithmo or the system since the last press (`plugin:opener|…`) */
  asked = (cmd) => this.#ask('asked', cmd)

  /** Is this screen up? By its heading */
  async on(heading) {
    const now = await this.heading()
    if (!fits(heading, now)) throw new Error(`the screen is “${now}”`)
    return true
  }

  /** What's written in the window now */
  async says(words) {
    const text = await this.text()
    return words instanceof RegExp ? words.test(text) : text.includes(words)
  }

  /** The line with these words on the screen, and the whole path of the folder it names:
      `{ says, path }`; null when it isn't there */
  line = (words) => this.#ask('line', words)

  /** What failed or needs a decision: the note over the window's foot, `{ title, line, keys, more }`, or null */
  note = () => this.#ask('note')
  /** The first-time tip that's up, or null: `{ title, line, keys }` */
  tip = () => this.#ask('note', 'tip')

  /** Is this the note that shows? */
  async notes(title, line) {
    const note = await this.note()
    if (!note || !fits(title, note.title) || !fits(line, note.line)) throw new Error(note ? `the note says “${note.title}”: ${note.line}` : 'there’s no note')
    return true
  }

  /** The same, on the page of another of Ithmo's windows (the pop-up over the desktop: "popup") */
  async askIn(label, what, ...args) {
    if (!(await this.#driver.execIn(label, 'return !!window.__e2e'))) await this.#driver.execIn(label, `(${inPage})()`)
    return this.#driver.execIn(label, `return window.__e2e.${what} instanceof Function ? window.__e2e.${what}(...arguments) : window.__e2e.${what}`, args)
  }

  /** Every key on screen, for the books. Something on top of a key, or something that looks like
      one, only counts when it stays there: screens slide in and out. */
  async look() {
    let [keys, pretenders] = [await this.#ask('keys'), await this.#ask('pretenders')]
    for (let i = 0; i < 12 && (pretenders.length || keys.some((k) => k.by && !k.popup)); i++) {
      await sleep(250)
      ;[keys, pretenders] = [await this.#ask('keys'), await this.#ask('pretenders')]
    }
    const where = await this.heading()
    this.#ledger.saw(keys, where)
    this.#ledger.pretends(pretenders, where)
    return keys
  }

  keys = () => this.#ask('keys')

  async #presses({ x, y }, button) {
    await sleep(this.#last + HAND - Date.now())
    await this.#driver.press(x, y, button)
    this.#last = Date.now()
  }

  /** Presses it without a word about it: only to get back to a known screen (`Trip.home`) */
  async tidy(key) {
    const at = key.n !== undefined && (await this.#ask('aim', key.n))
    if (at && !at.by && !at.off) await this.#presses(at)
  }

  /** A double click: the second press comes before anybody could have read what came of the first */
  async twice(want) {
    const at = await this.#aim(want, await this.find(want))
    await sleep(this.#last + HAND - Date.now())
    const began = Date.now()
    await this.#driver.press(at.x, at.y)
    await this.#driver.press(at.x, at.y)
    this.#last = Date.now()
    if (this.#last - began > 390) throw new Error(`the two presses took ${this.#last - began} ms: that’s no double click`)
  }

  /** `want`: a name, or `{ name, role, place, nth }` (names and places may be patterns) */
  async find(want, ms = 8000) {
    const { name, role, place, nth } = typeof want === 'string' || want instanceof RegExp ? { name: want } : want
    const words = [name, role && `(${role})`, place && `on ${place}`].filter(Boolean).join(' ')
    return until(
      `the key ${words} is on screen`,
      async () => {
        const all = await this.#ask('keys')
        const found = all.filter((k) => fits(name, k.name) && fits(role, k.role) && fits(place, k.place))
        if (nth === undefined && found.length > 1) throw new Error(`there are ${found.length}: ${found.map((k) => this.#ledger.id(k)).join(', ')}`)
        const key = found.at(nth ?? 0)
        if (!key) throw new Error(`these are: ${all.map((k) => this.#ledger.id(k)).join(', ')}`)
        return key
      },
      ms,
    )
  }

  /** Is it there now? (Nothing is waited for.) */
  async has(want) {
    return this.find(want, 0).then(
      (k) => k,
      () => null,
    )
  }

  /** Where to press it, once it has stopped moving, and its number by then */
  async #aim(want, key) {
    let last
    return until(
      `“${this.#ledger.id(key)}” can be pressed`,
      async () => {
        let at = await this.#ask('aim', key.n)
        if (!at) {
          key = await this.find(want, 2000)
          at = await this.#ask('aim', key.n)
        }
        if (at?.by === 'the pop-up') {
          await this.dismissPopup()
          return false
        }
        if (at?.by) throw new Error(`${at.by} is on top of it`)
        if (at?.off) throw new Error('it’s greyed out')
        const still = at && last && Math.abs(at.x - last.x) < 1 && Math.abs(at.y - last.y) < 1
        last = at
        return still && { ...at, n: key.n }
      },
      6000,
    )
  }

  /** Waits for it; when it never comes, what the window said meanwhile is part of the reason, and
      what the mouse did in the page */
  async #comesTo(what, happened, ms) {
    const heard = await this.#ask('heard').catch(() => null)
    const said = new Set()
    const ask = async () => {
      for (const words of await this.#ask('warnings').catch(() => [])) said.add(`“${words}”`)
      return happened()
    }
    await until(what, ask, ms).catch((e) => {
      throw new Error([e.message, said.size && `the window says: ${[...said].join(', then ')}`, heard && `the page heard: ${heard}`].filter(Boolean).join('; '))
    })
  }

  /**
   * Presses a key as a person does, and waits for what it should do.
   * @param want what to press (see `find`)
   * @param what what should happen, in words: it's what the report says about this key
   * @param happened asked until it says yes
   */
  async press(want, what, happened, { ms = 8000, button = 0 } = {}) {
    if (typeof what !== 'string' || typeof happened !== 'function') throw new Error(`nothing says what ${JSON.stringify(want)} should do`)
    const key = await this.find(want, ms)
    await this.look()
    for (let tries = 1; ; tries++) {
      // (looking at all the keys gave them new numbers)
      const now = await this.find(want, 2000)
      const at = await this.#aim(want, now)
      if (now.faint && this.#driver.hovers) {
        await this.#driver.hover(at.x, at.y)
        await until(`“${this.#ledger.id(key)}” shows once the mouse is there`, async () => !(await this.#ask('aim', at.n))?.faint, 3000)
      }
      await this.#ask('forget')
      this.#ledger.tried(key)
      await this.#presses(at, button)
      // What stands behind words that change (the ⓘ behind a speed) moves with them, now and then
      // just as the mouse gets there: a person presses again, too
      const got = await this.#ask('missed', at.n).catch(() => null)
      if (!got) break
      this.#ledger.slipped(key, got)
      if (tries === 3) throw new Error(`“${this.#ledger.id(key)}” moves away from under the mouse: ${got} got the press`)
    }
    await this.#comesTo(`pressing “${this.#ledger.id(key)}”: ${what}`, happened, ms)
    this.#ledger.checked(key, what)
    await this.look().catch(() => {}) // (the window may be gone: that can be what the key does)
    return key
  }

  /** It's there and can't be pressed, as it should be now (`why`) */
  async greyed(want, why) {
    const key = await this.find(want)
    if (!key.off) throw new Error(`“${this.#ledger.id(key)}” can be pressed, although ${why}`)
    await this.look()
    this.#ledger.checked(key, `greyed out: ${why}`)
  }

  /** The right mouse button, on what's written there (a row): its menu opens */
  async menu(text) {
    const at = await until(`“${text}” is on screen`, async () => {
      const it = await this.#ask('words', text)
      if (it?.by) throw new Error(`${it.by} is on top of it`)
      return it
    })
    await this.#ask('forget')
    await this.#driver.press(at.x, at.y, 2)
    await this.#comesTo('its menu opens', async () => (await this.keys()).some((k) => k.role === 'menuitem'), 8000)
    return this.look()
  }

  /** Types into a field, over what's there */
  async fill(want, text, what, happened, { enter = false, ms = 8000 } = {}) {
    const key = await this.find(want, ms)
    const at = await this.#aim(want, key)
    await this.#driver.press(at.x, at.y)
    await until(`the field “${key.name}” has the keyboard`, () => this.exec('return ["INPUT", "TEXTAREA"].includes(document.activeElement?.tagName)'), 3000)
    if (this.#driver.hovers) {
      await this.#driver.key('a', ['Control'])
      await this.#driver.key('Delete')
    }
    if (text) await this.#driver.type(text)
    else if (!this.#driver.hovers) await this.#driver.type('')
    if (enter) await this.#driver.key('Enter')
    await this.#comesTo(`typing into “${this.#ledger.id(key)}”: ${what}`, happened, ms)
    this.#ledger.checked(key, what)
    await this.look()
  }

  key = (key, mods) => this.#driver.key(key, mods)

  /** After some keys somebody takes the mouse again: it moves, and presses nothing */
  async mouse() {
    for (const at of [200, 220]) await this.#driver.hover(at, at)
  }

  /** Goes on in another of Ithmo's windows (the small one that asks: "accept"), then comes back */
  async inside(label, fn) {
    await until(`the window “${label}” is open`, () => this.#driver.enter(label), 20_000)
    try {
      return await fn()
    } finally {
      await until('back in the main window', () => this.#driver.enter('main'), 20_000)
    }
  }

  /** What stands at the bottom of the window (a first-time tip, a note) can lie over a key. A person
      closes it, or a tip is gone with whatever they do next. */
  async dismissPopup() {
    const gone = async () => !(await this.exec('return !!document.querySelector("[data-note-kind] button")'))
    const key = await this.has({ name: 'Dismiss', place: /^(Tip|Note)$/ })
    if (!key) return until('what stood there is gone', gone, 12_000)
    const at = await this.#ask('aim', key.n)
    if (!at || at.by) return until('what stood there is gone', gone, 12_000)
    this.#ledger.saw([key], await this.heading())
    await this.#driver.press(at.x, at.y)
    await until('what stood there is gone', gone, 3000)
    this.#ledger.checked(key, 'it goes')
  }
}
