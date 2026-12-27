// Mission 10 §1.0: the real built app starts whatever was saved, and a stuck copy
// of Ithmo never keeps a new launch from opening. No WebDriver: it starts the
// app, reads its log (the launch breadcrumbs say how far it got) and, for the
// stuck copy, freezes a running one the way a hung window thread freezes it
// (SIGSTOP; NtSuspendProcess on Windows: every thread stops, the heartbeat too).
//
//   node e2e/launch.mjs <path to the built app>
//
// LAUNCH_ONLY="quit together": only these parts, while something is being tried (their names are
// in `part('…')` below).
//
// Only on GitHub's computers: it ends Ithmo processes and writes settings in the
// real profile (CLAUDE.md, "This Mac": never on someone's own).
import { execFileSync, spawn, spawnSync } from 'node:child_process'
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { homedir, tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { system } from './lib/system.mjs'
import { addRule, freeze as freezeOnWindows, markFile, removeRules, rulesFor, rulesWrong, webviewFolder, webviews } from './windows.mjs'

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

const only = process.env.LAUNCH_ONLY?.split(/\s+/).filter(Boolean) ?? []
const part = (name) => !only.length || only.includes(name)
if (only.length) console.log(`only these parts: ${only.join(', ')}`)

const results = []
const check = (name, ok, detail = '') => {
  results.push({ name, ok: !!ok, detail })
  console.log(`${ok ? '✓' : '✗'} ${name}${detail ? `: ${detail}` : ''}`)
}

const logSize = () => (existsSync(logFile) ? statSync(logFile).size : 0)
const logFrom = (offset) => (existsSync(logFile) ? readFileSync(logFile).subarray(offset).toString('utf8') : '')
const children = new Set()

function start(...args) {
  const offset = logSize()
  const child = spawn(app, args, { stdio: 'ignore', detached: false })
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
  if (win) freezeOnWindows(pid)
  else process.kill(pid, 'SIGSTOP')
}
const pidsIn = (text) => [...text.matchAll(/launch: process (\d+) starting/g)].map((m) => Number(m[1]))
const save = (appearance) => {
  mkdirSync(dataDir, { recursive: true })
  rmSync(guard, { force: true })
  writeFileSync(settings, JSON.stringify({ appearance }))
}
const saved = () => JSON.parse(readFileSync(settings, 'utf8')).appearance

/** Windows: up to beta.5 a start that met an Ithmo just ending went on as a second whole one, and from
    then on every start did (the owner, 26 Dec: "Now I have two windows"). `system` presses and looks from
    outside; how it's now is asked of the system, not of Ithmo. */
async function oneIthmo() {
  const desk = await system()
  mkdirSync('e2e-shots', { recursive: true })
  const ithmos = () => desk.ask('ithmos')
  const inWords = ({ all, port }) =>
    `${all.length} running${all.map((i) => ` (${i.id}: ${i.shown} of ${i.windows} windows on screen, ${i.icons} icons)`).join('')}; 47920 is ${port ? 'open' : 'closed'}`
  const isOne = ({ all, port }, shown = 1) => all.length === 1 && all[0].windows === 1 && all[0].shown === shown && all[0].icons === 1 && port

  /** One Ithmo: one process with one window, that's on screen (`shown`: 0, that isn't), one icon beside the
      clock, on its usual port. And it stays like that */
  async function one({ shown = 1, ms = 15_000 } = {}) {
    const end = Date.now() + ms
    let now
    do {
      now = await ithmos()
      if (isOne(now, shown)) {
        await sleep(500)
        now = await ithmos()
        if (isOne(now, shown)) return { ok: true, id: now.all[0].id, at: now.all[0].at, said: inWords(now) }
      } else await sleep(150)
    } while (Date.now() < end)
    return { ok: false, said: inWords(now) }
  }
  /** Quit Ithmo, in the menu of its icon beside the clock */
  async function quit(id) {
    await desk.ask('tray menu', { of: id })
    const line = await until2(async () => (await desk.ask('menu')).items.find((i) => i.name === 'Quit Ithmo'), 4000)
    if (!line) throw new Error('its menu didn’t open, or “Quit Ithmo” isn’t in it')
    await desk.ask('click', { x: line.x, y: line.y })
  }
  const until2 = async (ask, ms) => {
    const end = Date.now() + ms
    for (;;) {
      const v = await ask()
      if (v || Date.now() > end) return v
      await sleep(60)
    }
  }
  /** The one that runs, or a fresh one when there's none or more than one */
  async function fresh() {
    const now = await ithmos()
    if (isOne(now)) return now.all[0].id
    killAll()
    await until2(async () => !(await ithmos()).all.length, 10_000)
    await sleep(300)
    start()
    const it = await one({ ms: 60_000 })
    if (!it.ok) throw new Error(`a fresh one didn’t open: ${it.said}`)
    return it.id
  }
  /** The same thing so many times. One line for all of them: how many were right, and what the first of
      the others looked like */
  async function rounds(name, times, once) {
    const wrong = []
    for (let i = 0; i < times; i++) {
      const offset = logSize()
      try {
        const it = await once(i)
        if (!it.ok) wrong.push(`${it.said}; the log: ${tail(logFrom(offset), 25)}`)
      } catch (e) {
        wrong.push(e.message)
      }
    }
    check(`${name}, ${times} times`, !wrong.length, wrong.length ? `${wrong.length} went wrong. The first: ${wrong[0]}` : '')
  }

  try {
    save('light')
    // What's kept in its folder must still be there when all of this is over (every whole Ithmo keeps it in
    // its own memory and writes the whole file, so with two of them the last one won)
    await fresh()
    killAll()
    await sleep(1000)
    const kept = { ...JSON.parse(readFileSync(settings, 'utf8')), appearance: 'light', device_name: 'Desk PC', clipboard_shortcut: 'Control+Alt+Shift+J' }
    writeFileSync(settings, JSON.stringify(kept))
    const paired = () => JSON.parse(readFileSync(join(dataDir, 'peers.json'), 'utf8')).map(({ id, name, trusted }) => `${name} (${id.slice(0, 6)}, ${trusted ? 'paired' : 'not paired'})`)
    copyFileSync('crates/portal-core/tests/fixtures/paired-0.3.1/a/peers.json', join(dataDir, 'peers.json'))
    const computers = paired()

    // 8. Ended, and opened again 0 to 2 seconds later: half of them with Quit, half by force
    if (part('quit')) {
      for (const [how, end] of [
        ['Quit', quit],
        ['ended by force', async (id) => process.kill(id)],
      ])
        for (const wait of [0, 200, 500, 1000, 2000])
          await rounds(`${how}, opened again ${wait} ms later: one Ithmo, and its window opens`, 5, async () => {
            await end(await fresh())
            await sleep(wait)
            start()
            return one()
          })
      const offset = logSize()
      const id = await fresh()
      await quit(id)
      const gone = await until2(async () => !(await ithmos()).all.some((i) => i.shown || i.icons), 700)
      check('Quit takes the window and the icon away at once', gone, inWords(await ithmos()))
      await until2(() => !alive(id), 10_000)
      check('  and the log says that Quit was pressed, and that Ithmo has ended', /launch: Quit was pressed/.test(logFrom(offset)) && /launch: Ithmo has ended/.test(logFrom(offset)), tail(logFrom(offset), 6))
      check('  and nothing of it runs any more', !alive(id) && !(await ithmos()).all.length)
    }

    // 9. Three starts at the same moment: with nothing running, and while one is just quitting
    if (part('together')) {
      await rounds('Three starts at the same moment: one Ithmo, and its window opens', 20, async (i) => {
        if (i % 2) await quit(await fresh())
        else {
          killAll()
          await until2(async () => !(await ithmos()).all.length, 10_000)
        }
        start()
        start()
        start()
        return one({ ms: 30_000 })
      })
    }

    // 10. End task in Task Manager asks every window of Ithmo's to close, and ends it by force about two
    //     seconds later. taskkill without /F only asks
    if (part('asked')) {
      const asks = async (id) => {
        const { asked } = await desk.ask('ask to close', { of: id })
        if (asked.length < 4) throw new Error(`only these windows were found: ${asked.join(', ')}`)
      }
      for (const wait of [200, 500, 1000, 1500, 3000])
        await rounds(`End task, opened again ${wait} ms later: one Ithmo, and its window opens`, 3, async () => {
          const id = await fresh()
          await asks(id)
          const force = sleep(1700).then(() => alive(id) && process.kill(id))
          await sleep(wait)
          start()
          await force
          await sleep(300)
          return one()
        })
      for (const wait of [200, 1500, 3000, 7000])
        await rounds(`taskkill without /F, opened again ${wait} ms later: one Ithmo, and its window opens`, 2, async () => {
          const id = await fresh()
          spawnSync('taskkill', ['/PID', String(id)])
          await sleep(wait)
          start()
          return one()
        })
      await rounds('  the same with every window asked to close: one Ithmo, and its window opens', 3, async (i) => {
        await asks(await fresh())
        await sleep([300, 2500, 7000][i])
        start()
        return one()
      })
    }

    // …and the real Task Manager: its list, "Ithmo" typed into it, and Del, which is End task
    if (part('taskmanager')) {
      const tries = []
      for (const wait of [300, 1200]) {
        const offset = logSize()
        const id = await fresh()
        spawn('taskmgr.exe', [], { stdio: 'ignore', shell: true })
        await sleep(6000)
        await desk.ask('task manager', { name: 'Ithmo' })
        const closing = await until2(async () => /the window is hidden: closed/.test(logFrom(offset)), 4000)
        await sleep(wait)
        start()
        await sleep(3000)
        const it = await one()
        tries.push(`${wait} ms: ${closing ? 'its window was closed' : 'nothing came of it'}; ${it.said}; the log: ${tail(logFrom(offset), 30)}`)
        await desk.picture(resolve('e2e-shots', `task manager ${wait}.png`))
        check(`End task in the real Task Manager, opened again ${wait} ms later: one Ithmo, and its window opens`, closing && it.ok, it.said)
        check('  and it opens once: it never shows in the one that’s being ended', !/Ithmo was started again/.test(logFrom(offset)))
        spawnSync('taskkill', ['/F', '/IM', 'Taskmgr.exe'])
        killAll()
        await sleep(1500)
      }
      console.log(`(the real Task Manager)\n  ${tries.join('\n  ')}`)
    }

    // 11. Open at login starts it with --hidden: only a start by a person brings the window
    if (part('quiet')) {
      const quietly = async () => {
        start('--hidden')
        return one({ shown: 0 })
      }
      killAll()
      await until2(async () => !(await ithmos()).all.length, 10_000)
      const alone = await quietly()
      check('Started quietly: one Ithmo with its icon, and no window on screen', alone.ok, alone.said)
      const twice = await quietly()
      check('  a second quiet start doesn’t bring the window either', twice.ok && twice.id === alone.id, twice.said)
      start()
      const opened = await one()
      check('  opened by a person: its window, and still one Ithmo', opened.ok && opened.id === alone.id, opened.said)
      if (opened.ok) await quit(opened.id)
      const waited = await quietly()
      check('  one that had to wait for the one before to end stays quiet, too', waited.ok && waited.id !== opened.id, waited.said)
    }

    // 12. WebView2, which draws the window, ends or crashes: the window is there again, with something in it
    if (part('drawn')) {
      const drawn = async ({ at }) => {
        const { colours, black } = await desk.ask('colours', at)
        return { fine: colours > 40 && black < 50, said: `${colours} colours, ${black} % black` }
      }
      const comesBack = async (what, find) => {
        killAll() // (one whose window is empty looks well from outside)
        await sleep(1000)
        await fresh()
        const before = await one()
        const seen = await until2(async () => (await drawn(before)).fine, 20_000)
        const helper = find(webviews())
        if (!seen || !helper) return check(`${what}: the window is made anew`, false, `before: ${(await drawn(before)).said}; the process: ${JSON.stringify(helper)}`)
        const offset = logSize()
        process.kill(helper.pid)
        const began = Date.now()
        let look = { said: 'no window' }
        const back = await until2(async () => {
          const now = await ithmos()
          if (!isOne(now) || webviews().some((w) => w.pid === helper.pid)) return false
          look = await drawn(now.all[0])
          return look.fine
        }, 15_000)
        const took = Date.now() - began
        const log = logFrom(offset)
        check(`${what}: the window is there again, and it isn’t empty`, back && (await one()).ok, `${took} ms; ${look.said}; ${inWords(await ithmos())}; the log: ${tail(log, 12)}`)
        await desk.picture(resolve('e2e-shots', `${what}.png`))
        const said = /^(\S+)Z\s.*launch: (the window is made anew|the page is loaded again)/m.exec(log)
        check('  within 2 s', said && Date.parse(`${said[1]}Z`) - began < 2000, said ? `${Date.parse(`${said[1]}Z`) - began} ms` : 'the log doesn’t say that it was')
        // (the new one ends with Ithmo, too, whatever ends that)
        const now = webviews()
        for (const { id } of (await ithmos()).all) process.kill(id)
        const gone = await until2(async () => webviews().length === 0, 5000)
        check('  and what draws it now still ends with Ithmo', now.length && gone && !/can’t be tied/.test(log), `${now.length} processes; ${webviews().length} left`)
        const errors = log.split('\n').filter((l) => /0x8007139F/.test(l)).length
        check('  the error that comes with it is logged once at most', errors <= 1, `${errors} times`)
      }
      await comesBack('WebView2 is ended', (all) => all.find((w) => w.browser))
      await comesBack('The page crashes', (all) => all.find((w) => w.type === 'renderer'))
      // While nobody sees the window, that stays so
      const id = await fresh()
      await desk.ask('close', { handle: await handleOf(id) })
      const hidden = await one({ shown: 0 })
      process.kill(webviews().find((w) => w.browser).pid)
      await sleep(4000)
      const still = await one({ shown: 0 })
      check('WebView2 is ended while the window is closed: it stays closed', hidden.ok && still.ok && still.id === id, still.said)
      start()
      const again = await one()
      const look = again.ok ? await until2(async () => (await drawn(again)).fine, 10_000) : false
      check('  opened again, there’s something in it', look, again.ok ? (await drawn(again)).said : again.said)
    }

    const now = JSON.parse(readFileSync(settings, 'utf8'))
    const lost = Object.keys(kept).filter((k) => JSON.stringify(now[k]) !== JSON.stringify(kept[k]))
    check('After all of that the paired computer is still there', computers.length && paired().join() === computers.join(), `${computers.join()} → ${paired().join()}`)
    check('  and every setting is as it was', !lost.length, lost.map((k) => `${k}: ${JSON.stringify(kept[k])} → ${JSON.stringify(now[k])}`).join('; '))
  } catch (e) {
    check('One Ithmo: all of it was looked at', false, e.stack)
  } finally {
    killAll()
    desk.close()
  }

  async function handleOf(id) {
    return (await desk.ask('windows')).windows.find((w) => w.Title === 'Ithmo' && !w.Tool && w.W > 100 && w.Id === id)?.Handle
  }
}

try {
  // 1. every saved appearance opens, with nothing set aside and nothing stuck
  for (const a of part('appearance') ? ['light', 'dark', 'system', 'light', 'dark'] : []) {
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
  if (part('appearance')) {
    killAll()
    await sleep(1500)
    save('light')
    writeFileSync(guard, 'switching the appearance')
    const { offset } = start()
    const ok = await ready(offset)
    const log = logFrom(offset)
    check('a marker left behind: opens, in System, saying so', ok && /opening in System appearance instead of the saved Light/.test(log), tail(log))
    check('  and the saved setting is System now', !!(await until(() => saved() === 'system', 15000)), `saved: ${saved()}`)
    check('  and the marker is gone', !!(await until(() => !existsSync(guard), 15000)), existsSync(guard) ? `still there: ${readFileSync(guard, 'utf8')}; log: ${tail(logFrom(offset))}` : '')
  }

  // 3. a copy that has frozen: a new launch ends it and opens (the heartbeat has gone stale)
  if (part('frozen')) {
    killAll()
    await sleep(1500)
    save('system')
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
  if (part('frozen')) {
    killAll()
    await sleep(1500)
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

  // ---- Windows, Mission 11 §12.1 ----
  if (win) {
    // 5. Ithmo is ended (End task, a crash) while its WebView2 hangs: nothing of it stays behind. A
    //    browser process that hangs can't notice by itself that Ithmo has gone.
    if (part('helpers')) {
      killAll()
      await sleep(1500)
      const { child, offset } = start()
      check('a copy to be ended opens', await ready(offset))
      const before = webviews()
      const browser = before.find((w) => w.browser)
      check('  its WebView2 helpers are found', !!browser && before.length > 1, `${before.length}, the browser process ${browser?.pid}`)
      if (browser) freezeOnWindows(browser.pid)
      process.kill(child.pid) // only Ithmo itself, at once (Node does no less on Windows)
      const began = Date.now()
      const gone = await until(() => webviews().length === 0, 8000, 100)
      check('  Ithmo ended, its WebView2 hanging: all of its helpers end with it', !!gone, gone ? `within ${Date.now() - began} ms` : `left: ${JSON.stringify(webviews())}`)
      for (const w of webviews()) kill(w.pid)
    }

    // 6. What an older version left behind goes at the next start; what isn't Ithmo's, or somebody's
    //    own, never. The helpers are played by copies of Node under WebView2's name.
    if (part('helpers')) {
      const dir = mkdtempSync(join(tmpdir(), 'ithmo-helpers-'))
      const helper = join(dir, 'msedgewebview2.exe')
      copyFileSync(process.execPath, helper)
      const waits = ['-e', 'setTimeout(() => {}, 600000)', '--']
      const orphan = (folder) =>
        Number(
          execFileSync(process.execPath, ['-e', `const c = require('node:child_process').spawn(${JSON.stringify(helper)}, ${JSON.stringify([...waits, `--user-data-dir=${folder}`])}, { detached: true, stdio: 'ignore' }); c.unref(); console.log(c.pid)`]).toString(),
        )
      const ours = join(webviewFolder(), 'EBWebView')
      const left = orphan(ours)
      const teams = orphan(join(process.env.LOCALAPPDATA, 'Somebody else', 'EBWebView'))
      const alike = orphan(join(`${webviewFolder()}2`, 'EBWebView'))
      const held = spawn(helper, [...waits, `--user-data-dir=${ours}`], { stdio: 'ignore' })
      await sleep(500)
      check('four helpers to choose from are running', [left, teams, alike, held.pid].every(alive))
      const { offset } = start() // (the copy before this one was ended: its file names a process that's gone)
      const ok = await ready(offset)
      const said = /WebView2 helpers left behind.*/.exec(logFrom(offset))?.[0] ?? 'the log says nothing about them'
      check('a helper left behind by an earlier run is ended at the next start', ok && !alive(left), said)
      check('  not one of another program', alive(teams))
      check('  not one whose folder only begins like ours', alive(alike))
      check('  not one whose program is still running', alive(held.pid))
      const took = Number(/(\d+) ms/.exec(said)?.[1] ?? NaN)
      check('  and looking for them takes no time worth mentioning', took < 500, said)
      for (const pid of [left, teams, alike, held.pid]) kill(pid)
      killAll()
    }

    // 7. "Fix it" for the firewall is Ithmo itself, started as an administrator (as GitHub's account
    //    is) for only that: no window, no second copy, nothing in the log
    if (part('firewall')) {
      const exe = resolve(app)
      const other = 'C:\\Somewhere else\\Ithmo.exe'
      const mark = markFile()
      if (only.length) {
        await ready(start().offset)
        killAll()
      }
      check('the last copy left its file (so this looks in the right place)', existsSync(mark), mark)
      rmSync(mark, { force: true })
      const logBefore = logSize()
      const run = (...args) => spawnSync(app, args, { timeout: 30000 }).status
      try {
        removeRules(exe)
        addRule(exe, 'Ithmo', 'Block')
        addRule(other, 'Ithmo', 'Allow')
        check('a rule that blocks Ithmo is there', rulesFor(exe).some((r) => !r.allow))
        check('anything else beside the argument: refused', run('--allow-in-firewall', other) === 87 && rulesFor(exe).some((r) => !r.allow))
        const code = run('--allow-in-firewall')
        check('Ithmo lets itself through the firewall and ends', code === 0 && !rulesWrong(rulesFor(exe)), `exit ${code}; ${rulesWrong(rulesFor(exe)) || 'its two rules'}`)
        check('  a second time leaves the same two', run('--allow-in-firewall') === 0 && !rulesWrong(rulesFor(exe)), rulesWrong(rulesFor(exe)))
        check('  another program’s rule of the same name is still there', rulesFor(other).length === 1)
        check('  it opened no window, wrote no log and left no file', logSize() === logBefore && !existsSync(mark))
        const forgot = run('--forget-in-firewall')
        check('Ithmo takes its rules away again', forgot === 0 && rulesFor(exe).length === 0 && rulesFor(other).length === 1, `exit ${forgot}; ${rulesFor(exe).length} left`)
      } finally {
        killAll()
        removeRules(exe)
        removeRules(other)
      }
    }

    // ---- Mission 12, item 32: whatever is pressed, one Ithmo runs, and its window opens ----
    if (['quit', 'together', 'asked', 'taskmanager', 'quiet', 'drawn'].some(part)) await oneIthmo()
  }
} finally {
  killAll()
  console.log(`pids seen: ${pidsIn(logFrom(0)).length}`)
}
writeFileSync('e2e-launch-results.json', JSON.stringify(results, null, 2))
const failed = results.filter((r) => !r.ok)
console.log(failed.length ? `${failed.length} of ${results.length} checks failed` : `all ${results.length} checks passed`)
process.exit(failed.length ? 1 : 0)
