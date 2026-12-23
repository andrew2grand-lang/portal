/* What happens beside the big window: the small one that asks about files while the big one is
   closed, and the lines of the menu beside the clock.

   The small window closes itself once it's answered, so what came of a press is looked up in the
   files and on the other computer, never on its own page. */
import { existsSync } from 'node:fs'
import { join } from 'node:path'
import { mac, win } from '../lib/app.mjs'
import { sleep, until } from '../lib/wait.mjs'
import { closeWindow } from './window.mjs'

const SMALL = 'accept'

export async function small(t) {
  const { page, check, studio, files, system } = t
  if (!win && !mac) return
  const on = (name, role) => ({ name, role, place: new RegExp(`^Small window “accept”, ${studio.name} wants to send you `) })
  const here = (name) => existsSync(join(t.received, name))
  const declined = () => studio.event('transfer', (x) => x.phase === 'declined', 5000)
  const gone = () => until('the small window is closed', async () => !(await page.driver.enter(SMALL)), 10_000).finally(() => page.driver.enter('main'))

  /** Files are offered while the big window is closed (and may not come forward by itself), then `how` */
  const asked = async (how, name) => {
    await t.show()
    await closeWindow(t)
    await studio.send(files.file(name))
    await until('they’re offered', async () => (await t.transfer(studio))?.phase === 'offered')
    await sleep(800)
    if (await t.shown()) throw new Error('the big window came forward, although that’s turned off')
    await how()
  }

  await page.invoke('portal_save_settings', { patch: { bringForward: false } })
  await check('Files are offered, the window is closed, Ithmo is started again: a small window asks; Accept', async () => {
    await asked(() => t.again(), 'small and taken.txt')
    await page.inside(SMALL, () => page.press(on('Accept'), 'the files arrive', () => here('small and taken.txt'), { ms: 15_000 }))
    await gone()
    if (await t.shown()) throw new Error('the big window opened, too')
  })
  await check('The small window: Decline', async () => {
    await asked(() => t.again(), 'small and not taken.txt')
    await page.inside(SMALL, () => page.press(on('Decline'), 'nothing comes, and the other computer is told', declined))
    await gone()
    if (here('small and not taken.txt')) throw new Error('it’s here all the same')
  })
  await check('The small window: always accept from this computer, on and off; Enter accepts', async () => {
    await asked(() => t.again(), 'small and entered.txt')
    await page.inside(SMALL, async () => {
      const always = on(`Always accept from ${studio.name}`, 'switch')
      for (const [is, words] of [
        ['always', 'its files come without a question from now on'],
        ['ask', 'its files are asked about again'],
      ])
        await page.press(always, words, async () => (await t.peer(studio)).incoming === is)
      await page.exec('document.activeElement?.blur()')
      await page.key('Enter')
    })
    await until('Enter takes them', () => here('small and entered.txt'), 15_000)
    await gone()
  })
  await check('The small window: Esc declines', async () => {
    await asked(() => t.again(), 'small and escaped.txt')
    await page.inside(SMALL, async () => {
      await page.find(on('Accept'))
      await page.key('Escape')
    })
    await declined()
    await gone()
  })
  for (const [how, opens] of [
    ['Review incoming files, beside the clock', () => system.tray('Review incoming files (1)')],
    ...(win ? [['a click on the icon beside the clock', () => system.tray()]] : []),
  ])
    await check(`The small window opens with ${how}, too`, async () => {
      await asked(opens, 'small and reviewed.txt')
      await page.inside(SMALL, () => page.press(on('Decline'), 'nothing comes, and the other computer is told', declined))
      await gone()
    })
  await page.invoke('portal_save_settings', { patch: { bringForward: true } })
  await t.home()
}

// Ithmo's own pop-up (Mission 11 §7) comes here, with another program in front. Its page is one more
// of Ithmo's windows: `page.inside(<its label>, …)`, as above.

/** The menu beside the clock: what isn't about the window. (A pairing request's line: several.mjs) */
export async function menu(t) {
  const { page, check, system } = t
  if (!system.tray) return
  const paused = async () => (await page.me()).clipboardPaused
  await check('Beside the clock: Pause clipboard sync for an hour, until Ithmo restarts, and Resume', async () => {
    for (const [line, is] of [
      ['For 1 hour', (at) => Math.abs(at - Date.now() - 3_600_000) < 60_000],
      ['Until Ithmo restarts', (at) => at === 0],
    ]) {
      await system.tray('Pause clipboard sync', line)
      await until(`it’s paused: ${line}`, async () => is(await paused()))
      await system.tray('Resume clipboard sync')
      await until('what’s copied goes again', async () => (await paused()) === null)
    }
  })
}
