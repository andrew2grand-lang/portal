/* Sending: the send list, one file, a folder, a mix; stopped, paused, turned down, too big. */
import { statSync, symlinkSync } from 'node:fs'
import { join } from 'node:path'
import { sleep, until } from '../lib/wait.mjs'
import { mac } from '../lib/app.mjs'
import { arrived, CHANGED, list, MB, moving, nothingLeft, offer, picks, twins } from './common.mjs'

export async function sendList(t) {
  const { page, check, studio, files } = t
  await check('“Send with Ithmo” puts files and folders on the send list', async () => {
    await list(t, files.file('holiday.jpg', 40_000), files.file('budget.xlsx', 9000), files.folder('Plans', { 'one.txt': 100, 'deep/two.txt': 200 }))
    for (const name of ['holiday', 'budget', 'Plans']) if (!(await page.says(name))) throw new Error(`${name} isn’t on it`)
  })
  await check('The send list: a file’s × takes it off', () => page.press('Remove holiday.jpg', 'it’s off the list, the others stay', async () => (await page.on('2 items')) && !(await page.has('Remove holiday.jpg')) && page.has('Remove budget.xlsx')))
  await check('The send list: + adds more', async () => {
    const open = () => page.press('Add more', 'its small menu opens', () => page.has({ name: 'Add files', role: 'menuitem' }))
    await open()
    await picks(t, { name: 'Add files', role: 'menuitem' }, false)
    if (!(await page.has({ name: 'Add folder', role: 'menuitem' }))) await open()
    await picks(t, { name: 'Add folder', role: 'menuitem' }, true)
    if (await page.has({ name: 'Add folder', role: 'menuitem' })) await page.key('Escape')
  })
  await check('The send list: Clear', () => page.press('Clear', 'the list is empty, and it’s the Send screen again', () => page.on(`Send to ${studio.name}`)))
  await check('The Send screen’s own keys open the system’s dialogs', async () => {
    await picks(t, 'Drop or click to choose', false)
    await picks(t, 'Add files', false)
    await picks(t, 'Add folder', true)
  })
  // Adding files during a send (Mission 11 §3) and the list that opens then come here
}

export async function sending(t) {
  const { page, check, studio, files, home } = t
  const idle = () => page.on(`Send to ${studio.name}`)
  const done = () => page.press({ name: 'Done', place: 'Sent' }, 'back to the Send screen', async () => (await idle()) && !(await t.transfer(studio)))
  const back = home.bind(t)

  await check('Cancel while the other computer is asked', async () => {
    const { id } = await offer(t, studio, files.file('early.txt'))
    await page.press({ name: 'Cancel', place: `Waiting for ${studio.name} to accept` }, 'nothing is offered there any more', async () => (await idle()) && studio.event('transfer', (x) => x.id === id && (x.gone || x.phase === 'cancelled'), 5000))
  })
  await back()

  for (const [what, make] of [
    ['one file', () => [files.file('letter.pdf', 300_000)]],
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
    await page.press({ name: /^Show the \d+ items? left out$/ }, 'it says which, and why', () => page.says('link.txt'))
    await done()
  })
  await back()
  if (!mac)
    await check('Sent: a name that was changed there is named', async () => {
      await offer(t, studio, twins(t))
      await studio.order('accept')
      await until('it says Sent', () => page.on('Sent'), 20_000)
      await page.press({ name: /^Show the \d+ changed names?$/ }, 'it says which, and why', () => page.says(CHANGED))
      await done()
    })
  await back()

  // ---- Under way ---------------------------------------------------------
  const under = `Sending to ${studio.name}`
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
  let id
  const big = files.file('film.mov', 70 * MB)
  const start = async () => {
    if ((await phase()) === 'running' && (await page.on(under).catch(() => false))) return
    await back()
    id = await moving(t, studio, big)
  }

  await check('Sending: about this speed, and where to report it', async () => {
    await start()
    await page.press('About this speed', 'a small card says what it depends on', () => page.has(/^Seems far too slow/))
    await page.press(/^Seems far too slow/, 'Help opens at “Report a problem”', async () => (await page.on('Help')) && page.says('Report a problem'))
    await page.key('Escape')
    await until('the transfer is on screen again', () => page.on(under))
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
    if (await page.has('Resume')) throw new Error('Resume is there, and can’t do anything')
    await page.press({ name: 'Cancel', place: paused }, 'it asks first', () => page.has('Keep it paused'))
    await page.press({ name: 'Keep it paused', place: paused }, 'it stays paused', async () => (await page.has('Cancel')) && (await phase()) === 'paused')
    await studio.order('resume')
    await until('it goes on', () => page.on(under))
  })
  const stops = async (place) => {
    await page.press({ name: 'Cancel', place }, 'it asks first', () => page.has({ name: 'Stop sending', place }))
    await page.press({ name: 'Stop sending', place }, 'it’s cancelled here and there, and the part there is gone', async () => (await page.on('Cancelled')) && (await there((x) => x.id === id && x.phase === 'cancelled')) && nothingLeft(studio.receive), { ms: 15_000 })
  }
  await check('Paused on the other computer: Stop sending', async () => {
    await start()
    await studio.order('pause')
    const paused = `Paused by ${studio.name}`
    await until('it says who paused', () => page.on(paused))
    await stops(paused)
  })
  await check('Paused on both: Resume here waits for the other one', async () => {
    await start()
    await page.press({ name: 'Pause', place: under }, 'nothing moves', () => page.on('Paused'))
    await studio.order('pause')
    const both = `Paused here and on ${studio.name}`
    await until('it says so', () => page.on(both))
    await page.press({ name: 'Cancel', place: both }, 'it asks first', () => page.has('Keep it paused'))
    await page.press({ name: 'Keep it paused', place: both }, 'it stays paused', async () => (await page.has('Resume')) && (await phase()) === 'paused')
    await page.press({ name: 'Resume', place: both }, 'now only the other computer holds it', () => page.on(`Paused by ${studio.name}`))
    await studio.order('resume')
    await until('it goes on', async () => (await page.on(under)) && moves(), 15_000)
  })
  await check('Paused on both: Stop sending', async () => {
    await start()
    await page.press({ name: 'Pause', place: under }, 'nothing moves', () => page.on('Paused'))
    await studio.order('pause')
    const both = `Paused here and on ${studio.name}`
    await until('it says so', () => page.on(both))
    await stops(both)
  })
  await check('Paused: Cancel asks first', async () => {
    await start()
    await page.press({ name: 'Pause', place: under }, 'nothing moves', () => page.on('Paused'))
    await page.press({ name: 'Cancel', place: 'Paused' }, 'it asks first', () => page.has('Keep it paused'))
    await page.press({ name: 'Keep it paused', place: 'Paused' }, 'it stays paused', async () => (await page.has('Resume')) && (await phase()) === 'paused')
    await stops('Paused')
  })
  await check('Cancelled: OK', () => page.press({ name: 'OK', place: 'Cancelled' }, 'back to the Send screen', async () => (await idle()) && !(await t.transfer(studio))))
  await back()

  await check('Sending: Cancel asks first; Stop sending stops it on both computers', async () => {
    await start()
    await page.press({ name: 'Cancel', place: under }, 'it asks first', () => page.has('Stop sending'))
    await page.press({ name: 'Keep sending', place: under }, 'it goes on', async () => (await page.has('Pause')) && moves(), { ms: 15_000 })
    await stops(under)
  })
  await check('Cancelled: Send again sends the same once more', async () => {
    let again
    await page.press({ name: 'Send again', place: 'Cancelled' }, 'the other computer is asked for the same file', async () => {
      again ??= await there((x) => x.direction === 'in' && x.phase === 'offered')
      return page.on(`Waiting for ${studio.name} to accept`)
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
    await until('it says so', () => page.on(by))
    await page.press({ name: 'OK', place: by }, 'back to the Send screen', idle)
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
      return page.on(`Waiting for ${studio.name} to accept`)
    })
    await studio.order('accept')
    await arrived(studio, again.id, [path])
    if (statSync(path).size !== 5000) throw new Error('that was the wrong file')
    await until('it says Sent', () => page.on('Sent'))
  })
  await t.home()
  await check('Transfer stopped: OK', async () => {
    await list(t, files.huge('second archive.bin', 8e12))
    await page.press({ name: `Send to ${studio.name}` }, 'it goes to the other computer', async () => !(await page.on('1 item').catch(() => false)))
    await studio.order('accept').catch(() => {})
    await until('it stops', () => page.on('Transfer stopped'), 20_000)
    await page.press({ name: 'OK', place: 'Transfer stopped' }, 'back to the Send screen', async () => (await idle()) && !(await t.transfer(studio)))
  })
  await t.home()
}

/** More files for a computer that's busy: they go next */
export async function next(t) {
  const { page, check, studio, files } = t
  const under = `Sending to ${studio.name}`
  await check('While one is going: the next files wait, and can be taken back', async () => {
    await moving(t, studio, files.file('long film.mov', 90 * MB))
    for (const [what, ...paths] of [
      ['afterwards.txt', files.file('afterwards.txt')],
      ['2 files', files.file('later.txt'), files.file('later still.txt')],
    ]) {
      await list(t, ...paths)
      await page.press({ name: `Send next to ${studio.name}` }, 'they wait behind this one', async () => (await page.on(under)) && (await page.snap()).next.length === 1)
      await page.press({ name: `Don’t send ${what}` }, 'they’re off again, and the first goes on', async () => (await page.snap()).next.length === 0 && page.on(under))
    }
  })
  await check('While one is going: the next files go by themselves', async () => {
    const second = files.file('and then this.txt', 5000)
    await list(t, second)
    await page.press({ name: `Send next to ${studio.name}` }, 'they wait behind this one', async () => (await page.snap()).next.length === 1)
    studio.line.rate = Infinity
    const { id } = await studio.event('transfer', (x) => x.direction === 'in' && x.phase === 'offered' && JSON.stringify(x).includes('and then this.txt'), 40_000)
    await studio.order('accept')
    await arrived(studio, id, [second])
  })
  studio.line.rate = Infinity
  await t.home()
}
