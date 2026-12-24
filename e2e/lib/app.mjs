/* Ithmo itself, as built: where it keeps its things, and how it's started again. */
import { execFileSync, spawn } from 'node:child_process'
import { existsSync, readFileSync } from 'node:fs'
import { homedir } from 'node:os'
import { basename, join } from 'node:path'
import { createInterface } from 'node:readline'
import { invitation } from './remote.mjs'
import { sleep } from './wait.mjs'

const ID = 'com.ithmo.desktop'
export const win = process.platform === 'win32'
export const mac = process.platform === 'darwin'
const share = process.env.XDG_DATA_HOME ?? join(homedir(), '.local/share')
export const logFile = win
  ? join(process.env.LOCALAPPDATA ?? '', ID, 'logs/ithmo.log')
  : mac
    ? join(homedir(), 'Library/Logs', ID, 'ithmo.log')
    : join(share, ID, 'logs/ithmo.log')
export const log = () => (existsSync(logFile) ? readFileSync(logFile, 'utf8') : '')
/** What Ithmo wrote last about its window: "in front", "hidden: closed; Ithmo goes on without it", … It
    looks at every change, and says so in its log (src-tauri/src/window.rs) */
export const lastLook = () => log().split(' window: the window is ').slice(1).at(-1)?.split(/[\r\n]/)[0] ?? ''

/** Starts it with the test's own way into the page (macOS; elsewhere the driver starts it) */
export async function startWithWayIn(app, args = []) {
  const child = spawn(app, args, { stdio: ['ignore', 'pipe', 'inherit'], env: { ...process.env, ITHMO_E2E_REMOTE: '1' } })
  const invited = new Promise((ok, no) => {
    // (read to the end: a full pipe would stop the app)
    createInterface({ input: child.stdout }).on('line', (line) => invitation(line) && ok(invitation(line)))
    child.once('exit', (code) => no(new Error(`Ithmo ended (${code}) before it let the test in`)))
    setTimeout(() => no(new Error('Ithmo didn’t let the test in within 90 s')), 90_000).unref()
  })
  return { child, way: await invited }
}

/** Starts it as a person does, and nobody drives it */
export const startAlone = (app) => spawn(app, [], { stdio: 'ignore' })

/** Where it keeps its things, what its page's engine writes, and its log */
export const folders = win
  ? { data: join(process.env.APPDATA ?? '', ID), page: join(process.env.LOCALAPPDATA ?? '', ID, 'EBWebView') }
  : { data: join(homedir(), 'Library/Application Support', ID), page: join(homedir(), 'Library/WebKit', ID) }

/** It's gone from one moment to the next, as in a crash or with End task: no goodbye, nothing saved */
export function endAtOnce(app) {
  if (win) execFileSync('taskkill', ['/F', '/T', '/IM', basename(app)], { stdio: 'ignore' })
  else execFileSync('pkill', ['-9', '-x', basename(app)])
}

/** Is there a process of this program? */
export function running(app) {
  const name = basename(app)
  if (win) return execFileSync('tasklist', ['/FI', `IMAGENAME eq ${name}`, '/NH']).toString().includes(name)
  try {
    return execFileSync('pgrep', ['-x', name]).length > 0
  } catch {
    return false
  }
}

/** Starts it once more while it runs, as a double click or "Send with Ithmo" does: this copy hands
    over what it was given, and ends */
export async function startAgain(app, args = []) {
  const child = spawn(app, args, { stdio: 'ignore' })
  const ended = new Promise((done) => child.once('exit', (code) => done(code ?? -1)))
  const code = await Promise.race([ended, sleep(30_000).then(() => null)])
  if (code !== null) return code
  child.kill('SIGKILL')
  throw new Error('the second copy was still running after 30 s')
}
