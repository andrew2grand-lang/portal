/* What was sent and received: Recent on the Send screen, and History. */
import { existsSync, unlinkSync } from 'node:fs'
import { until } from '../lib/wait.mjs'
import { list, quickly } from './common.mjs'
import { roomy } from './window.mjs'

export const recent = (t) => roomy(t, () => onSend(t))

async function onSend(t) {
  const { page, check, studio, files } = t
  const kept = () => page.invoke('portal_history')
  /** How many it shows is the window's height (two, or up to five): their names, from the top */
  const rows = async () => (await page.keys()).flatMap((k) => /^Remove (.+) from Recent$/.exec(k.name)?.[1] ?? [])
  /** Only this one goes, no older one comes up in its place, and all of them stay in History */
  const goes = async (what, want) => {
    const [before, { length }] = [await rows(), await kept()]
    await page.press(want, 'it’s gone from here, and still in History', async () => String(await rows()) === String(before.filter((r) => r !== what)) && (await kept()).length === length)
  }
  const cross = (what) => goes(what, { name: `Remove ${what} from Recent` })

  await check('Recent: × takes one off the Send screen; the others stay, and all stay in History', async () => {
    await quickly(t, studio, ...['first.txt', 'second.txt', 'third.txt', 'fourth.txt'].map((name) => files.file(name)))
    await quickly(t, studio, ...['one of them.txt', 'two of them.txt', 'three of them.txt'].map((name) => files.file(name)), files.folder('Fourth', { 'a.txt': 10 }))
    await cross('4 files')
    await cross('4 items')
  })
  await check('Recent: one file, with × and with the right mouse button', async () => {
    await quickly(t, studio, files.file('fifth.txt'))
    await quickly(t, studio, files.file('sixth.txt'))
    await cross('fifth.txt')
    await page.menu('sixth.txt')
    await goes('sixth.txt', { name: 'Remove', role: 'menuitem' })
  })
  await check('Recent: See all opens History', async () => {
    await quickly(t, studio, files.file('seventh.txt'))
    await page.press('See all', 'History opens, with this one', async () => (await page.on('History')) && page.says('seventh.txt'))
  })
  await t.home()
  await check('A file on the send list that’s gone: it says so; OK', async () => {
    const path = files.file('vanished.txt')
    await list(t, path)
    unlinkSync(path)
    // (Mission 12 §37: what to do about it, too)
    await page.press({ name: `Send to ${studio.name}` }, 'it says that nothing was sent, and why', async () => (await page.on('Nothing was sent')) && page.says('It was moved or deleted. Put it back, or choose it again.'))
    await page.press({ name: 'OK', place: 'Nothing was sent' }, 'back to the Send screen', () => page.on(`Send to ${studio.name}`))
  })
  await t.home()
}

export async function history(t) {
  const { page, check, studio, files, received } = t
  const kept = () => page.invoke('portal_history')
  const off = (what) => ({ name: `Remove ${what} from history` })
  const names = (e) => e.items.map((i) => i.name).join(', ')

  await check('History: its key at the foot opens and closes it', async () => {
    const key = { name: 'History', place: 'Window' }
    await page.press(key, 'it opens', () => page.on('History'))
    await page.press(key, 'it closes', () => page.on(`Send to ${studio.name}`))
    await page.press(key, 'it opens', () => page.on('History'))
    await page.press({ name: 'Close', place: 'History' }, 'it closes', () => page.on(`Send to ${studio.name}`))
    await page.press(key, 'it opens', () => page.on('History'))
  })
  await check('History: × and the right mouse button take one off; the files stay', async () => {
    const before = await kept()
    await page.press({ ...off('seventh.txt'), nth: 0 }, 'only this one is gone', async () => {
      const now = await kept()
      return now.length === before.length - 1 && !now.some((e) => names(e) === 'seventh.txt')
    })
    await page.menu('sixth.txt')
    await page.press({ name: 'Remove from history', role: 'menuitem' }, 'only this one is gone', async () => {
      const now = await kept()
      return now.length === before.length - 2 && !now.some((e) => names(e) === 'sixth.txt')
    })
    for (const what of ['4 files', '4 items']) {
      const { length } = await kept()
      await page.press({ ...off(what), nth: 0 }, 'only this one is gone', async () => (await kept()).length === length - 1)
    }
    if (!existsSync(files.root) || !existsSync(received)) throw new Error('files went with it')
  })
  // Mission 12, item 41: as the Shelf's Remove, and no Undo
  await check('History: Clear all asks with a red key; Esc and 3 seconds turn it back, a second press empties the list', async () => {
    const before = (await kept()).length
    const [clear, red] = [{ name: 'Clear all', place: 'History' }, { name: 'Clear all: press again', place: 'History' }]
    const all = async () => (await kept()).length === before && !(await page.has(red)) && page.has(clear)
    await page.press(clear, 'it’s red, and everything is there', async () => (await page.has(red)) && (await kept()).length === before)
    await page.key('Escape')
    await until('Esc turns it back', all)
    await page.press(clear, 'it’s red again', () => page.has(red))
    await until('after 3 seconds it’s back by itself', all, 6000)
    await page.press(clear, 'it’s red once more', () => page.has(red))
    await page.press(red, 'nothing is left', async () => (await kept()).length === 0 && page.says('Nothing in History.'))
    if (await page.has('Undo')) throw new Error('there’s still an Undo')
  })
  await t.home()
}
