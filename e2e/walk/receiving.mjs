/* Receiving: the question, one file, several, a folder; what the keys on Received really do;
   stopped, paused, more of it added there, and too big for this computer. */
import { basename, join } from 'node:path'
import { existsSync, symlinkSync, unlinkSync } from 'node:fs'
import { mac } from '../lib/app.mjs'
import { holds, same } from '../lib/files.mjs'
import { sleep, until } from '../lib/wait.mjs'
import { closesReport, opensReport } from './report.mjs'
import { WAS_SLOW } from './sending.mjs'
import { arrived, cancels, CHANGED, coming, copies, forbidden, incoming, list, MB, names, opens, received, SHOW, shows, SLOW, stops, takesOff, twins } from './common.mjs'

export async function receiving(t) {
  const { page, check, studio, files, clipboard } = t
  const asks = new RegExp(`^${studio.name} wants to send you `)
  const idle = () => page.on(`Send to ${studio.name}`)
  const there = (fits) => studio.event('transfer', fits, 5000)

  await check('Files are offered: what, how much and where to; Decline', async () => {
    await incoming(t, studio, files.file('not this.txt', 1200))
    if (!(await page.says('not this.txt')) || !(await page.says('saves to'))) throw new Error('it doesn’t say what, or where it goes')
    await page.press({ name: 'Decline', place: asks }, 'nothing comes, and the other computer is told', async () => (await idle()) && there((x) => x.phase === 'declined'))
  })
  await t.home()
  await check('Files are offered: always accept from this computer, on and off', async () => {
    await incoming(t, studio, files.file('nor this.txt'))
    const always = { name: `Always accept from ${studio.name}`, role: 'switch' }
    for (const [is, words] of [
      ['always', 'its files come without a question from now on'],
      ['ask', 'its files are asked about again'],
    ])
      await page.press(always, words, async () => (await t.peer(studio)).incoming === is)
    await page.press({ name: 'Decline', place: asks }, 'nothing comes, and the other computer is told', async () => (await idle()) && there((x) => x.phase === 'declined'))
  })
  await t.home()

  for (const [what, make] of [
    ['one file', () => [files.file('invitation.txt', 700)]],
    ['several files', () => [files.file('one.png', 90_000), files.file('two.pdf', 800_000), files.file('drei – ä.txt', 40)]],
    ['a folder', () => [files.folder('From Studio', { 'readme.txt': 200, 'pictures/a.jpg': 1_200_000, 'pictures/none.txt': 0 })]],
  ]) {
    let paths
    let saved
    const arrived = await check(`Received, ${what}: it’s all there`, async () => {
      paths = make()
      const result = await received(t, studio, ...paths)
      saved = paths.map((p) => join(result.savedTo, basename(p)))
      for (const [i, p] of paths.entries()) if (!same(p, saved[i])) throw new Error(`${basename(p)} isn’t the same in ${result.savedTo}`)
      if (!result.savedTo.startsWith(t.received)) throw new Error(`it went to ${result.savedTo}`)
    })
    if (!arrived) {
      await t.home()
      continue
    }
    const on = (name) => ({ name, place: 'Received' })
    // (of several the one that Received shows: the first that was chosen there, Mission 12 §20)
    const [first] = saved
    await check(`Received, ${what}: ${SHOW}`, () => shows(t, on(SHOW), first))
    if (what === 'one file')
      await check(`Received, ${what}: its picture opens it, and so does its name`, async () => {
        const open = `Open ${basename(saved[0])}`
        await opens(t, { name: open, place: 'Received, the picture' }, saved[0])
        await opens(t, on(open), saved[0])
      })
    else
      await check(`Received, ${what}: only a picture, and nothing to open`, async () => {
        const key = (await page.keys()).find((k) => /^Received/.test(k.place) && /^Open/.test(k.name))
        if (key) throw new Error(`there’s “${key.name}”`)
      })
    await check(`Received, ${what}: Copy`, () => (clipboard ? copies(t, on('Copy'), saved) : page.press(on('Copy'), 'it says that it can’t', () => page.says('It wasn’t copied.'))))
    await check(`Received, ${what}: Done`, () => page.press(on('Done'), 'back to the Send screen; the files stay', async () => (await idle()) && !(await t.transfer(studio)) && saved.every((s, i) => same(paths[i], s))))
    await t.home()
  }

  // Mission 12, item 10
  await check('A delivery is done while Settings is open: Received comes over it, and Done leads back to the same tab', async () => {
    await page.invoke('portal_set_incoming', { peerId: studio.id, value: 'always' })
    await page.press({ name: 'Settings', place: 'Title bar' }, 'Settings opens', () => page.on('Settings'))
    const tab = { name: 'Devices', role: 'tab', place: 'Settings' }
    await page.press(tab, 'its rows are there', async () => (await page.has(tab))?.on)
    await studio.send(files.file('while in Settings.txt', 300))
    await until('Received comes by itself', () => page.on('Received'), 15_000)
    await page.press({ name: 'Done', place: 'Received' }, 'Settings is there again, on the same tab', async () => (await page.on('Settings')) && (await page.has(tab))?.on && !(await t.transfer(studio)))
    await page.invoke('portal_set_incoming', { peerId: studio.id, value: 'ask' })
  })
  await t.home()

  await check('Received: what was left out is named', async () => {
    const folder = files.folder('Linked', { 'real.txt': 100 })
    symlinkSync(files.file('elsewhere.txt'), join(folder, 'shortcut.txt'))
    await received(t, studio, folder)
    await names(t, 'Received', /^Show the \d+ items? left out$/, '“1 item left out”', 'shortcut.txt')
  })
  await t.home()
  if (!mac)
    await check('Received: a name that was changed is named, and both files are there', async () => {
      const both = twins(t)
      const { savedTo } = await received(t, studio, both)
      await names(t, 'Received', /^Show the \d+ changed names?$/, '“1 changed name”', CHANGED)
      const inside = (folder) => Object.values(holds(folder)).sort().join()
      if (inside(both) !== inside(join(savedTo, basename(both)))) throw new Error(`they aren’t the same in ${savedTo}`)
    })
  await t.home()
  // Mission 12 §37: gone there after it was offered
  await check('Not all of it came: Received counts, and says which and why', async () => {
    const folder = files.folder('Half here', { 'a.txt': 100, 'b.txt': 200, 'c.txt': 300, 'd.txt': 400 })
    await incoming(t, studio, folder)
    for (const name of ['b.txt', 'c.txt', 'd.txt']) unlinkSync(join(folder, name))
    const part = 'Received 1 of 4'
    await page.press({ name: 'Accept' }, 'it says how many of how many', () => page.on(part), { ms: 20_000 })
    if (!(await page.says(`It was moved or deleted on ${studio.name}.`))) throw new Error('it doesn’t say why')
    await names(t, part, /^Show all \d+ that didn’t come$/, '“3 files didn’t come”', 'd.txt')
    const { savedTo } = (await t.transfer(studio)).result
    await shows(t, { name: SHOW, place: part }, join(savedTo, 'Half here'))
    await (clipboard ? copies(t, { name: 'Copy', place: part }, [join(savedTo, 'Half here')]) : page.press({ name: 'Copy', place: part }, 'it says that it can’t', () => page.says('It wasn’t copied.')))
    await page.press({ name: 'Done', place: part }, 'back to the Send screen', async () => (await idle()) && !(await t.transfer(studio)))
  })
  await t.home()
  await check('Nothing of it came: it’s never called Received', async () => {
    const file = files.file('not for us.txt', 500)
    await incoming(t, studio, file)
    const allow = forbidden(file)
    const none = 'Nothing arrived'
    await page.press({ name: 'Accept' }, 'it says so', () => page.on(none), { ms: 20_000 })
    allow()
    if (!(await page.says(`Ithmo isn’t allowed to open it on ${studio.name}.`))) throw new Error('it doesn’t say why')
    if (!(await studio.nothingKept())) throw new Error('something is left of it')
    await opensReport(t, { name: 'Report a problem', place: none }, /^Receiving from .+ stopped\. Ithmo isn’t allowed to open it on /)
    await closesReport(t)
    await page.press({ name: 'OK', place: none }, 'back to the Send screen', async () => (await idle()) && !(await t.transfer(studio)))
  })
  await t.home()

  // ---- Under way ---------------------------------------------------------
  const under = `Receiving from ${studio.name}`
  const phase = async () => (await t.transfer(studio))?.phase
  const bytes = async () => (await t.transfer(studio)).bytes
  const moves = async () => {
    const now = await bytes()
    return until('it moves on', async () => (await bytes()) > now, 6000)
  }
  const big = files.file('concert.mov', 70 * MB)
  const start = async () => {
    if ((await phase()) === 'running' && (await page.on(under).catch(() => false))) return
    await coming(t, studio, big)
  }

  await check('Receiving: about this speed, and a report from there', async () => {
    await start()
    await page.press({ name: 'About this speed', place: under }, 'a small card says what it depends on', () => page.has(/^Seems far too slow/))
    await page.key('Escape')
    await until('Esc closes it', async () => !(await page.has(/^Seems far too slow/)))
    await page.press({ name: 'About this speed', place: under }, 'a small card says what it depends on', () => page.has(/^Seems far too slow/))
    await opensReport(t, /^Seems far too slow/, WAS_SLOW)
    await closesReport(t)
  })
  await check('Receiving: Pause, then Resume', async () => {
    await start()
    await page.press({ name: 'Pause', place: under }, 'nothing moves, and the other computer knows who paused', async () => {
      if (!(await page.on('Paused')) || !(await there((x) => x.pausedBy === 'there'))) return false
      const now = await bytes()
      await sleep(1200)
      return (await bytes()) === now
    }, { ms: 15_000 })
    await page.press({ name: 'Resume', place: 'Paused' }, 'it goes on', async () => (await page.on(under)) && moves(), { ms: 15_000 })
  })
  await check('Receiving: Cancel asks first; Stop receiving stops it on both computers', async () => {
    await start()
    await cancels(t, studio, under, false)
    await page.press({ name: 'Keep receiving', place: under }, 'it goes on', async () => (await page.has('Pause')) && moves(), { ms: 15_000 })
    await stops(t, studio, under, false)
    await page.press({ name: 'OK', place: 'Cancelled' }, 'back to the Send screen', idle)
  })
  await t.home()
  await check('Receiving, paused: Stop receiving', async () => {
    await start()
    await page.press({ name: 'Pause', place: under }, 'nothing moves', () => page.on('Paused'))
    await stops(t, studio, 'Paused', false)
  })
  await t.home()
  await check('Receiving: the other computer cancels, and it says so', async () => {
    await start()
    await studio.order('cancel')
    const by = `Cancelled by ${studio.name}`
    await until('it says by whom', async () => (await page.on(by)) && studio.nothingKept())
    await page.press({ name: 'OK', place: by }, 'back to the Send screen', idle)
  })
  await t.home()

  await check('Receiving several: Show all opens the list, Hide closes it', async () => {
    await coming(t, studio, files.file('one of three.txt', 200), files.file('two of three.txt', 300), big)
    const rows = () => page.exec('return document.querySelectorAll("[role=group] li[aria-posinset]").length')
    await page.press({ name: 'Show all', place: under }, 'the list opens', async () => (await rows()) === 3)
    await page.press({ name: 'Hide', place: under }, 'it’s one row again', async () => !(await rows()))
  })
  await t.home()
  await check('More is added there: it says so, one of them is taken off here, and Received counts the rest', async () => {
    await page.invoke('portal_set_incoming', { peerId: studio.id, value: 'always' })
    const more = [files.file('one more.txt', 4000), files.folder('And more', { 'a.txt': 30 })]
    const not = files.file('not this one.txt', 5000)
    studio.line.rate = SLOW
    await studio.send(big)
    await until('it’s coming, without a question', async () => (await page.on(under)) && (await bytes()) > 0, 15_000)
    await studio.send(...more, not)
    await until('it counts them in', () => page.says('3 more items added. They come next.'))
    // Mission 12 §17: it opens here as well, and what's taken off doesn't come; there it says who did it
    await page.press({ name: 'Show what was added', place: under }, 'each of them is there', async () => !!(await page.has({ name: `Remove ${basename(not)}`, place: under })))
    await takesOff(t, under, basename(not), async () => (await page.says('2 more items added. They come next.')) && !(await page.has({ name: `Remove ${basename(not)}`, place: under })))
    await studio.event('transfer', (x) => x.direction === 'out' && x.takenOff?.items === 1, 10_000)
    await page.press({ name: 'Hide what was added', place: under }, 'the list closes', async () => !(await page.has({ name: `Remove ${basename(more[0])}`, place: under })))
    // …and all of it at once; what’s added after that comes
    await takesOff(t, under, 'the 2 added items', async () => !(await page.says('2 more items added.')))
    await studio.event('transfer', (x) => x.direction === 'out' && x.takenOff?.items === 3, 10_000)
    await studio.send(...more)
    await until('it counts those in', () => page.says('2 more items added. They come next.'))
    studio.line.rate = Infinity
    await until('Received counts it all', async () => (await page.on('Received')) && page.says('3 items'), 60_000)
    const { savedTo } = (await t.transfer(studio)).result
    for (const path of [big, ...more]) if (!same(path, join(savedTo, basename(path)))) throw new Error(`${basename(path)} isn’t the same in ${savedTo}`)
    if (existsSync(join(savedTo, basename(not)))) throw new Error('what was taken off is there all the same')
  })
  await page.invoke('portal_set_incoming', { peerId: studio.id, value: 'ask' })
  await t.home()

  await check('While something comes from there: the next files for there wait, and can be taken back', async () => {
    await start()
    for (const names of [['afterwards.txt'], ['later.txt', 'later still.txt']]) {
      await list(t, ...names.map((name) => files.file(name)))
      await page.press({ name: `Send next to ${studio.name}` }, 'they wait behind this one', async () => (await page.on(under)) && (await page.snap()).next.length === 1 && page.says(`Next for ${studio.name}:`))
      await page.press({ name: `Don’t send ${names.length === 1 ? names[0] : `${names.length} files`}`, place: under }, 'they’re off again, and the first comes on', async () => !(await page.snap()).next.length && page.on(under))
    }
  })
  await check('While something comes from there: the next files go by themselves', async () => {
    await start()
    const second = files.file('and back to there.txt', 5000)
    await list(t, second)
    await page.press({ name: `Send next to ${studio.name}` }, 'they wait behind this one', async () => (await page.snap()).next.length === 1)
    studio.line.rate = Infinity
    const { id } = await studio.event('transfer', (x) => x.direction === 'in' && x.phase === 'offered', 40_000)
    await studio.order('accept')
    await arrived(studio, id, [second])
  })
  studio.line.rate = Infinity
  await t.home()

  await check('Too big for this computer: it says so before anything comes', async () => {
    await studio.send(files.huge('everything.bin', 8e12))
    await until('it asks, or says that there’s no room', async () => /wants to send you|Transfer stopped/.test(await page.heading()))
    if (await page.has({ name: 'Accept', place: asks })) await page.press({ name: 'Accept', place: asks }, 'it says that there isn’t enough space', () => page.on('Transfer stopped'))
    if (!(await page.says(/not enough space/i))) throw new Error('it doesn’t say why')
    await page.press({ name: 'OK', place: 'Transfer stopped' }, 'back to the Send screen', idle)
  })
  await t.home()
}
