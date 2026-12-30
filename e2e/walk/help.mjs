/* Help with its questions, the tips that come back, and Details with the technical log. */
import { existsSync } from 'node:fs'
import { join } from 'node:path'
import { mac, win } from '../lib/app.mjs'
import { until } from '../lib/wait.mjs'
import { quickly, received, triesAgain } from './common.mjs'
import { closesReport, opensReport } from './report.mjs'
import { savesLog } from './settings.mjs'
import { SHELF_TIP, closesTip, firstTime, tipIsUp } from './start.mjs'
import { roomy } from './window.mjs'

export async function help(t) {
  const { page, check, studio, files } = t
  const on = (name, role) => ({ name, place: 'Help', ...(role && { role }) })
  const field = on('Search Help', 'field')
  /** Is this answer open? */
  const open = (question) => page.exec('return [...document.querySelectorAll("button[aria-expanded]")].find((b) => b.textContent.trim() === arguments[0])?.getAttribute("aria-expanded") === "true"', [question])
  const questions = () => page.exec('return [...document.querySelectorAll("section[aria-label] li > button[aria-expanded]")].map((b) => b.textContent.trim())')
  const start = async () => {
    await t.settings()
    // (`press`, not `tidy`: the page before may still lie over the key, going, and that one gives up then)
    await page.press({ name: 'Help', role: 'button', place: 'Settings, General' }, 'Help is up', () => page.on('Help'))
  }

  await check('Help: every question opens to its answer, and closes', async () => {
    await start()
    const all = await questions()
    if (all.length < 20) throw new Error(`there are only ${all.length} questions`)
    for (const question of all) {
      await page.press(on(question), 'its answer opens', () => open(question))
      await page.press(on(question), 'its answer closes', async () => !(await open(question)))
    }
  })
  await check('Help: Search finds the questions with these words, or says there are none', async () => {
    await start()
    const all = (await questions()).length
    await page.fill(field, 'pause', 'only what has this word is left, with its answer', async () => {
      const left = await questions()
      return left.length > 0 && left.length < all && left.includes('Can I pause or cancel?') && open('Can I pause or cancel?')
    })
    await page.fill(field, 'xylophone', 'it says that there’s nothing', () => page.says('Nothing in Help matches that.'))
    await page.fill(field, '', 'all of them are back', async () => (await questions()).length === all)
  })
  await check('Help: every key under an answer goes where it says', async () => {
    const at = (tab) => async () => (await page.on('Settings')) && (await page.has({ name: tab, role: 'tab' }))?.on
    const nearby = () => page.on(/^(Pair another computer|No (other )?computers found)$/)
    const clip = () => page.on('Copy here, paste there')
    for (const [question, name, goes] of [
      ['How do I add another computer later?', 'Pair another computer', nearby],
      ['Is it my computer or someone else’s?', 'Open Settings → Devices', at('Devices')],
      ['How do I update?', 'Open Settings', at('General')],
      ['Who can send files to me?', 'Open Settings → Devices', at('Devices')],
      ['Where do received files go?', 'Open Settings → Received files', at('Received files')],
      ['Where did my transfers go?', 'Open History', () => page.on('History')],
      ['How do I choose who gets it?', 'Open Clipboard', clip],
      ['Can I send just once?', 'Open Clipboard', clip],
      ['What is the Shelf?', 'Open the Shelf', () => page.on('Shelf')],
      ['How do I remove something?', 'Open Settings → Advanced', () => page.on('Advanced')],
      ['My network keeps computers apart.', 'Type its address', () => page.on('Type its address')],
      ['Something doesn’t work.', 'Open Details', () => page.on('Details')],
      ['Something doesn’t work.', 'Connection check', () => page.on('Connection check')],
      ...(win ? [['No computers found?', 'Connection check', () => page.on('Connection check')]] : []),
    ]) {
      await start()
      await page.press(on(question), 'its answer opens', () => open(question))
      await page.press(on(name), `“${question}” leads there`, goes)
    }
  })
  // (on a Mac; and Linux wears the Mac's clothes, but has nothing that opens such an address: a note says so)
  if (!win)
    await check('Help: Open Local Network asks the Mac for its settings, at that page', async () => {
      const question = 'No computers found?'
      await start()
      await page.press(on(question), 'its answer opens', () => open(question))
      await page.press(on('Open Local Network'), 'the system is asked for its settings', async () => {
        const [asked] = await page.asked('plugin:opener|open_url')
        if (!/Privacy_LocalNetwork$/.test(asked?.url)) throw new Error(`it asked for ${JSON.stringify(asked)}`)
        return true
      })
      if (mac) return
      const not = 'That page didn’t open'
      if (await until('a note says that it didn’t open', () => page.notes(not), 4000).catch(() => false)) await triesAgain(t, not, 'plugin:opener|open_url')
    })
  await check('Help: Report a problem, from both of its answers', async () => {
    for (const question of ['Why is it slow?', 'How do I report it?']) {
      await start()
      await page.press(on(question), 'its answer opens', () => open(question))
      await opensReport(t, on('Report a problem'))
      await closesReport(t)
      await page.on('Help')
    }
  })
  const tips = () => check('Help: Show tips again: the tip on Send, and its ×; the one on the Shelf goes once something is kept there', async () => {
    // (it never lies over Add files: at this size there's only room for it under Recent)
    await t.home()
    await quickly(t, studio, files.file('a line in Recent.txt'))
    await start()
    // (below the topics, with nothing opened: Mission 12, item 40)
    await page.press(on('Show tips again'), 'it says that they’ll come', () => page.says('They’ll show again.'))
    await page.press(on('Close'), 'Help closes', () => page.on(`Send to ${studio.name}`))
    // (Linux wears the Mac's clothes)
    await tipIsUp(t, ...(win
      ? ['Right-click to send', 'Right-click any file and choose Send with Ithmo. On Windows 11 it’s under Show more options.']
      : ['Drop files on the menu bar', 'The Ithmo icon at the top of your screen takes files too, even with this window closed.']))
    await closesTip(t)
    await firstTime(t, 'Shelf', 'Shelf', ...SHELF_TIP)
    await page.invoke('portal_shelf_add', { name: '', text: 'Kept for later', private: false })
    await until('the tip goes: it’s done', async () => !(await page.tip()), 3000)
    await page.invoke('portal_shelf_remove', { ids: null })
  })
  await roomy(t, tips)
  await t.home()
  await check('Help: Show tips again: the next delivery asks where files go, as the first one did', async () => {
    // (Mission 12 §16: the ways to receive, whatever the folder is called)
    const chosen = { name: 'Loose', role: 'radio', place: 'Received' }
    await received(t, studio, files.file('asked once more.txt'))
    await until('it asks', async () => (await page.says('Where should files go from now on?')) && (await page.find(chosen)).on)
    await page.press(chosen, 'pressed though it’s chosen already, that’s the answer: it stays there', async () => (await t.transfer(studio)).putAway.answered && existsSync(join(t.received, 'asked once more.txt')))
  })
  await t.home()
}

export async function details(t) {
  const { page, check, studio, files, clipboard, system } = t
  const on = (name, role) => ({ name, place: 'Details', ...(role && { role }) })
  const foot = { name: 'Details', place: 'Window' }
  const idle = () => page.on(`Send to ${studio.name}`)
  // (only the last 300 lines are kept, and the walk makes more: so what happened just now has to be there)
  const shows = async () => (await page.on('Details')) && page.says(`Offered for Details.txt to ${studio.name}`)
  const open = async () => {
    if (await page.on('Details').catch(() => false)) return
    await t.home()
    await page.press(foot, 'it says what happened', shows)
  }

  await check('Details: what happened, in words; its key, the arrow and Close', async () => {
    await quickly(t, studio, files.file('for Details.txt'))
    await open()
    await page.press(foot, 'it closes', idle)
    // (the small arrow at the other end does the same; it’s hidden from screen readers, so it has no name)
    const arrow = { name: '', place: 'Window' }
    await page.press(arrow, 'it says what happened', shows)
    await page.press(arrow, 'it closes', idle)
    await page.press(foot, 'it says what happened', shows)
    await page.press(on('Close'), 'it closes', idle)
  })
  await check('Details: the technical part, on and off', async () => {
    await open()
    const more = () => page.exec('return document.querySelector("[role=log]").innerText.length')
    const before = await more()
    const key = on('Technical details', 'switch')
    await page.press(key, 'each line says more', async () => (await more()) > before && (await page.find(key)).on)
    await page.press(key, 'only the plain words are left', async () => (await more()) < before + 200 && !(await page.find(key)).on)
  })
  await check('Details: Copy technical log', async () => {
    await open()
    const key = on('Copy technical log')
    if (clipboard)
      return page.press(key, 'the whole log is on the clipboard', async () => /started as/i.test((await system.clipboard()).text ?? '') && page.says('Technical log copied'))
    const not = 'The technical log wasn’t copied'
    await page.press(key, 'a note says that it can’t', () => page.notes(not))
    await triesAgain(t, not, 'portal_copy_technical_log')
    await page.press(key, 'a note says that it can’t', () => page.notes(not))
    await savesLog(t, { name: 'Save it instead', place: `Note “${not}”` })
  })
  await check('Details: Save technical log', async () => {
    await open()
    await savesLog(t, on('Save technical log'))
  })
  await t.home()
}
