/* Windows and Linux: the window through tauri-driver, in plain HTTP, no library. The driver
   starts the app itself, and moves a real mouse in the page. */
import { win } from './app.mjs'
import { sleep } from './wait.mjs'

const EL = 'element-6066-11e4-a23d-4f5a6e4b5b33'
/** The keys the walk presses, as WebDriver writes them */
const KEYS = { Enter: '\uE007', Escape: '\uE00C', Tab: '\uE004', Control: '\uE009', Alt: '\uE00A', Shift: '\uE008', Delete: '\uE017', ArrowDown: '\uE015', End: '\uE010' }

export async function webdriver(app, args = []) {
  const url = process.env.TAURI_DRIVER ?? 'http://127.0.0.1:4444'
  const call = async (method, path, body) => {
    const r = await fetch(url + path, {
      method,
      headers: { 'content-type': 'application/json' },
      body: body === undefined ? undefined : JSON.stringify(body),
      signal: AbortSignal.timeout(60_000),
    })
    const j = await r.json().catch(() => ({}))
    if (!r.ok || j.value?.error) throw new Error(`${method} ${path.replace(/\/session\/[^/]+/, '')}: ${JSON.stringify(j.value ?? j).slice(0, 400)}`)
    return j.value
  }
  const session = await call('POST', '/session', {
    capabilities: { alwaysMatch: { browserName: 'wry', 'tauri:options': { application: app, args } } },
  })
  const on = (path) => `/session/${session.sessionId}${path}`
  await call('POST', on('/timeouts'), { script: 30_000 }).catch(() => {})

  const pointer = (...actions) => call('POST', on('/actions'), { actions: [{ type: 'pointer', id: 'mouse', parameters: { pointerType: 'mouse' }, actions }] })
  const move = (x, y) => ({ type: 'pointerMove', duration: 0, origin: 'viewport', x: Math.round(x), y: Math.round(y) })
  const keys = (...actions) => call('POST', on('/actions'), { actions: [{ type: 'key', id: 'keyboard', actions }] })

  const windows = new Map()

  const driver = {
    /** Its mouse is a real one: what shows only under the mouse shows */
    hovers: true,
    /** Runs a function's body in the page; `arguments` are its arguments */
    exec: (script, args = []) => call('POST', on('/execute/sync'), { script, args }),
    /** The same, for one that answers later: its last argument is what to call */
    execAsync: (script, args = []) => call('POST', on('/execute/async'), { script, args }),
    hover: (x, y) => pointer(move(x, y)),
    /** (WebKit's driver on Linux makes a click of the right button, too: there its menu is asked
        for as on a Mac) */
    async press(x, y, button = 0) {
      if (button === 2 && !win) return driver.exec('window.__e2e.menuPress(arguments[0], arguments[1])', [x, y])
      await pointer(move(x, y), { type: 'pointerDown', button }, { type: 'pause', duration: 40 }, { type: 'pointerUp', button })
    },
    /** Types into the field that has the keyboard. (WebKit's driver loses the Shift that “:” and
        capitals need: there it all goes in at once, as on a Mac.) */
    async type(text) {
      if (!win) return driver.exec('return window.__e2e.type(arguments[0])', [text])
      const el = await call('GET', on('/element/active'))
      await call('POST', on(`/element/${el[EL] ?? Object.values(el)[0]}/value`), { text })
    },
    async key(key, mods = []) {
      const down = mods.map((m) => ({ type: 'keyDown', value: KEYS[m] }))
      const up = mods.toReversed().map((m) => ({ type: 'keyUp', value: KEYS[m] }))
      const value = KEYS[key] ?? key
      await keys(...down, { type: 'keyDown', value }, { type: 'keyUp', value }, ...up)
    },
    /** Goes on in the window with this label ("main", "accept"); false when there's none */
    async enter(label) {
      for (const handle of await call('GET', on('/window/handles'))) {
        await call('POST', on('/window'), { handle })
        const here = await driver.exec('return window.__TAURI_INTERNALS__?.metadata?.currentWindow?.label').catch(() => null)
        if (here === label) return true
      }
      return false
    },
    /** Runs this in the window with this label, and comes back to the one it was in */
    async execIn(label, script, args = []) {
      const here = await call('GET', on('/window'))
      try {
        // (it's looked for again when it isn't where it was)
        const known = windows.get(label)
        const found = known && (await call('POST', on('/window'), { handle: known }).then(() => true, () => false))
        if (!found) {
          if (!(await driver.enter(label))) throw new Error(`there’s no window “${label}”`)
          windows.set(label, await call('GET', on('/window')))
        }
        return await driver.exec(script, args)
      } finally {
        await call('POST', on('/window'), { handle: here })
      }
    },
    /** The window is this much lower (Linux: elsewhere the system is asked, system.mjs) */
    async lower(px) {
      const { width, height } = await call('GET', on('/window/rect'))
      await call('POST', on('/window/rect'), { width, height: height - px })
    },
    picture: async () => Buffer.from(await call('GET', on('/screenshot')), 'base64'),
    async close() {
      await call('DELETE', on('')).catch(() => {})
      await sleep(1000)
    },
  }
  return driver
}
