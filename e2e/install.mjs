// The Windows installer, for real (Mission 11 §12.1): over the version before it, over copies that run,
// hang or belong to somebody else on the same computer, and off again. It starts no PowerShell, taskkill
// or netsh any more, so this shows that what those did is still done.
//
//   node e2e/install.mjs <the new setup.exe> <0.6.0-beta.4's setup.exe> <0.6.0-beta.5's setup.exe>
//
// Only on GitHub's computers: it installs, ends processes and makes an account.
import { spawn } from 'node:child_process'
import { createHash, randomBytes } from 'node:crypto'
import { copyFileSync, existsSync, mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { system } from './lib/system.mjs'
import { addRule, freeze, markFile, ps, rulesFor, rulesWrong, startAs, webviews } from './windows.mjs'

if (process.env.GITHUB_ACTIONS !== 'true' || process.platform !== 'win32') {
  console.error('e2e/install.mjs runs only on GitHub Actions, on Windows (it installs Ithmo and ends processes)')
  process.exit(2)
}
const [setup, before, beta5] = process.argv.slice(2).map((p) => resolve(p))
if (!setup || !before || !beta5) {
  console.error('usage: node e2e/install.mjs <new setup.exe> <beta.4’s setup.exe> <beta.5’s setup.exe>')
  process.exit(2)
}
const ID = 'com.ithmo.desktop'
const dir = join(process.env.ProgramFiles, 'Ithmo')
const app = join(dir, 'Ithmo.exe')
const logFile = join(process.env.LOCALAPPDATA, ID, 'logs', 'ithmo.log')
const mark = markFile()
const sleep = (ms) => new Promise((r) => setTimeout(r, ms))

const results = []
const check = (name, ok, detail = '') => {
  results.push({ name, ok, detail })
  console.log(`${ok ? '✓' : '✗'} ${name}${detail ? `: ${detail}` : ''}`)
}
async function until(fn, ms, step = 250) {
  const end = Date.now() + ms
  while (Date.now() < end) {
    const v = fn()
    if (v) return v
    await sleep(step)
  }
  return fn()
}
const logSize = () => (existsSync(logFile) ? statSync(logFile).size : 0)
const logFrom = (offset) => (existsSync(logFile) ? readFileSync(logFile).subarray(offset).toString('utf8') : '')
const print = (p) => (existsSync(p) ? createHash('sha256').update(readFileSync(p)).digest('hex').slice(0, 12) : 'not there')
const running = () => ps(`(Get-Process -Name Ithmo -ErrorAction SilentlyContinue).Id -join ' '`).split(' ').filter(Boolean).map(Number)
const endAll = () => ps(`Get-Process -Name Ithmo, msedgewebview2 -ErrorAction SilentlyContinue | Stop-Process -Force`)

async function start() {
  const offset = logSize()
  const child = spawn(app, [], { stdio: 'ignore', cwd: dir })
  const ok = await until(() => /launch: ready/.test(logFrom(offset)), 90000)
  return { pid: child.pid, ok: !!ok, offset }
}

/** Runs an installer. Its code (null: it never ended), and how long it took. */
async function install(file, ...how) {
  const began = Date.now()
  const child = spawn(file, how, { stdio: 'ignore' })
  const code = await Promise.race([new Promise((r) => child.on('exit', r)), sleep(120000).then(() => null)])
  if (code === null) child.kill()
  return { code, ms: Date.now() - began }
}

const verbs = () => ps(`foreach ($k in '*', 'Directory') { (Get-ItemProperty -LiteralPath "HKCU:\\Software\\Classes\\$k\\shell\\Ithmo\\command" -ErrorAction SilentlyContinue).'(default)' }`).split(/\r?\n/).filter(Boolean)

try {
  // 1. Over beta.4, which hangs together with its WebView2: what the owner's PC met (Mission 10 §1.0)
  const old = await install(before, '/S')
  check('0.6.0-beta.4 installs', old.code === 0 && existsSync(app), `exit ${old.code}, ${old.ms} ms`)
  const oldApp = print(app)
  // (a copy of the old program, for later: it runs from anywhere)
  const aside = join(mkdtempSync(join(tmpdir(), 'ithmo-older-')), 'Ithmo.exe')
  copyFileSync(app, aside)
  // As the old version's switch wrote it: without quotation marks, though there's a space in the path
  const RUN = 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Run'
  const loginLine = () => ps(`(Get-ItemProperty -LiteralPath '${RUN}' -ErrorAction SilentlyContinue).Ithmo`)
  ps(`Set-ItemProperty -LiteralPath '${RUN}' -Name Ithmo -Value '${app} --hidden'`)
  addRule(app, 'Ithmo', 'Block') // Cancel was pressed on Windows' question once
  const hung = await start()
  check('  and opens', hung.ok)
  const left = webviews().find((w) => w.browser)
  check('  its browser process is found', !!left, `process ${left?.pid}`)
  freeze(left.pid)
  freeze(hung.pid)
  const over = await install(setup, '/S')
  check('the new one installs over a copy that hangs', over.code === 0 && print(app) !== oldApp, `exit ${over.code}, ${over.ms} ms; ${oldApp} → ${print(app)}`)
  check('  without half a minute of waiting', over.ms < 25000, `${over.ms} ms`)
  check('  the copy that hung is gone', !running().includes(hung.pid))
  check('  (ended, not closed: it left its file)', existsSync(mark), mark)
  check('  its two firewall rules are there, and none that blocks', !rulesWrong(rulesFor(app)), rulesWrong(rulesFor(app)))
  check('  “Send with Ithmo” is there for files and folders', verbs().length === 2 && verbs().every((v) => v === `"${app}" --send "%1"`), verbs().join(' | '))
  const first = await start()
  check('it opens, also with the old one’s hanging WebView2 still about', first.ok, /WebView2 helpers left behind.*/.exec(logFrom(first.offset))?.[0] ?? 'the log says nothing about helpers')
  check('  which is gone now', !webviews().some((w) => w.pid === left.pid))

  // Mission 12, item 45: Open at login was on, and still is after the update
  check('its entry in Windows’ startup list is still there, and has quotation marks now', !!(await until(() => loginLine() === `"${app}" --hidden`, 15000)), loginLine())
  endAll()
  await sleep(1500)
  {
    const offset = logSize()
    ps(`Invoke-CimMethod -ClassName Win32_Process -MethodName Create -Arguments @{ CommandLine = '${loginLine()}' } | Out-Null`)
    const quiet = await until(() => /launch: ready/.test(logFrom(offset)), 60000)
    check('  started with just that line, as Windows does: one Ithmo, and it stays quiet', !!quiet && running().length === 1 && !/window: showing/.test(logFrom(offset)), `${running().length} running`)
    // …with its icon beside the clock, and its window opens when somebody opens it
    const desk = await system()
    const looks = async () => (await desk.ask('ithmos')).all
    const said = (all) => all.map((i) => `${i.id}: ${i.shown} of ${i.windows} windows on screen, ${i.icons} icons`).join('; ')
    const there = await looks()
    check('  its icon is beside the clock, and no window on screen', there.length === 1 && there[0].icons === 1 && there[0].shown === 0, said(there))
    const again = spawn(app, [], { stdio: 'ignore' })
    await new Promise((r) => again.on('exit', r))
    await sleep(1500)
    const now = await looks()
    check('  opened by a person: its window, and still that one Ithmo', now.length === 1 && now[0].id === there[0]?.id && now[0].shown === 1, said(now))
    desk.close()
  }

  // Mission 12, item 32: several older ones at once, each of them whole (the owner's PC had eight). They came
  // about because the first one's mark was there and its window wasn't, so that's how they're made here
  {
    endAll()
    await sleep(1500)
    const mark = spawn('powershell', ['-NoProfile', '-NonInteractive', '-Command', "$m = New-Object Threading.Mutex($false, 'com.ithmo.desktop-sim'); [Console]::Out.WriteLine('held'); Start-Sleep 600"], { stdio: ['ignore', 'pipe', 'ignore'] })
    await new Promise((r) => mark.stdout.once('data', r))
    const since = logSize()
    const older = [1, 2, 3].map(() => spawn(aside, [], { stdio: 'ignore' }).pid)
    await until(() => (logFrom(since).match(/launch: ready/g) ?? []).length >= 3, 60000)
    await sleep(3000)
    const all = older.filter((pid) => running().includes(pid))
    mark.kill()
    check('three older Ithmos run at the same time, each of them whole', all.length === 3, `${all.length} of them`)
    const it = await start()
    check('a new one ends them in good order and is the only one', it.ok && running().join() === String(it.pid), `${running().length} running; ${logFrom(it.offset).split('\n').filter((l) => /older Ithmos/.test(l)).join(' | ')}`)
    check('  none of them had to be ended by force', (logFrom(it.offset).match(/older Ithmos.*\): ended\r?$/gm) ?? []).length === 3)
    const again = spawn(app, [], { stdio: 'ignore' })
    await new Promise((r) => again.on('exit', r))
    check('  and the next start is handed over to it', running().join() === String(it.pid))
    // …and one that's alone and well: the new one takes its place
    endAll()
    await sleep(1500)
    const alone = spawn(aside, [], { stdio: 'ignore' }).pid
    await sleep(6000)
    const wasThere = running().join() === String(alone)
    const after = await start()
    check('an older one that’s alone makes room for the new one, too', wasThere && after.ok && running().join() === String(after.pid), `${running().length} running`)
  }

  // 2. Over a copy that runs and is well: it's asked to close, as when Windows shuts down
  check('a copy that runs says so in its file', existsSync(mark), mark)
  const runs = running()
  const well = await install(setup, '/P')
  check('it installs over a copy that runs', well.code === 0 && runs.length === 1 && !running().includes(runs[0]), `exit ${well.code}, ${well.ms} ms`)
  check('  which could end in good order', !existsSync(mark), existsSync(mark) ? `left its mark: ${readFileSync(mark, 'utf8').trim()}` : '')
  check('  at once', well.ms < 25000, `${well.ms} ms`)

  // 3. Over the copy of somebody else who uses this computer too
  const who = 'ithmo-other'
  const word = `${randomBytes(12).toString('base64url')}aA1!`
  ps(`New-LocalUser -Name '${who}' -Password (ConvertTo-SecureString '${word}' -AsPlainText -Force) | Out-Null; Add-LocalGroupMember -SID S-1-5-32-545 -Member '${who}'`)
  try {
    const startTheirs = async () => {
      const id = startAs(who, word, app)
      await sleep(8000)
      const owner = running().includes(id) ? ps(`(Get-CimInstance Win32_Process -Filter "ProcessId=${id}" | Invoke-CimMethod -MethodName GetOwner).User`) : 'nobody: it ended'
      check('somebody else’s copy is running', owner === who, `process ${id}, of ${owner}`)
      return id
    }
    const theirs = await startTheirs()
    const shared = await install(setup, '/S')
    check('it installs over somebody else’s copy', shared.code === 0 && !running().includes(theirs), `exit ${shared.code}, ${shared.ms} ms`)
    const stuck = await startTheirs()
    freeze(stuck)
    const past = await install(setup, '/S')
    check('it installs over somebody else’s copy that hangs', past.code === 0 && !running().includes(stuck), `exit ${past.code}, ${past.ms} ms`)
  } finally {
    endAll()
    ps(`Remove-LocalUser -Name '${who}'`)
  }

  // 4. Off again, with a copy running
  const last = await start()
  check('it still opens after all that', last.ok)
  spawn(join(dir, 'uninstall.exe'), ['/S'], { stdio: 'ignore' })
  check('it uninstalls while it runs', !!(await until(() => !existsSync(app), 60000)) && !running().includes(last.pid))
  await sleep(2000)
  check('  its firewall rules are gone', rulesFor(app).length === 0, `${rulesFor(app).length} left`)
  check('  “Send with Ithmo” is gone', verbs().length === 0)

  // 5. Mission 12, item 7: an update is only an update. The real beta.4 and beta.5, each with every setting
  // changed from what's usual (the files the core's own test reads, `received.rs`), a paired computer and an
  // identity of its own; the new version over it while it runs; and then all of it is as it was
  const kept = join(process.env.APPDATA, ID)
  const fixture = (name) => join('crates', 'portal-core', 'tests', 'fixtures', name)
  const read = (name) => JSON.parse(readFileSync(join(kept, name), 'utf8'))
  for (const [version, file, settings] of [['0.6.0-beta.4', before, 'settings-beta4.json'], ['0.6.0-beta.5', beta5, 'settings-beta5.json']]) {
    endAll()
    await sleep(1500)
    rmSync(kept, { recursive: true, force: true })
    const theirs = await install(file, '/S')
    const new1 = await start()
    check(`${version} installs and opens, as somebody new has it`, theirs.code === 0 && new1.ok && existsSync(join(kept, 'identity.json')), `exit ${theirs.code}`)
    endAll()
    await sleep(1500)
    const place = mkdtempSync(join(tmpdir(), 'ithmo-incoming-'))
    writeFileSync(join(kept, 'settings.json'), JSON.stringify({ ...JSON.parse(readFileSync(fixture(settings), 'utf8')), receive_dir: place }, null, 2))
    copyFileSync(fixture('paired-0.3.1/a/peers.json'), join(kept, 'peers.json'))
    const old = await start()
    await sleep(3000)
    // (what it makes of them itself is what the owner has)
    const [was, paired, self] = [read('settings.json'), read('peers.json'), readFileSync(join(kept, 'identity.json'), 'utf8')]
    check(`  it runs with settings of somebody’s own`, old.ok && was.receive_dir === place && was.appearance === 'dark')
    const over = await install(setup, '/P')
    const it = await start()
    await sleep(3000)
    const now = read('settings.json')
    const said = (v) => JSON.stringify(v)
    const wrong = Object.keys(was).filter((key) => {
      // (as in `an_update_asks_nothing_and_finds_every_setting_as_it_was`: nobody asks these any more, and "Ask me" is
      // one folder. That's how it's read; the file is written anew only when somebody changes something)
      if (['received_before', 'place_asked', 'managers_told'].includes(key)) return false
      if (key === 'many' && was[key] === 'ask') return !['ask', 'folder'].includes(now[key])
      return said(now[key]) !== said(was[key])
    })
    check(`the new one over ${version}, while it runs: every setting is as it was`, over.code === 0 && it.ok && !wrong.length, wrong.map((k) => `${k}: ${said(was[k])} → ${said(now[k])}`).join('; ') || `${Object.keys(was).length} settings`)
    check('  no question, no welcome', !now.ask_place && now.first_run === 'done', `ask_place ${now.ask_place}, first_run ${now.first_run}`)
    const names = (all) => said((Array.isArray(all) ? all : Object.values(all)).map((p) => p.id ?? p))
    check('  the paired computer is there, and it’s the same computer itself', names(read('peers.json')) === names(paired) && readFileSync(join(kept, 'identity.json'), 'utf8') === self)
    check('  nothing in its log went wrong', !/ ERROR |panicked/.test(logFrom(it.offset)), / ERROR .*|panicked.*/.exec(logFrom(it.offset))?.[0] ?? '')
    endAll()
    await sleep(1500)
    rmSync(place, { recursive: true, force: true })
  }
  spawn(join(dir, 'uninstall.exe'), ['/S'], { stdio: 'ignore' })
  check('and off again', !!(await until(() => !existsSync(app), 60000)))
} catch (e) {
  check('the whole walk', false, e.stderr?.toString() || e.stack || String(e))
} finally {
  try {
    endAll()
  } catch {}
  rmSync(mark, { force: true })
}
writeFileSync('e2e-install-results.json', JSON.stringify(results, null, 2))
const failed = results.filter((r) => !r.ok)
console.log(failed.length ? `${failed.length} of ${results.length} checks failed` : `all ${results.length} checks passed`)
process.exit(failed.length ? 1 : 0)
