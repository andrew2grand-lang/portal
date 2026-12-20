// Mission 10 §13.7: the pictures the fresh-eyes reviewers get, and nothing else:
// every screen this mission changed, in light and dark, on the Mac and the Windows
// skin at the default size, plus a frame sequence of one screen change (what the
// owner's glitch frames showed). Named plainly so a reader who has never seen
// the app can tell what each shows.
//
// Usage: node scripts/with-dev-server.mjs scripts/review-shots.mjs <outdir> [--engine=chrome]
import { chromium, webkit } from 'playwright'
import { mkdirSync } from 'node:fs'

const arg = (name, fallback) => process.argv.find((a) => a.startsWith(`--${name}=`))?.slice(name.length + 3) ?? fallback
const out = process.argv.slice(2).find((a) => !a.startsWith('--')) ?? 'review'
const base = process.env.PORTAL_URL ?? 'http://localhost:5180/'
const engine = arg('engine', 'chromium')
mkdirSync(out, { recursive: true })

const tab = (p, name) => p.getByRole('tab', { name, exact: true }).or(p.getByRole('button', { name, exact: true })).first().click()
const press = (p, name) => p.getByRole('button', { name, exact: true }).first().click()
const settle = (p, ms = 1100) => p.waitForTimeout(ms)
const addFiles = (p) => p.getByRole('button', { name: 'Add files', exact: true }).first().click()

// [file name, scenario, extra query, what to do before the picture]
const STATES = [
  ['01-send-with-two-computers-and-a-first-tip', 'online', '&devices=2', async (p) => settle(p, 1900)],
  ['02-clipboard-with-the-sync-switch', 'online', '&devices=2', async (p) => { await tab(p, 'Clipboard'); await settle(p, 1900) }],
  ['03-clipboard-sync-choose-computers', 'online', '&devices=2', async (p) => { await p.getByRole('button', { name: /Clipboard sync/ }).first().click(); await settle(p, 600) }],
  ['04-shelf-with-items', 'online', '&devices=2&shelf=1', async (p) => { await tab(p, 'Shelf'); await settle(p, 1900) }],
  ['05-shelf-first-press-turns-the-x-into-remove', 'online', '&devices=2&shelf=1', async (p) => { await tab(p, 'Shelf'); await settle(p, 1500); await p.getByRole('button', { name: /^Remove this item$/ }).nth(1).click(); await settle(p, 400) }],
  ['06-sending-a-file-with-the-speed-note', 'sending', '&devices=2', async (p) => { await settle(p, 1500); await p.getByRole('button', { name: 'About this speed' }).first().click(); await settle(p, 400) }],
  ['07-paused-because-the-other-computer-dropped', 'paused-in', '&devices=2', async (p) => settle(p, 1500)],
  ['08-received-files-done-screen', 'done-in', '&devices=2', async (p) => settle(p, 1800)],
  ['09-searching-no-computer-found-yet', 'unreachable', '&devices=2', async (p) => settle(p, 1500)],
  ['10-settings-general-updates-first', 'online', '&devices=2', async (p) => { await press(p, 'Settings'); await settle(p, 1200) }],
  ['11-help-topics-with-two-questions-open', 'online', '&devices=2', async (p) => { await press(p, 'Settings'); await settle(p, 600); await press(p, 'Help'); await settle(p, 700); await p.getByRole('button', { name: 'How do I pair my other computer?' }).click(); await p.getByRole('button', { name: 'Why is it slow?' }).click(); await settle(p, 300) }],
  ['12-welcome-on-a-new-install', 'first-run', '', async (p) => settle(p, 1500)],
  ['13-send-screen-at-the-smallest-window', 'online', '&devices=2', async (p) => { await p.setViewportSize({ width: 420, height: 560 }); await settle(p, 1200) }],
  ['14-ready-to-send-six-items-as-a-grid', 'online', '&devices=2&pick=mixed', async (p) => { await addFiles(p); await settle(p, 1800) }],
  ['15-ready-to-send-at-the-smallest-window', 'online', '&devices=2&pick=mixed', async (p) => { await p.setViewportSize({ width: 420, height: 560 }); await addFiles(p); await settle(p, 1800) }],
  ['16-ready-to-send-one-photo', 'online', '&devices=2&pick=one', async (p) => { await addFiles(p); await settle(p, 1800) }],
  ['17-ready-to-send-the-only-computer-is-asleep', 'offline', '&pick=few', async (p) => { await addFiles(p); await settle(p, 1800) }],
  ['18-ready-to-send-one-of-two-is-asleep', 'offline', '&devices=2&pick=few', async (p) => { await addFiles(p); await settle(p, 1800) }],
  ['19-send-screen-one-of-two-is-asleep', 'offline', '&devices=2', async (p) => settle(p, 1500)],
]

const launcher = engine === 'webkit' ? webkit : chromium
const channel = engine === 'msedge' || engine === 'chrome' ? engine : undefined
const browser = await launcher.launch({ channel })
for (const os of ['mac', 'win']) {
  for (const theme of ['light', 'dark']) {
    for (const [name, scenario, extra, act] of STATES) {
      const page = await browser.newPage({ viewport: { width: 552, height: 780 }, colorScheme: theme })
      await page.goto(`${base}?mock=${scenario}&os=${os}${extra}`)
      await page.waitForTimeout(900)
      await act(page).catch((e) => console.log(`- ${name} ${os} ${theme}: ${String(e.message).split('\n')[0]}`))
      await page.screenshot({ path: `${out}/${name}__${os}-${theme}.png` })
      await page.close()
    }
  }
}
// A screen change in six frames (Send → Clipboard), light and dark: what the owner's frames showed
for (const [os, theme] of [['mac', 'light'], ['win', 'dark']]) {
  const page = await browser.newPage({ viewport: { width: 552, height: 780 }, colorScheme: theme })
  await page.goto(`${base}?mock=paused-in&os=${os}&devices=2`)
  await page.waitForTimeout(1500)
  await page.evaluate(() => { document.documentElement.dataset.frameTest = '1' })
  const click = tab(page, 'Clipboard')
  for (const [i, ms] of [30, 60, 90, 150, 250, 450].entries()) {
    if (i === 0) await click
    await page.waitForTimeout(i === 0 ? ms : ms - [30, 60, 90, 150, 250, 450][i - 1])
    await page.screenshot({ path: `${out}/20-changing-screens-frame-${i + 1}-after-${ms}ms__${os}-${theme}.png` })
  }
  await page.close()
}
await browser.close()
console.log('pictures in', out)
