/* Report a problem (§11.2): one sheet over whatever screen is there, from wherever something can go
   wrong. What's saved is a text file, and the walk reads it: it says what happened, and nobody can
   tell from it whose computers these are or what they sent. */
import { readFileSync } from 'node:fs'
import { homedir, networkInterfaces } from 'node:os'
import { basename, dirname } from 'node:path'
import { win } from '../lib/app.mjs'
import { until } from '../lib/wait.mjs'
import { closesNote, SHOW, shown } from './common.mjs'

const sheet = (name, role) => ({ name, ...(role && { role }), place: '“Report a problem”' })
const saved = (name) => ({ name, place: '“Report saved”' })
const box = sheet('What happened?', 'field')
/** What's in the box; null when the sheet isn't there */
const written = (t) => t.page.exec('return document.querySelector("[data-sheet=report] textarea")?.value ?? null')

/** Its key, wherever it is: the sheet opens over the screen, with these words in it already */
export const opensReport = (t, key, words = '') =>
  t.page.press(key, 'the sheet for a report opens over the screen, and the keyboard is in it', async () => {
    const now = await written(t)
    if (now === null || !(words instanceof RegExp ? words.test(now) : now === words)) throw new Error(`in the box it says ${JSON.stringify(now)}`)
    return t.page.exec('return document.activeElement?.tagName === "TEXTAREA"')
  })
export const closesReport = (t, name = 'Cancel') => t.page.press(sheet(name), 'the sheet goes', async () => (await written(t)) === null)

/** Save report: it says what the file is called. (Without a name in the way: “Ithmo report 24 Dec.txt”) */
async function saves(t) {
  let name
  await t.page.press(sheet('Save report'), 'it says that it’s saved, and what the file is called', async () => {
    name = /“(Ithmo report \d+ \w+(?: \(\d+\))?\.txt)” is in Downloads\./.exec(await t.page.text())?.[1]
    return !!name && !!(await t.page.has(saved('Done')))
  }, { ms: 20_000 })
  return name
}

/** Save report, and Show: what the file says */
export async function savesReport(t) {
  const { page, system } = t
  const name = await saves(t)
  let path
  await page.press(saved(SHOW), 'the sheet goes, and the file manager shows the file', async () => {
    ;[path] = (await page.asked('plugin:opener|reveal_item_in_dir')).flatMap((a) => a.paths ?? [a.path])
    if (!path) throw new Error('nobody asked the file manager to show it')
    if (basename(path) !== name) throw new Error(`it shows ${path}, not “${name}”`)
    if (await page.has(saved('Done'))) return false
    if (!system.selected) return true
    // (the first time File Explorer shows a folder it can leave out what's selected: common.mjs)
    if (win && !shown.has(dirname(path))) return (await system.folders()).some((f) => f.path === dirname(path))
    return (await system.selected()).some((p) => basename(p) === name)
  }, { ms: 20_000 })
  shown.add(dirname(path))
  if (system.closeFolders) await system.closeFolders()
  // (GitHub's Linux has no file manager, and a note says that it couldn't be shown)
  else await until('a note says so', () => page.note()).then(() => closesNote(t))
  return readFileSync(path, 'utf8')
}

/** It has its form, with these words in it, and nothing in it is a name or an address of anybody */
export async function readsWell(t, text, words, { log = true } = {}) {
  const parts = /^Ithmo report, format 1\n.+\n\nWHAT HAPPENED\n([^]*)\n\nTHE COMPUTERS\n([^]*)\nTHE TECHNICAL LOG([^]*)$/.exec(text.replaceAll('\r\n', '\n'))
  if (!parts) throw new Error(`it isn’t a report: ${text.slice(0, 300)}`)
  const [, what, computers, lines] = parts
  if (!(words instanceof RegExp ? words.test(what) : what === words)) throw new Error(`what happened: ${JSON.stringify(what)}`)
  if (!/^Computer A, this one: Ithmo /m.test(computers) || !/^Computer B: Ithmo /m.test(computers)) throw new Error(`the computers: ${computers}`)
  const count = lines.trim().split('\n').length
  if (log ? count < 20 : !lines.includes('(it wasn’t added)') || count > 1) throw new Error(`the technical log: ${lines.slice(0, 300)}`)
  // Every name this walk has given to a computer or a file, this computer's own things, and where it is
  const { me, peers } = await t.page.snap()
  const known = [me.name, ...peers.map((p) => p.name), ...t.ledger.names('<computer>', '<item>'), basename(homedir()), basename(t.root), '127.0.0.1', ...Object.values(networkInterfaces()).flat().map((n) => n.address)]
  // (a plain word like "photos" is one of Ithmo's own, too)
  const told = [...new Set(known)].filter((n) => n.length > 3 && (/[^a-z]/.test(n) || n === basename(homedir())) && text.includes(n))
  if (told.length) throw new Error(`${told.map((n) => `“${n}” is in it: ${text.split('\n').find((l) => l.includes(n)).slice(0, 200)}`).join('; ')}`)
}

export async function report(t) {
  const { page, check, studio } = t
  const about = (name) => ({ name, place: 'About' })
  const details = (name) => ({ name, place: 'Details' })
  const typed = 'It stopped in the middle.\nTwice.'
  const log = sheet('Add the technical log', 'switch')
  const flips = (is) => page.press(log, is ? 'the log goes with it' : 'the log stays out of it', async () => (await page.find(log)).on === is)

  await check('Settings: About, and Back', async () => {
    await t.settings()
    await page.press({ name: 'About', role: 'button', place: 'Settings, General' }, 'it says which Ithmo this is, and on what', async () => (await page.on('About')) && page.says((await page.invoke('portal_update_status')).current))
    await page.press(about('Back'), 'Settings is there again', () => page.on('Settings'))
  })
  await check('About: Report a problem: a file with what was written and the log, and nobody’s name in it', async () => {
    await t.settings('About')
    await opensReport(t, about('Report a problem'))
    await page.fill(box, typed, 'what’s typed is there', async () => (await written(t)) === typed)
    await flips(false)
    await flips(true)
    await readsWell(t, await savesReport(t), typed)
  })
  await check('Details: Report a problem: what was typed is there again after Cancel, × and Esc; without the log', async () => {
    await t.home()
    await page.press({ name: 'Details', place: 'Window' }, 'it says what happened', () => page.on('Details'))
    await opensReport(t, details('Report a problem'))
    await page.fill(box, typed, 'what’s typed is there', async () => (await written(t)) === typed)
    await closesReport(t)
    await opensReport(t, details('Report a problem'), typed)
    await closesReport(t, 'Close')
    await opensReport(t, details('Report a problem'), typed)
    await page.key('Escape')
    await until('Esc closes the sheet, and nothing under it', async () => (await written(t)) === null && page.on('Details'))
    await opensReport(t, details('Report a problem'), typed)
    await flips(false)
    await readsWell(t, await savesReport(t), typed, { log: false })
    await opensReport(t, details('Report a problem'))
    await saves(t)
    await page.press(saved('Done'), 'the sheet goes', async () => !(await page.has(saved('Done'))) && page.on('Details'))
  })
  await t.home()
  await until('nothing is left open', () => page.on(`Send to ${studio.name}`))
}
