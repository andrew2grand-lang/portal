// End-to-end smoke test of the real built app (beta.2): drives the window
// through tauri-driver (WebDriver) and, after every control, asks the real
// core for its state through the app's own IPC, so a control that looks
// right but changes nothing fails. No WebDriver library: plain HTTP.
//
//   tauri-driver &   (on Windows: --native-driver <msedgedriver.exe>)
//   node e2e/smoke.mjs <path to the built app>
//
// Exits 1 when a covered control fails. Writes e2e-results.json.
import { readdirSync, statSync, writeFileSync } from 'node:fs'
import { homedir } from 'node:os'
import { join } from 'node:path'

const DRIVER = process.env.TAURI_DRIVER ?? 'http://127.0.0.1:4444'
// Switching Open at login on registers a login item: only on GitHub's
// computers, never on someone's own (CLAUDE.md, "This Mac")
const ON_GITHUB = process.env.GITHUB_ACTIONS === 'true'
const [app] = process.argv.slice(2)
if (!app) {
  console.error('usage: node e2e/smoke.mjs <app>')
  process.exit(2)
}
const EL = 'element-6066-11e4-a23d-4f5a6e4b5b33'
const sleep = (ms) => new Promise((r) => setTimeout(r, ms))

async function wd(method, path, body) {
  const r = await fetch(DRIVER + path, {
    method,
    headers: { 'content-type': 'application/json' },
    body: body === undefined ? undefined : JSON.stringify(body),
  })
  const j = await r.json().catch(() => ({}))
  if (!r.ok || j.value?.error) throw new Error(`${method} ${path}: ${JSON.stringify(j.value ?? j).slice(0, 400)}`)
  return j.value
}

const session = await wd('POST', '/session', {
  capabilities: { alwaysMatch: { browserName: 'wry', 'tauri:options': { application: app } } },
})
const S = (p) => `/session/${session.sessionId}${p}`
const exec = (script, args = []) => wd('POST', S('/execute/sync'), { script, args })
const execAsync = (script, args = []) => wd('POST', S('/execute/async'), { script, args })

/** A command on the real core, from inside the window */
async function invoke(cmd, args = {}) {
  const r = await execAsync(
    'const done = arguments[arguments.length - 1];' +
      'window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then((v) => done({ ok: v === undefined ? null : v }), (e) => done({ err: String(e) }))',
    [cmd, args],
  )
  if (r?.err) throw new Error(`${cmd}: ${r.err}`)
  return r?.ok
}
const snap = () => invoke('portal_snapshot')

async function find(xpath, timeout = 8000) {
  const until = Date.now() + timeout
  for (;;) {
    const found = await wd('POST', S('/elements'), { using: 'xpath', value: xpath })
    if (found.length) return found[0][EL] ?? found[0].ELEMENT ?? Object.values(found[0])[0]
    if (Date.now() > until) throw new Error(`not on screen: ${xpath}`)
    await sleep(200)
  }
}
/** The node itself, found again inside the page (WebKitWebDriver doesn't
    pass element references into scripts) */
const inPage = (xpath) => `document.evaluate(${JSON.stringify(xpath)}, document, null, XPathResult.FIRST_ORDERED_NODE_TYPE, null).singleNodeValue`
async function click(xpath) {
  const el = await find(xpath)
  await exec(`const n = ${inPage(xpath)}; if (n) n.scrollIntoView({ block: 'center' })`)
  try {
    await wd('POST', S(`/element/${el}/click`), {})
  } catch {
    // Hidden or covered (a visually hidden checkbox, a window that starts
    // hidden): click it as a script would; React sees the same events
    await exec(`${inPage(xpath)}.click()`)
  }
}
async function typeInto(xpath, text) {
  // (one screen may still be going as the next one comes: the field that was found then takes nothing)
  for (const end = Date.now() + 3000; ; await sleep(200)) {
    const el = await find(xpath)
    await exec(`const n = ${inPage(xpath)}; n.scrollIntoView({ block: 'center' }); n.focus(); if (n.select) n.select()`)
    await wd('POST', S(`/element/${el}/clear`), {}).catch(() => {})
    try {
      return await wd('POST', S(`/element/${el}/value`), { text })
    } catch (e) {
      if (Date.now() > end || !/not interactable|not focusable|stale/i.test(e.message)) throw e
    }
  }
}
/** Waits for the real core (or a check) to agree */
async function until(what, pred, timeout = 8000) {
  const end = Date.now() + timeout
  let last
  for (;;) {
    try {
      last = await pred()
      if (last) return last
    } catch (e) {
      last = e.message
    }
    if (Date.now() > end) throw new Error(`${what} (last: ${JSON.stringify(last)?.slice(0, 200)})`)
    await sleep(250)
  }
}
const pageText = () => exec('return document.body.innerText')

const button = (name) => `//button[normalize-space(.)="${name}" or @aria-label="${name}"]`
const radio = (name) => `//*[@role="radio"][normalize-space(.)="${name}" or @aria-label="${name}"]`
const checkbox = (text) => `//label[.//span[normalize-space(.)="${text}"]]//input[@type="checkbox"]`
const tab = (name) => `//*[@role="tab"][normalize-space(.)="${name}"]`
const field = (label) => `//input[@id=(//label[normalize-space(.)="${label}"]/@for)]`

/** What's in Downloads that Ithmo writes itself, by the start of its name */
const DOWNLOADS = join(homedir(), 'Downloads')
const inDownloads = (start) => {
  try {
    return readdirSync(DOWNLOADS).filter((n) => n.startsWith(start) && statSync(join(DOWNLOADS, n)).size > 0)
  } catch {
    return []
  }
}

const results = []
async function check(name, fn) {
  try {
    await fn()
    results.push({ name, ok: true })
    console.log(`✓ ${name}`)
  } catch (e) {
    results.push({ name, ok: false, why: e.message })
    console.log(`✗ ${name}\n    ${e.message}`)
  }
}
const me = async () => (await snap()).me
/** Settings showing, whatever is open now (its key toggles, so don't just press it) */
async function openSettings(on = 'General') {
  const open = await exec(`return !!${inPage('//h2[normalize-space(.)="Settings"]')}`)
  if (!open) await click(button('Settings'))
  await find(`//h2[normalize-space(.)="Settings"]`)
  // Mission 07 §3.2: Settings is in tabs
  await click(tab(on))
}

try {
  await until('the window rendered', async () => (await pageText()).length > 20, 30000)
  await until('the core answered', async () => (await snap())?.me?.id, 30000)

  // ---- The welcome (Mission 10 §2: no tour; Get started goes to the normal pairing screen) --
  await check('The welcome: Get started, no tour', async () => {
    await find(`//h2[normalize-space(.)="Welcome to Ithmo"]`, 15000)
    await click(button('Get started'))
    await until('the core marks the welcome seen', async () => (await me()).firstRun === 'done')
    // nothing dims the window and no "1 of 4" steps appear
    if (/\b1 of 4\b|Skip tour/.test(await pageText())) throw new Error('the tour is still there')
  })

  // ---- Settings ------------------------------------------------------------
  await check('Settings opens', () => click(button('Settings')).then(() => find(`//h2[normalize-space(.)="Settings"]`)))
  // Mission 10 §1.0: Settings → Appearance froze the Windows app (a lock held across a
  // native call made from another thread). Switched here through the real command, in a row
  // and without waiting between, the window must keep answering and follow the value.
  await check('Appearance: System, Light, Dark, System, in a row, never stops answering', async () => {
    const theme = () => exec('return document.documentElement.dataset.theme')
    for (let round = 0; round < 4; round++) {
      for (const value of ['light', 'dark', 'system', 'light', 'system', 'dark', 'system']) {
        await invoke('portal_save_settings', { patch: { appearance: value } })
        await until(`the core keeps ${value}`, async () => (await me()).appearance === value, 8000)
        if (value !== 'system') await until(`the page is ${value}`, async () => (await theme()) === value, 8000)
        // answered in time: a window thread stuck inside a native call can't run this
        const t0 = Date.now()
        await exec('return 1')
        if (Date.now() - t0 > 4000) throw new Error(`the window took ${Date.now() - t0} ms to answer after ${value}`)
      }
    }
  })
  // Mission 09 §2.4: the name and the kind in the "How others see" sheet
  await check('Name (Shows as → Change)', async () => {
    await openSettings('General')
    await click(button('Change'))
    await typeInto(field('Name'), 'E2E Computer\uE007')
    await until('the core has the new name', async () => (await me()).name === 'E2E Computer')
  })
  await check('Show it as Desktop, then Laptop (Shows as → Change)', async () => {
    await openSettings('General')
    for (const [pick, kind] of [
      ['Desktop', 'desktop'],
      ['Laptop', 'laptop'],
    ]) {
      await click(button('Change'))
      await click(`//button[@role="radio"][normalize-space(.)="${pick}"]`)
      await click(`//*[@role="dialog"]//button[normalize-space(.)="Done"]`)
      await until(`the core shows it as a ${kind}`, async () => (await me()).kindChoice === kind && (await me()).kind === kind)
    }
  })
  for (const [label, mode] of [
    ['Ithmo folder', 'app_folder'],
    ['New folder each time', 'numbered'],
    ['Straight in', 'loose'],
  ]) {
    await check(`Received files: ${label}`, async () => {
      await openSettings('Received files')
      await click(radio(label))
      await until(`the core's mode is ${mode}`, async () => (await me()).receiveMode === mode)
    })
  }
  await check('A folder for each computer', async () => {
    await click(radio('Ithmo folder'))
    await click(checkbox('A folder for each computer'))
    await until('the core has a folder per computer', async () => (await me()).folderPerDevice === true)
    await click(radio('Straight in'))
  })
  // The owner's round: the two file switches are in Advanced → Files, both on by default
  await check('Keep each file’s original dates (Settings → Advanced → Files)', async () => {
    await openSettings('General')
    await click(button('Advanced'))
    const was = (await me()).keepDates
    await click(checkbox('Keep each file’s original dates'))
    await until('the core flipped it', async () => (await me()).keepDates === !was)
    await click(checkbox('Keep each file’s original dates'))
    await until('and back', async () => (await me()).keepDates === was)
  })
  await check('Leave out hidden system files (Settings → Advanced → Files)', async () => {
    const was = (await me()).skipJunk
    await click(checkbox('Leave out hidden system files'))
    await until('the core flipped it', async () => (await me()).skipJunk === !was)
    await click(checkbox('Leave out hidden system files'))
    await until('and back', async () => (await me()).skipJunk === was)
  })
  await check('Install updates automatically (Settings → Advanced)', async () => {
    const was = (await me()).autoUpdate
    await click(checkbox('Install updates automatically'))
    await until('the core flipped it', async () => (await me()).autoUpdate === !was)
    await click(checkbox('Install updates automatically'))
    await click(button('Back'))
    await find(`//h2[normalize-space(.)="Settings"]`)
  })
  if (ON_GITHUB)
    await check('Open at login', async () => {
      await openSettings('General')
      const was = await invoke('plugin:autostart|is_enabled')
      await click(checkbox('Open at login'))
      await until('the system flipped it', async () => (await invoke('plugin:autostart|is_enabled')) === !was)
      await click(checkbox('Open at login'))
    })
  // The owner's round: the version and updates are in General
  // Mission 10 §8: no "Get test builds" switch; this is a debug build of a beta, so the core
  // checks the beta feed by itself. Updates are the first card of General.
  await check('No Get test builds switch; this beta checks the beta feed itself', async () => {
    await openSettings('General')
    if ((await pageText()).includes('Get test builds')) throw new Error('the switch is still on screen')
    if (!(await me()).testBuilds) throw new Error('a beta build is not getting test builds')
  })
  await check('Check for updates (Settings → General, first card)', async () => {
    await openSettings('General')
    const before = (await invoke('portal_update_status'))?.checkedMs ?? 0
    await click(button('Check for updates'))
    await until('a new check finished', async () => ((await invoke('portal_update_status'))?.checkedMs ?? 0) > before, 30000)
  })
  // Mission 08: the shortcut is a row of General (its tab held only it)
  await check('Send clipboard shortcut: Change… (Settings → General)', async () => {
    await openSettings('General')
    const was = (await invoke('portal_shortcut'))?.shortcut
    // The Change… beside the shortcut (not the received files' one)
    await click(`//p[normalize-space(.)="Send clipboard shortcut"]/../following-sibling::button[1]`)
    await exec(
      "window.dispatchEvent(new KeyboardEvent('keydown', { key: 'K', code: 'KeyK', ctrlKey: true, altKey: true, shiftKey: true, bubbles: true }))",
    )
    await until('the core has a new shortcut', async () => {
      const now = (await invoke('portal_shortcut'))?.shortcut
      return now && now !== was
    })
  })
  await check('Connection check (Settings → Advanced)', async () => {
    await openSettings()
    await click(button('Advanced'))
    await click(button('Connection check'))
    await find(`//h2[normalize-space(.)="Connection check"]`)
    await until('the core listed its checks', async () => (await snap()).doctor?.length > 0)
  })
  await check('Connect by IP (Settings → Advanced; an address that doesn’t answer is said)', async () => {
    await openSettings()
    await click(button('Advanced'))
    await click(button('Connect by IP'))
    await typeInto(field('The other computer’s IP address'), '127.0.0.1:9\uE007')
    await until('the window said it didn’t answer', async () => /answer|reach|couldn/i.test(await pageText()), 20000)
  })
  await check('Save technical log (Settings → Advanced)', async () => {
    await openSettings()
    await click(button('Advanced'))
    await click(button('Save technical log'))
    // (the key itself says "technical log": what counts is the file)
    await until('the log is in Downloads', () => inDownloads('Ithmo technical log ').length > 0)
    // Back to Settings' tabs (Advanced has Back, not the gear)
    await click(button('Back'))
    await find(`//h2[normalize-space(.)="Settings"]`)
  })
  await check('Report a problem (Settings → About): a file, and where it is', async () => {
    await openSettings()
    await click(button('About'))
    await click(button('Report a problem'))
    // (over the page, not instead of it)
    await find(`//*[@data-sheet="report"]//h2[normalize-space(.)="Report a problem"]`)
    await click(button('Save report'))
    const sheet = () => exec(`return ${inPage('//*[@data-sheet="report"]')}?.innerText ?? 'no sheet'`)
    // (if it can't be saved, the sheet says why)
    await until('it says “Report saved”', async () => {
      const words = await sheet()
      if (!words.includes('Report saved')) throw new Error(words.slice(-160))
      return true
    }, 15000)
    if (!inDownloads('Ithmo report ').length) throw new Error('it isn’t in Downloads')
    if (!/“Ithmo report \d+ \w+( \(\d+\))?\.txt” is in Downloads/.test(await pageText())) throw new Error('it doesn’t say what the file is called')
    await click(button('Done'))
    await click(button('Back'))
    await find(`//h2[normalize-space(.)="Settings"]`)
  })
  await check('Help (Settings → Help)', async () => {
    await openSettings()
    await click(button('Help'))
    await find(`//h2[normalize-space(.)="Help"]`)
  })

  // ---- Shelf -----------------------------------------------------------------
  await check('Shelf: add a private item', async () => {
    await click(button('Shelf'))
    // The restyle: the sunken box (no name field), the lock key is Private
    await typeInto(`//textarea[@aria-label="Text to keep"]`, 'e2e-secret-123')
    await click(button('Private'))
    await click(button('Add'))
    await until('the core keeps it, private', async () => (await snap()).shelf.some((i) => i.private))
  })
  await check('Shelf: Reveal', async () => {
    await click(button('Reveal this private item'))
    await until('its text shows', async () => (await pageText()).includes('e2e-secret-123'))
  })
  await check('Shelf: Copy', async () => {
    await click(`//button[normalize-space(.)="Copy"]`)
    // Copied, or (Linux has no clipboard in this build) said why not: the window answered
    await until('the window answered', async () => /Copied|clipboard/i.test(await pageText()))
  })
  // Mission 10 §5: the row's × is a double press. The first turns it into a red "Remove"
  // (nothing is removed), the second removes it; no "Removed · Undo" row.
  await check('Shelf: × turns into Remove, a second press removes', async () => {
    await click(button('Remove this private item'))
    await find(button('Remove this private item: press again'))
    if (!(await snap()).shelf.some((i) => i.private)) throw new Error('the first press removed it')
    // (the second half of a double click doesn't count)
    await sleep(450)
    await click(button('Remove this private item: press again'))
    await until('the core removed it', async () => !(await snap()).shelf.some((i) => i.private))
    if (/\bUndo\b/.test(await pageText())) throw new Error('an Undo row is on screen')
  })
  // something on the Shelf again for Clear Shelf
  await check('Shelf: add an item to clear', async () => {
    await typeInto(`//textarea[@aria-label="Text to keep"]`, 'e2e-clear-me')
    await click(button('Add'))
    await until('the core keeps it', async () => (await snap()).shelf.length > 0)
  })
  // Mission 08: clearing is in Settings → Advanced
  await check('Shelf: Clear Shelf', async () => {
    await openSettings('General')
    await click(button('Advanced'))
    await click(button('Clear Shelf…'))
    await sleep(450) // (the second half of a double click clears nothing)
    await click(`//button[normalize-space(.)="Clear Shelf"]`)
    await until('the core cleared it', async () => (await snap()).shelf.length === 0)
    await click(button('Back'))
  })

  // The owner's round: History is the link beside Details at the bottom
  await check('History opens from the bottom bar', async () => {
    await click(button('History'))
    await until('History is on screen', async () => /Nothing in History|Sent and received, newest first/.test(await pageText()))
  })

  // ---- Home ------------------------------------------------------------------
  // Details: the bar at the bottom of every screen (decision 474)
  await check('Details shows what the core did', async () => {
    await click(button('Details'))
    await until('the core’s lines are there', async () => /started as/i.test(await pageText()))
  })
} finally {
  await wd('DELETE', S('')).catch(() => {})
}

/** Controls a single computer can't exercise, and why */
const notCovered = [
  ['Received files: Change…', 'opens the system folder picker'],
  ['Received files: Open', 'opens the file manager; nothing in the core changes'],
  ['Drop well, Add files, Add folder', 'open the system file picker (dropping is the core’s describe/send, covered by the core tests)'],
  ['The send list’s image previews', 'need files picked in the system file picker (the core’s preview tests cover JPEG, PNG and turned phone photos on macOS, Windows and Linux)'],
  ['Clipboard place (Send clipboard, Change and its switches, pause, Recent, Keep on Shelf)', 'needs a paired computer'],
  ['The device panel’s tiles and + (where files go, pair another)', 'shown only with two or more paired computers'],
  ['Settings → Devices (Incoming files, Your computer / Someone else’s; ⋯ Rename, Disconnect, Remove), “Is this your computer?”', 'need a paired computer'],
  ['Pause and Resume (Mission 07)', 'need a transfer between two computers (the core’s loopback tests cover both sides)'],
  ['History: Recent and its ×, See all, a row’s × and right-click, Clear all and Undo, Clear transfer history', 'need a delivered transfer (the core’s loopback tests cover it)'],
  ['Send with Ithmo (File Explorer’s context menu, Finder’s Services, the Dock icon)', 'start from the system’s file manager; the hand-over is covered by unit tests'],
  ['Allow pairing again', 'shown only after ten wrong codes'],
  ['Fix it (Windows firewall)', 'shown only when a firewall rule blocks Ithmo'],
  ['Restart Ithmo to update', 'needs a newer build on the feed, and restarts the app'],
  ...(ON_GITHUB ? [] : [['Open at login', 'runs only on GitHub’s computers: switching it on registers a login item']]),
]
writeFileSync('e2e-results.json', JSON.stringify({ results, notCovered }, null, 2))
const failed = results.filter((r) => !r.ok)
console.log(`\n${results.length - failed.length} of ${results.length} controls changed the real core as expected.`)
console.log('Not covered here:')
for (const [what, why] of notCovered) console.log(`  - ${what}: ${why}`)
process.exit(failed.length ? 1 : 0)
