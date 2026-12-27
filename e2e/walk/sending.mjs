/* Sending: the send list, one file, a folder, a mix; stopped, paused, turned down, too big; files
   added on the way, the list of what's sent, a low window, and the very end. From the press on Send
   it's one screen, "Sending to …": what changes on it is the line under the title, the numbers and
   the keys (§3). */
import { existsSync, statSync, symlinkSync, unlinkSync } from 'node:fs'
import { basename, dirname, join } from 'node:path'
import { sleep, until } from '../lib/wait.mjs'
import { mac, win } from '../lib/app.mjs'
import { closesReport, opensReport, readsWell, savesReport } from './report.mjs'
import { arrived, cancels, CHANGED, forbidden, goes, list, MB, moving, names, offer, picks, stops, takesOff, twins, waits } from './common.mjs'

/** What Ithmo writes into a report from the ⓘ beside a speed */
export const WAS_SLOW = /^(Sending to|Receiving from) .+ was slow(: [\d.,]+ \S+|,) over .+\.$/

export async function sendList(t) {
  const { page, check, studio, files } = t
  await check('“Send with Ithmo” puts files and folders on the send list', async () => {
    await list(t, files.file('holiday.jpg', 40_000), files.file('budget.xlsx', 9000), files.folder('Plans', { 'one.txt': 100, 'deep/two.txt': 200 }))
    for (const name of ['holiday', 'budget', 'Plans']) if (!(await page.says(name))) throw new Error(`${name} isn’t on it`)
  })
  await check('The send list: a file’s × takes it off', () => page.press('Remove holiday.jpg', 'it’s off the list, the others stay', async () => (await page.on('2 items')) && !(await page.has('Remove holiday.jpg')) && page.has('Remove budget.xlsx')))
  for (const [where, place] of [
    ['+ Add at the top', '2 items'],
    ['the tile after the last one', '2 items, the list'],
  ])
    await check(`The send list: more can be added, by ${where}`, async () => {
      const open = () => page.press({ name: 'Add more', place }, 'its small menu opens', () => page.has({ name: 'Add files', role: 'menuitem' }))
      await open()
      await picks(t, { name: 'Add files', role: 'menuitem' }, false)
      if (!(await page.has({ name: 'Add folder', role: 'menuitem' }))) await open()
      await picks(t, { name: 'Add folder', role: 'menuitem' }, true)
      if (await page.has({ name: 'Add folder', role: 'menuitem' })) await page.key('Escape')
    })
  await check('The send list: the page is loaded anew (its process had crashed), and what’s on it is still there', async () => {
    const before = await page.heading()
    await page.exec('location.reload()')
    await until('the list is there again', async () => (await page.on(before)) && (await page.has('Remove budget.xlsx')) && !(await page.has('Remove holiday.jpg')), 15_000)
  })
  await check('The send list: Clear', () => page.press('Clear', 'the list is empty, and it’s the Send screen again', () => page.on(`Send to ${studio.name}`)))
  await check('A long send list draws only what’s in view: scrolled to, one goes with its ×, the last one with End and Delete, and then the mouse again; the others are sent', async () => {
    const photos = [...Array(60).keys()].map((i) => files.file(`photo ${String(i + 1).padStart(2, '0')}.txt`, 200 + i))
    const off = (n) => `Remove photo ${n}.txt`
    await list(t, ...photos)
    if (await page.has(off(31))) throw new Error('one that’s far down is drawn all the same')
    // (as with the wheel: a bit further each time)
    const further = () => page.exec('document.querySelector(\'[aria-label="Send list"]\').parentElement.scrollBy({ top: 150, behavior: "instant" })')
    await until('scrolled down, it’s there', async () => (await page.has(off(31))) ?? (await further(), null), 20_000)
    await page.press(off(31), 'only this one is off the list', async () => (await page.on('59 items')) && !(await page.has(off(31))) && page.has(off(32)))
    await page.key('End')
    await until('End goes to the last one', async () => /^photo 60\.txt/.test((await page.exec('return document.querySelector("[data-current]")?.getAttribute("aria-label")')) ?? ''))
    await page.key('Delete')
    await until('Delete takes it off', () => page.on('58 items'))
    // (while keys are used no × takes a press: the mouse may lie on one by chance)
    await page.mouse()
    await page.press(off(59), 'only this one is off the list', async () => (await page.on('57 items')) && !(await page.has(off(59))) && page.has(off(58)))
    const { id } = await offer(t, studio)
    await studio.order('accept')
    const { savedTo } = await arrived(studio, id, photos.filter((_, i) => ![30, 58, 59].includes(i)))
    for (const i of [30, 58, 59]) if (existsSync(join(savedTo, basename(photos[i])))) throw new Error(`${basename(photos[i])} went along`)
  })
  await t.home()
  await check('The Send screen’s own keys open the system’s dialogs', async () => {
    await picks(t, 'Drop or click to choose', false)
    await picks(t, 'Add files', false)
    await picks(t, 'Add folder', true)
  })
  if (win) await markedAndAdded(t)
}

/** Windows' own dialog lets one mark folders among files, and hands over the files alone, without a word (the
    owner, 26 Dec: "It was four things that I selected, and I only got three"). What's marked is what's added */
async function markedAndAdded(t) {
  const { page, check, system, files } = t
  const four = [files.file('Marked/plan of the house.pdf', 3000), files.file('Marked/note.txt', 100), files.folder('Marked/Photos', { 'garden.jpg': 5000 }), files.folder('Marked/Bills', { 'may.txt': 10, 'june.txt': 10 })]
  const [plan, note, photos, bills] = four.map((p) => basename(p))
  const opens = async () => {
    // (what a check that failed left open or on the list isn't in the way of the next)
    if (await system.picker()) await system.closePicker()
    await t.home()
    await page.press('Add files', 'the system’s dialog opens', () => system.picker(), { ms: 15_000 })
    await system.ask('dialog goes to', { path: dirname(four[0]) })
    await until('it shows the folder with the four', async () => (await system.ask('dialog')).items.length === 4, 10_000)
  }
  for (const [what, marked] of [
    ['two files', [plan, note]],
    ['a file and two folders', [plan, photos, bills]],
    ['two folders', [photos, bills]],
    ['a folder alone', [photos]],
    ['one file', [note]],
  ])
    await check(`Add files: ${what} marked, and all of it is added`, async () => {
      await opens()
      await system.ask('dialog mark', { names: marked })
      await system.ask('dialog key')
      await until('they’re on the send list', async () => (await page.on(marked.length === 1 ? '1 item' : `${marked.length} items`)) && !(await system.picker()), 10_000)
      for (const name of marked) if (!(await page.says(name.split('.')[0]))) throw new Error(`${name} isn’t on it`)
      await t.home()
    })
  await check('Add files: after a folder was added, it opens where that was', async () => {
    await opens()
    await system.ask('dialog mark', { names: [bills] })
    await system.ask('dialog key')
    await until('it’s on the send list', async () => (await page.on('1 item')) && !(await system.picker()), 10_000)
    await t.home()
    await page.press('Add files', 'the system’s dialog opens', () => system.picker(), { ms: 15_000 })
    await until('it shows the same folder', async () => (await system.ask('dialog')).items.length === 4, 10_000)
    await system.closePicker()
    await until('Cancel adds nothing', async () => !(await system.picker()) && !(await page.on('1 item').catch(() => false)))
  })
  await check('Add files: a folder that’s double-clicked opens, and what’s typed counts', async () => {
    await opens()
    await system.ask('dialog open', { name: bills })
    await until('the folder is open', async () => (await system.ask('dialog')).items.length === 2, 10_000)
    await system.ask('dialog goes to', { path: join(dirname(four[0]), bills, 'may.txt') })
    await until('the file that was typed is on the send list', async () => (await page.on('1 item')) && (await page.says('may')) && !(await system.picker()), 10_000)
    await t.home()
  })
  await check('Add files: the page is loaded anew while the dialog is open (its process had crashed): what’s picked then is on the list all the same', async () => {
    await opens()
    await page.exec('location.reload()')
    await until('the page is there again', () => page.on(`Send to ${t.studio.name}`), 15_000)
    await system.ask('dialog mark', { names: [plan, photos] })
    await system.ask('dialog key')
    await until('both are on the send list', async () => (await page.on('2 items')) && !(await system.picker()), 10_000)
    await t.home()
  })
  // The keyboard: Enter on a folder opens it, as in every dialog of Windows'. Files among them are added
  await check('Add files: Enter on a marked folder opens it, and Enter with a file and a folder marked adds both', async () => {
    await opens()
    await system.ask('dialog mark', { names: [bills] })
    await system.ask('dialog focus', { name: bills })
    await system.ask('keys', { codes: [13] })
    await until('the folder is open', async () => (await system.ask('dialog')).items.length === 2, 10_000)
    await opens()
    await system.ask('dialog mark', { names: [plan, photos] })
    await system.ask('keys', { codes: [13] })
    await until('both are on the send list', async () => (await page.on('2 items')) && !(await system.picker()), 10_000)
    await t.home()
  })
  // (as soon as something is typed, Windows takes the mark off the folder, in plain sight: nothing goes missing
  // in silence. Should another Windows leave it, Ithmo says "1 folder wasn’t added": portal-sys/src/pick.rs)
  await check('Add files: a folder is marked, and then a file’s name typed: the mark goes, and the file is added', async () => {
    await opens()
    await system.ask('dialog mark', { names: [photos] })
    await system.ask('dialog type', { text: note })
    const { names: marked } = await system.ask('dialog marked')
    if (marked.length) throw new Error(`still marked: ${marked.join(', ')}`)
    await system.ask('dialog key')
    await until('the file is on the send list', async () => (await page.on('1 item')) && !(await system.picker()), 10_000)
    await t.home()
  })
  if (await system.picker()) await system.closePicker()
}

export async function sending(t) {
  const { page, check, studio, files, home } = t
  const under = `Sending to ${studio.name}`
  const idle = () => page.on(`Send to ${studio.name}`)
  const done = () => page.press({ name: 'Done', place: 'Sent' }, 'back to the Send screen', async () => (await idle()) && !(await t.transfer(studio)))
  const back = home.bind(t)

  await check('While nobody there has answered: Pause waits, too, and Cancel takes it back at once', async () => {
    const { id } = await offer(t, studio, files.file('early.txt'))
    await page.greyed({ name: 'Pause', place: under }, 'nothing is on its way yet')
    let told
    await page.press({ name: 'Cancel', place: under }, 'nothing is offered there any more', async () => {
      told ??= await studio.event('transfer', (x) => x.id === id && (x.gone || x.phase === 'cancelled'), 5000)
      return (await idle()) && studio.nothingKept()
    })
  })
  await back()

  for (const [what, make] of [
    ['one file', () => [files.file('letter.pdf', 300_000)]],
    // (one of the things the owner saw work: it goes as it is, nobody looks into it)
    ['a zip', () => [files.file('Invoices 2026.zip', 2 * MB)]],
    ['a folder', () => [files.folder('Kitchen', { 'plan.pdf': 200_000, 'photos/before.jpg': 1_500_000, 'photos/empty.txt': 0, 'photos/old/really old.txt': 10 })]],
    ['a mix', () => [files.file('song.mp3', 4 * MB), files.folder('Garden', { 'list.txt': 500, 'bed/roses.txt': 40 }), files.file('täglich – notes (1).txt', 90)]],
  ]) {
    await check(`Send ${what}: it arrives whole`, async () => {
      const paths = make()
      const { id } = await offer(t, studio, ...paths)
      await studio.order('accept')
      await arrived(studio, id, paths)
      await until('it says Sent', () => page.on('Sent'))
      await done()
    })
    await back()
  }

  await check('Sent: what was left out is named', async () => {
    const folder = files.folder('With a link', { 'real.txt': 100 })
    symlinkSync(files.file('outside.txt'), join(folder, 'link.txt'))
    await offer(t, studio, folder)
    await studio.order('accept')
    await until('it says Sent', () => page.on('Sent'), 20_000)
    await names(t, 'Sent', /^Show the \d+ items? left out$/, '“1 item left out”', 'link.txt')
    await done()
  })
  await back()
  if (!mac)
    await check('Sent: a name that was changed there is named', async () => {
      await offer(t, studio, twins(t))
      await studio.order('accept')
      await until('it says Sent', () => page.on('Sent'), 20_000)
      await names(t, 'Sent', /^Show the \d+ changed names?$/, '“1 changed name”', CHANGED)
      await done()
    })
  await back()
  // Mission 12 §37: gone after it was offered, so nobody can read it when its turn comes
  await check('Not all of it went: Sent counts, two are named with the reason, and the rest in a card', async () => {
    const folder = files.folder('Half gone', { 'a.txt': 100, 'b.txt': 200, 'c.txt': 300, 'd.txt': 400 })
    await offer(t, studio, folder)
    for (const name of ['b.txt', 'c.txt', 'd.txt']) unlinkSync(join(folder, name))
    await studio.order('accept')
    await until('it says how many of how many', () => page.on('Sent 1 of 4'), 20_000)
    if (!(await page.says('It was moved or deleted.'))) throw new Error('it doesn’t say why')
    await names(t, 'Sent 1 of 4', /^Show all \d+ that didn’t go$/, '“3 files didn’t go”', 'd.txt')
    await page.press({ name: 'Done', place: 'Sent 1 of 4' }, 'back to the Send screen', async () => (await idle()) && !(await t.transfer(studio)))
  })
  await back()
  await check('Nothing of it went: it’s never called Sent, a report can be made, and Try again sends it', async () => {
    const file = files.file('not for everybody.txt', 500)
    await offer(t, studio, file)
    const allow = forbidden(file)
    await studio.order('accept')
    const none = 'Nothing was sent'
    await until('it says so', () => page.on(none), 20_000)
    if (!(await page.says('Ithmo isn’t allowed to open it. Allow it, then try again.'))) throw new Error('it doesn’t say why')
    if (!(await studio.nothingKept())) throw new Error('something is left there')
    await opensReport(t, { name: 'Report a problem', place: none }, /^Sending to .+ stopped\. Ithmo isn’t allowed to open it\./)
    await closesReport(t)
    allow()
    studio.now()
    let again
    await page.press({ name: 'Try again', place: none }, 'the other computer is asked again', async () => {
      again ??= await studio.event('transfer', (x) => x.direction === 'in' && x.phase === 'offered', 5000)
      return (await page.on(under)) && waits(t, studio)
    })
    await studio.order('accept')
    await arrived(studio, again.id, [file])
    await until('it says Sent', () => page.on('Sent'))
    await done()
  })
  await back()

  // ---- Under way ---------------------------------------------------------
  const phase = async () => (await t.transfer(studio))?.phase
  const still = async () => {
    const { bytes } = await t.transfer(studio)
    await sleep(1200)
    const now = (await t.transfer(studio)).bytes
    if (now !== bytes) throw new Error(`it still moves: ${bytes}, then ${now}`)
    return true
  }
  const moves = async () => {
    const { bytes } = await t.transfer(studio)
    return until('it moves on', async () => (await t.transfer(studio)).bytes > bytes, 6000)
  }
  const there = (fits) => studio.event('transfer', fits, 5000)
  const big = files.file('film.mov', 70 * MB)
  const start = async () => {
    if ((await phase()) === 'running' && (await page.on(under).catch(() => false))) return
    await back()
    await moving(t, studio, big)
  }
  const both = `Paused here and on ${studio.name}`
  const pauses = () => page.press({ name: 'Pause', place: under }, 'nothing moves', () => page.on('Paused'))

  await check('Sending: about this speed, and where to report it', async () => {
    await start()
    await page.press('About this speed', 'a small card says what it depends on', () => page.has(/^Seems far too slow/))
    await opensReport(t, /^Seems far too slow/, WAS_SLOW)
    await closesReport(t)
    await until('the transfer is on screen', () => page.on(under))
  })
  await check('Sending: Pause, then Resume', async () => {
    await start()
    await page.press({ name: 'Pause', place: under }, 'nothing moves, and the other computer knows who paused', async () => (await page.on('Paused')) && (await t.transfer(studio)).pausedBy === 'here' && (await there((x) => x.pausedBy === 'there')) && still(), { ms: 15_000 })
    await page.press({ name: 'Resume', place: 'Paused' }, 'it goes on', async () => (await page.on(under)) && (await phase()) === 'running' && moves(), { ms: 15_000 })
  })
  await check('Paused on the other computer: only Cancel here, and it can be left alone', async () => {
    await start()
    await studio.order('pause')
    const paused = `Paused by ${studio.name}`
    await until('it says who paused', () => page.on(paused))
    for (const key of ['Resume', 'Files', 'Folder']) if (await page.has(key)) throw new Error(`${key} is there, and can’t do anything`)
    await cancels(t, studio, paused)
    await page.press({ name: 'Keep it paused', place: paused }, 'it stays paused', async () => (await page.has('Cancel')) && (await phase()) === 'paused')
    await studio.order('resume')
    await until('it goes on', () => page.on(under))
  })
  await check('Paused on the other computer: Stop sending', async () => {
    await start()
    await studio.order('pause')
    const paused = `Paused by ${studio.name}`
    await until('it says who paused', () => page.on(paused))
    await stops(t, studio, paused)
  })
  await check('Paused on both: Resume here waits for the other one', async () => {
    await start()
    await pauses()
    await studio.order('pause')
    await until('it says so', () => page.on(both))
    await cancels(t, studio, both)
    await page.press({ name: 'Keep it paused', place: both }, 'it stays paused', async () => (await page.has('Resume')) && (await phase()) === 'paused')
    await page.press({ name: 'Resume', place: both }, 'now only the other computer holds it', () => page.on(`Paused by ${studio.name}`))
    await studio.order('resume')
    await until('it goes on', async () => (await page.on(under)) && moves(), 15_000)
  })
  await check('Paused on both: Stop sending', async () => {
    await start()
    await pauses()
    await studio.order('pause')
    await until('it says so', () => page.on(both))
    await stops(t, studio, both)
  })
  await check('Paused: Cancel asks first', async () => {
    await start()
    await pauses()
    await cancels(t, studio, 'Paused')
    await page.press({ name: 'Keep it paused', place: 'Paused' }, 'it stays paused', async () => (await page.has('Resume')) && (await phase()) === 'paused')
    await stops(t, studio, 'Paused')
  })
  await check('Cancelled: OK', () => page.press({ name: 'OK', place: 'Cancelled' }, 'back to the Send screen', async () => (await idle()) && !(await t.transfer(studio))))
  await back()

  await check('Sending: Cancel asks first; Stop sending stops it on both computers', async () => {
    await start()
    await cancels(t, studio, under)
    await page.press({ name: 'Keep sending', place: under }, 'it goes on', async () => (await page.has('Pause')) && moves(), { ms: 15_000 })
    await stops(t, studio, under)
  })
  await check('Cancelled: Send again sends the same once more', async () => {
    let again
    await page.press({ name: 'Send again', place: 'Cancelled' }, 'the other computer is asked for the same file', async () => {
      again ??= await there((x) => x.direction === 'in' && x.phase === 'offered')
      return (await page.on(under)) && waits(t, studio)
    })
    studio.line.rate = Infinity
    await studio.order('accept')
    await arrived(studio, again.id, [big])
    await until('it says Sent', () => page.on('Sent'))
    await done()
  })
  await back()

  await check('Cancelled on the other computer: it says by whom', async () => {
    await start()
    await studio.order('cancel')
    const by = `Cancelled by ${studio.name}`
    await until('it says so', async () => (await page.on(by)) && studio.nothingKept())
    await page.press({ name: 'OK', place: by }, 'back to the Send screen', idle)
  })
  await back()
  await check('Add to this send, above the keys: Files, Folder; also while it’s paused here, or on both', async () => {
    await start()
    for (const [place, before] of [
      [under, async () => {}],
      ['Paused', pauses],
      [both, () => studio.order('pause')],
    ]) {
      await before()
      await until(`it says “${place}”`, () => page.on(place))
      await picks(t, { name: 'Files', place }, false)
      await picks(t, { name: 'Folder', place }, true)
    }
  })
  studio.line.rate = Infinity
  await back()
}

/** The other computer says no, may not, or can't */
export async function turnedDown(t) {
  const { page, check, studio, files } = t
  const idle = () => page.on(`Send to ${studio.name}`)

  await check('Declined there: it says so, and nothing went', async () => {
    await offer(t, studio, files.file('unwanted.txt'))
    await studio.order('decline')
    await until('it says so', () => page.on(`${studio.name} declined`))
    await page.press({ name: 'OK', place: `${studio.name} declined` }, 'back to the Send screen', async () => (await idle()) && !(await t.transfer(studio)))
  })
  await t.home()
  await check('Not allowed there (Never): it says where to change that, and Cancel takes it back', async () => {
    await studio.order('incoming never')
    await list(t, files.file('blocked.txt'))
    const blocked = new RegExp(`^${studio.name} doesn’t accept files from this (PC|Mac|computer)$`)
    await page.press({ name: `Send to ${studio.name}` }, 'it says that the other computer takes nothing', () => page.on(blocked))
    await page.press({ name: 'Cancel', place: blocked }, 'back to the Send screen', async () => (await idle()) && !(await t.transfer(studio)))
  })
  await studio.order('incoming ask')
  await t.home()
  await check('Too big for the other computer: it stops with the reason; Send again, once it fits, sends it', async () => {
    const path = files.huge('archive.bin', 8e12)
    await list(t, path)
    const stopped = () => page.on('Transfer stopped')
    await page.press({ name: `Send to ${studio.name}` }, 'it goes to the other computer', async () => !(await page.on('1 item').catch(() => false)))
    await studio.order('accept').catch(() => {}) // (it may turn it down by itself, before anybody is asked)
    await until('it says that there isn’t enough space', async () => (await stopped()) && page.says('enough free space'), 20_000)
    files.resize(path, 5000)
    studio.now()
    let again
    await page.press({ name: 'Send again', place: 'Transfer stopped' }, 'the other computer is asked again', async () => {
      again ??= await studio.event('transfer', (x) => x.direction === 'in' && x.phase === 'offered', 5000)
      return (await page.on(`Sending to ${studio.name}`)) && waits(t, studio)
    })
    await studio.order('accept')
    await arrived(studio, again.id, [path])
    if (statSync(path).size !== 5000) throw new Error('that was the wrong file')
    await until('it says Sent', () => page.on('Sent'))
  })
  await t.home()
  await check('Transfer stopped: Report a problem: a file that says why, and nobody’s name in it; OK', async () => {
    await list(t, files.huge('second archive.bin', 8e12))
    await page.press({ name: `Send to ${studio.name}` }, 'it goes to the other computer', async () => !(await page.on('1 item').catch(() => false)))
    await studio.order('accept').catch(() => {})
    await until('it stops', () => page.on('Transfer stopped'), 20_000)
    const why = /^Sending to (.+) stopped\. .*enough free space/
    await opensReport(t, { name: 'Report a problem', place: 'Transfer stopped' }, why)
    await readsWell(t, await savesReport(t), new RegExp(why.source.replace('(.+)', 'Computer [A-Z]+')))
    await page.press({ name: 'OK', place: 'Transfer stopped' }, 'back to the Send screen', async () => (await idle()) && !(await t.transfer(studio)))
  })
  await t.home()
}

/** Files added while a send is under way go with it: no list, no second Send (§3.2) */
export async function adding(t) {
  const { page, check, studio, files } = t
  const under = `Sending to ${studio.name}`
  const film = files.file('long film.mov', 90 * MB)
  const total = async () => (await t.transfer(studio)).totalBytes
  /** Handed over by "Send with Ithmo": they're counted in on the screen that's there */
  const add = async (then, ...paths) => {
    const before = await total()
    await t.handOver(...paths)
    const said = `${paths.length} more item${paths.length > 1 ? 's' : ''} added. ${then}`
    await until(`it says “${said}”`, async () => (await page.on(under)) && (await page.says(said)) && (await total()) > before)
  }
  const asked = `${studio.name} will be asked.`

  await check('Added to a send, and somebody there is asked each time: it says so, and × takes them back', async () => {
    await moving(t, studio, film)
    const alone = await total()
    for (const names of [['afterwards.txt'], ['later.txt', 'later still.txt']]) {
      const them = names.length === 1 ? 'It' : 'They'
      await add(asked, ...names.map((name) => files.file(name)))
      await until(`${them.toLowerCase()} can be listed`, async () => (await t.transfer(studio)).added?.things?.length === names.length)
      if (names.length > 1) {
        // One of them by its own ×, in the list that opens under the line
        await page.press({ name: 'Show what was added', place: under }, 'each of them is there', async () => (await page.has({ name: `Remove ${names[0]}`, place: under })) && !!(await page.has({ name: `Remove ${names[1]}`, place: under })))
        await takesOff(t, under, names[0], async () => (await page.says(`1 more item added. ${asked}`)) && (await page.snap()).next.flatMap((n) => n.names).join() === names[1])
        await page.press({ name: 'Hide what was added', place: under }, 'the list closes', async () => !(await page.has({ name: `Remove ${names[1]}`, place: under })))
      }
      await takesOff(t, under, 'the 1 added item', async () => !(await page.snap()).next.length && (await total()) === alone && !(await page.says('added.')) && page.on(under))
    }
  })
  await check('Added, and nobody takes them back: they follow by themselves on the same screen, and Sent counts them all', async () => {
    const second = files.file('and then this.txt', 5000)
    await add(asked, second)
    studio.line.rate = Infinity
    const { id } = await studio.event('transfer', (x) => x.direction === 'in' && x.phase === 'offered' && JSON.stringify(x).includes('and then this.txt'), 40_000)
    await until('the same screen waits for the answer', async () => (await page.on(under)) && waits(t, studio))
    await studio.order('accept')
    await arrived(studio, id, [second])
    await until('Sent counts them all', async () => (await page.on('Sent')) && page.says('2 items'))
  })
  await t.home()

  // (from here on Studio takes files by itself)
  await studio.order('incoming always')
  await check('Added to a send that nobody has to accept: they join it, and it’s one delivery', async () => {
    const id = await goes(t, studio, film)
    const more = [files.file('joined.txt', 3000), files.file('joined, too.jpg', 40_000), files.folder('Joined', { 'a.txt': 10, 'b/c.txt': 20 })]
    await add('They go next.', ...more)
    await until('the other computer counts them in, too', () => studio.event('transfer', (x) => x.id === id && x.added?.items === 3, 5000))
    studio.line.rate = Infinity
    await arrived(studio, id, [film, ...more])
    await until('Sent counts them all', async () => (await page.on('Sent')) && page.says('4 items'))
  })
  await t.home()
  await check('Cancel is for all of it: also for what had arrived whole before the added ones began', async () => {
    // (27 Dec, on GitHub's Linux, with 20 MB: the second one came after 1 s of 7 and still went as a transfer of its
    // own, without a word in the log. Why isn't known yet; the log says it from now on)
    const first = 45 * MB
    await goes(t, studio, files.file('first.mov', first))
    await add('It goes next.', files.file('second.mov', 60 * MB))
    await until('the first is there, and the second is on its way', async () => (await t.transfer(studio)).bytes > first + MB && !(await page.says('added.')), 45_000)
    await stops(t, studio, under)
  })
  await t.home()
  await check('Cancel is for all of it: also for what was added and waits', async () => {
    await goes(t, studio, film)
    await add('It goes next.', files.file('never mind.txt'))
    await stops(t, studio, under)
    if ((await page.snap()).next.length) throw new Error('what was added still waits')
  })
  await studio.order('incoming ask')
  studio.line.rate = Infinity
  await t.home()
}

/** What's sent, as one row that opens to a list (§3.3); and a low window (§9) */
export async function listed(t) {
  const { page, check, studio, files } = t
  const under = `Sending to ${studio.name}`
  const on = (name, place = under) => ({ name, place })
  // (the smallest go first: so the film is on its way at once, and stays there)
  const many = [...Array(11).keys()].map((i) => files.file(`picture ${String(i + 1).padStart(2, '0')}.jpg`, 30_000 + i))
  many.push(files.file('film of all that.mov', 110 * MB))
  const rows = () => page.exec('return [...document.querySelectorAll("[role=group] li[aria-posinset]")].map((li) => li.textContent)')
  const opens = 'the list opens, and follows the one that’s on its way'
  const isOpen = async () => {
    const all = await rows()
    return all.some((r) => /^film of all that\.mov.*Sending$/.test(r)) && all.some((r) => /^picture 11\.jpg.*Done$/.test(r))
  }
  const isClosed = async () => !(await rows()).length && page.says('11 of 12 done')
  const start = async () => {
    await t.home()
    await moving(t, studio, ...many)
    await until('the film is on its way', () => page.says('11 of 12 done'))
  }

  await check('What’s sent is one row: Show all opens the list, Hide closes it; also while it’s paused, by whomever', async () => {
    await start()
    await page.press(on('Show all'), opens, isOpen)
    await page.press(on('Hide'), 'it’s one row again', isClosed)
    const [both, there] = [`Paused here and on ${studio.name}`, `Paused by ${studio.name}`]
    for (const [place, before] of [
      ['Paused', () => page.press(on('Pause'), 'nothing moves', () => page.on('Paused'))],
      [both, () => studio.order('pause')],
      [there, () => page.press(on('Resume', both), 'now only the other computer holds it', () => page.on(there))],
    ]) {
      await before()
      await until(`it says “${place}”`, () => page.on(place))
      await page.press(on('Show all', place), 'the list opens', async () => (await rows()).length > 2)
      await page.press(on('Hide', place), 'it’s one row again', isClosed)
    }
    await studio.order('resume')
    await until('it goes on', () => page.on(under))
  })
  await check('The list that’s left open is open in the next send, too', async () => {
    await page.press(on('Show all'), opens, isOpen)
    await stops(t, studio, under)
    await start()
    await until('it opens by itself', isOpen)
    await page.press(on('Hide'), 'it’s one row again', isClosed)
  })
  await check('A low window: the list has a page of its own, and + adds', async () => {
    await start()
    await t.low(async () => {
      const page12 = '“12 items”'
      await until('the add row is one key', async () => (await page.has(on('Add to this send'))) && !(await page.has(on('Files'))))
      await page.press(on('Show all'), 'the list opens on a page over the card', async () => (await isOpen()) && page.has(on('Hide', page12)))
      await page.press(on('Hide', page12), 'the page is gone', async () => !(await rows()).length)
      const plus = () => page.press(on('Add to this send'), 'its small menu opens', () => page.has({ name: 'Add files', role: 'menuitem' }))
      const menu = (name) => ({ name, role: 'menuitem', place: 'Menu “Add to this send”' })
      await plus()
      await picks(t, menu('Add files'), false)
      if (!(await page.has(menu('Add folder')))) await plus()
      await picks(t, menu('Add folder'), true)
      if (await page.has(menu('Add folder'))) await page.key('Escape')
    })
    await until('the row is there again', () => page.has(on('Files')))
  })
  studio.line.rate = Infinity
  await t.home()
}

/** Everything is there, and it's being checked and put in its place: a cancel still counts (§3.8).
    (The other computer takes its time over it: a few seconds longer than it needs.) */
export async function finishing(t) {
  const { page, check, studio, files } = t
  const under = `Sending to ${studio.name}`
  const connected = () => until('they’re connected', async () => (await t.peer(studio)).online, 60_000)
  await studio.anew('--finishes-after', '6')
  await connected()
  await t.home()
  const finishes = async (name) => {
    const path = files.file(name, 2 * MB)
    const { id } = await offer(t, studio, path)
    await studio.order('accept')
    await until('it says “Finishing…”', async () => (await page.on(under)) && page.says('Finishing…'), 15_000)
    return { id, path }
  }
  await check('At the very end it says “Finishing…”, and then Sent', async () => {
    const { id, path } = await finishes('nearly there.pdf')
    await arrived(studio, id, [path])
    await until('it says Sent', () => page.on('Sent'))
  })
  await t.home()
  await check('Cancel while it’s finishing: nothing is kept', async () => {
    await finishes('not after all.pdf')
    await stops(t, studio, under)
  })
  await t.home()
  await check('Cancelled there while it’s finishing: it says by whom, and nothing is kept', async () => {
    await finishes('nor this one.pdf')
    await studio.order('cancel')
    await until('it says so', async () => (await page.on(`Cancelled by ${studio.name}`)) && studio.nothingKept(), 15_000)
  })
  await studio.anew()
  await connected()
  await t.home()
}
