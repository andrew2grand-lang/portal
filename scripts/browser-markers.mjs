// What browsers really put beside a copy, and what Ithmo makes of it (Mission 04 §4.3, Mission 12
// item 24), with the browsers that GitHub's Windows and Mac have. Never on a computer somebody
// uses: it copies to the system's own clipboard, and presses keys.
//
// Each browser copies from an ordinary web page (a selection, and the ways a page's own Copy key
// has), from its own pages, and from its own window (the address bar: a web address, and words
// typed there, which is what a password from the small window under its toolbar looks like). After
// each, examples/clip_formats lists the clipboard by format name, with the kind of page the browser
// says it's from, never the content or the address, and says what Ithmo makes of it.
//
// "Normal" needs launchPersistentContext: Playwright's default contexts are off the record, like
// incognito. Firefox is Playwright's build; Edge, Chrome and Safari are the ones installed there.
//
// Usage: cargo build -p portal-sys --example clip_formats
//        node scripts/browser-markers.mjs [path to clip_formats]
//        WAYS='address bar' TIMES=10 node … (only the ways whose name has that in it, each so many times:
//        for one that goes wrong now and then)
// Writes browser-markers.json and prints a table; what the screen showed when a way of copying couldn't be tried
// is in the folder browser-markers. Exits 1 if something private would go, if
// something that people copy every day wouldn't, or if a way of copying couldn't be tried and
// isn't on the list of those that can't (CANT).
import { chromium, firefox } from 'playwright'
import { execFileSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, writeFileSync } from 'node:fs'
import { createServer } from 'node:http'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { system } from '../e2e/lib/system.mjs'

const mac = process.platform === 'darwin'
const tool = process.argv[2] ?? join('target', 'debug', 'examples', mac ? 'clip_formats' : 'clip_formats.exe')
const PRIVATE = ['ExcludeClipboardContentFromMonitorProcessing', 'Clipboard Viewer Ignore', 'CanIncludeInClipboardHistory', 'CanUploadToCloudClipboard', 'org.nspasteboard.ConcealedType', 'org.nspasteboard.TransientType']
const HELD = mac ? 'Meta' : 'Control'
const sleep = (ms) => new Promise((r) => setTimeout(r, ms))
const sys = await system(0)
const [WAYS, TIMES] = [new RegExp(process.env.WAYS ?? ''), Number(process.env.TIMES ?? 1)]

/** Copy keys as web pages have them: each has its own way */
const KEYS = {
  writeText: `navigator.clipboard.writeText('Written by the page').then(done, failed)`,
  write: `navigator.clipboard.write([new ClipboardItem({ 'text/plain': new Blob(['Rich'], { type: 'text/plain' }), 'text/html': new Blob(['<b>Rich</b>'], { type: 'text/html' }) })]).then(done, failed)`,
  execCommand: `(getSelection().selectAllChildren(document.getElementById('t')), document.execCommand('copy') ? done() : failed('no'))`,
  'own handler': `(document.addEventListener('copy', (e) => { e.clipboardData.setData('text/plain', 'Set by the page'); e.preventDefault() }, { once: true }), document.execCommand('copy') ? done() : failed('no'))`,
}
const page = (frame) => `<!doctype html><meta charset="utf-8"><title>-</title>
<script>const done = () => { document.title = 'copied' }, failed = (e) => { document.title = 'refused: ' + e }</script>
<p id="t" style="padding-top:60px">The quick brown fox jumps over the lazy dog</p><input id="field" value="Typed in a field">
<img id="i" width="60" height="60" src="data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==">
<a id="m" href="mailto:somebody@mail.example">Write to us</a>
<img id="w" width="300" height="60" alt="" src="data:image/svg+xml,${encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" width="300" height="60"><rect width="300" height="60" fill="#fff"/><text x="12" y="40" font-size="30" font-family="Arial">Meeting at four</text></svg>')}">
${Object.entries(KEYS).map(([name, does], i) => `<button id="k${i}" onclick="${does.replaceAll('"', '&quot;')}">${name}</button>`).join('\n')}
${frame ? `<iframe id="f" src="${frame}" allow="clipboard-write" width="600" height="160"></iframe>` : ''}`
/** A page that's full of words: one is wherever somebody clicks */
const PDF = (() => {
  const words = `BT /F1 28 Tf 30 TL 60 750 Td ${'(The quick brown fox jumps over the lazy dog) Tj T* '.repeat(24)}ET`
  const parts = ['<</Type/Catalog/Pages 2 0 R>>', '<</Type/Pages/Kids[3 0 R]/Count 1>>', '<</Type/Page/Parent 2 0 R/MediaBox[0 0 700 800]/Contents 4 0 R/Resources<</Font<</F1 5 0 R>>>>>>', `<</Length ${words.length}>>stream\n${words}\nendstream`, '<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>']
  let all = '%PDF-1.4\n'
  const at = parts.map((part, i) => ((all += ''), [all.length, (all += `${i + 1} 0 obj${part}endobj\n`)][0]))
  const table = all.length
  return `${all}xref\n0 ${parts.length + 1}\n0000000000 65535 f \n${at.map((n) => `${String(n).padStart(10, '0')} 00000 n \n`).join('')}trailer<</Size ${parts.length + 1}/Root 1 0 R>>\nstartxref\n${table}\n%%EOF`
})()
let port
const server = createServer((req, res) => {
  if (req.url === '/words.pdf') return res.setHeader('content-type', 'application/pdf').end(PDF)
  res.setHeader('content-type', 'text/html')
  // (a frame from another place: 127.0.0.1 and localhost are two)
  const one = Object.keys(KEYS)[req.url.match(/^\/one\/(\d)/)?.[1] ?? -1]
  res.end(one ? `<!doctype html><title>-</title><script>const done = () => {}, failed = done</script><p id="t">The quick brown fox</p>
<button style="position:fixed;inset:0;width:100%" onclick="${KEYS[one].replaceAll('"', '&quot;')}">${one}</button>` : page(req.url === '/framed' ? `http://localhost:${port}/` : null))
}).listen(0)
await new Promise((r) => server.once('listening', r))
port = server.address().port
// A secure context (127.0.0.1), so navigator.clipboard works
const url = `http://127.0.0.1:${port}/framed`

const profile = () => mkdtempSync(join(tmpdir(), 'markers-'))
/** `own`: pages of the browser's own; `passwords`: the one with the passwords. (`viewport: null`: the page is as
    large as its window. Else it says a size of Playwright's, and a click on the screen misses) */
const configs = [
  { browser: 'Firefox', mode: 'normal', own: 'about:mozilla', passwords: 'about:logins', open: () => firefox.launchPersistentContext(profile(), { headless: false, viewport: null }) },
  { browser: 'Firefox', mode: 'private', open: () => firefox.launchPersistentContext(profile(), { headless: false, viewport: null, firefoxUserPrefs: { 'browser.privatebrowsing.autostart': true } }) },
  { browser: 'Edge', mode: 'normal', own: 'edge://version', passwords: 'edge://settings/autofill/passwords', open: () => chromium.launchPersistentContext(profile(), { channel: 'msedge', headless: false, viewport: null }) },
  { browser: 'Edge', mode: 'InPrivate', open: async () => (await chromium.launch({ channel: 'msedge', headless: false })).newContext({ viewport: null }) },
  { browser: 'Chrome', mode: 'normal', own: 'chrome://version', passwords: 'chrome://password-manager/passwords', open: () => chromium.launchPersistentContext(profile(), { channel: 'chrome', headless: false, viewport: null }) },
  { browser: 'Chrome', mode: 'incognito', open: async () => (await chromium.launch({ channel: 'chrome', headless: false })).newContext({ viewport: null }) },
]

async function inspect() {
  for (let i = 0; ; i++) {
    const is = JSON.parse(execFileSync(tool, { encoding: 'utf8' }).trim())
    if (is.ithmo !== 'busy' || i === 10) return is
    await sleep(300)
  }
}
/** Something is copied that no browser has to do with. (On Windows not by the helper: its window would
    keep everybody else's copy waiting) */
const put = (text) => (mac ? sys.copy({ text }) : execFileSync('clip.exe', { input: text }))
const within = (ms, what) => Promise.race([what, sleep(ms).then(() => { throw new Error(`nothing after ${ms} ms`) })])
/** Keys as a person presses them: the browser's own window hears them, too */
const CODES = { ctrl: 0x11, a: 0x41, c: 0x43, l: 0x4c, v: 0x56 }
const pressed = (key) => (mac ? sys.ask('keys', { key, held: ['command down'] }) : sys.ask('keys', { codes: [CODES.ctrl, CODES[key]] }))

/** What can't be tried on GitHub's computers, and why; it's tested with the same clipboard made up, or it's
    the owner's to try. Anything else that couldn't be tried is a fault of this check */
const CANT = [
  { is: /its Copy password$/, why: 'the browser asks for the computer’s own password first' },
  { is: /^about:mozilla, a selection$/, why: 'Playwright’s Firefox never says that this page is there' },
  { is: /^Copy text from image/, why: 'the browser reads the picture with a part that it fetches first, or not at all' },
]

const cant = (r) => CANT.find(({ is }) => is.test(r.method ?? ''))

const results = []
/** One way of copying. A copy that didn't happen shows: the clipboard wasn't changed */
async function copied(which, method, goes, act) {
  if (WAYS.test(method)) for (let i = 0; i < TIMES; i++) await copiedOnce(which, method, goes, act)
}
async function copiedOnce(which, method, goes, act) {
  const row = { ...which, method, goes }
  try {
    await put('before')
    await sleep(150)
    const before = await inspect()
    row.title = await within(40_000, act())
    await sleep(600)
    Object.assign(row, await inspect())
    if (row.change === before.change) row.error = `nothing was copied (${row.title ?? 'no word'})`
    // (words that were put there by this script, for the address bar)
    else if (!row.app || /powershell|clip\.exe/i.test(row.app)) row.error = `it isn’t the browser’s copy, but ${row.app ?? 'nobody’s'}`
  } catch (e) {
    row.error = String(e).split('\n')[0]
  }
  if (row.error && !cant(row)) {
    mkdirSync('browser-markers', { recursive: true })
    const file = `${results.length} ${which.browser} ${which.mode} ${method}`.replace(/[^\w.]+/g, '-')
    await Promise.resolve(sys.picture(join(process.cwd(), 'browser-markers', `${file}.png`))).catch(() => {})
  }
  results.push(row)
}

for (const { browser, mode, own, passwords, open } of configs) {
  const which = { browser, mode }
  let context
  try {
    context = await within(60_000, open())
  } catch (e) {
    results.push({ ...which, error: `couldn't start: ${String(e).split('\n')[0]}` })
    continue
  }
  // (Edge and Chrome mark what's copied in a private window on Windows, and nothing at all on a Mac: it goes there.
  // Nobody said it must stay)
  const open_ = mode === 'normal' || browser === 'Firefox' || mac
  // On a Mac Firefox says no page, whatever is copied, and Safari neither: nothing tells a password from any other
  // words there. So they aren't among the browsers whose own window is held back, and Help says so
  const untold = mac && browser === 'Firefox'
  try {
    if (browser !== 'Firefox') await context.grantPermissions(['clipboard-read', 'clipboard-write'], { origin: `http://127.0.0.1:${port}` })
    const p = context.pages()[0] ?? (await context.newPage())
    await p.goto(url)
    await p.bringToFront()
    const click = async (x, y) => sys.click({ x: Math.round(x), y: Math.round(y) })
    /** Into the page, near its top: this browser is the program somebody works in now. (The window can
        be larger than the screen of GitHub's computers) */
    const work = async () => {
      const at = await p.evaluate(() => {
        addEventListener('mousedown', (e) => (window.at = { x: e.screenX - e.clientX, y: e.screenY - e.clientY }), { capture: true, once: true })
        return { x: screenX + 300, y: screenY + outerHeight - innerHeight + 24 }
      })
      await click(at.x, at.y)
      await sleep(400)
      corner = (await p.evaluate(() => window.at)) ?? corner
    }
    /** Where the page begins on the screen, by a click that it heard. (What a page knows of its window's size
        counts edges that nobody sees: 8 pixels, and a line of words is missed) */
    let corner = null
    await work()
    const keys = async (where, name) => {
      await p.evaluate(() => (document.title = '-'))
      await where.locator(`#k${Object.keys(KEYS).indexOf(name)}`).click()
      await sleep(300)
      return p.title()
    }
    await copied(which, 'a selection', open_, async () => {
      await p.evaluate(() => getSelection().selectAllChildren(document.getElementById('t')))
      await p.keyboard.press(`${HELD}+C`)
    })
    await copied(which, 'in a field', open_, async () => {
      await p.locator('#field').selectText()
      await p.keyboard.press(`${HELD}+C`)
    })
    for (const name of Object.keys(KEYS)) await copied(which, `Copy key, ${name}`, open_, () => keys(p, name))
    await copied(which, 'Copy key in a frame', open_, () => keys(p.frameLocator('#f'), 'execCommand'))
    /** The right mouse button on this, and the line of the menu that says so */
    const fromMenu = async (id, line) => {
      const at = await p.evaluate((id) => {
        // (what's marked from before would give the menu its own lines)
        getSelection().removeAllRanges()
        const el = document.getElementById(id)
        el.scrollIntoView({ block: 'center' })
        const box = el.getBoundingClientRect()
        return { x: box.x + box.width / 2, y: box.y + box.height / 2 }
      }, id)
      if (!corner) throw new Error('the page never heard a click')
      await sys.ask('click', { x: Math.round(corner.x + at.x), y: Math.round(corner.y + at.y), right: true })
      let items = []
      for (let i = 0; i < 8 && !items.some((it) => line.test(it.name)); i++) {
        await sleep(400)
        items = (await sys.ask('browser menu')).items
      }
      const it = items.find((it) => line.test(it.name))
      if (!it) {
        await sys.ask('keys', { codes: [0x1b] })
        throw new Error(`no such line in the menu: ${items.map((it) => it.name).join(' | ').slice(0, 400) || 'it says nothing'}`)
      }
      await sys.ask('click', { x: it.x, y: it.y })
      await sleep(1200)
      return it.name
    }
    if (!mac) {
      await copied(which, 'Copy image in its menu', open_, () => fromMenu('i', /^copy image$/i))
      // (Edge and Chrome say the page, and mark it as private not even in a private window: it goes. Firefox says
      // no page, and then it can't be told from a password: it stays, one press sends it)
      await copied(which, 'Copy email address in its menu', browser !== 'Firefox', () => fromMenu('m', /^copy e-?mail address/i))
      if (browser !== 'Firefox') await copied(which, 'Copy text from image in its menu', open_, () => fromMenu('w', /copy text from image/i))
    }
    // Words from a PDF, as the browser shows it: by the keys a person presses, after a click into it
    await copied(which, 'words from a PDF', open_, async () => {
      const middle = await p.evaluate(() => ({ x: screenX + outerWidth / 2, y: screenY + outerHeight - innerHeight / 2 }))
      await p.goto(`http://127.0.0.1:${port}/words.pdf`).catch(() => {}) // (it says "aborted" where a viewer takes over)
      // (one browser shows it sooner than another)
      const { change } = await inspect()
      for (let i = 0; i < 4 && (await inspect()).change === change; i++) {
        await sleep(3000)
        await click(middle.x, middle.y)
        for (const key of ['a', 'c']) await pressed(key).then(() => sleep(600))
        // (Edge's viewer marks nothing with that: the one word under two quick clicks)
        if ((await inspect()).change !== change) break
        for (let n = 0; n < 2; n++) await click(middle.x, middle.y)
        await pressed('c').then(() => sleep(600))
      }
    })
    await p.goto(url)
    if (mode !== 'normal') continue

    // The browser's own window: its address bar, by the keys a person presses
    const leaves = async () => {
      for (let n = 0; n < 2; n++) await (mac ? sys.ask('keys', { key: String.fromCharCode(27), held: [] }) : sys.ask('keys', { codes: [0x1b] }))
      await p.goto(url)
    }
    await copied(which, 'address bar, the address', true, async () => {
      await work()
      for (const key of ['l', 'a', 'c']) await pressed(key).then(() => sleep(250))
    })
    await copied(which, 'address bar, typed words', untold, async () => {
      // Words that never got there leave the page's address, and then that is what's copied (it goes, and
      // should): so what was copied is read again, and it's done anew, slower
      const instead = []
      for (const slowly of [250, 600, 1200]) {
        // (what the address bar suggests lies over the page, and a click on it is a search)
        await leaves()
        await put('hunter22')
        await work()
        for (const key of ['l', 'a', 'v', 'a', 'c']) await pressed(key).then(() => sleep(slowly))
        await sleep(300)
        const got = (await sys.clipboard()).text?.trim()
        if (got === 'hunter22') return instead.length ? `not before it had copied ${instead.join(' and ')}` : 'copied'
        instead.push(/^https?:/.test(got ?? '') ? 'a web address' : got ? 'other words' : 'nothing')
      }
      throw new Error(`the typed words were never copied, but ${instead.join(', ')}`)
    })
    // Its own pages
    await copied(which, `${own}, a selection`, false, async () => {
      // (no click there: what's at that place can be a link)
      await p.goto(own)
      await p.bringToFront()
      await p.evaluate(() => getSelection().selectAllChildren(document.body))
      await p.keyboard.press(`${HELD}+C`)
    })
    await copied(which, `${passwords}, writeText`, untold, async () => {
      await p.goto(passwords)
      await p.bringToFront()
      return p.evaluate(() => navigator.clipboard.writeText('hunter22').then(() => 'copied', (e) => `refused: ${e}`))
    })
    if (browser === 'Firefox')
      // A made-up password saved there, and the page's own key for it
      await copied(which, `${passwords}, its Copy password`, false, async () => {
        await p.locator('create-login-button, .create-login-button, #create-login-button').first().click({ timeout: 3000 })
        // (its fields are in parts of the page's own making: typed as a person does, from one to the next)
        await sleep(500)
        for (const words of ['https://example.com', 'somebody', 'hunter22']) {
          await p.keyboard.type(words)
          await p.keyboard.press('Tab')
        }
        await p.keyboard.press('Enter')
        await sleep(1000)
        const names = await p.locator('button').evaluateAll((all) => all.map((b) => `${b.className}|${b.textContent.trim().slice(0, 20)}`))
        const key = p.getByRole('button', { name: /copy/i })
        await key.last().click({ timeout: 3000 }).catch(() => { throw new Error(`no such key among ${names.join('; ').slice(0, 300)}`) })
      })
    else
      // (what comes up instead may ask for the computer's own password: then that's what the row says)
      await copied(which, `${passwords}, its Copy password`, false, async () => {
        await p.locator('#addPasswordButton').click({ timeout: 3000 })
        await p.locator('#websiteInput input').fill('example.com', { timeout: 3000 })
        await p.locator('#usernameInput input').fill('somebody', { timeout: 3000 })
        await p.locator('#passwordInput input').fill('hunter22', { timeout: 3000 })
        await p.locator('#addButton').click({ timeout: 3000 })
        await p.locator('password-list-item').first().click({ timeout: 3000 })
        await p.locator('#copyPasswordButton').click({ timeout: 3000 })
      })
  } catch (e) {
    results.push({ ...which, error: String(e).split('\n')[0] })
  } finally {
    await within(10_000, context.close()).catch(() => {})
  }
}
// The Mac's own Safari has no driver here: a page that is one large Copy key, and the keys a person presses
if (mac) {
  const which = { browser: 'Safari', mode: 'normal' }
  const { x, y, w, h } = await sys.ask('room')
  const middle = () => sys.click({ x: x + w / 2, y: y + h / 2 })
  const show = (path) => {
    execFileSync('open', ['-a', 'Safari', `http://127.0.0.1:${port}${path}`])
    return sleep(3000)
  }
  await show('/')
  await copied(which, 'a selection', true, async () => {
    await middle()
    for (const key of ['a', 'c']) await pressed(key).then(() => sleep(250))
  })
  for (const [i, name] of Object.keys(KEYS).entries())
    await copied(which, `Copy key, ${name}`, true, async () => {
      await show(`/one/${i}`)
      await middle()
    })
  await copied(which, 'address bar, the address', true, async () => {
    for (const key of ['l', 'a', 'c']) await pressed(key).then(() => sleep(250))
  })
}
server.close()

/** Does it go across as Ithmo is now? */
const went = (r) => r.ithmo?.startsWith('contents')
writeFileSync('browser-markers.json', JSON.stringify(results, null, 2))
const wrong = results.filter((r) => !r.error && r.goes !== undefined && went(r) !== r.goes)
const failed = results.filter((r) => r.error && !cant(r))
for (const r of results) {
  const marks = (r.formats ?? []).filter((f) => PRIVATE.includes(f))
  const said = r.error ? `${cant(r) ? `can’t be tried here (${cant(r).why}):` : 'NOT TRIED:'} ${r.error}` : `page ${(r.page ?? 'none').padEnd(18)} ${wrong.includes(r) ? 'WRONG ' : ''}Ithmo: ${r.ithmo} ${marks.length ? `(${marks.join(', ')})` : ''}${r.title?.startsWith('not before') ? ` [${r.title}]` : ''}`
  console.log(`${r.browser.padEnd(8)} ${r.mode.padEnd(10)} ${(r.method ?? '').padEnd(52)} ${said}`)
}
const tried = results.filter((r) => !r.error).length
console.log(`${results.length} ways of copying: ${tried} tried, ${wrong.length} of them go or stay as they shouldn’t; ${results.length - tried - failed.length} can’t be tried here, ${failed.length} should have been`)
process.exit(wrong.length || failed.length ? 1 : 0)
