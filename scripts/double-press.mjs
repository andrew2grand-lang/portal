// A press counts once (Mission 11 §13). What a key stands for can change under the finger: a question comes in
// its place, the next offer takes the first one's. So, in the browser preview, on both skins:
//   - the small window: Return pressed twice, or held, accepts the first offer and not the next one unread;
//     and its keys are heard from the moment it shows something;
//   - the Shelf's ×, by a double click or a held Return: red, and nothing is removed;
//   - "Clear transfer history": a double click asks, and clears nothing;
//   - History's "Clear all" (Mission 12, item 41): the first press turns it red and keeps everything, the second one
//     empties the list; a press elsewhere, Esc or 3 seconds turn it back;
//   - Send, pressed again before the core has answered: everything goes once;
//   - a file dropped on the Shelf while a send is under way: the window shows the send it joins.
//
// Usage: node scripts/with-dev-server.mjs scripts/double-press.mjs [--engine=chrome|webkit|msedge] [--only=words]
import { chromium, webkit } from 'playwright'

const arg = (name, fallback) => process.argv.find((a) => a.startsWith(`--${name}=`))?.slice(name.length + 3) ?? fallback
const base = process.env.PORTAL_URL ?? 'http://localhost:5180/'
const engine = arg('engine', 'chromium')
const only = arg('only', '')
const browser = await (engine === 'webkit' ? webkit : chromium).launch({ channel: engine === 'msedge' || engine === 'chrome' ? engine : undefined })
console.log(`engine: ${engine} ${browser.version()}`)

const key = (page, name) => page.getByRole('button', { name, exact: true }).first()
/** The commands the core was given since then, of this kind */
const told = (page, cmd) => page.evaluate((cmd) => window.__mock.calls.filter((c) => c.cmd === cmd).map((c) => JSON.stringify(c.args)), cmd)
const PAUSE = 450

const CASES = [
  ['Return twice in the small window answers one offer', 'many-offers&view=accept', async (page, no) => {
    await page.getByText(/^1 of 2/).waitFor()
    await page.waitForTimeout(PAUSE)
    await page.keyboard.press('Enter')
    await page.getByText(/^1 of 2/).waitFor({ state: 'detached' })
    await page.keyboard.press('Enter')
    await page.waitForTimeout(150)
    if ((await told(page, 'portal_accept')).length !== 1) return no('the second one was accepted before anybody could read it')
    await page.waitForTimeout(PAUSE)
    await page.keyboard.press('Enter')
    await page.waitForTimeout(150)
    if ((await told(page, 'portal_accept')).length !== 2) no('a while later Return doesn’t accept it')
  }],
  ['…and so does a Return that’s held down', 'many-offers&view=accept', async (page, no) => {
    await page.getByText(/^1 of 2/).waitFor()
    await page.waitForTimeout(PAUSE)
    await page.keyboard.down('Enter')
    for (let i = 0; i < 12; i++) {
      await page.waitForTimeout(60)
      await page.keyboard.down('Enter')
    }
    await page.keyboard.up('Enter')
    if ((await told(page, 'portal_accept')).length !== 1) no(`${(await told(page, 'portal_accept')).length} were accepted`)
  }],
  ['Esc in the very moment the small window has its keys', 'offer-in&view=accept&still=1', async (page, no) => {
    await page.addInitScript(() => {
      new MutationObserver((_, seen) => {
        if (![...document.querySelectorAll('button')].some((b) => b.textContent.startsWith('Accept'))) return
        seen.disconnect()
        window.__pressed = true
        ;(document.activeElement ?? document.body).dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }))
      }).observe(document, { childList: true, subtree: true })
    })
    await page.reload()
    await page.waitForFunction(() => window.__pressed)
    await page.waitForTimeout(150)
    if ((await told(page, 'portal_decline')).length !== 1) no('nobody hears it')
  }],
  ['the Shelf’s ×', 'online&shelf=1', async (page, no) => {
    await key(page, 'Shelf').click()
    const rows = page.locator('ul[aria-label="Shelf"] > li')
    await rows.first().waitFor()
    const count = await rows.count()
    await key(page, 'Remove this item').dblclick()
    await key(page, 'Remove this item: press again').waitFor({ timeout: 1000 }).catch(() => no('a double click doesn’t leave it red'))
    if ((await rows.count()) !== count) return no('a double click removes it')
    await page.keyboard.press('Escape')
    await key(page, 'Remove this item').focus()
    await page.keyboard.down('Enter')
    for (let i = 0; i < 12; i++) {
      await page.waitForTimeout(60)
      await page.keyboard.down('Enter')
    }
    await page.keyboard.up('Enter')
    if ((await rows.count()) !== count) return no('a held Return removes it')
    await page.waitForTimeout(PAUSE)
    await key(page, 'Remove this item: press again').click()
    await page.waitForFunction((n) => document.querySelectorAll('ul[aria-label="Shelf"] > li').length === n, count - 1, { timeout: 2000 }).catch(() => no('and a real second press doesn’t'))
  }],
  ['Clear transfer history', 'online', async (page, no) => {
    await key(page, 'Settings').click()
    await key(page, 'Advanced').click()
    const clear = page.getByRole('button', { name: /^Clear transfer history/ })
    await clear.scrollIntoViewIfNeeded()
    const { x, y, width, height } = await clear.boundingBox()
    // (where the key was that asks, the one that clears it is now)
    for (const part of [0.15, 0.5, 0.85]) {
      await page.mouse.dblclick(x + width * part, y + height / 2)
      await page.waitForTimeout(100)
      if ((await told(page, 'portal_clear_history')).length) return no('a double click clears it')
      if (await key(page, 'Keep').count()) await key(page, 'Keep').click()
    }
  }],
  ['History’s Clear all', 'online', async (page, no) => {
    await key(page, 'History').click()
    const rows = page.locator('[data-stage-view="history"] li')
    await rows.first().waitFor()
    const count = await rows.count()
    const [clear, red] = [key(page, 'Clear all'), key(page, 'Clear all: press again')]
    const [a, b] = [await clear.boundingBox(), await page.locator('[data-stage-view="history"]').getByRole('button', { name: 'Close', exact: true }).boundingBox()]
    const apart = Math.round(b.x - a.x - a.width)
    if (apart !== 8) no(`it’s ${apart} px from the ×, not 8`)
    const keeps = async (what) => {
      if ((await rows.count()) !== count || (await told(page, 'portal_history_remove')).length) no(`${what} clears it`)
    }
    const back = async (what) => {
      await clear.waitFor({ timeout: 1000 }).catch(() => no(`${what} doesn’t turn it back`))
      await keeps(what)
    }
    const before = await clear.boundingBox()
    await clear.dblclick()
    if (!(await red.waitFor({ timeout: 1000 }).then(() => true, () => false))) return no('a double click doesn’t leave it red')
    await keeps('a double click')
    const after = await red.boundingBox()
    if (Math.abs(after.width - before.width) > 1 || Math.abs(after.x - before.x) > 1) no(`it changes its size: ${before.width} before, ${after.width} red`)
    await page.keyboard.press('Escape')
    await back('Esc')
    await clear.click()
    await red.waitFor()
    await page.getByRole('heading', { name: 'History' }).click()
    await back('a press elsewhere')
    await clear.click()
    await red.waitFor()
    await page.waitForTimeout(2300)
    if (!(await red.count())) no('it turns back before 3 seconds')
    await page.waitForTimeout(900)
    await back('waiting 3 seconds')
    await clear.click()
    await page.waitForTimeout(PAUSE)
    await red.click()
    await page.getByText('Nothing in History.').waitFor({ timeout: 2000 }).catch(() => no('and a real second press doesn’t clear it'))
    if (await key(page, 'Undo').count()) no('there’s still an Undo')
    // (the key goes with the list: the keyboard is on the title, not nowhere)
    const at = await page.evaluate(() => document.activeElement?.textContent)
    if (at !== 'History') no(`the keyboard is on “${at?.slice(0, 40)}”`)
  }],
  ['Send, before the core has answered', 'online&pick=mixed', async (page, no) => {
    await key(page, 'Add files').click()
    const send = page.getByRole('button', { name: /^Send to/ }).last()
    await send.waitFor()
    await page.waitForTimeout(400)
    await page.evaluate(() => (window.__mock.slow = 800))
    await send.click()
    await page.waitForTimeout(PAUSE)
    await send.click({ timeout: 1000 }).catch(() => {}) // (it may be greyed by then)
    await page.waitForTimeout(1200)
    const sends = await told(page, 'portal_send')
    if (sends.length !== 1) no(`it went ${sends.length} times`)
  }],
  ['a drop on the Shelf while a send is under way', 'sending&shelf=1&still=1', async (page, no) => {
    await key(page, 'Shelf').click()
    await page.getByRole('textbox', { name: 'Text to keep' }).waitFor()
    await page.evaluate(() => window.__mock.dropFiles(['leaflet.pdf']))
    await page.getByRole('heading', { name: /^Sending to/ }).waitFor({ timeout: 2000 }).catch(() => no('the window says nothing of the send it joined'))
  }],
]

const problems = []
let checked = 0
for (const os of ['mac', 'win']) {
  for (const [name, query, run] of CASES) {
    if (!name.includes(only)) continue
    checked++
    const small = query.includes('view=accept')
    const page = await browser.newPage({ viewport: small ? { width: 440, height: 560 } : { width: 552, height: 780 } })
    await page.addInitScript(() => localStorage.setItem('ithmo.tips.seen', '["send","clipboard","shelf"]'))
    try {
      await page.goto(`${base}?mock=${query}&os=${os}`, { timeout: 60_000 })
      await page.waitForFunction(() => window.__mock)
      await page.evaluate(() => (window.__mock.calls = []))
      await page.waitForTimeout(500)
      await run(page, (why) => problems.push(`${os}: ${name}: ${why}`))
    } catch (e) {
      problems.push(`${os}: ${name}: couldn’t go on: ${String(e.message ?? e).split('\n')[0]}`)
    }
    await page.close()
  }
}
await browser.close()
for (const p of problems) console.log(`✗ ${p}`)
console.log(problems.length ? `\n${problems.length} of ${checked} cases failed` : `all ${checked} cases hold`)
process.exit(problems.length ? 1 : 0)
