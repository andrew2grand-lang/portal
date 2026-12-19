// Mission 10 §1.0: the real built app starts whatever was saved, and a stuck copy
// of Ithmo never keeps a new launch from opening. No WebDriver: it starts the
// app, reads its log (the launch breadcrumbs say how far it got) and, for the
// stuck copy, freezes a running one the way a hung window thread freezes it
// (SIGSTOP; NtSuspendProcess on Windows: every thread stops, the heartbeat too).
//
//   node e2e/launch.mjs <path to the built app>
//
// Only on GitHub's computers: it ends Ithmo processes and writes settings in the
// real profile (CLAUDE.md, "This Mac": never on someone's own).
import { execFileSync, spawn } from 'node:child_process'
import { existsSync, mkdirSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { homedir } from 'node:os'
import { join } from 'node:path'

if (process.env.GITHUB_ACTIONS !== 'true') {
  console.error('e2e/launch.mjs runs only on GitHub Actions (it ends Ithmo processes and writes its settings)')
  process.exit(2)
}
const [app] = process.argv.slice(2)
if (!app) {
  console.error('usage: node e2e/launch.mjs <app>')
  process.exit(2)
}
const ID = 'com.ithmo.desktop'
const win = process.platform === 'win32'
const mac = process.platform === 'darwin'
const dataDir = win ? join(process.env.APPDATA, ID) : mac ? join(homedir(), 'Library/Application Support', ID) : join(process.env.XDG_DATA_HOME ?? join(homedir(), '.local/share'), ID)
const logFile = win ? join(process.env.LOCALAPPDATA, ID, 'logs/ithmo.log') : mac ? join(homedir(), 'Library/Logs', ID, 'ithmo.log') : join(process.env.XDG_DATA_HOME ?? join(homedir(), '.local/share'), ID, 'logs/ithmo.log')
const settings = join(dataDir, 'settings.json')
const guard = join(dataDir, 'native.guard')
const sleep = (ms) => new Promise((r) => setTimeout(r, ms))

const results = []
const check = (name, ok, detail = '') => {
  results.push({ name, ok, detail })
  console.log(`${ok ? '✓' : '✗'} ${name}${detail ? `: ${detail}` : ''}`)
}

const logSize = () => (existsSync(logFile) ? statSync(logFile).size : 0)
const logFrom = (offset) => (existsSync(logFile) ? readFileSync(logFile).subarray(offset).toString('utf8') : '')
const children = new Set()

function start(env = {}) {
  const offset = logSize()
  const child = spawn(app, [], { stdio: 'ignore', detached: false, env: { ...process.env, ...env } })
  children.add(child)
  return { child, offset }
}
async function until(fn, ms, step = 300) {
  const end = Date.now() + ms
  while (Date.now() < end) {
    const v = fn()
    if (v) return v
    await sleep(step)
  }
  return fn()
}
// a cold start of a debug build can take 30 s on a busy runner (WebKitGTK on a virtual display)
const ready = (offset, ms = 90000) => until(() => /launch: ready/.test(logFrom(offset)), ms)
const tail = (text, n = 14) => text.split('\n').slice(-n).join(' | ')

function kill(pid) {
  try {
    if (win) execFileSync('taskkill', ['/F', '/T', '/PID', String(pid)], { stdio: 'ignore' })
    else process.kill(pid, 'SIGKILL')
  } catch {}
}
function killAll() {
  for (const c of children) if (c.pid) kill(c.pid)
  children.clear()
  // a launch that started itself again isn't ours by id: by program name (this runs only on CI)
  const name = app.split(/[\\/]/).pop()
  try {
    if (win) execFileSync('taskkill', ['/F', '/T', '/IM', name], { stdio: 'ignore' })
    else execFileSync('pkill', ['-9', '-x', name], { stdio: 'ignore' })
  } catch {}
}
function alive(pid) {
  try {
    if (win) return execFileSync('tasklist', ['/FI', `PID eq ${pid}`, '/NH']).toString().includes(String(pid))
    process.kill(pid, 0)
    return true
  } catch {
    return false
  }
}
function freeze(pid) {
  if (win) {
    const ps =
      `$p = Get-Process -Id ${pid}; Add-Type -MemberDefinition '[DllImport("ntdll.dll")] public static extern int NtSuspendProcess(IntPtr h);' -Name Nt -Namespace W; [void][W.Nt]::NtSuspendProcess($p.Handle)`
    execFileSync('powershell', ['-NoProfile', '-NonInteractive', '-Command', ps])
  } else process.kill(pid, 'SIGSTOP')
}
const pidsIn = (text) => [...text.matchAll(/launch: process (\d+) starting/g)].map((m) => Number(m[1]))
const save = (appearance) => {
  mkdirSync(dataDir, { recursive: true })
  rmSync(guard, { force: true })
  writeFileSync(settings, JSON.stringify({ appearance }))
}
const saved = () => JSON.parse(readFileSync(settings, 'utf8')).appearance

try {
  // 1. every saved appearance opens, with nothing set aside and nothing stuck
  for (const a of ['light', 'dark', 'system', 'light', 'dark']) {
    killAll()
    await sleep(1500)
    save(a)
    const { child, offset } = start()
    const ok = await ready(offset)
    const log = logFrom(offset)
    // a slow cold start logs "has not answered" (the watchdog doing its job): not a failure; the
    // saved appearance being set aside, or never getting to "ready", is
    check(`opens with "${a}" saved`, ok && !/instead of the saved/.test(log), ok ? tail(log, 4) : `no "ready" in 90 s; last lines: ${tail(log)}`)
    check(`  "${a}" is still what is saved`, saved() === a)
    killAll()
    child.kill()
  }

  // 2. a start that stopped inside a native step: the saved appearance is set aside, once, and put right
  killAll()
  await sleep(1500)
  save('light')
  writeFileSync(guard, 'switching the appearance')
  {
    const { offset } = start()
    const ok = await ready(offset)
    const log = logFrom(offset)
    check('a marker left behind: opens, in System, saying so', ok && /opening in System appearance instead of the saved Light/.test(log), tail(log))
    check('  and the saved setting is System now', !!(await until(() => saved() === 'system', 15000)), `saved: ${saved()}`)
    check('  and the marker is gone', !!(await until(() => !existsSync(guard), 15000)), existsSync(guard) ? `still there: ${readFileSync(guard, 'utf8')}; log: ${tail(logFrom(offset))}` : '')
  }

  // 3. a copy that has frozen: a new launch ends it and opens (the heartbeat has gone stale)
  killAll()
  await sleep(1500)
  save('system')
  {
    const first = start()
    check('the first copy opens', await ready(first.offset))
    const frozenPid = first.child.pid
    freeze(frozenPid)
    await sleep(14000) // longer than the 8 s the heartbeat may be quiet
    const second = start()
    const ok = await ready(second.offset, 90000)
    const log = logFrom(second.offset)
    check('a frozen copy is ended and the new launch opens', ok && /ending it and starting fresh/.test(log), tail(log))
    check('  the frozen copy is gone', !alive(frozenPid))
  }

  // 4. a launch made 5 s after the freeze, while the copy has only gone quiet (not yet the 8 s):
  //    it looks again every second, then ends it and starts, instead of being swallowed
  killAll()
  await sleep(1500)
  {
    const first = start()
    check('another first copy opens', await ready(first.offset))
    const frozenPid = first.child.pid
    freeze(frozenPid)
    await sleep(5000)
    const second = start()
    const text = () => logFrom(second.offset)
    const ok = await until(() => /ending it and starting fresh/.test(text()) && /launch: ready/.test(text()), 90000, 500)
    check('a launch made soon after the freeze waits, ends the stuck copy and opens', !!ok && /looking again/.test(text()) && !alive(frozenPid), tail(text()))
  }
} finally {
  killAll()
  console.log(`pids seen: ${pidsIn(logFrom(0)).length}`)
}
writeFileSync('e2e-launch-results.json', JSON.stringify(results, null, 2))
const failed = results.filter((r) => !r.ok)
console.log(failed.length ? `${failed.length} of ${results.length} checks failed` : `all ${results.length} checks passed`)
process.exit(failed.length ? 1 : 0)
