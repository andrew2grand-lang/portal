// What Ithmo costs while it does nothing (Mission 11 §12.5): the real app and a second real computer,
// connected, Ithmo's window closed, nothing moving, for ten minutes. What's written down: the processor
// time of Ithmo and of the processes it started, what it wrote, and what went between the two.
//
//   node e2e/idle.mjs measure <the built app> <the second computer> <commit> <result.json>
//   node e2e/idle.mjs table <system> <before.json> <after.json>
//
// Windows: with tauri-driver running (only to pair the two: nobody drives Ithmo while it's measured).
// macOS: the app built with the feature e2e-remote.
//
// Only on GitHub's computers. The processor time is read of processes by their number, which this
// started or which those started: nothing here ever goes through a list of all that runs.
import { execFile } from 'node:child_process'
import { existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, watch, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { promisify } from 'node:util'
import { endAtOnce, folders, log, mac, startAlone, startWithWayIn, win } from './lib/app.mjs'
import { table } from './lib/idle.mjs'
import { Ledger } from './lib/keys.mjs'
import { Page } from './lib/page.mjs'
import { Peer } from './lib/peer.mjs'
import { relay } from './lib/relay.mjs'
import { remote } from './lib/remote.mjs'
import { system } from './lib/system.mjs'
import { sleep, until } from './lib/wait.mjs'
import { webdriver } from './lib/webdriver.mjs'

const [what, ...args] = process.argv.slice(2)
if (what === 'table') {
  const [name, ...files] = args
  console.log(table(name, ...files.map((f) => JSON.parse(readFileSync(f, 'utf8')))))
  process.exit(0)
}
if (process.env.GITHUB_ACTIONS !== 'true') {
  console.error('e2e/idle.mjs measures only on GitHub Actions (it starts Ithmo, and clears its settings first)')
  process.exit(2)
}

const MINUTES = 10
/** Until everything that comes with a start is over */
const SETTLES = 120_000
const [app, peerProgram, commit, result] = args

/** What a program says. (Never waited for with everything else held up: the line between the two computers is in
    this very process. Stopped for a few seconds, it was an outage to Ithmo, with a second connection and all) */
const asks = async (program, ...given) => (await promisify(execFile)(program, given)).stdout

/** The processes that this one started, and those that they started: asked for by the number of who started them */
async function startedBy(pid) {
  let out = ''
  try {
    out = win
      ? // (Windows gives numbers out again: whatever is older than this one was started by another)
        await asks('powershell.exe', '-NoProfile', '-Command', `$began = (Get-CimInstance Win32_Process -Filter "ProcessId=${pid}").CreationDate; Get-CimInstance Win32_Process -Filter "ParentProcessId=${pid}" | Where-Object { $_.CreationDate -ge $began } | ForEach-Object { "$($_.ProcessId) $($_.Name)" }`)
      : await asks('pgrep', '-l', '-P', String(pid))
  } catch {
    // (pgrep says so when there's none)
  }
  const own = out.split('\n').flatMap((line) => {
    const [, id, name] = /^(\d+) (.+?)(?:\.exe)?\s*$/.exec(line) ?? []
    return id ? [{ pid: Number(id), what: name }] : []
  })
  const all = []
  for (const one of own) all.push(one, ...(await startedBy(one.pid)))
  return all
}
/** Its processor time so far, in seconds; null once it's gone */
async function used(pid) {
  try {
    if (win) return Number(await asks('powershell.exe', '-NoProfile', '-Command', `(Get-Process -Id ${pid}).TotalProcessorTime.TotalSeconds.ToString([Globalization.CultureInfo]::InvariantCulture)`))
    const parts = (await asks('ps', '-o', 'time=', '-p', String(pid))).trim().split(/[:-]/).map(Number)
    return parts.reduce((all, part) => all * 60 + part, 0)
  } catch {
    return null
  }
}
const usedBy = async (all) => {
  const each = []
  for (const { pid } of all) each.push(await used(pid))
  return each
}
/** What's written in this folder from now on: which files, and how often the system said so */
function writes(folder) {
  mkdirSync(folder, { recursive: true })
  const seen = {}
  const looks = watch(folder, { recursive: true }, (_, file) => {
    const name = String(file).replaceAll('\\', '/')
    seen[name] = (seen[name] ?? 0) + 1
  })
  return () => (looks.close(), seen)
}

// ---- A first start, only to pair the two ----------------------------------------
for (const dir of Object.values(folders)) rmSync(dir, { recursive: true, force: true, maxRetries: 40, retryDelay: 500 })
const root = realpathSync.native(mkdtempSync(join(tmpdir(), 'ithmo-idle-')))
const line = await relay()
const dirs = { data: join(root, 'data'), receive: join(root, 'received') }
for (const dir of Object.values(dirs)) mkdirSync(dir)
const studio = await Peer.start(peerProgram, { name: 'Studio', toldPort: line.port, ...dirs })
line.to = studio.port

const first = mac ? await startWithWayIn(app) : null
const driver = first ? await remote(first.way) : await webdriver(app)
const page = new Page(driver, new Ledger())
await until('the core answers', async () => (await page.me())?.id, 60_000)
await page.invoke('portal_save_settings', { patch: { firstRun: 'done', receiveDir: dirs.receive } })
const { id: peerId } = await page.invoke('portal_connect', { address: `127.0.0.1:${line.port}` })
await page.invoke('portal_pair', { peerId })
await studio.event('pairing', (p) => p.step === 'asked')
await studio.order('show-code')
const { code } = await studio.event('pairing', (p) => p.code)
await until('it asks for the code', async () => (await page.snap()).pairing?.step === 'code')
await page.invoke('portal_pairing', { action: { type: 'code', code } })
await studio.event('pairing', (p) => p.step === 'paired')
// As with most people: it's their own computer, and what's copied goes there
await page.invoke('portal_pairing', { action: { type: 'dismiss' } })
await page.invoke('portal_set_yours', { peer: peerId, yours: true })
await page.invoke('portal_set_clip_sync', { peerId, on: true })
await studio.order('yours')
await until('they’re paired and connected', async () => (await page.snap()).peers.some((p) => p.paired && p.online && p.yours && p.clip.mine))
await sleep(3000)
await driver.close()
if (mac) first.child.kill('SIGKILL')
else await sleep(2000)
try {
  endAtOnce(app)
} catch {
  // (its driver has ended it)
}
await until('nobody’s there any more', async () => (await studio.status()).peers.every((p) => !p.online), 60_000)

// ---- And now as a person has it: started, its window closed, and left alone --------
const child = startAlone(app)
await until('they’re connected', async () => (await studio.status()).peers.some((p) => p.online), 90_000)
const desk = await system(child.pid)
await until('its window is on screen', async () => (await desk.window())?.shown, 60_000)
if (win) await desk.ask('close', { handle: (await desk.window()).handle })
else await desk.light(['AXCloseButton'])
await until('its window is closed', async () => !(await desk.window())?.shown)
// (this helper has done its part: it mustn't be counted, nor keep the computer busy)
desk.close()
await sleep(SETTLES)

const all = [{ pid: child.pid, what: 'Ithmo' }, ...(await startedBy(child.pid))]
console.log(`Ithmo and the processes it started: ${all.map((p) => `${p.what} ${p.pid}`).join(', ')}`)
const before = await usedBy(all)
const said = log().length
const [data, engine] = [writes(folders.data), writes(folders.page)]
const began = Date.now()
const [minutes, bytes] = [[], line.bytes]
for (let i = 1; i <= MINUTES; i++) {
  const { pieces } = line
  await sleep(began + i * 60_000 - Date.now())
  minutes.push(line.pieces - pieces)
}
const seconds = (Date.now() - began) / 1000
const after = await usedBy(all)
const measured = {
  commit,
  seconds,
  processes: all.map((p, i) => ({ what: p.what, seconds: after[i] === null || before[i] === null ? 0 : after[i] - before[i], ...(after[i] === null && { gone: true }) })),
  messages: { minutes, bytes: line.bytes - bytes },
  data: data(),
  page: engine(),
  log: log().slice(said).split('\n').filter(Boolean),
}
const online = (await studio.status()).peers.some((p) => p.online)
writeFileSync(result, JSON.stringify(measured, null, 2))
console.log(JSON.stringify(measured, null, 2))
// (its page's processes go with it, or the next round couldn't clear their folder)
for (const { pid } of all) {
  try {
    process.kill(pid, 'SIGKILL')
  } catch {
    // (gone already)
  }
}
await studio.quit()
line.close()
if (!online) throw new Error('they weren’t connected any more at the end')
if (!existsSync(result)) throw new Error('nothing was written down')
process.exit(0)
