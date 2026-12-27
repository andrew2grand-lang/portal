// Clipboard's Recent (Mission 12, item 28), pressed as a person does: a row opens where it stands, one at
// a time; its keys never open it; and the bookmark says whether it's on the Shelf, for as long as it is.
//
// Usage: node scripts/with-dev-server.mjs scripts/clip-recent.mjs [--engine=chromium|webkit|msedge|chrome]
import { chromium, webkit } from 'playwright'

const arg = (name, fallback) => process.argv.find((a) => a.startsWith(`--${name}=`))?.slice(name.length + 3) ?? fallback
const base = process.env.PORTAL_URL ?? 'http://localhost:5180/'
const engine = arg('engine', 'chromium')
const browser = await (engine === 'webkit' ? webkit : chromium).launch({ channel: engine === 'msedge' || engine === 'chrome' ? engine : undefined })
const problems = []
const check = (what, is, wanted) => {
  const ok = JSON.stringify(is) === JSON.stringify(wanted)
  if (!ok) problems.push(`${what}: ${JSON.stringify(is)}, not ${JSON.stringify(wanted)}`)
  console.log(`${ok ? 'ok  ' : 'FAIL'}  ${what}${ok ? '' : `: ${JSON.stringify(is)}, not ${JSON.stringify(wanted)}`}`)
}

const page = await browser.newPage({ viewport: { width: 552, height: 780 } })
page.on('pageerror', (e) => problems.push(`the page broke: ${e}`))
await page.addInitScript(() => localStorage.setItem('ithmo.tips.seen', JSON.stringify(['send', 'clipboard', 'shelf'])))
const show = async () => {
  await page.goto(`${base}?mock=online&clip=mixed&os=win&still=1`)
  await page.getByRole('button', { name: 'Clipboard', exact: true }).first().click()
  await page.getByRole('heading', { name: 'Copy here, paste there' }).waitFor()
  await page.waitForTimeout(500)
}
const rows = page.locator('[aria-label="Recent"] li')
const row = (words) => rows.filter({ hasText: words }).first()
const [MEETING, PICTURE, FLAT, LONG] = ['Meeting moved', 'An image', 'Flat 3', 'Harbour walk']
const open = () => rows.evaluateAll((all) => all.flatMap((li, i) => (li.hasAttribute('data-open') ? [i] : [])))
const key = (words, name) => row(words).getByRole('button', { name, exact: true })
/** How the bookmark looks: `filled`, and how much of it is there without the pointer */
const bookmark = (words) =>
  row(words).evaluate((li) => {
    const at = li.querySelector('[data-kept], [class*="clipKeep"]')
    const [key, icon] = [at.querySelector('button'), at.querySelector('svg path')]
    return { kept: key.getAttribute('aria-pressed') === 'true', shows: Number(getComputedStyle(key).opacity), name: key.getAttribute('aria-label'), colour: getComputedStyle(icon).fill === 'none' ? getComputedStyle(icon).stroke : getComputedStyle(key.querySelector('svg')).color }
  })
const away = () => page.mouse.move(5, 5)

await show()
check('nothing is open at first', await open(), [])
await row(MEETING).click({ position: { x: 120, y: 34 } }) // (where it says "From Desk PC")
check('a press on a row opens it', await open(), [0])
check('…with all of its text, and its line breaks', await row(MEETING).locator('[class*="clipWhole"]').evaluate((el) => [el.textContent.split('\n').length, getComputedStyle(el).whiteSpace]), [3, 'pre-wrap'])
await row(FLAT).click({ position: { x: 90, y: 10 } })
check('another one opens, and the first one closes', await open(), [2])
await row(FLAT).click({ position: { x: 90, y: 10 } })
check('a second press closes it', await open(), [])
await row(PICTURE).click({ position: { x: 90, y: 10 } })
const picture = row(PICTURE).locator('img[class*="clipPicture"]')
await picture.waitFor()
check('a picture opens too, no higher than 300 and no wider than the row, as it is', await picture.evaluate((img) => {
  const [p, r] = [img.getBoundingClientRect(), img.closest('li').getBoundingClientRect()]
  return [p.height <= 300, p.width <= r.width, Math.abs(p.width / p.height - 1280 / 853) < 0.02]
}), [true, true, true])
check('its little one is all of it, and not a piece out of its middle', await row(PICTURE).locator('img[class*="clipThumb"]').evaluate((img) => getComputedStyle(img).objectFit), 'contain')
await row(LONG).click({ position: { x: 90, y: 10 } })
check('a long text scrolls in the row, which takes half of the card at most', await row(LONG).locator('[class*="clipWhole"]').evaluate((el) => {
  const card = el.closest('[data-stage-card]').getBoundingClientRect()
  return [el.scrollHeight > el.clientHeight, el.clientHeight <= card.height / 2 + 1, el.tabIndex]
}), [true, true, 0])

// The keyboard: Enter and Space on the row, and its keys never open it
await show()
await row(MEETING).locator('button[aria-expanded]').focus()
await page.keyboard.press('Enter')
await page.waitForTimeout(150)
check('Enter opens it', [await open(), await row(MEETING).locator('button[aria-expanded]').getAttribute('aria-expanded')], [[0], 'true'])
await page.keyboard.press('Space')
await page.waitForTimeout(150)
check('Space closes it', await open(), [])
await key(MEETING, 'Copy').click()
await page.waitForTimeout(200)
check('Copy never opens it', await open(), [])

// Some of the words marked: the keyboard closes and opens it all the same
await row(MEETING).locator('button[aria-expanded]').focus()
await page.keyboard.press('Enter')
await page.waitForTimeout(150)
await row(MEETING).locator('[class*="clipWhole"]').evaluate((el) => getSelection().setBaseAndExtent(el.firstChild, 0, el.firstChild, 7))
await page.keyboard.press('Enter')
await page.waitForTimeout(150)
check('with words marked in it, Enter still closes it', await open(), [])
// A very long text shows its beginning, and says so
await page.evaluate(() => {
  const at = window.__TAURI_INTERNALS__
  const ask = at.invoke
  at.invoke = (cmd, ...rest) => (cmd === 'portal_clip_read' ? Promise.resolve({ text: 'All of it. '.repeat(5957), picture: null, more: true }) : ask(cmd, ...rest))
})
await row(FLAT).click({ position: { x: 90, y: 10 } })
await page.waitForTimeout(200)
check('of a very long text it says that this is the beginning', [await open(), await row(FLAT).getByText('This is the beginning. Copy gives all of it.').isVisible()], [[2], true])
await show()

// The bookmark
await away()
await page.waitForTimeout(300)
const [text1, text2] = await page.evaluate(() => {
  const probe = document.body.appendChild(document.createElement('i'))
  const colour = (name) => ((probe.style.color = `var(${name})`), getComputedStyle(probe).color)
  const both = [colour('--text-1'), colour('--text-2')]
  probe.remove()
  return both
})
check('not on the Shelf: nothing without the pointer', await bookmark(MEETING).then((b) => [b.kept, b.shows, b.name]), [false, 0, 'Keep on Shelf'])
await row(MEETING).hover()
await page.waitForTimeout(300)
check('…an outline under it, in the second colour of the words', await bookmark(MEETING).then((b) => [b.shows, b.colour]), [1, text2])
await key(MEETING, 'Keep on Shelf').click()
await page.waitForTimeout(300)
check('kept: the keyboard is still on the same key', await page.evaluate(() => document.activeElement?.getAttribute('aria-label')), 'On the Shelf')
check('…and it didn’t open the row', await open(), [])
await away()
await page.waitForTimeout(300)
check('kept: filled in the colour of the words, and it stays without the pointer', await bookmark(MEETING), { kept: true, shows: 1, name: 'On the Shelf', colour: text1 })
await page.getByRole('button', { name: 'Send', exact: true }).first().click()
await page.waitForTimeout(600)
await page.getByRole('button', { name: 'Clipboard', exact: true }).first().click()
await page.waitForTimeout(600)
check('…also after another page', await bookmark(MEETING).then((b) => b.kept), true)
await page.waitForTimeout(500)
await key(MEETING, 'On the Shelf').click()
const red = row(MEETING).getByRole('button', { name: 'Remove this from the Shelf: press again' })
check('pressed again it’s the red Remove, and still on the Shelf', [await red.innerText(), await red.getAttribute('data-variant'), await page.evaluate(async () => (await window.__TAURI_INTERNALS__.invoke('portal_snapshot')).shelf.length)], ['Remove', 'remove', 1])
await page.keyboard.press('Escape')
await page.waitForTimeout(200)
check('Esc turns it back', await bookmark(MEETING).then((b) => [b.kept, b.name]), [true, 'On the Shelf'])
await page.waitForTimeout(500)
await key(MEETING, 'On the Shelf').click()
await page.waitForTimeout(500)
await red.click()
await page.waitForTimeout(300)
check('the second press takes it off the Shelf: an outline again', [await bookmark(MEETING).then((b) => b.kept), await page.evaluate(async () => (await window.__TAURI_INTERNALS__.invoke('portal_snapshot')).shelf.length)], [false, 0])
// (one press is one press)
await page.waitForTimeout(500)
await key(FLAT, 'Keep on Shelf').dblclick()
await page.waitForTimeout(300)
check('a double click keeps it, and asks nothing', await bookmark(FLAT).then((b) => [b.kept, b.name]), [true, 'On the Shelf'])
// Taken off on another computer
const gone = Date.now()
await page.evaluate(async () => {
  const { invoke } = window.__TAURI_INTERNALS__
  await invoke('portal_shelf_remove', { ids: null })
})
await page.waitForFunction(() => !document.querySelector('[aria-label="Recent"] [data-kept]'), null, { timeout: 3000 }).catch(() => problems.push('taken off elsewhere, it stays filled'))
check('taken off on another computer: an outline within a second', Date.now() - gone < 1000, true)

await browser.close()
if (problems.length) {
  console.log(`\n${problems.join('\n')}`)
  process.exit(1)
}
console.log('\nRecent opens, closes, keeps and lets go as it should')
