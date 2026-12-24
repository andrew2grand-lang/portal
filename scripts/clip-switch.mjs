// Mission 10 §3.1, checked in the real window (mock core): the clipboard switch on every
// tab says who it goes to ("with Desk PC" / "with 2 computers" / "Choose computers" /
// "Off"), is the master on/off without touching anyone's own choice, opens the
// per-computer choice from its label (so a clipboard can go to one computer, some, or all),
// is grey with nobody chosen and opens the choice then, greys someone else's computer, stays in sync
// with the Clipboard screen's own line, works from the keyboard, and is hidden when
// nothing is paired.
//
// Usage: node scripts/with-dev-server.mjs scripts/clip-switch.mjs [--engine=chrome]
import { chromium, webkit } from 'playwright'

const arg = (name, fallback) => process.argv.find((a) => a.startsWith(`--${name}=`))?.slice(name.length + 3) ?? fallback
const base = process.env.PORTAL_URL ?? 'http://localhost:5180/'
const engine = arg('engine', 'chromium')
const launcher = engine === 'webkit' ? webkit : chromium
const channel = engine === 'msedge' || engine === 'chrome' ? engine : undefined
const browser = await launcher.launch({ channel })
console.log(`engine: ${engine} ${browser.version()}`)

let bad = 0
const ok = (cond, what) => {
  if (!cond) bad++
  console.log(`${cond ? '✓' : '✗'} ${what}`)
}
const settle = (p, ms = 500) => p.waitForTimeout(ms)
const master = (p) => p.getByRole('switch', { name: 'Clipboard sync', exact: true })
const label = (p) => p.getByRole('button', { name: /^Clipboard sync/ })
const popover = (p) => p.getByRole('dialog', { name: 'Share your clipboard with' })
/** Green (on), or grey */
const green = async (p) => (await master(p).getAttribute('aria-checked')) === 'true'
const second = async (p) => (await label(p).locator('[class*="_sub_"]').innerText()).trim()
const tab = (p, name) => p.getByRole('tab', { name, exact: true }).or(p.getByRole('button', { name, exact: true })).first().click()

for (const os of ['mac', 'win']) {
  const page = await browser.newPage({ viewport: { width: 552, height: 780 } })
  await page.goto(`${base}?mock=online&os=${os}&devices=3&theirs=1`)
  await master(page).waitFor({ timeout: 8000 })
  await settle(page, 1200)
  const tag = `${os}:`

  // on every tab
  for (const t of ['Send', 'Clipboard', 'Shelf']) {
    await tab(page, t)
    await settle(page)
    ok(await master(page).isVisible(), `${tag} the switch is on the ${t} tab`)
  }
  await tab(page, 'Send')

  // the label opens the per-computer choice; the choice lists every paired computer, theirs greyed
  await label(page).click()
  await popover(page).waitFor({ timeout: 4000 })
  const rows = popover(page).locator('li')
  ok((await rows.count()) === 3, `${tag} the choice lists the three paired computers`)
  const greyed = popover(page).locator('li[data-off]')
  ok((await greyed.count()) === 1 && /Someone else’s: send by hand only/.test(await greyed.innerText()), `${tag} someone else's computer is greyed with "Someone else’s: send by hand only"`)
  ok(await greyed.getByRole('switch').isDisabled(), `${tag} …and its switch can't be turned on`)
  const mine = popover(page).locator('li:not([data-off])').getByRole('switch')
  ok((await mine.count()) === 2, `${tag} one switch per computer of the owner's`)

  // one, some, all, none: the words under the label follow
  for (const i of [0, 1]) if ((await mine.nth(i).getAttribute('aria-checked')) === 'true') await mine.nth(i).click()
  await settle(page, 300)
  ok((await second(page)) === 'Choose computers', `${tag} nobody chosen → "Choose computers" (was ${JSON.stringify(await second(page))})`)
  ok(!(await green(page)), `${tag} …and the switch is grey, not green`)
  await mine.nth(0).click()
  await settle(page, 300)
  const one = await second(page)
  ok(/^with .+/.test(one) && !/computers$/.test(one), `${tag} one computer → "${one}"`)
  ok(await green(page), `${tag} …and the switch is green`)
  await mine.nth(1).click()
  await settle(page, 300)
  ok((await second(page)) === 'with 2 computers', `${tag} two computers → "with 2 computers" (was ${JSON.stringify(await second(page))})`)

  // the Clipboard screen's own line stays in step
  await page.keyboard.press('Escape')
  await tab(page, 'Clipboard')
  await settle(page, 900)
  const line = (await page.locator('[class*="_syncWords_"]').first().innerText()).trim()
  ok(/2 computers/.test(line), `${tag} the Clipboard screen's line agrees: "${line}"`)

  // the master off: "Off"; it changes nobody's own choice; on again brings the same words back
  await master(page).click()
  await settle(page, 400)
  ok((await second(page)) === 'Off' && (await master(page).getAttribute('aria-checked')) === 'false', `${tag} the master off → "Off"`)
  await master(page).click()
  await settle(page, 400)
  ok((await second(page)) === 'with 2 computers', `${tag} on again → the same two computers, none re-chosen (was ${JSON.stringify(await second(page))})`)

  // with nobody chosen a press opens the choice, and it's green once somebody is chosen
  await label(page).click()
  await popover(page).waitFor()
  for (const i of [0, 1]) if ((await mine.nth(i).getAttribute('aria-checked')) === 'true') await mine.nth(i).click()
  await page.keyboard.press('Escape')
  await settle(page, 300)
  await master(page).click()
  await popover(page).waitFor({ timeout: 4000 }).then(
    () => ok(true, `${tag} a press with nobody chosen opens the choice`),
    () => ok(false, `${tag} a press with nobody chosen opens the choice`),
  )
  ok(!(await green(page)), `${tag} …and it stays grey until somebody is chosen`)
  await mine.nth(0).click()
  await settle(page, 300)
  ok(await green(page), `${tag} …then it's green`)
  await page.keyboard.press('Escape')

  // keyboard: Tab reaches the label and the switch; Space flips the switch; Enter on the label opens the choice
  await label(page).focus()
  await page.keyboard.press('Enter')
  ok(await popover(page).isVisible().catch(() => false), `${tag} Enter on the label opens the choice`)
  await page.keyboard.press('Escape')
  await master(page).focus()
  const before = await master(page).getAttribute('aria-checked')
  await page.keyboard.press('Space')
  await settle(page, 300)
  ok((await master(page).getAttribute('aria-checked')) !== before, `${tag} Space flips the switch`)
  await page.close()
}

// nothing paired: no switch
const bare = await browser.newPage({ viewport: { width: 552, height: 780 } })
await bare.goto(`${base}?mock=searching&os=mac`)
await settle(bare, 1500)
ok((await master(bare).count()) === 0, `nothing paired: the switch is hidden`)
await bare.close()

await browser.close()
console.log(bad ? `\n${bad} failed` : '\n§3.1 behaves as the brief says')
process.exit(bad ? 1 : 0)
