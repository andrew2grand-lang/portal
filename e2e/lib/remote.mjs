/* macOS: no WebDriver can drive the window of an app there, so the page is reached through
   src-tauri/src/e2e_remote.rs (built only by e2e.yml): it says a port and a token on standard
   output, and runs the scripts it's sent. The same interface as webdriver.mjs, but with no real
   mouse in the page: a press is the events a mouse makes, sent to what's on top at that point. */
import { connect } from 'node:net'
import { createInterface } from 'node:readline'
import { sleep, until } from './wait.mjs'

/** The page's answer to a script comes as JSON in a string: a value, or what it threw */
export const wrapped = (script, args) =>
  `(() => { try { const v = (function () { ${script}\n}).apply(null, ${JSON.stringify(args)}); return JSON.stringify({ ok: v === undefined ? null : v }) } catch (e) { return JSON.stringify({ err: String(e?.stack ?? e) }) } })()`

/** Where `e2e_remote.rs` said it listens */
export function invitation(line) {
  const [, port, token] = /^e2e-remote (\d+) ([0-9a-f]{64})$/.exec(line.trim()) ?? []
  return token ? { port: Number(port), token } : null
}

/** One line to it, and what comes back on that connection: how the test sees that it turns
    away whoever doesn't know the token */
export const knock = (port, line) =>
  new Promise((done) => {
    const socket = connect(port, '127.0.0.1')
    let heard = ''
    socket.on('connect', () => socket.write(line))
    socket.on('data', (d) => (heard += d))
    socket.on('error', () => {})
    socket.on('close', () => done(heard))
  })

export async function remote({ port, token }) {
  const socket = connect(port, '127.0.0.1')
  await new Promise((ok, no) => socket.once('connect', ok).once('error', no))
  socket.write(`${token}\n`)
  const waiting = new Map()
  const lines = createInterface({ input: socket })
  lines.on('line', (line) => {
    const answer = JSON.parse(line)
    waiting.get(answer.id)?.(answer)
    waiting.delete(answer.id)
  })
  socket.on('error', () => {})
  socket.on('close', () => {
    for (const answer of waiting.values()) answer({ failed: 'the app hung up' })
    waiting.clear()
  })

  let id = 0
  let label = 'main'
  const ask = (window, script) => {
    const n = ++id
    return new Promise((done) => {
      waiting.set(n, done)
      socket.write(`${JSON.stringify({ id: n, window, script })}\n`)
    })
  }
  const run = async (window, script, args) => {
    const answer = await ask(window, wrapped(script, args))
    if (answer.failed) throw new Error(`in the page: ${answer.failed}`)
    if (!answer.said) throw new Error('in the page: the script came to nothing')
    const { ok, err } = JSON.parse(JSON.parse(answer.said))
    if (err) throw new Error(`in the page: ${err}`)
    return ok
  }
  const exec = (script, args = []) => run(label, script, args)

  return {
    hovers: false,
    /** Where the pop-up is. Its page was built in one window and moved into a panel, which the framework knows
        nothing of: Ithmo says it itself. Null: there hasn't been one yet */
    async panel() {
      const { said, failed } = await ask('panel', '')
      if (failed) throw new Error(`its pop-up: ${failed}`)
      return JSON.parse(said)
    },
    exec,
    execIn: (window, script, args = []) => run(window, script, args),
    async execAsync(script, args = []) {
      const box = `e2e-${++id}`
      await exec(`const box = arguments[0]; const done = (v) => { window[box] = JSON.stringify(v ?? null) }; (function () { ${script}\n}).apply(null, [...arguments[1], done])`, [box, args])
      const said = await until('the page answered', () => exec('const v = window[arguments[0]]; delete window[arguments[0]]; return v', [box]), 30_000)
      return JSON.parse(said)
    },
    hover: (x, y) => exec('window.__e2e.move(arguments[0], arguments[1])', [x, y]),
    press: (x, y, button = 0) => exec(`window.__e2e.${button === 2 ? 'menuPress' : 'press'}(arguments[0], arguments[1])`, [x, y]),
    type: (text) => exec('window.__e2e.type(arguments[0])', [text]),
    async key(key, mods = []) {
      const code = key.length === 1 ? `Key${key.toUpperCase()}` : key
      await exec('window.__e2e.key(arguments[0], arguments[1], arguments[2])', [key, code, Object.fromEntries(mods.map((m) => [`${{ Control: 'ctrl' }[m] ?? m.toLowerCase()}Key`, true]))])
    },
    async enter(window) {
      try {
        await run(window, 'return 1', [])
        label = window
        return true
      } catch {
        return false
      }
    },
    picture: null,
    async close() {
      socket.destroy()
      await sleep(200)
    },
  }
}
